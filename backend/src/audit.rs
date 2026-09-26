//! Compliance audit logging.
//!
//! An append-only `audit_log` table plus a small writer used from HTTP handlers
//! to record *who did what, from where, and when* for AML, GDPR, admin-security
//! and payments review. This is the Frontend half of the cross-service design in
//! `COMPLIANCE_AUDIT_LOG_PLAN.md`; the Bot keeps its own `event_audit_log` for
//! money-movement events and a read view unions the two.
//!
//! Two write paths:
//! * [`record`] — best-effort. Logs a warning on failure but never propagates an
//!   error, so ordinary user actions are never broken by an audit hiccup.
//! * [`record_or_refuse`] — for the "must-log-or-refuse" critical set (credential
//!   reveal, admin tier grant, account deletion). Returns `Err` if the write
//!   fails so the caller can refuse the action.
//!
//! Call sites MUST NOT place secrets (API keys, exchange secrets, passphrases,
//! passwords, TOTP seeds, JWTs) into `metadata`. As a safety net, [`record`]
//! strips a denylist of sensitive keys before insert — but log *that* a secret
//! was revealed and *which* credential, never the value.

use std::sync::OnceLock;

use axum::http::HeaderMap;
use chrono::{DateTime, SubsecRound, Utc};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, QueryBuilder, Row};
use uuid::Uuid;

use crate::auth::UserIdentity;

/// Event category — the compliance regime a row belongs to.
pub mod category {
    pub const AUTH: &str = "auth";
    pub const ADMIN: &str = "admin";
    pub const PAYMENT: &str = "payment";
    pub const SUBSCRIPTION: &str = "subscription";
    pub const GDPR: &str = "gdpr";
    pub const CREDENTIAL: &str = "credential";
    pub const FINANCIAL: &str = "financial";
}

/// Severity — drives alerting; `critical` rows should page.
pub mod severity {
    pub const INFO: &str = "info";
    pub const WARNING: &str = "warning";
    pub const CRITICAL: &str = "critical";
}

/// Metadata keys that must never be persisted, even if a caller accidentally
/// includes them. Matched case-insensitively against the top-level object keys.
const SENSITIVE_KEYS: &[&str] = &[
    "secret",
    "secret_key",
    "api_key",
    "apikey",
    "passphrase",
    "password",
    "private_key",
    "privatekey",
    "token",
    "access_token",
    "refresh_token",
    "totp_secret",
    "seed",
    "mnemonic",
];

