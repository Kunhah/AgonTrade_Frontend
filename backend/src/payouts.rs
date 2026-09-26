use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::shared::postgres;

const MIN_WITHDRAWAL_CENTS: i64 = 5_000;
const MAX_PENDING_NOTES_LEN: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrincipalType {
    Affiliate,
    Reseller,
    Creator,
}

impl PrincipalType {
    pub fn as_str(&self) -> &'static str {
        match self {
            PrincipalType::Affiliate => "affiliate",
            PrincipalType::Reseller => "reseller",
            PrincipalType::Creator => "creator",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "affiliate" => Some(PrincipalType::Affiliate),
            "reseller" => Some(PrincipalType::Reseller),
            "creator" => Some(PrincipalType::Creator),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PayoutMethod {
    Crypto,
    StripeConnect,
    /// Fiat payout to a PayPal account, settled via the PayPal Payouts API.
    PayPal,
}

impl PayoutMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            PayoutMethod::Crypto => "crypto",
            PayoutMethod::StripeConnect => "stripe_connect",
            PayoutMethod::PayPal => "paypal",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "crypto" => Some(PayoutMethod::Crypto),
            "stripe_connect" => Some(PayoutMethod::StripeConnect),
            "paypal" => Some(PayoutMethod::PayPal),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PayoutStatus {
    Pending,
    Approved,
    Processing,
    Paid,
    Rejected,
}

impl PayoutStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PayoutStatus::Pending => "pending",
            PayoutStatus::Approved => "approved",
            PayoutStatus::Processing => "processing",
            PayoutStatus::Paid => "paid",
            PayoutStatus::Rejected => "rejected",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(PayoutStatus::Pending),
            "approved" => Some(PayoutStatus::Approved),
            "processing" => Some(PayoutStatus::Processing),
            "paid" => Some(PayoutStatus::Paid),
            "rejected" => Some(PayoutStatus::Rejected),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PayoutDestination {
    pub method: PayoutMethod,
    /// Required for `crypto`: target wallet address.
    pub wallet_address: Option<String>,
    /// Optional for `crypto`: chain hint (e.g. "ethereum", "polygon", "base").
    pub network: Option<String>,
    /// Required for `stripe_connect`: connected account id (acct_...).
    pub stripe_account_id: Option<String>,
    /// Required for `paypal`: the recipient's PayPal account email.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paypal_email: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PayoutRequestRecord {
    pub id: Uuid,
    pub principal_type: PrincipalType,
    pub principal_id: String,
    pub amount_cents: i64,
    pub currency: String,
    pub method: PayoutMethod,
    pub destination: PayoutDestination,
    pub status: PayoutStatus,
    pub requested_at: DateTime<Utc>,
    pub processed_at: Option<DateTime<Utc>>,
    pub processed_by: Option<String>,
    pub tx_ref: Option<String>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BalanceSummary {
    pub principal_type: PrincipalType,
    pub principal_id: String,
    pub currency: String,
    pub lifetime_cents: i64,
    pub pending_cents: i64,
    pub paid_cents: i64,
    pub available_cents: i64,
    pub min_withdrawal_cents: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WithdrawRequestPayload {
    pub amount_cents: i64,
    pub method: PayoutMethod,
    pub wallet_address: Option<String>,
    pub network: Option<String>,
    pub stripe_account_id: Option<String>,
    pub paypal_email: Option<String>,
    pub notes: Option<String>,
}

#[derive(Clone)]
pub struct PayoutsService {
    pool: PgPool,
}

impl PayoutsService {
    pub async fn new_from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env()
            .map_err(|_| "POSTGRES_DATABASE_URL is required".to_string())?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| format!("Failed to connect to Postgres: {e}"))?;
        initialize_schema(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn compute_balance(
        &self,
        principal_type: PrincipalType,
        principal_id: &str,
    ) -> Result<BalanceSummary, String> {
        let lifetime = self.lifetime_cents(principal_type, principal_id).await?;
        let (pending_cents, paid_cents) =
            self.withdrawal_totals(principal_type, principal_id).await?;
        // committed = pending + approved + processing + paid; rejected does not consume balance.
        let committed = pending_cents.saturating_add(paid_cents);
        let available = lifetime.saturating_sub(committed).max(0);
        Ok(BalanceSummary {
            principal_type,
            principal_id: principal_id.to_string(),
            currency: "usd".to_string(),
            lifetime_cents: lifetime,
            pending_cents,
            paid_cents,
            available_cents: available,
            min_withdrawal_cents: MIN_WITHDRAWAL_CENTS,
        })
    }

    pub async fn list_for_principal(
        &self,
        principal_type: PrincipalType,
        principal_id: &str,
    ) -> Vec<PayoutRequestRecord> {
        sqlx::query(
            r#"
            SELECT id, principal_type, principal_id, amount_cents, currency, method,
                   destination, status, requested_at, processed_at, processed_by, tx_ref, notes
            FROM payout_requests
            WHERE principal_type = $1 AND principal_id = $2
            ORDER BY requested_at DESC, id ASC
            "#,
        )
        .bind(principal_type.as_str())
        .bind(principal_id)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(payout_record_from_row)
        .collect()
    }

    pub async fn request_withdrawal(
        &self,
        principal_type: PrincipalType,
        principal_id: &str,
        payload: WithdrawRequestPayload,
    ) -> Result<PayoutRequestRecord, String> {
        if principal_id.trim().is_empty() {
            return Err("Missing principal id".to_string());
        }
        let amount_cents = payload.amount_cents;
        if amount_cents < MIN_WITHDRAWAL_CENTS {
            return Err(format!(
                "Minimum withdrawal is {} cents",
                MIN_WITHDRAWAL_CENTS
            ));
        }
        let destination = build_destination(payload.method, &payload)?;
        let notes = payload.notes.and_then(|n| {
            let trimmed = n.trim();
            if trimmed.is_empty() {
                None
            } else if trimmed.len() > MAX_PENDING_NOTES_LEN {
                Some(trimmed[..MAX_PENDING_NOTES_LEN].to_string())
            } else {
                Some(trimmed.to_string())
            }
        });
        let balance = self.compute_balance(principal_type, principal_id).await?;
        if amount_cents > balance.available_cents {
            return Err("Amount exceeds available balance".to_string());
        }
        let destination_json = serde_json::to_value(&destination)
            .map_err(|e| format!("Failed to serialize destination: {e}"))?;
        let id = Uuid::new_v4();
        let now = Utc::now();
        sqlx::query(
            r#"
            INSERT INTO payout_requests (
                id, principal_type, principal_id, amount_cents, currency, method,
                destination, status, requested_at, notes
            )
            VALUES ($1, $2, $3, $4, 'usd', $5, $6, 'pending', $7, $8)
            "#,
        )
        .bind(id)
        .bind(principal_type.as_str())
        .bind(principal_id)
        .bind(amount_cents)
        .bind(payload.method.as_str())
        .bind(&destination_json)
        .bind(now)
        .bind(notes.clone())
        .execute(&self.pool)
        .await
        .map_err(|e| {
            // Unique partial index on (principal_type, principal_id) WHERE status='pending'
            // makes duplicate pending requests fail.
            if e.to_string().contains("payout_requests_one_pending") {
                "A pending withdrawal already exists. Wait for it to be processed.".to_string()
            } else {
                format!("Failed to record withdrawal request: {e}")
            }
        })?;
        Ok(PayoutRequestRecord {
            id,
            principal_type,
            principal_id: principal_id.to_string(),
            amount_cents,
            currency: "usd".to_string(),
            method: payload.method,
            destination,
            status: PayoutStatus::Pending,
            requested_at: now,
            processed_at: None,
            processed_by: None,
            tx_ref: None,
            notes,
        })
    }

    pub async fn list_admin(
        &self,
        principal_type: Option<PrincipalType>,
        status: Option<PayoutStatus>,
        limit: i64,
    ) -> Vec<PayoutRequestRecord> {
        let limit = limit.clamp(1, 500);
        let rows = sqlx::query(
            r#"
            SELECT id, principal_type, principal_id, amount_cents, currency, method,
                   destination, status, requested_at, processed_at, processed_by, tx_ref, notes
            FROM payout_requests
            WHERE ($1::TEXT IS NULL OR principal_type = $1)
              AND ($2::TEXT IS NULL OR status = $2)
            ORDER BY
              CASE status WHEN 'pending' THEN 0 WHEN 'approved' THEN 1 WHEN 'processing' THEN 2
                          WHEN 'paid' THEN 3 ELSE 4 END,
              requested_at DESC
            LIMIT $3
            "#,
        )
        .bind(principal_type.map(|p| p.as_str()))
        .bind(status.map(|s| s.as_str()))
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        rows.into_iter()
            .filter_map(payout_record_from_row)
            .collect()
    }

    pub async fn transition_status(
        &self,
        id: Uuid,
        from_allowed: &[PayoutStatus],
        to: PayoutStatus,
        processed_by: &str,
        tx_ref: Option<String>,
        notes: Option<String>,
    ) -> Result<PayoutRequestRecord, String> {
        let allowed: Vec<&str> = from_allowed.iter().map(|s| s.as_str()).collect();
        let now = Utc::now();
        let row = sqlx::query(
            r#"
            UPDATE payout_requests
            SET status = $1,
                processed_at = $2,
                processed_by = $3,
                tx_ref = COALESCE($4, tx_ref),
                notes = COALESCE($5, notes)
            WHERE id = $6 AND status = ANY($7)
            RETURNING id, principal_type, principal_id, amount_cents, currency, method,
                      destination, status, requested_at, processed_at, processed_by, tx_ref, notes
            "#,
        )
        .bind(to.as_str())
        .bind(now)
        .bind(processed_by)
        .bind(tx_ref)
        .bind(notes)
        .bind(id)
        .bind(&allowed)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| format!("Failed to update payout request: {e}"))?;

        let Some(row) = row else {
            return Err("Payout request not found or not in an allowed state".to_string());
        };
        payout_record_from_row(row).ok_or_else(|| "Malformed payout row".to_string())
    }

    /// Load a single payout request by id (admin use — e.g. before dispatching
    /// a PayPal payout so we know the amount and recipient email).
    pub async fn get_by_id(&self, id: Uuid) -> Option<PayoutRequestRecord> {
        let row = sqlx::query(
            r#"
            SELECT id, principal_type, principal_id, amount_cents, currency, method,
                   destination, status, requested_at, processed_at, processed_by, tx_ref, notes
            FROM payout_requests
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()?;
        payout_record_from_row(row)
    }

    async fn lifetime_cents(
        &self,
        principal_type: PrincipalType,
        principal_id: &str,
    ) -> Result<i64, String> {
        let total: Option<i64> = match principal_type {
            PrincipalType::Affiliate => sqlx::query_scalar(
                "SELECT COALESCE(SUM(amount_cents), 0)::BIGINT FROM affiliate_payouts WHERE affiliate_address = $1",
            )
            .bind(principal_id)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| format!("Failed to read affiliate lifetime payouts: {e}"))?,
            PrincipalType::Reseller => sqlx::query_scalar(
                "SELECT COALESCE(SUM(payout_cents), 0)::BIGINT FROM reseller_sales WHERE reseller_id = $1",
            )
            .bind(principal_id)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| format!("Failed to read reseller lifetime payouts: {e}"))?,
            // Creator earnings are keyed by the creator's user UUID (as text).
            PrincipalType::Creator => sqlx::query_scalar(
                "SELECT COALESCE(SUM(amount_cents), 0)::BIGINT FROM creator_earnings WHERE creator_id = $1::uuid",
            )
            .bind(principal_id)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| format!("Failed to read creator lifetime earnings: {e}"))?,
        };
        Ok(total.unwrap_or(0))
    }

    async fn withdrawal_totals(
        &self,
        principal_type: PrincipalType,
        principal_id: &str,
    ) -> Result<(i64, i64), String> {
        let row = sqlx::query(
            r#"
            SELECT
                COALESCE(SUM(CASE WHEN status IN ('pending','approved','processing') THEN amount_cents ELSE 0 END), 0)::BIGINT AS pending_cents,
                COALESCE(SUM(CASE WHEN status = 'paid' THEN amount_cents ELSE 0 END), 0)::BIGINT AS paid_cents
            FROM payout_requests
            WHERE principal_type = $1 AND principal_id = $2
            "#,
        )
        .bind(principal_type.as_str())
        .bind(principal_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| format!("Failed to read withdrawal totals: {e}"))?;
        let pending = row.try_get::<i64, _>("pending_cents").unwrap_or(0);
        let paid = row.try_get::<i64, _>("paid_cents").unwrap_or(0);
        Ok((pending, paid))
    }
}

fn build_destination(
    method: PayoutMethod,
    payload: &WithdrawRequestPayload,
) -> Result<PayoutDestination, String> {
    match method {
        PayoutMethod::Crypto => {
            let wallet = payload
                .wallet_address
                .as_ref()
                .map(|w| w.trim().to_string())
                .filter(|w| !w.is_empty())
                .ok_or_else(|| "wallet_address is required for crypto payouts".to_string())?;
            if wallet.len() > 128 {
                return Err("wallet_address is too long".to_string());
            }
            let network = payload
                .network
                .as_ref()
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty());
            Ok(PayoutDestination {
                method,
                wallet_address: Some(wallet),
                network,
                stripe_account_id: None,
                paypal_email: None,
            })
        }
        PayoutMethod::StripeConnect => {
            let account = payload
                .stripe_account_id
                .as_ref()
                .map(|a| a.trim().to_string())
                .filter(|a| !a.is_empty())
                .ok_or_else(|| {
                    "stripe_account_id is required for stripe_connect payouts".to_string()
                })?;
            if !account.starts_with("acct_") || account.len() > 64 {
                return Err("stripe_account_id must look like 'acct_…'".to_string());
            }
            Ok(PayoutDestination {
                method,
                wallet_address: None,
                network: None,
                stripe_account_id: Some(account),
                paypal_email: None,
            })
        }
        PayoutMethod::PayPal => {
            let email = payload
                .paypal_email
                .as_ref()
                .map(|e| e.trim().to_string())
                .filter(|e| !e.is_empty())
                .ok_or_else(|| "paypal_email is required for PayPal payouts".to_string())?;
            if !is_plausible_email(&email) || email.len() > 254 {
                return Err("paypal_email must be a valid email address".to_string());
            }
            Ok(PayoutDestination {
                method,
                wallet_address: None,
                network: None,
                stripe_account_id: None,
                paypal_email: Some(email),
            })
        }
    }
}

