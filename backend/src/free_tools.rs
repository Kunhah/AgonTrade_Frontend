//! Anonymous quota for the free online tools.
//!
//! The site ships four tools that run without an account (`/tools/...`): the
//! position sizer, the trade-journal analyzer, the buy-and-hold portfolio
//! backtest, and the chart reader. They are free, and they stay free — but
//! they are also the top of the funnel, so each one is metered per day and the
//! wall at the end asks for a (still free) account rather than for money.
//!
//! # What identifies a visitor
//!
//! Two counters, both incremented, and the **larger** of the two decides:
//!
//! * a signed id in the `agon_free_tools` cookie — survives an IP change, dies
//!   when the browser is cleared;
//! * a hash of the client IP — survives a cookie wipe or a private window,
//!   dies behind a shared NAT.
//!
//! Neither is sufficient alone and each covers the other's blind spot. Taking
//! the max rather than the sum means a visitor who clears cookies does not get
//! a fresh allowance, and one who keeps them is not charged twice for the same
//! run.
//!
//! The cookie is HMAC-signed so a client cannot mint itself unlimited ids by
//! editing the value; an unsigned or tampered cookie is treated as absent and
//! replaced. It is `HttpOnly` — page scripts never need to read it.
//!
//! # Fail-open, deliberately
//!
//! If Valkey is unreachable the tools keep working, uncounted. These are
//! marketing tools whose expensive path (the chart reader) is separately
//! capped by the bot's own body-size limit and by the reader's CPU budget;
//! breaking a free tool for every visitor because a cache is down would cost
//! more than the reads it would save.
//!
//! # A session cookie counts as signed in
//!
//! Anyone holding an `access_token` is unmetered here, and that check does not
//! verify the token — the bot does that on the routes that matter. Forging one
//! buys exactly what registering for the permanently free tier buys, so the
//! cheapest correct answer is to let the JWT be checked where it is used.

use std::env;

use axum::{
    extract::{Extension, Query},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Sha256;
use std::sync::Arc;
use uuid::Uuid;

use crate::api_client::ApiClient;

type HmacSha256 = Hmac<Sha256>;

/// Cookie carrying the anonymous id. Long-lived: the point is to recognise the
/// same browser tomorrow, not to track a session.
const ANON_COOKIE: &str = "agon_free_tools";
const ANON_COOKIE_MAX_AGE: i64 = 60 * 60 * 24 * 365;

/// Counter TTL. Longer than the window it covers so a run just before midnight
/// is still counted correctly by a reader a minute later.
const COUNTER_TTL_SECONDS: i64 = 60 * 60 * 48;

/// The metered tools and their daily anonymous allowance.
///
/// The numbers differ by what a run costs us and by how much of the tool a
/// visitor needs to see before the tool has made its case. The sizer is nearly
/// free to run and is the one most likely to be someone's daily habit, so it
/// is the most generous; the chart reader decodes an image and runs the vision
/// pipeline, so it is the tightest.
pub const FREE_TOOLS: &[(&str, u32)] = &[
    ("risk-card", 15),
    ("journal-analyzer", 5),
    ("portfolio-backtest", 5),
    ("chart-reader", 3),
];

fn limit_for(tool: &str) -> Option<u32> {
    FREE_TOOLS
        .iter()
        .find(|(name, _)| *name == tool)
        .map(|(_, limit)| *limit)
}

/// One tool's standing with this visitor.
#[derive(Debug, Serialize)]
pub struct ToolQuota {
    pub tool: String,
    pub limit: u32,
    pub used: u32,
    pub remaining: u32,
    /// True once the allowance is spent — the signal the page turns into the
    /// "create a free account" wall.
    pub requires_account: bool,
    /// False for a signed-in visitor: nothing is being counted, and the page
    /// should not show a remaining-uses badge that will never move.
    pub metered: bool,
    /// Next UTC midnight. `None` when unmetered.
    pub resets_at: Option<DateTime<Utc>>,
}

impl ToolQuota {
    fn unmetered(tool: &str) -> Self {
        Self {
            tool: tool.to_string(),
            limit: 0,
            used: 0,
            remaining: 0,
            requires_account: false,
            metered: false,
            resets_at: None,
        }
    }

    fn metered(tool: &str, limit: u32, used: u32) -> Self {
        Self {
            tool: tool.to_string(),
            limit,
            used,
            remaining: limit.saturating_sub(used),
            requires_account: used >= limit,
            metered: true,
            resets_at: Some(next_reset()),
        }
    }
}

/// Rolling reset at UTC midnight, matching the day key the counters use.
fn next_reset() -> DateTime<Utc> {
    let now = Utc::now();
    (now.date_naive() + Duration::days(1))
        .and_hms_opt(0, 0, 0)
        .map(|naive| DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc))
        .unwrap_or(now + Duration::days(1))
}