/// Create the append-only `audit_log` table, its indexes, and a guard trigger
/// that rejects any `UPDATE`/`DELETE` so the table is tamper-evident even if the
/// app runs as the table owner. Idempotent; safe to call on every boot.
pub async fn initialize_audit_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS audit_log (
            id                BIGSERIAL PRIMARY KEY,
            occurred_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),

            actor_user_id     UUID,
            actor_username    TEXT,
            actor_is_admin    BOOLEAN NOT NULL DEFAULT FALSE,
            actor_ip          TEXT,
            actor_user_agent  TEXT,
            actor_fingerprint TEXT,

            category          TEXT NOT NULL,
            event_type        TEXT NOT NULL,
            severity          TEXT NOT NULL DEFAULT 'info',
            success           BOOLEAN NOT NULL DEFAULT TRUE,

            target_user_id    UUID,
            target_type       TEXT,
            target_id         TEXT,
            target_label      TEXT,

            description       TEXT,
            metadata          JSONB NOT NULL DEFAULT '{}'::jsonb,
            http_status       INTEGER,
            correlation_id    UUID
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Optional tamper-evidence hash chain (populated only when AUDIT_HASH_CHAIN
    // is enabled). `row_hash = sha256(prev_hash || canonical(row))`, so any
    // after-the-fact edit/removal — even by a DB superuser who bypasses the
    // append-only trigger — breaks the chain and is detectable via `verify_chain`.
    for statement in [
        "ALTER TABLE audit_log ADD COLUMN IF NOT EXISTS prev_hash TEXT",
        "ALTER TABLE audit_log ADD COLUMN IF NOT EXISTS row_hash TEXT",
    ] {
        sqlx::query(statement).execute(pool).await?;
    }

    for statement in [
        "CREATE INDEX IF NOT EXISTS audit_log_actor_idx ON audit_log(actor_user_id, occurred_at DESC)",
        "CREATE INDEX IF NOT EXISTS audit_log_target_idx ON audit_log(target_user_id, occurred_at DESC)",
        "CREATE INDEX IF NOT EXISTS audit_log_type_idx ON audit_log(event_type, occurred_at DESC)",
        "CREATE INDEX IF NOT EXISTS audit_log_category_idx ON audit_log(category, occurred_at DESC)",
        "CREATE INDEX IF NOT EXISTS audit_log_time_idx ON audit_log(occurred_at DESC)",
    ] {
        sqlx::query(statement).execute(pool).await?;
    }

    // Append-only enforcement: reject mutations/deletes at the DB layer. This is
    // belt-and-suspenders alongside the intended insert-only runtime role; even
    // if the app connects as the owner, history cannot be silently rewritten.
    sqlx::query(
        r#"
        CREATE OR REPLACE FUNCTION audit_log_block_mutation() RETURNS trigger AS $$
        BEGIN
            RAISE EXCEPTION 'audit_log is append-only; % is not permitted', TG_OP;
        END;
        $$ LANGUAGE plpgsql
        "#,
    )
    .execute(pool)
    .await?;
    sqlx::query("DROP TRIGGER IF EXISTS audit_log_no_mutation ON audit_log")
        .execute(pool)
        .await?;
    sqlx::query(
        "CREATE TRIGGER audit_log_no_mutation BEFORE UPDATE OR DELETE ON audit_log \
         FOR EACH ROW EXECUTE FUNCTION audit_log_block_mutation()",
    )
    .execute(pool)
    .await?;

    initialize_audit_view(pool).await?;

    Ok(())
}

/// Columns the unified compliance view exposes, in CSV order. Shared by the
/// view definition, the JSON query, and the CSV exporter so the three never
/// drift.
const VIEW_COLUMNS: &[&str] = &[
    "source_service",
    "occurred_at",
    "actor_user_id",
    "actor_username",
    "actor_is_admin",
    "actor_ip",
    "category",
    "event_type",
    "severity",
    "success",
    "target_user_id",
    "target_type",
    "target_id",
    "description",
    "metadata",
    "correlation_id",
];

/// Frontend half of the unified view — `audit_log` normalised to [`VIEW_COLUMNS`].
const FRONTEND_VIEW_SELECT: &str = "SELECT 'frontend'::text AS source_service, \
     occurred_at, actor_user_id, actor_username, actor_is_admin, actor_ip, \
     category, event_type, severity, success, \
     target_user_id, target_type, target_id, description, metadata, correlation_id \
     FROM audit_log";

/// Bot half — `event_audit_log` (money-movement events) mapped onto the same
/// shape. The Bot table carries no actor/admin/IP context, so those are NULL and
/// every row is categorised `financial`.
const BOT_VIEW_SELECT: &str = "SELECT 'bot'::text AS source_service, \
     occurred_at, user_id AS actor_user_id, NULL::text AS actor_username, \
     FALSE AS actor_is_admin, NULL::text AS actor_ip, \
     'financial'::text AS category, event_type, 'info'::text AS severity, TRUE AS success, \
     user_id AS target_user_id, NULL::text AS target_type, NULL::text AS target_id, \
     producer AS description, payload AS metadata, correlation_id \
     FROM event_audit_log";