/// Minimal e-mail sanity check for PayPal recipient addresses — a single `@`
/// with non-empty local/domain parts and a dot in the domain. Not RFC-complete;
/// PayPal itself validates the address and will fail the payout item if unknown.
fn is_plausible_email(value: &str) -> bool {
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && domain.len() >= 3
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn payout_record_from_row(row: sqlx::postgres::PgRow) -> Option<PayoutRequestRecord> {
    let principal_type: String = row.try_get("principal_type").ok()?;
    let method: String = row.try_get("method").ok()?;
    let status: String = row.try_get("status").ok()?;
    let destination_json: serde_json::Value = row
        .try_get("destination")
        .unwrap_or(serde_json::Value::Null);
    let destination: PayoutDestination = serde_json::from_value(destination_json).ok()?;
    Some(PayoutRequestRecord {
        id: row.try_get("id").ok()?,
        principal_type: PrincipalType::parse(&principal_type)?,
        principal_id: row.try_get("principal_id").ok()?,
        amount_cents: row.try_get("amount_cents").ok()?,
        currency: row
            .try_get("currency")
            .unwrap_or_else(|_| "usd".to_string()),
        method: PayoutMethod::parse(&method)?,
        destination,
        status: PayoutStatus::parse(&status)?,
        requested_at: row.try_get("requested_at").unwrap_or_else(|_| Utc::now()),
        processed_at: row.try_get("processed_at").ok().flatten(),
        processed_by: row.try_get("processed_by").ok().flatten(),
        tx_ref: row.try_get("tx_ref").ok().flatten(),
        notes: row.try_get("notes").ok().flatten(),
    })
}

async fn initialize_schema(pool: &PgPool) -> Result<(), String> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS payout_requests (
            id UUID PRIMARY KEY,
            principal_type TEXT NOT NULL CHECK (principal_type IN ('affiliate','reseller','creator')),
            principal_id TEXT NOT NULL,
            amount_cents BIGINT NOT NULL CHECK (amount_cents > 0),
            currency TEXT NOT NULL DEFAULT 'usd',
            method TEXT NOT NULL CHECK (method IN ('crypto','stripe_connect','paypal')),
            destination JSONB NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending'
                CHECK (status IN ('pending','approved','processing','paid','rejected')),
            requested_at TIMESTAMPTZ NOT NULL,
            processed_at TIMESTAMPTZ,
            processed_by TEXT,
            tx_ref TEXT,
            notes TEXT
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create payout_requests: {e}"))?;

    // Migrate the principal_type CHECK on pre-existing DBs to allow 'creator'.
    let _ = sqlx::query(
        "ALTER TABLE payout_requests DROP CONSTRAINT IF EXISTS payout_requests_principal_type_check",
    )
    .execute(pool)
    .await;
    let _ = sqlx::query(
        "ALTER TABLE payout_requests ADD CONSTRAINT payout_requests_principal_type_check \
         CHECK (principal_type IN ('affiliate','reseller','creator'))",
    )
    .execute(pool)
    .await;

    // Migrate the method CHECK on pre-existing DBs to allow 'paypal'.
    let _ = sqlx::query(
        "ALTER TABLE payout_requests DROP CONSTRAINT IF EXISTS payout_requests_method_check",
    )
    .execute(pool)
    .await;
    let _ = sqlx::query(
        "ALTER TABLE payout_requests ADD CONSTRAINT payout_requests_method_check \
         CHECK (method IN ('crypto','stripe_connect','paypal'))",
    )
    .execute(pool)
    .await;

    // Defensive: the creator earnings ledger is owned by the marketplace module,
    // but payout balance reads it — ensure it exists regardless of init order.
    let _ = sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS creator_earnings (
            id UUID PRIMARY KEY,
            creator_id UUID NOT NULL,
            strategy_id UUID,
            purchase_id UUID,
            amount_cents BIGINT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS payout_requests_principal_idx \
         ON payout_requests(principal_type, principal_id, requested_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create payout_requests_principal_idx: {e}"))?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS payout_requests_status_idx \
         ON payout_requests(status, requested_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create payout_requests_status_idx: {e}"))?;

    sqlx::query(
        "CREATE UNIQUE INDEX IF NOT EXISTS payout_requests_one_pending \
         ON payout_requests(principal_type, principal_id) WHERE status = 'pending'",
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create payout_requests_one_pending: {e}"))?;

    Ok(())
}