fn day_key() -> String {
    Utc::now().format("%Y%m%d").to_string()
}

// ---------------------------------------------------------------------------
// Visitor identity
// ---------------------------------------------------------------------------

/// Secret for the cookie signature. Falls back to the secret the Frontend
/// backend already shares with the bot; with neither set, ids are signed with a
/// per-process random key, which means a redeploy hands everyone a fresh
/// allowance. That is the fail-open end of the trade — an unsigned cookie would
/// hand *every* visitor unlimited runs, permanently.
fn cookie_secret() -> &'static [u8] {
    use std::sync::OnceLock;
    static SECRET: OnceLock<Vec<u8>> = OnceLock::new();
    SECRET.get_or_init(|| {
        env::var("FREE_TOOLS_COOKIE_SECRET")
            .ok()
            .or_else(|| env::var("INTERNAL_SYNC_SECRET").ok())
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(|value| value.into_bytes())
            .unwrap_or_else(|| {
                tracing::warn!(
                    "free tools: no FREE_TOOLS_COOKIE_SECRET or INTERNAL_SYNC_SECRET; \
                     anonymous quotas reset on every restart"
                );
                Uuid::new_v4().as_bytes().to_vec()
            })
    })
}

fn sign(id: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(cookie_secret()).expect("HMAC accepts any key length");
    mac.update(id.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Parse `<uuid>.<hmac>`, rejecting anything that does not verify. Returns the
/// id only, since that is all the counters need.
fn verify_cookie(value: &str) -> Option<String> {
    let (id, signature) = value.split_once('.')?;
    if Uuid::parse_str(id).is_err() {
        return None;
    }
    // Constant-time compare: `Mac::verify_slice` does the work for us.
    let mut mac = HmacSha256::new_from_slice(cookie_secret()).ok()?;
    mac.update(id.as_bytes());
    let expected = hex::decode(signature).ok()?;
    mac.verify_slice(&expected).ok()?;
    Some(id.to_string())
}

/// The visitor as the counters see them.
struct Visitor {
    anon_id: String,
    /// Set when the caller arrived without a valid cookie, so the response has
    /// to hand one back.
    issue_cookie: bool,
    ip_hash: Option<String>,
    signed_in: bool,
}

fn resolve_visitor(headers: &HeaderMap) -> Visitor {
    let existing = crate::cookie_value(headers, ANON_COOKIE).and_then(|raw| verify_cookie(&raw));
    let (anon_id, issue_cookie) = match existing {
        Some(id) => (id, false),
        None => (Uuid::new_v4().to_string(), true),
    };
    Visitor {
        anon_id,
        issue_cookie,
        ip_hash: client_ip(headers).map(|ip| hash_ip(&ip)),
        signed_in: crate::extract_auth_token(headers).is_ok(),
    }
}

/// Header-only, like `audit::client_ip`: behind Traefik the socket address is
/// the proxy's, and these handlers do not all carry `ConnectInfo`.
fn client_ip(headers: &HeaderMap) -> Option<String> {
    for name in ["cf-connecting-ip", "x-real-ip", "x-forwarded-for"] {
        if let Some(value) = headers.get(name).and_then(|value| value.to_str().ok()) {
            let first = value.split(',').next().unwrap_or("").trim();
            if !first.is_empty() {
                return Some(first.to_string());
            }
        }
    }
    None
}

/// Raw IPs are never written to the counter keys — an address is personal data
/// and a quota does not need it, only a stable token for it.
fn hash_ip(ip: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(cookie_secret()).expect("HMAC accepts any key length");
    mac.update(ip.as_bytes());
    hex::encode(&mac.finalize().into_bytes()[..16])
}

fn anon_cookie_header(id: &str) -> Option<HeaderValue> {
    let secure = if crate::cookie_secure() {
        "; Secure"
    } else {
        ""
    };
    let cookie = format!(
        "{ANON_COOKIE}={id}.{signature}; HttpOnly; SameSite=Lax; Path=/; Max-Age={ANON_COOKIE_MAX_AGE}{secure}",
        signature = sign(id)
    );
    HeaderValue::from_str(&cookie).ok()
}

// ---------------------------------------------------------------------------
// Counters
// ---------------------------------------------------------------------------

async fn redis_conn() -> Option<redis::aio::MultiplexedConnection> {
    let url = env::var("VALKEY_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())?;
    let client = redis::Client::open(url).ok()?;
    client.get_multiplexed_async_connection().await.ok()
}

fn counter_keys(tool: &str, visitor: &Visitor) -> Vec<String> {
    let day = day_key();
    let mut keys = vec![format!("freetool:{tool}:c:{}:{day}", visitor.anon_id)];
    if let Some(ref ip_hash) = visitor.ip_hash {
        keys.push(format!("freetool:{tool}:i:{ip_hash}:{day}"));
    }
    keys
}

/// Reads both counters without touching them.
async fn peek(tool: &str, visitor: &Visitor) -> u32 {
    let Some(mut conn) = redis_conn().await else {
        return 0;
    };
    let mut used = 0_u32;
    for key in counter_keys(tool, visitor) {
        let value: Option<u32> = redis::cmd("GET")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .unwrap_or(None);
        used = used.max(value.unwrap_or(0));
    }
    used
}

/// Increments both counters and returns the resulting usage.
///
/// The increment happens before the work, not after: a run that fails halfway
/// still cost us the work, and counting only successes would let a caller spend
/// an unbounded amount of CPU on inputs that always fail.
async fn consume(tool: &str, visitor: &Visitor) -> u32 {
    let Some(mut conn) = redis_conn().await else {
        return 0;
    };
    let mut used = 0_u32;
    for key in counter_keys(tool, visitor) {
        let value: Option<u32> = redis::cmd("INCR")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .unwrap_or(None);
        let value = value.unwrap_or(0);
        if value == 1 {
            let _: Result<(), _> = redis::cmd("EXPIRE")
                .arg(&key)
                .arg(COUNTER_TTL_SECONDS)
                .query_async::<()>(&mut conn)
                .await;
        }
        used = used.max(value);
    }
    used
}

async fn quota_for(tool: &str, visitor: &Visitor) -> ToolQuota {
    if visitor.signed_in {
        return ToolQuota::unmetered(tool);
    }
    let limit = limit_for(tool).unwrap_or(0);
    ToolQuota::metered(tool, limit, peek(tool, visitor).await)
}

/// Attaches the anon cookie when the visitor arrived without a valid one.
fn with_cookie(visitor: &Visitor, mut response: Response) -> Response {
    if visitor.issue_cookie && !visitor.signed_in {
        if let Some(cookie) = anon_cookie_header(&visitor.anon_id) {
            response.headers_mut().append(header::SET_COOKIE, cookie);
        }
    }
    response
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct QuotaQuery {
    /// Omit to get every tool's standing in one call, which is what the tools
    /// hub does.
    pub tool: Option<String>,
}

/// `GET /api/free-tools/quota` — what is left, without spending any of it.
pub async fn get_quota(headers: HeaderMap, Query(query): Query<QuotaQuery>) -> Response {
    let visitor = resolve_visitor(&headers);

    let body = match query.tool.as_deref() {
        Some(tool) => {
            if limit_for(tool).is_none() {
                return with_cookie(
                    &visitor,
                    (
                        StatusCode::NOT_FOUND,
                        Json(json!({ "error": "Unknown tool" })),
                    )
                        .into_response(),
                );
            }
            json!({ "quotas": [quota_for(tool, &visitor).await] })
        }
        None => {
            let mut quotas = Vec::with_capacity(FREE_TOOLS.len());
            for (tool, _) in FREE_TOOLS {
                quotas.push(quota_for(tool, &visitor).await);
            }
            json!({ "quotas": quotas })
        }
    };

    with_cookie(&visitor, Json(body).into_response())
}

#[derive(Debug, Deserialize)]
pub struct ConsumeRequest {
    pub tool: String,
}

/// `POST /api/free-tools/consume` — spend one run of a tool that does its own
/// work in the browser.
///
/// The client-side tools (sizer, journal analyzer, portfolio backtest) compute
/// locally; there is no server call to hang the meter off, so they call this
/// first and render only if it says yes. A visitor who blocks the call gets a
/// tool that never unlocks, which is the failure direction we want.
///
/// Returns `402 Payment Required` when the allowance is spent — the body is
/// still a quota, so the page can render the account wall from the same shape
/// it renders the badge from.
pub async fn consume_quota(headers: HeaderMap, Json(payload): Json<ConsumeRequest>) -> Response {
    let visitor = resolve_visitor(&headers);
    let tool = payload.tool.trim();

    let Some(limit) = limit_for(tool) else {
        return with_cookie(
            &visitor,
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "Unknown tool" })),
            )
                .into_response(),
        );
    };

    if visitor.signed_in {
        return with_cookie(
            &visitor,
            Json(json!({ "quota": ToolQuota::unmetered(tool) })).into_response(),
        );
    }

    let used_before = peek(tool, &visitor).await;
    if used_before >= limit {
        let quota = ToolQuota::metered(tool, limit, used_before);
        return with_cookie(
            &visitor,
            (
                StatusCode::PAYMENT_REQUIRED,
                Json(json!({ "quota": quota })),
            )
                .into_response(),
        );
    }

    let used = consume(tool, &visitor).await.max(used_before + 1);
    with_cookie(
        &visitor,
        Json(json!({ "quota": ToolQuota::metered(tool, limit, used) })).into_response(),
    )
}