/// (Re)create `compliance_audit_view`, a read-only UNION of the Frontend
/// `audit_log` and the Bot's `event_audit_log`, so one query/export answers
/// cross-service compliance questions ("who revealed credentials AND what trades
/// executed last quarter"). The Bot table lives in the same shared Postgres but
/// is created by a different service, so we only union it when it exists and fall
/// back to a Frontend-only view (and tolerate Bot schema drift) otherwise. Runs
/// on every boot, so the view upgrades to the union once the Bot table appears.
async fn initialize_audit_view(pool: &PgPool) -> Result<(), sqlx::Error> {
    let bot_exists: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.event_audit_log')::text")
            .fetch_one(pool)
            .await?;

    if bot_exists.is_some() {
        let union_sql = format!(
            "CREATE OR REPLACE VIEW compliance_audit_view AS {FRONTEND_VIEW_SELECT} \
             UNION ALL {BOT_VIEW_SELECT}"
        );
        if sqlx::query(&union_sql).execute(pool).await.is_ok() {
            return Ok(());
        }
        // Bot table exists but its columns drifted from what we expect; don't
        // let that break compliance reads — fall through to Frontend-only.
        tracing::warn!(
            "event_audit_log present but union view creation failed; \
             compliance_audit_view will cover Frontend audit_log only"
        );
    }

    let frontend_only =
        format!("CREATE OR REPLACE VIEW compliance_audit_view AS {FRONTEND_VIEW_SELECT}");
    sqlx::query(&frontend_only).execute(pool).await?;
    Ok(())
}

/// Filters for a compliance audit query. All fields optional; absent = no filter.
#[derive(Debug, Default)]
pub struct AuditQuery {
    pub category: Option<String>,
    pub event_type: Option<String>,
    pub source_service: Option<String>,
    pub actor_user_id: Option<Uuid>,
    pub target_user_id: Option<Uuid>,
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    pub limit: i64,
}

impl AuditQuery {
    /// Clamp the limit into a sane range (1..=10000), defaulting to 500 when 0.
    pub fn clamped_limit(&self) -> i64 {
        match self.limit {
            0 => 500,
            n => n.clamp(1, 10_000),
        }
    }
}

/// Run a filtered read against `compliance_audit_view`, newest first. Returns one
/// JSON object per row (keys = [`VIEW_COLUMNS`]).
pub async fn query(pool: &PgPool, q: &AuditQuery) -> Result<Vec<Value>, sqlx::Error> {
    let mut qb: QueryBuilder<sqlx::Postgres> =
        QueryBuilder::new("SELECT to_jsonb(v) FROM compliance_audit_view v WHERE TRUE");
    if let Some(category) = &q.category {
        qb.push(" AND category = ").push_bind(category.clone());
    }
    if let Some(event_type) = &q.event_type {
        qb.push(" AND event_type = ").push_bind(event_type.clone());
    }
    if let Some(source) = &q.source_service {
        qb.push(" AND source_service = ").push_bind(source.clone());
    }
    if let Some(actor) = q.actor_user_id {
        qb.push(" AND actor_user_id = ").push_bind(actor);
    }
    if let Some(target) = q.target_user_id {
        qb.push(" AND target_user_id = ").push_bind(target);
    }
    if let Some(since) = q.since {
        qb.push(" AND occurred_at >= ").push_bind(since);
    }
    if let Some(until) = q.until {
        qb.push(" AND occurred_at <= ").push_bind(until);
    }
    qb.push(" ORDER BY occurred_at DESC LIMIT ")
        .push_bind(q.clamped_limit());
    qb.build_query_scalar::<Value>().fetch_all(pool).await
}