#[derive(Debug, Deserialize)]
pub struct AnalyzeQuery {
    pub symbol: Option<String>,
    pub timeframe: Option<String>,
    pub price_high: Option<String>,
    pub price_low: Option<String>,
}

/// `POST /api/free-tools/chart-reader/analyze` — the metered public reader.
///
/// Unlike the client-side tools this one has real work behind it, so the meter
/// and the work live in the same request: spend a run, proxy the bytes to the
/// bot's internal-only reader route, hand back whatever it says.
pub async fn analyze_chart(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<AnalyzeQuery>,
    body: axum::body::Bytes,
) -> Response {
    const TOOL: &str = "chart-reader";
    let visitor = resolve_visitor(&headers);
    let limit = limit_for(TOOL).unwrap_or(0);

    if !visitor.signed_in {
        let used_before = peek(TOOL, &visitor).await;
        if used_before >= limit {
            let quota = ToolQuota::metered(TOOL, limit, used_before);
            return with_cookie(
                &visitor,
                (
                    StatusCode::PAYMENT_REQUIRED,
                    Json(json!({
                        "success": false,
                        "error": "Free readings used up for today.",
                        "quota": quota,
                    })),
                )
                    .into_response(),
            );
        }
        consume(TOOL, &visitor).await;
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(';').next().unwrap_or("").trim().to_lowercase())
        .unwrap_or_default();
    if !matches!(
        content_type.as_str(),
        "image/jpeg" | "image/png" | "image/webp"
    ) {
        return with_cookie(
            &visitor,
            (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Json(json!({
                    "success": false,
                    "error": "Send raw JPEG, PNG, or WebP bytes with a matching Content-Type header.",
                })),
            )
                .into_response(),
        );
    }

    let mut params: Vec<String> = Vec::new();
    for (name, value) in [
        ("symbol", &query.symbol),
        ("timeframe", &query.timeframe),
        ("price_high", &query.price_high),
        ("price_low", &query.price_low),
    ] {
        if let Some(value) = value.as_ref().map(|v| v.trim()).filter(|v| !v.is_empty()) {
            params.push(format!("{name}={}", urlencoding::encode(value)));
        }
    }
    let path = if params.is_empty() {
        "/api/public/chart-reader/analyze".to_string()
    } else {
        format!("/api/public/chart-reader/analyze?{}", params.join("&"))
    };

    let response = api_client
        .post_internal_bytes(&path, body.to_vec(), &content_type)
        .await;

    let quota = quota_for(TOOL, &visitor).await;
    match response {
        Ok(mut value) => {
            if let Some(object) = value.as_object_mut() {
                object.insert(
                    "quota".to_string(),
                    serde_json::to_value(&quota).unwrap_or(Value::Null),
                );
            }
            with_cookie(&visitor, Json(value).into_response())
        }
        Err(error) => {
            tracing::warn!(%error, "free chart reader proxy failed");
            with_cookie(
                &visitor,
                (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({
                        "success": false,
                        "error": "The chart reader is unavailable right now.",
                        "quota": quota,
                    })),
                )
                    .into_response(),
            )
        }
    }
}