/// Render query rows as RFC-4180 CSV with a fixed header ([`VIEW_COLUMNS`]).
/// `metadata` is emitted as compact JSON inside a single cell.
pub fn rows_to_csv(rows: &[Value]) -> String {
    let mut out = String::new();
    out.push_str(&VIEW_COLUMNS.join(","));
    out.push('\n');
    for row in rows {
        let cells: Vec<String> = VIEW_COLUMNS
            .iter()
            .map(|col| {
                let cell = match row.get(*col) {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(s)) => s.clone(),
                    Some(other) => other.to_string(),
                };
                csv_escape(&cell)
            })
            .collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

/// Quote a CSV field if it contains a comma, quote, or newline (RFC 4180).
fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// Who performed the action and the request context they came from.
#[derive(Debug, Clone, Default)]
pub struct Actor {
    pub user_id: Option<Uuid>,
    pub username: Option<String>,
    pub is_admin: bool,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub fingerprint: Option<String>,
}

impl Actor {
    /// Build from a validated identity, pulling request context from headers.
    pub fn from_identity(identity: &UserIdentity, headers: &HeaderMap) -> Self {
        Self {
            user_id: Some(identity.user_id),
            username: Some(identity.username.clone()),
            is_admin: identity.is_admin,
            ip: client_ip(headers),
            user_agent: user_agent(headers),
            fingerprint: fingerprint(headers),
        }
    }

    /// Unauthenticated/unknown actor — for failed logins and pre-auth events.
    /// `username` is the identifier the caller *attempted*, not a verified one.
    pub fn anonymous(headers: &HeaderMap, attempted_username: Option<String>) -> Self {
        Self {
            user_id: None,
            username: attempted_username,
            is_admin: false,
            ip: client_ip(headers),
            user_agent: user_agent(headers),
            fingerprint: fingerprint(headers),
        }
    }
}

/// Best-effort client IP from proxy headers (honours the same trusted headers as
/// `resolve_client_ip`). Header-only: these handlers don't all carry the socket
/// `ConnectInfo`, and behind Traefik the real IP arrives in these headers anyway.
fn client_ip(headers: &HeaderMap) -> Option<String> {
    for name in ["cf-connecting-ip", "x-real-ip", "x-forwarded-for"] {
        if let Some(value) = headers.get(name).and_then(|v| v.to_str().ok()) {
            // X-Forwarded-For is a comma list; the first hop is the client.
            if let Some(first) = value.split(',').next() {
                let trimmed = first.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(512).collect())
}

fn fingerprint(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-machine-fingerprint")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
}

/// A single audit record, built fluently and handed to [`record`].
#[derive(Debug, Clone)]
pub struct AuditEvent {
    actor: Actor,
    category: &'static str,
    event_type: String,
    severity: &'static str,
    success: bool,
    target_user_id: Option<Uuid>,
    target_type: Option<String>,
    target_id: Option<String>,
    target_label: Option<String>,
    description: Option<String>,
    metadata: Value,
    http_status: Option<i32>,
    correlation_id: Option<Uuid>,
}

impl AuditEvent {
    pub fn new(actor: Actor, category: &'static str, event_type: impl Into<String>) -> Self {
        Self {
            actor,
            category,
            event_type: event_type.into(),
            severity: severity::INFO,
            success: true,
            target_user_id: None,
            target_type: None,
            target_id: None,
            target_label: None,
            description: None,
            metadata: json!({}),
            http_status: None,
            correlation_id: None,
        }
    }

    pub fn severity(mut self, severity: &'static str) -> Self {
        self.severity = severity;
        self
    }

    pub fn success(mut self, success: bool) -> Self {
        self.success = success;
        self
    }

    pub fn target_user(mut self, user_id: Uuid) -> Self {
        self.target_user_id = Some(user_id);
        self
    }

    pub fn target(
        mut self,
        target_type: impl Into<String>,
        id: impl Into<String>,
        label: Option<String>,
    ) -> Self {
        self.target_type = Some(target_type.into());
        self.target_id = Some(id.into());
        self.target_label = label;
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn metadata(mut self, metadata: Value) -> Self {
        self.metadata = metadata;
        self
    }

    pub fn http_status(mut self, status: i32) -> Self {
        self.http_status = Some(status);
        self
    }

    pub fn correlation_id(mut self, id: Uuid) -> Self {
        self.correlation_id = Some(id);
        self
    }

    async fn insert(&self, pool: &PgPool) -> Result<(), sqlx::Error> {
        let metadata = redact(self.metadata.clone());
        if hash_chain_enabled() {
            self.insert_chained(pool, &metadata).await
        } else {
            self.insert_plain(pool, &metadata).await
        }
    }

    /// Plain append — `occurred_at` defaults to NOW(), no hash columns.
    async fn insert_plain(&self, pool: &PgPool, metadata: &Value) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO audit_log \
                (actor_user_id, actor_username, actor_is_admin, actor_ip, actor_user_agent, \
                 actor_fingerprint, category, event_type, severity, success, \
                 target_user_id, target_type, target_id, target_label, \
                 description, metadata, http_status, correlation_id) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)",
        )
        .bind(self.actor.user_id)
        .bind(self.actor.username.as_deref())
        .bind(self.actor.is_admin)
        .bind(self.actor.ip.as_deref())
        .bind(self.actor.user_agent.as_deref())
        .bind(self.actor.fingerprint.as_deref())
        .bind(self.category)
        .bind(&self.event_type)
        .bind(self.severity)
        .bind(self.success)
        .bind(self.target_user_id)
        .bind(self.target_type.as_deref())
        .bind(self.target_id.as_deref())
        .bind(self.target_label.as_deref())
        .bind(self.description.as_deref())
        .bind(metadata)
        .bind(self.http_status)
        .bind(self.correlation_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Tamper-evident append. Serializes writers via a transaction-scoped advisory
    /// lock so the chain head can't race, links `row_hash` to the previous row's
    /// `row_hash`, and pins `occurred_at` (microsecond-truncated to match what
    /// Postgres stores) so [`verify_chain`] recomputes byte-identical digests.
    async fn insert_chained(&self, pool: &PgPool, metadata: &Value) -> Result<(), sqlx::Error> {
        let mut tx = pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(CHAIN_LOCK_KEY)
            .execute(&mut *tx)
            .await?;
        let prev_hash: Option<String> =
            sqlx::query_scalar("SELECT row_hash FROM audit_log ORDER BY id DESC LIMIT 1")
                .fetch_optional(&mut *tx)
                .await?
                .flatten();
        let occurred_at = Utc::now().trunc_subsecs(6);
        let row_hash = compute_row_hash(
            prev_hash.as_deref().unwrap_or(""),
            &occurred_at,
            self.category,
            &self.event_type,
            self.severity,
            self.success,
            self.actor.user_id,
            self.target_user_id,
            self.description.as_deref(),
            metadata,
        );
        sqlx::query(
            "INSERT INTO audit_log \
                (occurred_at, actor_user_id, actor_username, actor_is_admin, actor_ip, \
                 actor_user_agent, actor_fingerprint, category, event_type, severity, success, \
                 target_user_id, target_type, target_id, target_label, \
                 description, metadata, http_status, correlation_id, prev_hash, row_hash) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)",
        )
        .bind(occurred_at)
        .bind(self.actor.user_id)
        .bind(self.actor.username.as_deref())
        .bind(self.actor.is_admin)
        .bind(self.actor.ip.as_deref())
        .bind(self.actor.user_agent.as_deref())
        .bind(self.actor.fingerprint.as_deref())
        .bind(self.category)
        .bind(&self.event_type)
        .bind(self.severity)
        .bind(self.success)
        .bind(self.target_user_id)
        .bind(self.target_type.as_deref())
        .bind(self.target_id.as_deref())
        .bind(self.target_label.as_deref())
        .bind(self.description.as_deref())
        .bind(metadata)
        .bind(self.http_status)
        .bind(self.correlation_id)
        .bind(prev_hash)
        .bind(&row_hash)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// Advisory-lock key serializing hash-chain appends across all writers.
const CHAIN_LOCK_KEY: i64 = 0x4155_4449_545f_4348; // "AUDIT_CH"

/// Whether tamper-evidence hash chaining is on (env `AUDIT_HASH_CHAIN` truthy).
/// Read once; default off so the per-insert advisory lock is never paid unless
/// explicitly opted into.
fn hash_chain_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        matches!(
            std::env::var("AUDIT_HASH_CHAIN")
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// Build `row_hash = sha256_hex(prev_hash || canonical(row))`. The canonical
/// string joins the stable, compliance-relevant fields with a record separator;
/// `metadata` is canonicalised with sorted keys so a jsonb round-trip at verify
/// time reproduces it exactly.
#[allow(clippy::too_many_arguments)]
fn compute_row_hash(
    prev_hash: &str,
    occurred_at: &DateTime<Utc>,
    category: &str,
    event_type: &str,
    severity: &str,
    success: bool,
    actor_user_id: Option<Uuid>,
    target_user_id: Option<Uuid>,
    description: Option<&str>,
    metadata: &Value,
) -> String {
    let id = |v: Option<Uuid>| v.map(|u| u.to_string()).unwrap_or_default();
    let canonical = [
        occurred_at.to_rfc3339(),
        category.to_string(),
        event_type.to_string(),
        severity.to_string(),
        success.to_string(),
        id(actor_user_id),
        id(target_user_id),
        description.unwrap_or("").to_string(),
        canonical_json(metadata),
    ]
    .join("\u{1e}");
    let mut hasher = Sha256::new();
    hasher.update(prev_hash.as_bytes());
    hasher.update(canonical.as_bytes());
    hex::encode(hasher.finalize())
}

/// Deterministic JSON: object keys recursively sorted, no insignificant
/// whitespace. Stable across serde_json's `preserve_order` feature and jsonb
/// round-trips (Postgres normalises jsonb key order).
fn canonical_json(value: &Value) -> String {
    fn norm(v: &Value) -> Value {
        match v {
            Value::Object(map) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                Value::Object(
                    keys.into_iter()
                        .map(|k| (k.clone(), norm(&map[k])))
                        .collect(),
                )
            }
            Value::Array(items) => Value::Array(items.iter().map(norm).collect()),
            other => other.clone(),
        }
    }
    norm(value).to_string()
}

/// Result of a hash-chain integrity check.
#[derive(Debug, serde::Serialize)]
pub struct ChainVerification {
    pub enabled: bool,
    pub checked: i64,
    pub ok: bool,
    /// `id` of the first row whose hash didn't match (tamper/break point), if any.
    pub first_bad_id: Option<i64>,
}

/// Walk the hash-chained rows in `id` order and recompute each `row_hash`,
/// confirming the chain is intact. Only rows with a non-null `row_hash` (i.e.
/// written while chaining was enabled) participate; gaps before chaining was
/// turned on are ignored.
pub async fn verify_chain(pool: &PgPool) -> Result<ChainVerification, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, occurred_at, category, event_type, severity, success, \
                actor_user_id, target_user_id, description, metadata, prev_hash, row_hash \
         FROM audit_log WHERE row_hash IS NOT NULL ORDER BY id ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut prev = String::new();
    let mut checked: i64 = 0;
    for row in &rows {
        let occurred_at: DateTime<Utc> = row.get("occurred_at");
        let expected = compute_row_hash(
            &prev,
            &occurred_at,
            row.get::<&str, _>("category"),
            row.get::<&str, _>("event_type"),
            row.get::<&str, _>("severity"),
            row.get::<bool, _>("success"),
            row.get::<Option<Uuid>, _>("actor_user_id"),
            row.get::<Option<Uuid>, _>("target_user_id"),
            row.get::<Option<String>, _>("description").as_deref(),
            &row.get::<Value, _>("metadata"),
        );
        let stored: String = row.get("row_hash");
        if stored != expected {
            return Ok(ChainVerification {
                enabled: hash_chain_enabled(),
                checked,
                ok: false,
                first_bad_id: Some(row.get::<i64, _>("id")),
            });
        }
        prev = stored;
        checked += 1;
    }

    Ok(ChainVerification {
        enabled: hash_chain_enabled(),
        checked,
        ok: true,
        first_bad_id: None,
    })
}

/// Best-effort write. Failures are logged but swallowed so user actions are
/// never broken by an audit problem. Use for the vast majority of events.
pub async fn record(pool: &PgPool, event: AuditEvent) {
    if let Err(err) = event.insert(pool).await {
        tracing::error!(
            category = event.category,
            event_type = %event.event_type,
            "failed to write audit_log row: {err}"
        );
        return;
    }
    alert_if_critical(&event);
}

/// Must-log-or-refuse write for the critical set. Returns `Err` if the row can't
/// be persisted so the caller can refuse the underlying action.
pub async fn record_or_refuse(pool: &PgPool, event: &AuditEvent) -> Result<(), sqlx::Error> {
    if let Err(err) = event.insert(pool).await {
        tracing::error!(
            category = event.category,
            event_type = %event.event_type,
            "CRITICAL audit_log write failed, refusing action: {err}"
        );
        return Err(err);
    }
    alert_if_critical(event);
    Ok(())
}

/// Emit a high-visibility, structured signal for `critical`-severity events so
/// log-based alerting (the `audit_critical` target) can page on credential
/// reveals, admin tier grants, account deletions, etc.
fn alert_if_critical(event: &AuditEvent) {
    if event.severity == severity::CRITICAL {
        tracing::warn!(
            target: "audit_critical",
            category = event.category,
            event_type = %event.event_type,
            actor_user_id = ?event.actor.user_id,
            target_user_id = ?event.target_user_id,
            success = event.success,
            "CRITICAL compliance event recorded"
        );
    }
}

/// Drop sensitive top-level keys from a metadata object before persistence.
/// Defensive only — call sites should never include secrets in the first place.
fn redact(mut value: Value) -> Value {
    if let Value::Object(map) = &mut value {
        map.retain(|key, _| {
            let lower = key.to_ascii_lowercase();
            !SENSITIVE_KEYS.iter().any(|s| lower == *s)
        });
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_strips_sensitive_keys() {
        let cleaned = redact(json!({
            "broker": "okx",
            "secret_key": "abc123",
            "api_key": "k",
            "label": "main"
        }));
        assert_eq!(cleaned["broker"], json!("okx"));
        assert_eq!(cleaned["label"], json!("main"));
        assert!(cleaned.get("secret_key").is_none());
        assert!(cleaned.get("api_key").is_none());
    }

    #[test]
    fn redact_is_case_insensitive() {
        let cleaned = redact(json!({ "API_KEY": "x", "Passphrase": "y", "ok": 1 }));
        assert!(cleaned.get("API_KEY").is_none());
        assert!(cleaned.get("Passphrase").is_none());
        assert_eq!(cleaned["ok"], json!(1));
    }

    #[test]
    fn csv_export_has_header_and_escapes() {
        let rows = vec![json!({
            "source_service": "frontend",
            "event_type": "login_success",
            "description": "has, comma and \"quote\"",
            "metadata": { "tier": 2 }
        })];
        let csv = rows_to_csv(&rows);
        let mut lines = csv.lines();
        assert_eq!(lines.next().unwrap(), VIEW_COLUMNS.join(","));
        let data = lines.next().unwrap();
        assert!(data.contains("frontend"));
        assert!(data.contains("login_success"));
        // commas/quotes inside a field force quoting + doubled quotes
        assert!(data.contains("\"has, comma and \"\"quote\"\"\""));
        // nested object metadata becomes compact JSON in one cell; the inner
        // quotes are CSV-doubled and the cell is quoted: "{""tier"":2}"
        assert!(data.contains("\"{\"\"tier\"\":2}\""));
    }

    #[test]
    fn clamped_limit_defaults_and_bounds() {
        assert_eq!(AuditQuery::default().clamped_limit(), 500);
        assert_eq!(
            AuditQuery {
                limit: 50,
                ..Default::default()
            }
            .clamped_limit(),
            50
        );
        assert_eq!(
            AuditQuery {
                limit: 999_999,
                ..Default::default()
            }
            .clamped_limit(),
            10_000
        );
    }

    #[test]
    fn canonical_json_is_key_order_independent() {
        let a = json!({ "b": 1, "a": { "y": 2, "x": 3 } });
        let b = json!({ "a": { "x": 3, "y": 2 }, "b": 1 });
        assert_eq!(canonical_json(&a), canonical_json(&b));
        assert_eq!(canonical_json(&a), "{\"a\":{\"x\":3,\"y\":2},\"b\":1}");
    }

    #[test]
    fn row_hash_chains_and_detects_tamper() {
        let ts = "2026-06-13T00:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let meta = json!({ "tier": 2 });
        let h1 = compute_row_hash(
            "",
            &ts,
            "auth",
            "login_success",
            "info",
            true,
            None,
            None,
            Some("x"),
            &meta,
        );
        let h2 = compute_row_hash(
            &h1, &ts, "auth", "logout", "info", true, None, None, None, &meta,
        );
        // Deterministic + chained: same inputs reproduce the same hash.
        assert_eq!(
            h2,
            compute_row_hash(&h1, &ts, "auth", "logout", "info", true, None, None, None, &meta)
        );
        // Any field change (here event_type) yields a different hash.
        let tampered = compute_row_hash(
            &h1,
            &ts,
            "auth",
            "login_failure",
            "info",
            true,
            None,
            None,
            None,
            &meta,
        );
        assert_ne!(h2, tampered);
        // 64 hex chars = sha256.
        assert_eq!(h1.len(), 64);
    }
}