/// Everything under `/api/free-tools`.
pub fn routes() -> axum::Router {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/quota", get(get_quota))
        .route("/consume", post(consume_quota))
        .route(
            "/chart-reader/analyze",
            post(analyze_chart).layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tampered_cookie_is_rejected_rather_than_trusted() {
        let id = Uuid::new_v4().to_string();
        let signed = format!("{id}.{}", sign(&id));
        assert_eq!(verify_cookie(&signed).as_deref(), Some(id.as_str()));

        let other = Uuid::new_v4().to_string();
        assert!(verify_cookie(&format!("{other}.{}", sign(&id))).is_none());
        assert!(verify_cookie(&id).is_none());
        assert!(verify_cookie(&format!("{id}.deadbeef")).is_none());
    }

    #[test]
    fn an_exhausted_quota_asks_for_an_account() {
        let quota = ToolQuota::metered("risk-card", 3, 3);
        assert!(quota.requires_account);
        assert_eq!(quota.remaining, 0);

        // Counters can overshoot if two runs race; "remaining" must not wrap.
        let overshot = ToolQuota::metered("risk-card", 3, 9);
        assert_eq!(overshot.remaining, 0);

        let fresh = ToolQuota::metered("risk-card", 3, 1);
        assert!(!fresh.requires_account);
        assert_eq!(fresh.remaining, 2);
    }

    #[test]
    fn every_tool_has_a_usable_allowance() {
        for (tool, limit) in FREE_TOOLS {
            assert!(*limit > 0, "{tool} would be unusable at a limit of zero");
            assert_eq!(limit_for(tool), Some(*limit));
        }
        assert_eq!(limit_for("not-a-tool"), None);
    }
}
