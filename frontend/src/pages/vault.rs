#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
#[cfg(target_arch = "wasm32")]
use dioxus_router::use_navigator;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::rc::Rc;

use crate::components::admin_broadcast_panel::AdminBroadcastPanel;
use crate::components::announcements_panel::AnnouncementsPanel;
use crate::components::charts::{
    BarChartSvg, BarDatum, DonutChartSvg, DonutSlice, FunnelSvg, FunnelStage, LineChartSvg,
};
use crate::components::compliance_audit_panel::ComplianceAuditPanel;

#[cfg(target_arch = "wasm32")]
use js_sys::{Date, Uint8Array};
#[cfg(target_arch = "wasm32")]
use serde::de::DeserializeOwned;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::JsFuture;
#[cfg(target_arch = "wasm32")]
use web_sys::{Headers, Request, RequestInit, Response};

#[cfg(target_arch = "wasm32")]
use crate::app::Route;
#[cfg(target_arch = "wasm32")]
use crate::components::auth_panel::{logout_current_session, redirect_to_home};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_bytes, grpc_json, grpc_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{set_credentials, set_csrf_header};
use crate::{
    app::VAULT_API_PREFIX,
    i18n::{t, Language},
    seo::{apply_seo, console_seo},
};

fn vault_api(path: &str) -> String {
    format!(
        "{}/{}",
        VAULT_API_PREFIX.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ApiTransport {
    Grpc,
    Rest,
    Graphql,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug)]
enum VaultAccessError {
    NotAuthenticated,
    NotAdmin,
    Backend(String),
}

fn preferred_transport() -> ApiTransport {
    ApiTransport::Grpc
}

fn core_graphql_endpoint() -> &'static str {
    "/api/graphql"
}

fn vault_graphql_endpoint() -> String {
    vault_api("graphql")
}

#[cfg(target_arch = "wasm32")]
async fn rest_request_bytes(
    method: &str,
    url: &str,
    body: Option<String>,
) -> Result<Vec<u8>, String> {
    let mut opts = RequestInit::new();
    opts.set_method(method);
    set_credentials(&mut opts);
    if let Some(ref payload) = body {
        opts.set_body(&JsValue::from_str(payload));
    }
    let headers = Headers::new().map_err(|_| "Failed to build headers")?;
    if body.is_some() {
        headers
            .set("Content-Type", "application/json")
            .map_err(|_| "Failed to set content-type header")?;
    }
    set_csrf_header(&headers);
    opts.set_headers(&headers);
    let request =
        Request::new_with_str_and_init(url, &opts).map_err(|_| "Failed to build request")?;
    let window = web_sys::window().ok_or("No window")?;
    let response_value = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| "Request failed")?;
    let response: Response = response_value
        .dyn_into()
        .map_err(|_| "Failed to read response")?;
    let status = response.status();
    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|_| "Failed to read response body")?,
    )
    .await
    .map_err(|_| "Failed to read response body")?;
    let bytes = Uint8Array::new(&buffer).to_vec();
    if status >= 400 {
        let detail = String::from_utf8(bytes).unwrap_or_default();
        if detail.is_empty() {
            return Err(format!("HTTP {}", status));
        }
        return Err(detail);
    }
    Ok(bytes)
}

#[cfg(target_arch = "wasm32")]
async fn rest_text(method: &str, url: &str, body: Option<String>) -> Result<String, String> {
    let bytes = rest_request_bytes(method, url, body).await?;
    String::from_utf8(bytes).map_err(|e| format!("{e}"))
}

#[cfg(target_arch = "wasm32")]
async fn rest_json<T: DeserializeOwned>(
    method: &str,
    url: &str,
    body: Option<String>,
) -> Result<T, String> {
    let bytes = rest_request_bytes(method, url, body).await?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{e}"))
}

#[cfg(target_arch = "wasm32")]
#[derive(Serialize)]
struct GraphqlRequest {
    query: String,
    variables: serde_json::Value,
}

#[cfg(target_arch = "wasm32")]
#[derive(Deserialize)]
struct GraphqlResponse<T> {
    data: Option<T>,
    errors: Option<Vec<GraphqlError>>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Deserialize)]
struct GraphqlError {
    message: String,
}

#[cfg(target_arch = "wasm32")]
async fn graphql_request<T: DeserializeOwned>(
    endpoint: &str,
    query: &str,
    variables: serde_json::Value,
) -> Result<T, String> {
    let payload = GraphqlRequest {
        query: query.to_string(),
        variables,
    };
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    let response: GraphqlResponse<T> = rest_json("POST", endpoint, Some(body)).await?;
    if let Some(errors) = response.errors {
        let message = errors
            .into_iter()
            .map(|err| err.message)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(message);
    }
    response
        .data
        .ok_or_else(|| "GraphQL response missing data".to_string())
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct QrCodeSummary {
    id: String,
    code: String,
    name: String,
    target_path: String,
    is_active: bool,
    scan_count: i64,
    conversion_count: i64,
    conversion_rate: f64,
    tracking_url: String,
    created_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlTierCount {
    tier: i32,
    tier_name: String,
    count: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MarketingLink {
    id: String,
    code: String,
    name: String,
    target_path: String,
    origin: String,
    medium: Option<String>,
    campaign: Option<String>,
    is_active: bool,
    tracking_url: String,
    click_count: i64,
    #[serde(default)]
    unique_visitors: i64,
    #[serde(default)]
    clicks_7d: i64,
    #[serde(default)]
    clicks_30d: i64,
    #[serde(default)]
    mobile_clicks: i64,
    #[serde(default)]
    desktop_clicks: i64,
    #[serde(default)]
    bot_clicks: i64,
    #[serde(default)]
    top_referrer: Option<String>,
    #[serde(default)]
    last_click_ms: Option<i64>,
    #[serde(default)]
    landing_count: i64,
    #[serde(default)]
    unique_landings: i64,
    #[serde(default)]
    landings_7d: i64,
    #[serde(default)]
    landings_30d: i64,
    #[serde(default)]
    last_landing_ms: Option<i64>,
    signup_count: i64,
    #[serde(default)]
    signups_7d: i64,
    #[serde(default)]
    signups_30d: i64,
    #[serde(default)]
    last_signup_ms: Option<i64>,
    subscription_count: i64,
    signup_rate: f64,
    #[serde(default)]
    unique_rate: f64,
    conversion_rate: f64,
    #[serde(default)]
    landing_rate: f64,
    #[serde(default)]
    drop_off_rate: f64,
    #[serde(default)]
    visitor_conversion_rate: f64,
    #[serde(default)]
    click_to_paid_rate: f64,
    #[serde(default)]
    mrr_cents: i64,
    #[serde(default)]
    arr_cents: i64,
    #[serde(default)]
    revenue_per_click_cents: i64,
    #[serde(default)]
    funnel: Vec<MlFunnelStep>,
    tier_breakdown: Vec<MlTierCount>,
    created_at_ms: i64,
}

/// One step of a link's (or channel's) acquisition funnel. `step_rate` is the
/// conversion from the previous step, `overall_rate` from the first.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlFunnelStep {
    key: String,
    label: String,
    count: i64,
    #[serde(default)]
    step_rate: f64,
    #[serde(default)]
    overall_rate: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlOriginSummary {
    origin: String,
    link_count: i64,
    click_count: i64,
    #[serde(default)]
    landing_count: i64,
    signup_count: i64,
    subscription_count: i64,
    #[serde(default)]
    mrr_cents: i64,
    #[serde(default)]
    funnel: Vec<MlFunnelStep>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlChannelEntry {
    key: String,
    label: String,
    signup_count: i64,
    subscription_count: i64,
    #[serde(default)]
    conversion_rate: f64,
    #[serde(default)]
    mrr_cents: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlChannelSummary {
    channel: String,
    label: String,
    signup_count: i64,
    subscription_count: i64,
    #[serde(default)]
    click_count: i64,
    #[serde(default)]
    landing_count: i64,
    #[serde(default)]
    mrr_cents: i64,
    #[serde(default)]
    conversion_rate: f64,
    tier_breakdown: Vec<MlTierCount>,
    entries: Vec<MlChannelEntry>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlOverview {
    links: Vec<MarketingLink>,
    origins: Vec<MlOriginSummary>,
    channels: Vec<MlChannelSummary>,
    #[serde(default)]
    totals: MlTotals,
}

/// Account-wide rollup across every tracked link.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlTotals {
    #[serde(default)]
    link_count: i64,
    #[serde(default)]
    active_link_count: i64,
    #[serde(default)]
    click_count: i64,
    #[serde(default)]
    unique_visitors: i64,
    #[serde(default)]
    landing_count: i64,
    #[serde(default)]
    unique_landings: i64,
    #[serde(default)]
    signup_count: i64,
    #[serde(default)]
    subscription_count: i64,
    #[serde(default)]
    mrr_cents: i64,
    #[serde(default)]
    arr_cents: i64,
    #[serde(default)]
    landing_rate: f64,
    #[serde(default)]
    visitor_conversion_rate: f64,
    #[serde(default)]
    conversion_rate: f64,
    #[serde(default)]
    click_to_paid_rate: f64,
    #[serde(default)]
    funnel: Vec<MlFunnelStep>,
    #[serde(default)]
    tier_breakdown: Vec<MlTierCount>,
}

/// One calendar day of a link's funnel, for the per-link trend chart.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlDailyPoint {
    day: String,
    #[serde(default)]
    day_ms: i64,
    #[serde(default)]
    clicks: i64,
    #[serde(default)]
    unique_visitors: i64,
    #[serde(default)]
    landings: i64,
    #[serde(default)]
    signups: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlTimeseries {
    code: String,
    name: String,
    #[serde(default)]
    days: i64,
    #[serde(default)]
    points: Vec<MlDailyPoint>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Default)]
struct MlVisitor {
    email: Option<String>,
    username: Option<String>,
    tier: i32,
    tier_name: String,
    subscribed: bool,
    attributed_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct VaultManagedUser {
    user_id: String,
    username: Option<String>,
    email: Option<String>,
    tier: Option<i32>,
    roles: Option<Vec<String>>,
    billing_model: Option<String>,
    payment_mode: Option<String>,
    default_payment_method: Option<String>,
    allowed_payment_methods: Option<serde_json::Value>,
    performance_fee_bps: Option<i32>,
    enterprise_config: Option<serde_json::Value>,
    tier_expires_at: Option<String>,
    is_active: Option<bool>,
    email_verified: Option<bool>,
    two_factor_enabled: Option<bool>,
    last_login_at: Option<String>,
    last_login_ip: Option<String>,
    last_machine_fingerprint: Option<String>,
    terms_accepted: Option<bool>,
    privacy_accepted: Option<bool>,
    risk_acknowledged: Option<bool>,
    terms_version: Option<String>,
    privacy_version: Option<String>,
    consent_language: Option<String>,
    consented_at: Option<String>,
    consent_ip: Option<String>,
    consent_user_agent: Option<String>,
    created_at: Option<i64>,
    updated_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct VaultManagedBot {
    id: String,
    user_id: String,
    name: String,
    broker: String,
    symbol: String,
    is_active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct VaultUpdateUserPayload {
    username: Option<String>,
    email: Option<String>,
    tier: Option<String>,
    billing_model: Option<String>,
    payment_mode: Option<String>,
    default_payment_method: Option<String>,
    allowed_payment_methods: Option<serde_json::Value>,
    performance_fee_bps: Option<i32>,
    enterprise_config: Option<serde_json::Value>,
    tier_expires_at: Option<String>,
    roles: Option<Vec<String>>,
    is_active: Option<bool>,
    email_verified: Option<bool>,
    two_factor_enabled: Option<bool>,
    terms_accepted: Option<bool>,
    privacy_accepted: Option<bool>,
    risk_acknowledged: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct VaultManagedBotDetail {
    id: String,
    user_id: String,
    name: String,
    broker: String,
    symbol: String,
    is_active: bool,
    simulation_mode: bool,
    quantity: serde_json::Value,
    watchlist: Option<Vec<String>>,
    only_best_signal: Option<bool>,
    leverage: Option<i32>,
    margin_type: Option<String>,
    timeframe: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct VaultUpdateBotPayload {
    name: Option<String>,
    is_active: Option<bool>,
    quantity: Option<f64>,
    simulation_mode: Option<bool>,
    watchlist: Option<Vec<String>>,
    only_best_signal: Option<bool>,
    leverage: Option<i32>,
    margin_type: Option<String>,
    timeframe: Option<String>,
}

fn tier_label_from_value(tier: Option<i32>) -> String {
    match tier.unwrap_or(0) {
        6 => "enterprise".to_string(),
        5 => "fund".to_string(),
        4 => "vip".to_string(),
        3 => "advanced".to_string(),
        1 => "basic".to_string(),
        2 => "pro".to_string(),
        _ => "free".to_string(),
    }
}

// Admin status lives in the roles array, not the tier enum, so a naive
// `tier_label_from_value(user.tier)` hides admins entirely. Use this helper
// wherever a user's tier is rendered so admins are flagged in the list,
// snapshot, and editor chips.
fn user_has_admin_role(user: &VaultManagedUser) -> bool {
    user.roles
        .as_ref()
        .map(|roles| roles.iter().any(|r| r.eq_ignore_ascii_case("admin")))
        .unwrap_or(false)
}

fn json_value_to_plain_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(text) => text.clone(),
        _ => value.to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct VaultCreateBotPayload {
    name: String,
    broker: String,
    symbol: String,
    quantity: f64,
    simulation_mode: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct VaultHotLeadUser {
    user_id: String,
    email: Option<String>,
    tier: String,
    lead_score: i32,
    lead_bucket: String,
    last_activity_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct VaultHotLeadEmail {
    email: String,
    lead_score: i32,
    lead_bucket: String,
    last_activity_at: Option<i64>,
    newsletter_subscribed: bool,
    free_trial_started: bool,
    business_requests: i32,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct VaultHotLeadsResponse {
    bucket: String,
    users: Vec<VaultHotLeadUser>,
    #[serde(default)]
    emails: Vec<VaultHotLeadEmail>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Coupon {
    code: String,
    discount_percent: i32,
    active: bool,
    #[serde(default)]
    valid_until: Option<String>,
    #[serde(default)]
    max_redemptions: Option<i32>,
    #[serde(default)]
    times_redeemed: i32,
    #[serde(default)]
    allowed_tiers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CouponUpsertPayload {
    code: String,
    discount_percent: i32,
    active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    valid_until: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_redemptions: Option<i32>,
    allowed_tiers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CouponUpdatePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    discount_percent: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<bool>,
    /// Three-state: missing = leave alone, Some(None) = clear, Some(Some(_)) = set.
    #[serde(skip_serializing_if = "Option::is_none")]
    valid_until: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_redemptions: Option<Option<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    allowed_tiers: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CampaignPayload {
    name: String,
    subject: String,
    html: String,
    recipients: Option<Vec<String>>,
    send_to_newsletter: Option<bool>,
    ab_test: Option<CampaignAbTestPayload>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CampaignAbTestPayload {
    variants: Vec<CampaignVariantPayload>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CampaignVariantPayload {
    label: String,
    subject: String,
    html: String,
    allocation_percent: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct CampaignSummary {
    id: String,
    name: String,
    subject: String,
    status: String,
    recipient_count: i32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct CampaignVariantSummary {
    campaign_id: String,
    label: String,
    subject: String,
    allocation_percent: i32,
    recipient_count: i32,
    status: String,
    sent_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct CampaignVariantReport {
    campaign_id: String,
    winner_label: Option<String>,
    winner_basis: String,
    variants: Vec<CampaignVariantSummary>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct BlogPostAdmin {
    slug: String,
    title: String,
    excerpt: String,
    content: String,
    image_url: Option<String>,
    tags: Vec<String>,
    published: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct BlogPostCreatePayload {
    slug: String,
    title: String,
    excerpt: String,
    content: String,
    image_url: Option<String>,
    tags: Vec<String>,
    published: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct BlogPostUpdatePayload {
    title: Option<String>,
    excerpt: Option<String>,
    content: Option<String>,
    image_url: Option<String>,
    tags: Option<Vec<String>>,
    published: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct CredentialRow {
    credential_id: String,
    broker: String,
    label: String,
    is_active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CredentialCreatePayload {
    broker: String,
    label: String,
    api_key: String,
    secret_key: String,
    passphrase: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CredentialRotatePayload {
    api_key: String,
    secret_key: String,
    passphrase: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct RiskLimitPayload {
    org_id: Option<String>,
    scope_type: String,
    scope_id: String,
    max_position_size: Option<f64>,
    max_daily_loss: Option<f64>,
    max_notional_per_order: Option<f64>,
    max_daily_notional: Option<f64>,
    max_open_orders: Option<i32>,
    max_leverage: Option<i32>,
    allowed_margin_types: Option<Vec<String>>,
    kill_switch: Option<bool>,
    is_paused: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct RiskLimitResponse {
    max_position_size: Option<f64>,
    max_daily_loss: Option<f64>,
    max_notional_per_order: Option<f64>,
    max_daily_notional: Option<f64>,
    max_open_orders: Option<i32>,
    max_leverage: Option<i32>,
    allowed_margin_types: Option<Vec<String>>,
    kill_switch: Option<bool>,
    is_paused: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AuditEvent {
    event_id: String,
    actor_id: Option<String>,
    action: String,
    resource: String,
    metadata: serde_json::Value,
    created_at: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct OrderEvent {
    event_id: String,
    status: String,
    reason: Option<String>,
    metadata: serde_json::Value,
    created_at: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct BusinessMetricsMonth {
    month: String,
    revenue_gross: f64,
    revenue_net: f64,
    refunds: f64,
    chargebacks: f64,
    mrr: f64,
    arr: f64,
    churn_rate: f64,
    active_subscriptions: i32,
    new_subscriptions: i32,
    canceled_subscriptions: i32,
    reactivated_subscriptions: i32,
    trials_started: i32,
    trials_converted: i32,
    tier_purchases: HashMap<String, i32>,
    arpu: Option<f64>,
    ltv: Option<f64>,
    gross_margin: Option<f64>,
    notes: Option<String>,
    updated_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsOverview {
    generated_at: String,
    snapshot: AnalyticsSnapshot,
    monthly: Vec<AnalyticsMonthly>,
    lifetime: AnalyticsLifetime,
    tier_breakdown: Vec<AnalyticsTier>,
    source_breakdown: Vec<AnalyticsSource>,
    #[serde(default)]
    origin_breakdown: Vec<AnalyticsOrigin>,
    #[serde(default)]
    discovery: AnalyticsDiscovery,
    reseller: AnalyticsReseller,
    note: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsSnapshot {
    total_users: i64,
    active_paying: i64,
    free_users: i64,
    active_trials: i64,
    new_signups_30d: i64,
    new_customers_30d: i64,
    churned_30d: i64,
    mrr_cents: i64,
    arr_cents: i64,
    arpu_cents: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsMonthly {
    month: String,
    new_customers: i64,
    reactivated: i64,
    churned: i64,
    upgrades: i64,
    downgrades: i64,
    active_end: i64,
    net_change: i64,
    churn_rate: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsLifetime {
    avg_lifetime_days_churned: Option<f64>,
    avg_tenure_days_active: Option<f64>,
    ltv_cents: Option<i64>,
    trials_started: i64,
    trials_converted: i64,
    trial_conversion_rate: Option<f64>,
    cohorts: Vec<AnalyticsCohort>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsCohort {
    cohort_month: String,
    customers: i64,
    retained: i64,
    retention_rate: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsTier {
    tier: i32,
    name: String,
    customers: i64,
    mrr_cents: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsSource {
    source: String,
    subscribe_events: i64,
    cancel_events: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsOrigin {
    origin: String,
    signups: i64,
    active_subscriptions: i64,
    mrr_cents: i64,
}

/// Self-reported "How did you hear about us?" answers, with denominators.
#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
struct AnalyticsDiscovery {
    #[serde(default)]
    responses: i64,
    #[serde(default)]
    eligible_signups: i64,
    #[serde(default)]
    since: Option<String>,
    #[serde(default)]
    breakdown: Vec<AnalyticsDiscoveryStat>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsDiscoveryStat {
    source: String,
    signups: i64,
    active_subscriptions: i64,
    mrr_cents: i64,
}

fn discovery_source_label(source: &str) -> &'static str {
    match source {
        "chatgpt" => "ChatGPT",
        "other_ai" => "Other AI assistant",
        "google" => "Google / search engine",
        "youtube" => "YouTube",
        "x_twitter" => "X (Twitter)",
        "community" => "Online community",
        "friend" => "Friend or colleague",
        "other" => "Other",
        _ => "Unknown",
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct AnalyticsReseller {
    total_sales: i64,
    revenue_cents: i64,
    active_subscriptions: i64,
}

// Program-wide affiliate analytics for admins (GET /api/vault-9f3c7b/analytics/affiliates).
#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
struct AdminAffiliateAnalytics {
    #[serde(default)]
    totals: AdminAffiliateTotals,
    #[serde(default)]
    monthly: Vec<AffiliateMonthlyPoint>,
    #[serde(default)]
    tier_breakdown: Vec<AffiliateTierPoint>,
    #[serde(default)]
    leaderboard: Vec<AffiliateLeaderRow>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
struct AdminAffiliateTotals {
    #[serde(default)]
    total_affiliates: i64,
    #[serde(default)]
    active_affiliates: i64,
    #[serde(default)]
    signups: i64,
    #[serde(default)]
    conversions: i64,
    #[serde(default)]
    active_subscriptions: i64,
    #[serde(default)]
    conversion_rate: f64,
    #[serde(default)]
    revenue_cents: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
struct AffiliateMonthlyPoint {
    #[serde(default)]
    month: String,
    #[serde(default)]
    signups: i64,
    #[serde(default)]
    conversions: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
struct AffiliateTierPoint {
    #[serde(default)]
    tier: i32,
    #[serde(default)]
    label: String,
    #[serde(default)]
    customers: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
struct AffiliateLeaderRow {
    #[serde(default)]
    affiliate: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    signups: i64,
    #[serde(default)]
    conversions: i64,
    #[serde(default)]
    revenue_cents: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct ResellerPerformanceRow {
    reseller_id: String,
    username: String,
    email: String,
    approved: bool,
    conversion_score: i32,
    total_sales_count: i64,
    total_conversions: i64,
    total_sold_cents: i64,
    total_payout_cents: i64,
    total_licenses_purchased: i32,
    total_license_purchase_cents: i64,
    updated_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct ResellerSaleRow {
    id: String,
    reseller_id: String,
    user_email: Option<String>,
    amount_cents: i64,
    sale_type: String,
    payout_percent: i32,
    payout_cents: i64,
    created_at: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct ResellerDiscountTier {
    min_quantity: i32,
    discount_percent: i32,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct ResellerPricingConfig {
    tier_pricing: Vec<ResellerTierPricing>,
    updated_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct ResellerTierPricing {
    tier: String,
    base_license_price_cents: i64,
    discount_tiers: Vec<ResellerDiscountTier>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct ResellerPricingConfigUpdatePayload {
    tier_pricing: Vec<ResellerTierPricing>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct WhitelistEntry {
    email: String,
    crypto_wallet: Option<String>,
    /// Affiliate-only: coin the affiliate is paid in. Absent for resellers.
    #[serde(default)]
    payout_coin: Option<String>,
    email_verified: bool,
    wallet_verified: bool,
    created_at: Option<String>,
    updated_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct WhitelistUpsertPayload {
    email: String,
    crypto_wallet: Option<String>,
    /// Affiliate-only; skipped from the body when unset so reseller upserts are
    /// unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    payout_coin: Option<String>,
    email_verified: bool,
    wallet_verified: bool,
}

/// Treasury row: how much we still owe affiliates in a given coin.
#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
struct AffiliateOwedByCoin {
    #[serde(default)]
    coin: String,
    #[serde(default)]
    affiliates: i64,
    #[serde(default)]
    owed_cents: i64,
}

#[component]
pub fn VaultPage(lang: Language) -> Element {
    let language = lang;
    #[cfg(target_arch = "wasm32")]
    let navigator = use_navigator();
    let seo_content = console_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let coupons = use_signal(|| Vec::<Coupon>::new());
    let coupon_error = use_signal(|| Option::<String>::None);
    let coupon_loading = use_signal(|| false);
    let reseller_performance = use_signal(|| Vec::<ResellerPerformanceRow>::new());
    let reseller_performance_error = use_signal(|| Option::<String>::None);
    let reseller_performance_loading = use_signal(|| false);
    let reseller_sales = use_signal(|| Vec::<ResellerSaleRow>::new());
    let reseller_sales_error = use_signal(|| Option::<String>::None);
    let reseller_sales_loading = use_signal(|| false);
    let mut reseller_sort_by = use_signal(|| "score".to_string());
    let mut reseller_sort_order = use_signal(|| "desc".to_string());
    let reseller_pricing = use_signal(|| Option::<ResellerPricingConfig>::None);
    let reseller_pricing_error = use_signal(|| Option::<String>::None);
    let reseller_pricing_status = use_signal(|| Option::<String>::None);
    let reseller_whitelist = use_signal(|| Vec::<WhitelistEntry>::new());
    let reseller_whitelist_error = use_signal(|| Option::<String>::None);
    let reseller_whitelist_status = use_signal(|| Option::<String>::None);
    let mut reseller_whitelist_email = use_signal(String::new);
    let mut reseller_whitelist_wallet = use_signal(String::new);
    let mut reseller_whitelist_email_verified = use_signal(|| true);
    let mut reseller_whitelist_wallet_verified = use_signal(|| false);
    let affiliate_whitelist = use_signal(|| Vec::<WhitelistEntry>::new());
    let affiliate_whitelist_error = use_signal(|| Option::<String>::None);
    let affiliate_whitelist_status = use_signal(|| Option::<String>::None);
    let mut affiliate_whitelist_email = use_signal(String::new);
    let mut affiliate_whitelist_wallet = use_signal(String::new);
    let mut affiliate_whitelist_coin = use_signal(String::new);
    let mut affiliate_whitelist_email_verified = use_signal(|| true);
    let mut affiliate_whitelist_wallet_verified = use_signal(|| false);
    let affiliate_owed_by_coin = use_signal(|| Vec::<AffiliateOwedByCoin>::new());
    let affiliate_owed_by_coin_error = use_signal(|| Option::<String>::None);
    let mut reseller_basic_price = use_signal(|| "1470".to_string());
    let mut reseller_pro_price = use_signal(|| "3470".to_string());
    let mut reseller_advanced_price = use_signal(|| "6970".to_string());
    let mut reseller_vip_price = use_signal(|| "9970".to_string());
    let mut reseller_fund_price = use_signal(|| "16970".to_string());
    let mut reseller_enterprise_price = use_signal(|| "0".to_string());
    let mut reseller_discount_tiers = use_signal(|| "5:5,10:10,25:15,50:20".to_string());
    let mut new_coupon_code = use_signal(String::new);
    let mut new_coupon_discount = use_signal(|| 10_i32);
    let mut new_coupon_active = use_signal(|| true);
    let mut new_coupon_valid_until = use_signal(String::new);
    let mut new_coupon_max_redemptions = use_signal(String::new);
    let mut new_coupon_allowed_tiers = use_signal(String::new);
    let mut newsletter_subject = use_signal(String::new);
    let mut newsletter_html = use_signal(String::new);
    let newsletter_status = use_signal(|| Option::<String>::None);
    let mut newsletter_ab_test_enabled = use_signal(|| false);
    let mut newsletter_variant_a_subject = use_signal(String::new);
    let mut newsletter_variant_a_html = use_signal(String::new);
    let mut newsletter_variant_a_allocation = use_signal(|| "50".to_string());
    let mut newsletter_variant_b_subject = use_signal(String::new);
    let mut newsletter_variant_b_html = use_signal(String::new);
    let mut newsletter_variant_b_allocation = use_signal(|| "50".to_string());
    let campaigns = use_signal(|| Vec::<CampaignSummary>::new());
    let campaign_variant_reports = use_signal(|| HashMap::<String, CampaignVariantReport>::new());
    let campaign_results_status = use_signal(|| Option::<String>::None);
    let blog_posts = use_signal(|| Vec::<BlogPostAdmin>::new());
    let blog_error = use_signal(|| Option::<String>::None);
    let blog_loading = use_signal(|| false);
    let mut blog_search_query = use_signal(String::new);
    let mut blog_filter_mode = use_signal(|| "all".to_string());
    let mut selected_blog_slug = use_signal(String::new);
    let mut new_post_slug = use_signal(String::new);
    let mut new_post_title = use_signal(String::new);
    let mut new_post_excerpt = use_signal(String::new);
    let mut new_post_content = use_signal(String::new);
    let mut new_post_image = use_signal(String::new);
    let mut new_post_tags = use_signal(String::new);
    let mut new_post_published = use_signal(|| false);
    let business_metrics = use_signal(|| Vec::<BusinessMetricsMonth>::new());
    let business_metrics_error = use_signal(|| Option::<String>::None);
    let business_metrics_status = use_signal(|| Option::<String>::None);
    let business_metrics_loading = use_signal(|| false);
    let analytics = use_signal(|| Option::<AnalyticsOverview>::None);
    let affiliate_analytics = use_signal(|| Option::<AdminAffiliateAnalytics>::None);
    let analytics_error = use_signal(|| Option::<String>::None);
    let analytics_loading = use_signal(|| false);

    // Trackable marketing QR codes
    let qr_codes = use_signal(|| Vec::<QrCodeSummary>::new());
    let qr_error = use_signal(|| Option::<String>::None);
    let qr_loading = use_signal(|| false);
    let qr_status = use_signal(|| Option::<String>::None);
    let mut qr_new_name = use_signal(String::new);
    let mut qr_new_target = use_signal(String::new);
    let mut qr_new_code = use_signal(String::new);
    // code of the QR currently previewed inline (image loaded from the svg endpoint)
    let qr_preview = use_signal(|| Option::<String>::None);

    // Trackable marketing links (UTM-style attribution + channel rollups)
    let ml_overview = use_signal(MlOverview::default);
    let ml_error = use_signal(|| Option::<String>::None);
    let ml_loading = use_signal(|| false);
    let ml_status = use_signal(|| Option::<String>::None);
    let mut ml_new_name = use_signal(String::new);
    let mut ml_new_target = use_signal(String::new);
    let mut ml_new_origin = use_signal(String::new);
    let mut ml_new_medium = use_signal(String::new);
    let mut ml_new_campaign = use_signal(String::new);
    let mut ml_new_code = use_signal(String::new);
    // code of the link whose attributed visitors are expanded inline
    let ml_visitors_for = use_signal(|| Option::<String>::None);
    let ml_visitors = use_signal(|| Vec::<MlVisitor>::new());
    // code of the link whose daily trend is expanded inline, plus its series.
    // Fetched on demand rather than with the overview: one series per link
    // would make the panel's first paint wait on a query per campaign.
    let ml_trend_for = use_signal(|| Option::<String>::None);
    let ml_trend = use_signal(MlTimeseries::default);
    let mut ml_trend_days = use_signal(|| 30_i64);

    let credentials = use_signal(|| Vec::<CredentialRow>::new());
    let credential_status = use_signal(|| Option::<String>::None);
    let mut credential_broker = use_signal(String::new);
    let mut credential_label = use_signal(String::new);
    let mut credential_api_key = use_signal(String::new);
    let mut credential_secret_key = use_signal(String::new);
    let mut credential_passphrase = use_signal(String::new);
    let mut rotate_credential_id = use_signal(String::new);
    let mut rotate_api_key = use_signal(String::new);
    let mut rotate_secret_key = use_signal(String::new);
    let mut rotate_passphrase = use_signal(String::new);
    let mut risk_scope_type = use_signal(|| "bot".to_string());
    let mut risk_scope_id = use_signal(String::new);
    let mut risk_org_id = use_signal(String::new);
    let mut risk_max_position_size = use_signal(String::new);
    let mut risk_max_daily_loss = use_signal(String::new);
    let mut risk_max_notional = use_signal(String::new);
    let mut risk_max_daily_notional = use_signal(String::new);
    let mut risk_max_open_orders = use_signal(String::new);
    let mut risk_max_leverage = use_signal(String::new);
    let mut risk_allowed_margin_types = use_signal(String::new);
    let mut risk_kill_switch = use_signal(|| false);
    let mut risk_paused = use_signal(|| false);
    let risk_status = use_signal(|| Option::<String>::None);
    let audit_events = use_signal(|| Vec::<AuditEvent>::new());
    let audit_status = use_signal(|| Option::<String>::None);
    let mut lifecycle_order_id = use_signal(String::new);
    let lifecycle_events = use_signal(|| Vec::<OrderEvent>::new());
    let lifecycle_status = use_signal(|| Option::<String>::None);
    let mut report_bot_id = use_signal(String::new);
    let report_json = use_signal(|| Option::<String>::None);
    let report_status = use_signal(|| Option::<String>::None);
    let mut auth_checked = use_signal(|| false);
    // Keep the console focused on one operational workspace at a time. This
    // replaces the old long, anchor-only admin page with keyboard-friendly tabs.
    let mut active_console_tab = use_signal(|| "overview".to_string());
    let managed_users = use_signal(|| Vec::<VaultManagedUser>::new());
    let managed_users_status = use_signal(|| Option::<String>::None);
    let managed_security_status = use_signal(|| Option::<String>::None);
    // Tracks whether the editor has unsaved field changes. Reset on user
    // selection, on successful save, and when the populate effect refills
    // fields from the server. Toggled to true by every input handler so
    // the admin sees an explicit "Unsaved changes" badge and a pulsing
    // Save button instead of guessing at form state.
    let mut managed_user_dirty = use_signal(|| false);
    let mut managed_selected_user_id = use_signal(String::new);
    let managed_user_bots = use_signal(|| Vec::<VaultManagedBot>::new());
    let managed_user_bots_status = use_signal(|| Option::<String>::None);
    let mut user_workspace_tab = use_signal(|| "audit".to_string());
    let mut managed_username_edit = use_signal(String::new);
    let mut managed_email_edit = use_signal(String::new);
    let mut managed_tier_edit = use_signal(|| "free".to_string());
    let mut managed_roles_edit = use_signal(|| "[\"10001\"]".to_string());
    let mut managed_billing_model_edit = use_signal(|| "none".to_string());
    let mut managed_payment_mode_edit = use_signal(|| "none".to_string());
    let mut managed_default_payment_method_edit = use_signal(|| "none".to_string());
    let mut managed_allowed_payment_methods_edit = use_signal(|| "[]".to_string());
    let mut managed_performance_fee_bps_edit = use_signal(|| "0".to_string());
    let mut managed_enterprise_config_edit = use_signal(|| "null".to_string());
    let mut managed_tier_expires_at_edit = use_signal(String::new);
    let mut managed_active_edit = use_signal(|| true);
    let mut managed_email_verified_edit = use_signal(|| false);
    let mut managed_two_factor_edit = use_signal(|| false);
    let mut managed_terms_accepted_edit = use_signal(|| false);
    let mut managed_privacy_accepted_edit = use_signal(|| false);
    let mut managed_risk_acknowledged_edit = use_signal(|| false);
    let mut managed_terms_version_edit = use_signal(String::new);
    let mut managed_privacy_version_edit = use_signal(String::new);
    let mut managed_consent_language_edit = use_signal(String::new);
    let mut managed_consent_ip_edit = use_signal(String::new);
    let mut managed_consent_user_agent_edit = use_signal(String::new);
    let mut managed_new_bot_name = use_signal(String::new);
    let mut managed_new_bot_broker = use_signal(|| "binance".to_string());
    let mut managed_new_bot_symbol = use_signal(|| "BTCUSDT".to_string());
    let mut managed_new_bot_quantity = use_signal(|| "0.001".to_string());
    let managed_selected_bot = use_signal(|| Option::<VaultManagedBotDetail>::None);
    let managed_selected_bot_status = use_signal(|| Option::<String>::None);
    let mut managed_bot_name_edit = use_signal(String::new);
    let mut managed_bot_quantity_edit = use_signal(String::new);
    let mut managed_bot_timeframe_edit = use_signal(String::new);
    let mut managed_bot_margin_type_edit = use_signal(String::new);
    let mut managed_bot_leverage_edit = use_signal(String::new);
    let mut managed_bot_watchlist_edit = use_signal(String::new);
    let mut managed_bot_is_active_edit = use_signal(|| false);
    let mut managed_bot_simulation_mode_edit = use_signal(|| false);
    let mut managed_bot_only_best_signal_edit = use_signal(|| false);
    let mut user_search_query = use_signal(String::new);
    let mut user_filter_mode = use_signal(|| "all".to_string());
    let mut bot_search_query = use_signal(String::new);
    let mut bot_filter_mode = use_signal(|| "all".to_string());
    let mut admin_audit_query = use_signal(String::new);
    let hot_leads = use_signal(|| VaultHotLeadsResponse {
        bucket: "hot".to_string(),
        users: Vec::new(),
        emails: Vec::new(),
    });
    let hot_leads_status = use_signal(|| Option::<String>::None);
    let admin_login_approvals = use_signal(Vec::<AdminLoginApprovalRow>::new);
    let admin_login_approvals_status = use_signal(|| Option::<String>::None);
    // Per-request UX state for the security-critical "accept blocked admin login"
    // flow: which row is mid-approval (disable + spinner, no double-submit) and
    // which row is awaiting a second-click confirmation before it grants access.
    let approving_request_id = use_signal(|| Option::<String>::None);
    let confirming_request_id = use_signal(|| Option::<String>::None);
    let vault_access_error = use_signal(|| Option::<String>::None);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                navigator,
                auth_checked,
                vault_access_error,
                campaigns,
                campaign_variant_reports,
                campaign_results_status
            ];
            move || {
                spawn_local(async move {
                    match verify_vault_access().await {
                        Ok(()) => vault_access_error.set(None),
                        Err(VaultAccessError::NotAuthenticated) => {
                            navigator.replace(Route::LoginRoute { lang: language });
                            return;
                        }
                        Err(VaultAccessError::NotAdmin) => {
                            navigator.replace(Route::DashboardRoute { lang: language });
                            return;
                        }
                        Err(VaultAccessError::Backend(err)) => vault_access_error.set(Some(err)),
                    }
                    auth_checked.set(true);
                    campaign_results_status.set(Some(t(language, "vault.toast.campaign_loading").to_string()));
                    match fetch_campaigns().await {
                        Ok(list) => {
                            let recent: Vec<CampaignSummary> =
                                list.into_iter().take(8).collect();
                            let mut reports = HashMap::new();
                            for campaign in &recent {
                                match fetch_campaign_variant_report(&campaign.id).await {
                                    Ok(report) if !report.variants.is_empty() => {
                                        reports.insert(campaign.id.clone(), report);
                                    }
                                    Ok(_) => {}
                                    Err(err) => {
                                        campaign_results_status
                                            .set(Some(format!("{} {err}", t(language, "vault.toast.campaign_partial"))));
                                        campaigns.set(recent);
                                        campaign_variant_reports.set(reports);
                                        return;
                                    }
                                }
                            }
                            campaigns.set(recent);
                            campaign_variant_reports.set(reports);
                            campaign_results_status
                                .set(Some(t(language, "vault.toast.campaign_loaded").to_string()));
                        }
                        Err(err) => campaign_results_status.set(Some(err)),
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                managed_users,
                managed_selected_user_id,
                managed_username_edit,
                managed_email_edit,
                managed_tier_edit,
                managed_roles_edit,
                managed_billing_model_edit,
                managed_payment_mode_edit,
                managed_default_payment_method_edit,
                managed_allowed_payment_methods_edit,
                managed_performance_fee_bps_edit,
                managed_enterprise_config_edit,
                managed_tier_expires_at_edit,
                managed_active_edit,
                managed_email_verified_edit,
                managed_two_factor_edit,
                managed_terms_accepted_edit,
                managed_privacy_accepted_edit,
                managed_risk_acknowledged_edit,
                managed_terms_version_edit,
                managed_privacy_version_edit,
                managed_consent_language_edit,
                managed_consent_ip_edit,
                managed_consent_user_agent_edit,
                managed_user_dirty
            ];
            move || {
                let selected_id = managed_selected_user_id.read().clone();
                if selected_id.is_empty() {
                    return;
                }
                let users = managed_users.read().clone();
                if let Some(user) = users.into_iter().find(|user| user.user_id == selected_id) {
                    managed_username_edit.set(user.username.clone().unwrap_or_default());
                    managed_email_edit.set(user.email.clone().unwrap_or_default());
                    managed_tier_edit.set(tier_label_from_value(user.tier));
                    managed_roles_edit.set(
                        serde_json::to_string(&user.roles.clone().unwrap_or_default())
                            .unwrap_or_else(|_| "[]".to_string()),
                    );
                    managed_billing_model_edit.set(
                        user.billing_model
                            .clone()
                            .unwrap_or_else(|| "none".to_string()),
                    );
                    managed_payment_mode_edit.set(
                        user.payment_mode
                            .clone()
                            .unwrap_or_else(|| "none".to_string()),
                    );
                    managed_default_payment_method_edit.set(
                        user.default_payment_method
                            .clone()
                            .unwrap_or_else(|| "none".to_string()),
                    );
                    managed_allowed_payment_methods_edit.set(
                        user.allowed_payment_methods
                            .clone()
                            .unwrap_or_else(|| json!([]))
                            .to_string(),
                    );
                    managed_performance_fee_bps_edit
                        .set(user.performance_fee_bps.unwrap_or(0).to_string());
                    managed_enterprise_config_edit.set(
                        user.enterprise_config
                            .clone()
                            .unwrap_or(serde_json::Value::Null)
                            .to_string(),
                    );
                    managed_tier_expires_at_edit
                        .set(user.tier_expires_at.clone().unwrap_or_default());
                    managed_active_edit.set(user.is_active.unwrap_or(true));
                    managed_email_verified_edit.set(user.email_verified.unwrap_or(false));
                    managed_two_factor_edit.set(user.two_factor_enabled.unwrap_or(false));
                    managed_terms_accepted_edit.set(user.terms_accepted.unwrap_or(false));
                    managed_privacy_accepted_edit.set(user.privacy_accepted.unwrap_or(false));
                    managed_risk_acknowledged_edit.set(user.risk_acknowledged.unwrap_or(false));
                    managed_terms_version_edit.set(user.terms_version.clone().unwrap_or_default());
                    managed_privacy_version_edit
                        .set(user.privacy_version.clone().unwrap_or_default());
                    managed_consent_language_edit
                        .set(user.consent_language.clone().unwrap_or_default());
                    managed_consent_ip_edit.set(user.consent_ip.clone().unwrap_or_default());
                    managed_consent_user_agent_edit
                        .set(user.consent_user_agent.clone().unwrap_or_default());
                    managed_user_dirty.set(false);
                }
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        auth_checked.set(true);
    }

    if !*auth_checked.read() {
        return rsx! {
            div { class: "gradient-bg", style: "min-height: 100vh; padding-top: 7rem;",
                div { class: "container", style: "padding: 2rem 0; text-align: center; color: var(--text-muted);",
                    { t(language, "vault.access.checking") }
                }
            }
        };
    }

    if let Some(access_err) = vault_access_error.read().clone() {
        return rsx! {
            div { class: "gradient-bg", style: "min-height: 100vh; padding-top: 7rem;",
                div { class: "container", style: "padding: 2rem 0 3rem;",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid rgba(220,53,69,0.45);",
                        h2 { style: "color: #ffb3bd; margin: 0 0 0.5rem;", { t(language, "vault.access.unavailable_title") } }
                        p { style: "color: var(--text-muted); margin: 0 0 0.75rem;",
                            { t(language, "vault.access.unavailable_body") }
                        }
                        p { style: "color: #ffb3bd; margin: 0 0 1rem;", "{access_err}" }
                        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                            button {
                                class: "btn btn-primary-custom",
                                onclick: move |_| auth_checked.set(false),
                                { t(language, "vault.access.retry") }
                            }
                            a {
                                class: "btn btn-outline-custom",
                                href: format!("/{}/dashboard", language.as_path()),
                                { t(language, "vault.access.go_dashboard") }
                            }
                        }
                    }
                }
            }
        };
    }

    let managed_users_snapshot = managed_users.read().clone();
    let total_users = managed_users_snapshot.len();
    let active_users = managed_users_snapshot
        .iter()
        .filter(|u| u.is_active.unwrap_or(true))
        .count();
    let verified_users = managed_users_snapshot
        .iter()
        .filter(|u| u.email_verified.unwrap_or(false))
        .count();
    let risk_kill_switch_checked = *risk_kill_switch.read();
    let risk_paused_checked = *risk_paused.read();
    let credentials_snapshot = credentials.read().clone();
    let recent_campaigns = campaigns.read().clone();
    let campaign_variant_reports_snapshot = campaign_variant_reports.read().clone();
    let total_bots = managed_user_bots.read().len();
    // The task desk deliberately derives its counts from the same live sources as
    // the detailed workspaces. It is an operator inbox, not a second datastore.
    let hot_lead_count = hot_leads.read().users.len() + hot_leads.read().emails.len();
    let pending_login_count = admin_login_approvals.read().len();
    let inactive_user_count = total_users.saturating_sub(active_users);
    // Integrity checks are deliberately derived from the secured user list so
    // they cannot become stale, separate admin state.
    let mut managed_email_frequency = HashMap::<String, usize>::new();
    for user in &managed_users_snapshot {
        if let Some(email) = user.email.as_deref().map(str::trim).filter(|email| !email.is_empty()) {
            *managed_email_frequency.entry(email.to_lowercase()).or_default() += 1;
        }
    }
    let duplicate_email_groups = managed_email_frequency.values().filter(|count| **count > 1).count();
    let compliance_gap_count = managed_users_snapshot
        .iter()
        .filter(|user| user.is_active.unwrap_or(true))
        .filter(|user| !user.terms_accepted.unwrap_or(false) || !user.privacy_accepted.unwrap_or(false) || !user.risk_acknowledged.unwrap_or(false))
        .count();
    let unverified_user_count = managed_users_snapshot.iter().filter(|user| !user.email_verified.unwrap_or(false)).count();
    let admin_without_mfa_count = managed_users_snapshot
        .iter()
        .filter(|user| user_has_admin_role(user) && !user.two_factor_enabled.unwrap_or(false))
        .count();
    let selected_managed_user = managed_users_snapshot
        .iter()
        .find(|u| u.user_id == *managed_selected_user_id.read())
        .cloned();
    let filtered_users: Vec<VaultManagedUser> = {
        let query = user_search_query.read().trim().to_lowercase();
        let mode = user_filter_mode.read().clone();
        managed_users_snapshot
            .iter()
            .filter(|user| match mode.as_str() {
                "active" => user.is_active.unwrap_or(true),
                "disabled" => !user.is_active.unwrap_or(true),
                "verified" => user.email_verified.unwrap_or(false),
                "unverified" => !user.email_verified.unwrap_or(false),
                "compliance" => user.is_active.unwrap_or(true)
                    && (!user.terms_accepted.unwrap_or(false)
                        || !user.privacy_accepted.unwrap_or(false)
                        || !user.risk_acknowledged.unwrap_or(false)),
                "admin_mfa" => user_has_admin_role(user) && !user.two_factor_enabled.unwrap_or(false),
                "duplicates" => user
                    .email
                    .as_deref()
                    .map(str::trim)
                    .filter(|email| !email.is_empty())
                    .and_then(|email| managed_email_frequency.get(&email.to_lowercase()))
                    .copied()
                    .unwrap_or_default()
                    > 1,
                _ => true,
            })
            .filter(|user| {
                if query.is_empty() {
                    return true;
                }
                let username = user.username.clone().unwrap_or_default().to_lowercase();
                let email = user.email.clone().unwrap_or_default().to_lowercase();
                let user_id = user.user_id.to_lowercase();
                let tier = tier_label_from_value(user.tier);
                username.contains(&query)
                    || email.contains(&query)
                    || user_id.contains(&query)
                    || tier.contains(&query)
            })
            .cloned()
            .collect()
    };
    let filtered_bots: Vec<VaultManagedBot> = {
        let query = bot_search_query.read().trim().to_lowercase();
        let mode = bot_filter_mode.read().clone();
        managed_user_bots
            .read()
            .iter()
            .filter(|bot| match mode.as_str() {
                "active" => bot.is_active,
                "inactive" => !bot.is_active,
                _ => true,
            })
            .filter(|bot| {
                if query.is_empty() {
                    return true;
                }
                bot.name.to_lowercase().contains(&query)
                    || bot.symbol.to_lowercase().contains(&query)
                    || bot.broker.to_lowercase().contains(&query)
                    || bot.id.to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    };
    let active_bot_count = managed_user_bots.read().iter().filter(|bot| bot.is_active).count();
    let filtered_audit_events: Vec<AuditEvent> = {
        let query = admin_audit_query.read().trim().to_lowercase();
        audit_events
            .read()
            .iter()
            .filter(|event| {
                if query.is_empty() {
                    return true;
                }
                let action = event.action.to_lowercase();
                let resource = event.resource.to_lowercase();
                let actor = event.actor_id.clone().unwrap_or_default().to_lowercase();
                let metadata = event.metadata.to_string().to_lowercase();
                action.contains(&query)
                    || resource.contains(&query)
                    || actor.contains(&query)
                    || metadata.contains(&query)
            })
            .cloned()
            .collect()
    };
    let filtered_blog_posts: Vec<BlogPostAdmin> = {
        let query = blog_search_query.read().trim().to_lowercase();
        let mode = blog_filter_mode.read().clone();
        blog_posts
            .read()
            .iter()
            .filter(|post| match mode.as_str() {
                "published" => post.published,
                "drafts" => !post.published,
                _ => true,
            })
            .filter(|post| {
                if query.is_empty() {
                    return true;
                }
                post.slug.to_lowercase().contains(&query)
                    || post.title.to_lowercase().contains(&query)
                    || post.excerpt.to_lowercase().contains(&query)
                    || post.tags.iter().any(|tag| tag.to_lowercase().contains(&query))
            })
            .cloned()
            .collect()
    };
    let logout = {
        #[cfg(target_arch = "wasm32")]
        let navigator = navigator.clone();
        to_owned![vault_access_error];
        move |_| {
            vault_access_error.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let _ = navigator.clone();
                let _ = redirect_to_home;
                logout_current_session();
                if let Some(window) = web_sys::window() {
                    let target = format!("/{}/login?logout=1", language.as_path());
                    let _ = window.location().set_href(&target);
                }
            }
        }
    };
    let published_blog_post_count = blog_posts.read().iter().filter(|post| post.published).count();
    let blog_library_revealed = *blog_loading.read()
        || !blog_search_query.read().trim().is_empty()
        || blog_filter_mode.read().as_str() != "all";
    let selected_blog_post = {
        let selected_slug = selected_blog_slug.read().clone();
        let selected_from_filter = filtered_blog_posts
            .iter()
            .find(|post| post.slug == selected_slug)
            .cloned();
        selected_from_filter.or_else(|| filtered_blog_posts.first().cloned())
    };
    let execution_event_count = filtered_audit_events
        .iter()
        .filter(|event| {
            let combined = format!("{} {}", event.action, event.resource).to_lowercase();
            combined.contains("trade")
                || combined.contains("order")
                || combined.contains("execution")
                || combined.contains("fill")
        })
        .count();
    let bot_event_count = filtered_audit_events
        .iter()
        .filter(|event| {
            let combined = format!("{} {}", event.action, event.resource).to_lowercase();
            combined.contains("bot")
        })
        .count();

    let create_coupon_action = {
        to_owned![
            coupons,
            new_coupon_code,
            new_coupon_discount,
            new_coupon_active,
            new_coupon_valid_until,
            new_coupon_max_redemptions,
            new_coupon_allowed_tiers,
            coupon_error
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let code = new_coupon_code.read().trim().to_string();
                let discount = *new_coupon_discount.read();
                let active = *new_coupon_active.read();
                if code.is_empty() {
                    coupon_error.set(Some(t(language, "errors.vault.coupon_code_required").to_string()));
                    return;
                }
                let valid_until = parse_admin_datetime_input(&new_coupon_valid_until.read());
                let max_redemptions =
                    parse_admin_optional_positive_int(&new_coupon_max_redemptions.read());
                let allowed_tiers =
                    parse_admin_tier_list(&new_coupon_allowed_tiers.read());
                coupon_error.set(None);
                spawn_local(async move {
                    let payload = CouponUpsertPayload {
                        code,
                        discount_percent: discount,
                        active,
                        valid_until,
                        max_redemptions,
                        allowed_tiers,
                    };
                    match create_coupon(payload).await {
                        Ok(coupon) => {
                            let mut list = coupons.write();
                            if let Some(existing) = list.iter_mut().find(|c| c.code == coupon.code)
                            {
                                *existing = coupon;
                            } else {
                                list.push(coupon);
                            }
                        }
                        Err(err) => coupon_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let update_coupon_action = {
        to_owned![coupons, coupon_error];
        move |code: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let (
                    discount_percent,
                    active,
                    valid_until,
                    max_redemptions,
                    allowed_tiers,
                ) = {
                    let list = coupons.read();
                    match list.iter().find(|c| c.code == code) {
                        Some(coupon) => (
                            coupon.discount_percent,
                            coupon.active,
                            coupon.valid_until.clone(),
                            coupon.max_redemptions,
                            coupon.allowed_tiers.clone(),
                        ),
                        None => return,
                    }
                };
                spawn_local(async move {
                    let payload = CouponUpdatePayload {
                        discount_percent: Some(discount_percent),
                        active: Some(active),
                        // Always send the three optional fields as `Some(...)` so
                        // the backend takes our local view of "set or cleared",
                        // matching the vault edit semantics (admin sees a value,
                        // admin saves: that value wins).
                        valid_until: Some(valid_until),
                        max_redemptions: Some(max_redemptions),
                        allowed_tiers: Some(allowed_tiers),
                    };
                    match update_coupon(code.clone(), payload).await {
                        Ok(updated) => {
                            let mut list = coupons.write();
                            if let Some(existing) = list.iter_mut().find(|c| c.code == code) {
                                *existing = updated;
                            }
                        }
                        Err(err) => coupon_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let delete_coupon_action = {
        to_owned![coupons, coupon_error];
        move |code: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let confirmed = web_sys::window()
                    .and_then(|window| {
                        window
                            .confirm_with_message(&format!("{} {code}?", t(language, "vault.confirm.delete_coupon")))
                            .ok()
                    })
                    .unwrap_or(false);
                if !confirmed {
                    return;
                }
                spawn_local(async move {
                    match delete_coupon(code.clone()).await {
                        Ok(()) => {
                            let mut list = coupons.write();
                            list.retain(|c| c.code != code);
                        }
                        Err(err) => coupon_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_campaign_results_action = {
        to_owned![campaigns, campaign_variant_reports, campaign_results_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                campaign_results_status.set(Some(t(language, "vault.toast.campaign_loading").to_string()));
                spawn_local(async move {
                    match fetch_campaigns().await {
                        Ok(list) => {
                            let recent: Vec<CampaignSummary> =
                                list.into_iter().take(8).collect();
                            let mut reports = HashMap::new();
                            for campaign in &recent {
                                match fetch_campaign_variant_report(&campaign.id).await {
                                    Ok(report) if !report.variants.is_empty() => {
                                        reports.insert(campaign.id.clone(), report);
                                    }
                                    Ok(_) => {}
                                    Err(err) => {
                                        campaign_results_status
                                            .set(Some(format!("{} {err}", t(language, "vault.toast.campaign_partial"))));
                                        campaigns.set(recent);
                                        campaign_variant_reports.set(reports);
                                        return;
                                    }
                                }
                            }
                            campaigns.set(recent);
                            campaign_variant_reports.set(reports);
                            campaign_results_status
                                .set(Some(t(language, "vault.toast.campaign_loaded").to_string()));
                        }
                        Err(err) => campaign_results_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let send_newsletter_action = {
        to_owned![
            newsletter_subject,
            newsletter_html,
            newsletter_status,
            newsletter_ab_test_enabled,
            newsletter_variant_a_subject,
            newsletter_variant_a_html,
            newsletter_variant_a_allocation,
            newsletter_variant_b_subject,
            newsletter_variant_b_html,
            newsletter_variant_b_allocation,
            campaigns,
            campaign_variant_reports,
            campaign_results_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let ab_test_enabled = *newsletter_ab_test_enabled.read();
                let subject = newsletter_subject.read().trim().to_string();
                let html = newsletter_html.read().trim().to_string();
                let payload = if ab_test_enabled {
                    let variant_a_subject = newsletter_variant_a_subject.read().trim().to_string();
                    let variant_a_html = newsletter_variant_a_html.read().trim().to_string();
                    let variant_b_subject = newsletter_variant_b_subject.read().trim().to_string();
                    let variant_b_html = newsletter_variant_b_html.read().trim().to_string();
                    let variant_a_allocation = match newsletter_variant_a_allocation
                        .read()
                        .trim()
                        .parse::<u8>()
                    {
                        Ok(value) => value,
                        Err(_) => {
                            newsletter_status
                                .set(Some(t(language, "errors.vault.variant_a_allocation_number").to_string()));
                            return;
                        }
                    };
                    let variant_b_allocation = match newsletter_variant_b_allocation
                        .read()
                        .trim()
                        .parse::<u8>()
                    {
                        Ok(value) => value,
                        Err(_) => {
                            newsletter_status
                                .set(Some(t(language, "errors.vault.variant_b_allocation_number").to_string()));
                            return;
                        }
                    };
                    if variant_a_subject.is_empty()
                        || variant_a_html.is_empty()
                        || variant_b_subject.is_empty()
                        || variant_b_html.is_empty()
                    {
                        newsletter_status.set(Some(
                            t(language, "errors.vault.ab_variants_subject_html_required").to_string(),
                        ));
                        return;
                    }
                    if (variant_a_allocation as u16 + variant_b_allocation as u16) != 100 {
                        newsletter_status
                            .set(Some(t(language, "errors.vault.ab_allocations_sum_100").to_string()));
                        return;
                    }
                    CampaignPayload {
                        name: "newsletter".to_string(),
                        subject: String::new(),
                        html: String::new(),
                        recipients: None,
                        send_to_newsletter: Some(true),
                        ab_test: Some(CampaignAbTestPayload {
                            variants: vec![
                                CampaignVariantPayload {
                                    label: "A".to_string(),
                                    subject: variant_a_subject,
                                    html: variant_a_html,
                                    allocation_percent: Some(variant_a_allocation),
                                },
                                CampaignVariantPayload {
                                    label: "B".to_string(),
                                    subject: variant_b_subject,
                                    html: variant_b_html,
                                    allocation_percent: Some(variant_b_allocation),
                                },
                            ],
                        }),
                    }
                } else {
                    if subject.is_empty() || html.is_empty() {
                        newsletter_status
                            .set(Some(t(language, "errors.vault.subject_html_required").to_string()));
                        return;
                    }
                    CampaignPayload {
                        name: "newsletter".to_string(),
                        subject,
                        html,
                        recipients: None,
                        send_to_newsletter: Some(true),
                        ab_test: None,
                    }
                };
                newsletter_status.set(Some(t(language, "vault.toast.sending").to_string()));
                spawn_local(async move {
                    match send_campaign(payload).await {
                        Ok(summary) => {
                            newsletter_status.set(Some(format!(
                                "Sent campaign to {} subscribers. Status: {}",
                                summary.recipient_count, summary.status
                            )));
                            campaign_results_status
                                .set(Some(t(language, "vault.toast.campaign_refreshing").to_string()));
                            match fetch_campaigns().await {
                                Ok(list) => {
                                    let recent: Vec<CampaignSummary> =
                                        list.into_iter().take(8).collect();
                                    let mut reports = HashMap::new();
                                    for campaign in &recent {
                                        match fetch_campaign_variant_report(&campaign.id).await {
                                            Ok(report) if !report.variants.is_empty() => {
                                                reports.insert(campaign.id.clone(), report);
                                            }
                                            Ok(_) => {}
                                            Err(err) => {
                                                campaign_results_status.set(Some(format!(
                                                    "Campaign results partially loaded: {err}"
                                                )));
                                                campaigns.set(recent);
                                                campaign_variant_reports.set(reports);
                                                return;
                                            }
                                        }
                                    }
                                    campaigns.set(recent);
                                    campaign_variant_reports.set(reports);
                                    campaign_results_status
                                        .set(Some(t(language, "vault.toast.campaign_loaded").to_string()));
                                }
                                Err(err) => campaign_results_status.set(Some(err)),
                            }
                        }
                        Err(err) => newsletter_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_credentials = {
        to_owned![credentials, credential_status];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                credential_status.set(Some(t(language, "vault.toast.cred_loading").to_string()));
                spawn_local(async move {
                    match fetch_credentials().await {
                        Ok(list) => {
                            credentials.set(list);
                            credential_status.set(Some(t(language, "vault.toast.cred_loaded").to_string()));
                        }
                        Err(err) => credential_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let create_credential_action = {
        to_owned![
            credential_broker,
            credential_label,
            credential_api_key,
            credential_secret_key,
            credential_passphrase,
            credential_status
        ];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                let payload = CredentialCreatePayload {
                    broker: credential_broker.read().trim().to_string(),
                    label: credential_label.read().trim().to_string(),
                    api_key: credential_api_key.read().trim().to_string(),
                    secret_key: credential_secret_key.read().trim().to_string(),
                    passphrase: if credential_passphrase.read().trim().is_empty() {
                        None
                    } else {
                        Some(credential_passphrase.read().trim().to_string())
                    },
                };
                credential_status.set(Some(t(language, "vault.toast.cred_creating").to_string()));
                spawn_local(async move {
                    match create_credential(payload).await {
                        Ok(_) => credential_status.set(Some(t(language, "vault.toast.cred_created").to_string())),
                        Err(err) => credential_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let rotate_credential_action = {
        to_owned![
            rotate_credential_id,
            rotate_api_key,
            rotate_secret_key,
            rotate_passphrase,
            credential_status
        ];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                let credential_id = rotate_credential_id.read().trim().to_string();
                if credential_id.is_empty() {
                    credential_status.set(Some(t(language, "errors.vault.credential_id_required").to_string()));
                    return;
                }
                let payload = CredentialRotatePayload {
                    api_key: rotate_api_key.read().trim().to_string(),
                    secret_key: rotate_secret_key.read().trim().to_string(),
                    passphrase: if rotate_passphrase.read().trim().is_empty() {
                        None
                    } else {
                        Some(rotate_passphrase.read().trim().to_string())
                    },
                };
                credential_status.set(Some(t(language, "vault.toast.cred_rotating").to_string()));
                spawn_local(async move {
                    match rotate_credential(&credential_id, payload).await {
                        Ok(_) => credential_status.set(Some(t(language, "vault.toast.cred_rotated").to_string())),
                        Err(err) => credential_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let revoke_credential_action = {
        to_owned![credential_status];
        move |credential_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let mut credential_status = credential_status.clone();
                credential_status.set(Some(t(language, "vault.toast.cred_revoking").to_string()));
                spawn_local(async move {
                    match revoke_credential(&credential_id).await {
                        Ok(_) => credential_status.set(Some(t(language, "vault.toast.cred_revoked").to_string())),
                        Err(err) => credential_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let save_risk_limits_action = {
        to_owned![
            risk_scope_type,
            risk_scope_id,
            risk_org_id,
            risk_max_position_size,
            risk_max_daily_loss,
            risk_max_notional,
            risk_max_daily_notional,
            risk_max_open_orders,
            risk_max_leverage,
            risk_allowed_margin_types,
            risk_kill_switch,
            risk_paused,
            risk_status
        ];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                let payload = RiskLimitPayload {
                    org_id: parse_optional_string(risk_org_id.read().as_str()),
                    scope_type: risk_scope_type.read().trim().to_string(),
                    scope_id: risk_scope_id.read().trim().to_string(),
                    max_position_size: parse_optional_f64(risk_max_position_size.read().as_str()),
                    max_daily_loss: parse_optional_f64(risk_max_daily_loss.read().as_str()),
                    max_notional_per_order: parse_optional_f64(risk_max_notional.read().as_str()),
                    max_daily_notional: parse_optional_f64(risk_max_daily_notional.read().as_str()),
                    max_open_orders: parse_optional_i32(risk_max_open_orders.read().as_str()),
                    max_leverage: parse_optional_i32(risk_max_leverage.read().as_str()),
                    allowed_margin_types: parse_margin_types(
                        risk_allowed_margin_types.read().as_str(),
                    ),
                    kill_switch: Some(*risk_kill_switch.read()),
                    is_paused: Some(*risk_paused.read()),
                };
                risk_status.set(Some(t(language, "vault.toast.risk_saving").to_string()));
                spawn_local(async move {
                    match upsert_risk_limits(payload).await {
                        Ok(_) => risk_status.set(Some(t(language, "vault.toast.risk_saved").to_string())),
                        Err(err) => risk_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let load_risk_limits_action = {
        to_owned![
            risk_scope_type,
            risk_scope_id,
            risk_org_id,
            risk_max_position_size,
            risk_max_daily_loss,
            risk_max_notional,
            risk_max_daily_notional,
            risk_max_open_orders,
            risk_max_leverage,
            risk_allowed_margin_types,
            risk_kill_switch,
            risk_paused,
            risk_status
        ];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                let scope_type = risk_scope_type.read().trim().to_string();
                let scope_id = risk_scope_id.read().trim().to_string();
                let org_id = risk_org_id.read().trim().to_string();
                if scope_id.is_empty() {
                    risk_status.set(Some(t(language, "errors.vault.scope_id_required").to_string()));
                    return;
                }
                risk_status.set(Some(t(language, "vault.toast.risk_loading").to_string()));
                spawn_local(async move {
                    match fetch_risk_limits(&scope_type, &scope_id, &org_id).await {
                        Ok(limits) => {
                            risk_max_position_size
                                .set(format_optional_f64(limits.max_position_size));
                            risk_max_daily_loss.set(format_optional_f64(limits.max_daily_loss));
                            risk_max_notional
                                .set(format_optional_f64(limits.max_notional_per_order));
                            risk_max_daily_notional
                                .set(format_optional_f64(limits.max_daily_notional));
                            risk_max_open_orders.set(format_optional_i32(limits.max_open_orders));
                            risk_max_leverage.set(format_optional_i32(limits.max_leverage));
                            risk_allowed_margin_types
                                .set(format_margin_types(limits.allowed_margin_types));
                            risk_kill_switch.set(limits.kill_switch.unwrap_or(false));
                            risk_paused.set(limits.is_paused.unwrap_or(false));
                            risk_status.set(Some(t(language, "vault.toast.risk_loaded").to_string()));
                        }
                        Err(err) => risk_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let mut refresh_audit_action = {
        to_owned![managed_selected_user_id, audit_events, audit_status];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    audit_status.set(Some(t(language, "errors.vault.select_user_first").to_string()));
                    return;
                }
                audit_status.set(Some(t(language, "vault.toast.audit_loading").to_string()));
                spawn_local(async move {
                    match fetch_managed_user_audit_events(&user_id).await {
                        Ok(events) => {
                            audit_events.set(events);
                            audit_status.set(Some(t(language, "vault.toast.audit_loaded").to_string()));
                        }
                        Err(err) => audit_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let load_lifecycle_action = {
        to_owned![lifecycle_order_id, lifecycle_events, lifecycle_status];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                let order_id = lifecycle_order_id.read().trim().to_string();
                if order_id.is_empty() {
                    lifecycle_status.set(Some(t(language, "errors.vault.order_id_required").to_string()));
                    return;
                }
                lifecycle_status.set(Some(t(language, "vault.toast.lifecycle_loading").to_string()));
                spawn_local(async move {
                    match fetch_order_lifecycle(&order_id).await {
                        Ok(events) => {
                            lifecycle_events.set(events);
                            lifecycle_status.set(Some(t(language, "vault.toast.lifecycle_loaded").to_string()));
                        }
                        Err(err) => lifecycle_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let fetch_report_action = {
        to_owned![report_bot_id, report_json, report_status];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                let bot_id = report_bot_id.read().trim().to_string();
                if bot_id.is_empty() {
                    report_status.set(Some(t(language, "errors.vault.bot_id_required").to_string()));
                    return;
                }
                report_status.set(Some(t(language, "vault.toast.report_loading").to_string()));
                spawn_local(async move {
                    match fetch_report_json(&bot_id).await {
                        Ok(json) => {
                            report_json.set(Some(json));
                            report_status.set(Some(t(language, "vault.toast.report_loaded").to_string()));
                        }
                        Err(err) => report_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let download_report_action = {
        to_owned![report_bot_id, report_status];
        move |_: ()| {
            #[cfg(target_arch = "wasm32")]
            {
                let bot_id = report_bot_id.read().trim().to_string();
                if bot_id.is_empty() {
                    report_status.set(Some(t(language, "errors.vault.bot_id_required").to_string()));
                    return;
                }
                report_status.set(Some(t(language, "vault.toast.csv_preparing").to_string()));
                spawn_local(async move {
                    match download_report_csv(&bot_id).await {
                        Ok(_) => report_status.set(Some(t(language, "vault.toast.csv_started").to_string())),
                        Err(err) => report_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let create_blog_post_action = {
        to_owned![
            blog_posts,
            blog_error,
            selected_blog_slug,
            new_post_slug,
            new_post_title,
            new_post_excerpt,
            new_post_content,
            new_post_image,
            new_post_tags,
            new_post_published
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let slug = new_post_slug.read().trim().to_string();
                let title = new_post_title.read().trim().to_string();
                let excerpt = new_post_excerpt.read().trim().to_string();
                let content = new_post_content.read().trim().to_string();
                let image_url = normalize_optional_input(&new_post_image.read());
                let tags = parse_tags(&new_post_tags.read());
                let published = *new_post_published.read();
                if slug.is_empty() || title.is_empty() || excerpt.is_empty() {
                    blog_error.set(Some(t(language, "errors.vault.blog_slug_title_excerpt_required").to_string()));
                    return;
                }
                blog_error.set(None);
                spawn_local(async move {
                    let payload = BlogPostCreatePayload {
                        slug,
                        title,
                        excerpt,
                        content,
                        image_url,
                        tags,
                        published,
                    };
                    match create_blog_post(payload).await {
                        Ok(post) => {
                            selected_blog_slug.set(post.slug.clone());
                            let mut list = blog_posts.write();
                            list.insert(0, post);
                        }
                        Err(err) => blog_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let update_blog_post_action = {
        to_owned![blog_posts, blog_error, selected_blog_slug];
        move |slug: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let current = {
                    let list = blog_posts.read();
                    list.iter().find(|p| p.slug == slug).cloned()
                };
                let Some(current) = current else {
                    return;
                };
                spawn_local(async move {
                    let payload = BlogPostUpdatePayload {
                        title: Some(current.title),
                        excerpt: Some(current.excerpt),
                        content: Some(current.content),
                        image_url: current.image_url,
                        tags: Some(current.tags),
                        published: Some(current.published),
                    };
                    match update_blog_post(slug.clone(), payload).await {
                        Ok(updated) => {
                            selected_blog_slug.set(updated.slug.clone());
                            let mut list = blog_posts.write();
                            if let Some(existing) = list.iter_mut().find(|p| p.slug == slug) {
                                *existing = updated;
                            }
                        }
                        Err(err) => blog_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let delete_blog_post_action = {
        to_owned![blog_posts, blog_error, selected_blog_slug];
        move |slug: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let confirmed = web_sys::window()
                    .and_then(|window| {
                        window
                            .confirm_with_message(&format!("{} {slug}?", t(language, "vault.confirm.delete_blog")))
                            .ok()
                    })
                    .unwrap_or(false);
                if !confirmed {
                    return;
                }
                spawn_local(async move {
                    match delete_blog_post(slug.clone()).await {
                        Ok(()) => {
                            let mut list = blog_posts.write();
                            list.retain(|p| p.slug != slug);
                            let next_slug = list.first().map(|post| post.slug.clone()).unwrap_or_default();
                            selected_blog_slug.set(next_slug);
                        }
                        Err(err) => blog_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_business_metrics_action = {
        to_owned![
            business_metrics,
            business_metrics_error,
            business_metrics_loading,
            business_metrics_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                business_metrics_status.set(Some(t(language, "vault.toast.metrics_refreshing").to_string()));
                business_metrics_loading.set(true);
                spawn_local(async move {
                    match fetch_business_metrics().await {
                        Ok(list) => {
                            business_metrics.set(list);
                            business_metrics_status
                                .set(Some(t(language, "vault.toast.metrics_refreshed").to_string()));
                        }
                        Err(err) => business_metrics_error.set(Some(err)),
                    }
                    business_metrics_loading.set(false);
                });
            }
        }
    };

    let load_analytics_action = {
        to_owned![analytics, affiliate_analytics, analytics_error, analytics_loading];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                analytics_error.set(None);
                analytics_loading.set(true);
                spawn_local(async move {
                    match fetch_analytics().await {
                        Ok(data) => analytics.set(Some(data)),
                        Err(err) => analytics_error.set(Some(err)),
                    }
                    // Affiliate program analytics is a best-effort companion fetch;
                    // a failure here must not block the core analytics view.
                    if let Ok(aff) = fetch_affiliate_analytics().await {
                        affiliate_analytics.set(Some(aff));
                    }
                    analytics_loading.set(false);
                });
            }
        }
    };

    let load_qr_action = {
        to_owned![qr_codes, qr_error, qr_loading];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![qr_codes, qr_error, qr_loading];
                qr_error.set(None);
                qr_loading.set(true);
                spawn_local(async move {
                    match fetch_qr_codes().await {
                        Ok(list) => qr_codes.set(list),
                        Err(err) => qr_error.set(Some(err)),
                    }
                    qr_loading.set(false);
                });
            }
        }
    };

    let create_qr_action = {
        to_owned![qr_codes, qr_error, qr_status, qr_new_name, qr_new_target, qr_new_code];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![
                    qr_codes,
                    qr_error,
                    qr_status,
                    qr_new_name,
                    qr_new_target,
                    qr_new_code
                ];
                let name = qr_new_name.read().trim().to_string();
                let target = qr_new_target.read().trim().to_string();
                let code_raw = qr_new_code.read().trim().to_string();
                let code = if code_raw.is_empty() { None } else { Some(code_raw) };
                if name.is_empty() || target.is_empty() {
                    qr_error.set(Some(t(language, "vault.toast.qr_name_target_required").to_string()));
                    return;
                }
                qr_error.set(None);
                qr_status.set(None);
                spawn_local(async move {
                    match create_qr_code(name, target, code).await {
                        Ok(created) => {
                            qr_status.set(Some(format!("{} \"{}\".", t(language, "vault.toast.qr_created"), created.code)));
                            qr_new_name.set(String::new());
                            qr_new_target.set(String::new());
                            qr_new_code.set(String::new());
                            match fetch_qr_codes().await {
                                Ok(list) => qr_codes.set(list),
                                Err(err) => qr_error.set(Some(err)),
                            }
                        }
                        Err(err) => qr_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let load_ml_action = {
        to_owned![ml_overview, ml_error, ml_loading];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![ml_overview, ml_error, ml_loading];
                ml_error.set(None);
                ml_loading.set(true);
                spawn_local(async move {
                    match fetch_marketing_links().await {
                        Ok(overview) => ml_overview.set(overview),
                        Err(err) => ml_error.set(Some(err)),
                    }
                    ml_loading.set(false);
                });
            }
        }
    };

    let create_ml_action = {
        to_owned![
            ml_overview,
            ml_error,
            ml_status,
            ml_new_name,
            ml_new_target,
            ml_new_origin,
            ml_new_medium,
            ml_new_campaign,
            ml_new_code
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![
                    ml_overview,
                    ml_error,
                    ml_status,
                    ml_new_name,
                    ml_new_target,
                    ml_new_origin,
                    ml_new_medium,
                    ml_new_campaign,
                    ml_new_code
                ];
                let name = ml_new_name.read().trim().to_string();
                let target = ml_new_target.read().trim().to_string();
                let origin = ml_new_origin.read().trim().to_string();
                let medium_raw = ml_new_medium.read().trim().to_string();
                let campaign_raw = ml_new_campaign.read().trim().to_string();
                let code_raw = ml_new_code.read().trim().to_string();
                let code = if code_raw.is_empty() { None } else { Some(code_raw) };
                let medium = if medium_raw.is_empty() { None } else { Some(medium_raw) };
                let campaign = if campaign_raw.is_empty() { None } else { Some(campaign_raw) };
                if name.is_empty() || target.is_empty() || origin.is_empty() {
                    ml_error.set(Some("Name, target and origin/channel are required.".to_string()));
                    return;
                }
                ml_error.set(None);
                ml_status.set(None);
                spawn_local(async move {
                    match create_marketing_link(name, target, origin, medium, campaign, code).await {
                        Ok(created) => {
                            ml_status.set(Some(format!("Created link \"{}\".", created.code)));
                            ml_new_name.set(String::new());
                            ml_new_target.set(String::new());
                            ml_new_origin.set(String::new());
                            ml_new_medium.set(String::new());
                            ml_new_campaign.set(String::new());
                            ml_new_code.set(String::new());
                            match fetch_marketing_links().await {
                                Ok(overview) => ml_overview.set(overview),
                                Err(err) => ml_error.set(Some(err)),
                            }
                        }
                        Err(err) => ml_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let mut set_blog_post_field = {
        to_owned![blog_posts];
        move |slug: String, field: &str, value: String| {
            let mut list = blog_posts.write();
            if let Some(post) = list.iter_mut().find(|p| p.slug == slug) {
                match field {
                    "title" => post.title = value,
                    "excerpt" => post.excerpt = value,
                    "content" => post.content = value,
                    "image_url" => post.image_url = normalize_optional_input(&value),
                    "tags" => post.tags = parse_tags(&value),
                    _ => {}
                }
            }
        }
    };

    let mut set_blog_post_published = {
        to_owned![blog_posts];
        move |slug: String, value: bool| {
            let mut list = blog_posts.write();
            if let Some(post) = list.iter_mut().find(|p| p.slug == slug) {
                post.published = value;
            }
        }
    };

    let mut set_coupon_discount = {
        to_owned![coupons];
        move |code: String, value: i32| {
            let mut list = coupons.write();
            if let Some(coupon) = list.iter_mut().find(|c| c.code == code) {
                coupon.discount_percent = value;
            }
        }
    };

    let mut set_coupon_active = {
        to_owned![coupons];
        move |code: String, value: bool| {
            let mut list = coupons.write();
            if let Some(coupon) = list.iter_mut().find(|c| c.code == code) {
                coupon.active = value;
            }
        }
    };

    let mut set_coupon_valid_until = {
        to_owned![coupons];
        move |code: String, raw: String| {
            let mut list = coupons.write();
            if let Some(coupon) = list.iter_mut().find(|c| c.code == code) {
                coupon.valid_until = parse_admin_datetime_input(&raw);
            }
        }
    };

    let mut set_coupon_max_redemptions = {
        to_owned![coupons];
        move |code: String, raw: String| {
            let mut list = coupons.write();
            if let Some(coupon) = list.iter_mut().find(|c| c.code == code) {
                coupon.max_redemptions = parse_admin_optional_positive_int(&raw);
            }
        }
    };

    let mut set_coupon_allowed_tiers = {
        to_owned![coupons];
        move |code: String, raw: String| {
            let mut list = coupons.write();
            if let Some(coupon) = list.iter_mut().find(|c| c.code == code) {
                coupon.allowed_tiers = parse_admin_tier_list(&raw);
            }
        }
    };

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![coupons, coupon_error, coupon_loading];
            move || {
                spawn_local(async move {
                    coupon_loading.set(true);
                    match fetch_coupons().await {
                        Ok(list) => coupons.set(list),
                        Err(err) => coupon_error.set(Some(err)),
                    }
                    coupon_loading.set(false);
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![qr_codes, qr_error, qr_loading];
            move || {
                spawn_local(async move {
                    qr_loading.set(true);
                    match fetch_qr_codes().await {
                        Ok(list) => qr_codes.set(list),
                        Err(err) => qr_error.set(Some(err)),
                    }
                    qr_loading.set(false);
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![ml_overview, ml_error, ml_loading];
            move || {
                spawn_local(async move {
                    ml_loading.set(true);
                    match fetch_marketing_links().await {
                        Ok(overview) => ml_overview.set(overview),
                        Err(err) => ml_error.set(Some(err)),
                    }
                    ml_loading.set(false);
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                managed_users,
                managed_users_status,
                managed_selected_user_id,
                managed_username_edit,
                managed_email_edit,
                managed_tier_edit,
                managed_roles_edit,
                managed_billing_model_edit,
                managed_payment_mode_edit,
                managed_default_payment_method_edit,
                managed_allowed_payment_methods_edit,
                managed_performance_fee_bps_edit,
                managed_enterprise_config_edit,
                managed_tier_expires_at_edit,
                managed_active_edit,
                managed_email_verified_edit,
                managed_two_factor_edit,
                managed_terms_accepted_edit,
                managed_privacy_accepted_edit,
                managed_risk_acknowledged_edit,
                managed_terms_version_edit,
                managed_privacy_version_edit,
                managed_consent_language_edit,
                managed_consent_ip_edit,
                managed_consent_user_agent_edit
            ];
            move || {
                spawn_local(async move {
                    match fetch_managed_users().await {
                        Ok(list) => {
                            managed_users.set(list.clone());
                            if let Some(first) = list.first() {
                                managed_selected_user_id.set(first.user_id.clone());
                                managed_username_edit
                                    .set(first.username.clone().unwrap_or_default());
                                managed_email_edit.set(first.email.clone().unwrap_or_default());
                                managed_tier_edit.set(tier_label_from_value(first.tier));
                                managed_roles_edit.set(
                                    serde_json::to_string(&first.roles.clone().unwrap_or_default())
                                        .unwrap_or_else(|_| "[]".to_string()),
                                );
                                managed_billing_model_edit.set(
                                    first
                                        .billing_model
                                        .clone()
                                        .unwrap_or_else(|| "none".to_string()),
                                );
                                managed_payment_mode_edit.set(
                                    first
                                        .payment_mode
                                        .clone()
                                        .unwrap_or_else(|| "none".to_string()),
                                );
                                managed_default_payment_method_edit.set(
                                    first
                                        .default_payment_method
                                        .clone()
                                        .unwrap_or_else(|| "none".to_string()),
                                );
                                managed_allowed_payment_methods_edit.set(
                                    first
                                        .allowed_payment_methods
                                        .clone()
                                        .unwrap_or_else(|| json!([]))
                                        .to_string(),
                                );
                                managed_performance_fee_bps_edit
                                    .set(first.performance_fee_bps.unwrap_or(0).to_string());
                                managed_enterprise_config_edit.set(
                                    first
                                        .enterprise_config
                                        .clone()
                                        .unwrap_or(serde_json::Value::Null)
                                        .to_string(),
                                );
                                managed_tier_expires_at_edit
                                    .set(first.tier_expires_at.clone().unwrap_or_default());
                                managed_active_edit.set(first.is_active.unwrap_or(true));
                                managed_email_verified_edit
                                    .set(first.email_verified.unwrap_or(false));
                                managed_two_factor_edit
                                    .set(first.two_factor_enabled.unwrap_or(false));
                                managed_terms_accepted_edit
                                    .set(first.terms_accepted.unwrap_or(false));
                                managed_privacy_accepted_edit
                                    .set(first.privacy_accepted.unwrap_or(false));
                                managed_risk_acknowledged_edit
                                    .set(first.risk_acknowledged.unwrap_or(false));
                                managed_terms_version_edit
                                    .set(first.terms_version.clone().unwrap_or_default());
                                managed_privacy_version_edit
                                    .set(first.privacy_version.clone().unwrap_or_default());
                                managed_consent_language_edit
                                    .set(first.consent_language.clone().unwrap_or_default());
                                managed_consent_ip_edit
                                    .set(first.consent_ip.clone().unwrap_or_default());
                                managed_consent_user_agent_edit
                                    .set(first.consent_user_agent.clone().unwrap_or_default());
                            }
                        }
                        Err(err) => managed_users_status.set(Some(err)),
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                managed_selected_user_id,
                managed_user_bots,
                managed_user_bots_status
            ];
            move || {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_user_bots.set(Vec::new());
                    return;
                }
                spawn_local(async move {
                    managed_user_bots_status.set(Some(t(language, "vault.toast.bots_loading").to_string()));
                    match fetch_managed_user_bots(&user_id).await {
                        Ok(bots) => {
                            managed_user_bots.set(bots);
                            managed_user_bots_status.set(Some(t(language, "vault.toast.bots_loaded").to_string()));
                        }
                        Err(err) => managed_user_bots_status.set(Some(err)),
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![managed_selected_user_id, audit_events, audit_status];
            move || {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    audit_events.set(Vec::new());
                    audit_status.set(None);
                    return;
                }
                spawn_local(async move {
                    audit_status.set(Some(t(language, "vault.toast.audit_loading").to_string()));
                    match fetch_managed_user_audit_events(&user_id).await {
                        Ok(events) => {
                            audit_events.set(events);
                            audit_status.set(Some(t(language, "vault.toast.audit_loaded").to_string()));
                        }
                        Err(err) => audit_status.set(Some(err)),
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![hot_leads, hot_leads_status];
            move || {
                spawn_local(async move {
                    match fetch_hot_leads().await {
                        Ok(response) => hot_leads.set(response),
                        Err(err) => hot_leads_status.set(Some(err)),
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![admin_login_approvals, admin_login_approvals_status];
            move || {
                spawn_local(async move {
                    match fetch_admin_login_approvals().await {
                        Ok(list) => {
                            let count = list.len();
                            admin_login_approvals.set(list);
                            admin_login_approvals_status.set(Some(if count == 0 {
                                "No pending admin login approvals.".to_string()
                            } else {
                                format!("{count} pending admin login approval(s).")
                            }));
                        }
                        Err(err) => admin_login_approvals_status.set(Some(err)),
                    }
                });
            }
        });
    }

    let refresh_reseller_performance = {
        to_owned![
            reseller_performance,
            reseller_performance_error,
            reseller_performance_loading,
            reseller_sort_by,
            reseller_sort_order
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let sort_by = reseller_sort_by.read().clone();
                let sort_order = reseller_sort_order.read().clone();
                spawn_local(async move {
                    reseller_performance_loading.set(true);
                    reseller_performance_error.set(None);
                    match fetch_reseller_performance(&sort_by, &sort_order, 100).await {
                        Ok(rows) => reseller_performance.set(rows),
                        Err(err) => reseller_performance_error.set(Some(err)),
                    }
                    reseller_performance_loading.set(false);
                });
            }
        }
    };

    let refresh_reseller_sales = {
        to_owned![reseller_sales, reseller_sales_error, reseller_sales_loading];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                spawn_local(async move {
                    reseller_sales_loading.set(true);
                    reseller_sales_error.set(None);
                    match fetch_reseller_sales(200).await {
                        Ok(rows) => reseller_sales.set(rows),
                        Err(err) => reseller_sales_error.set(Some(err)),
                    }
                    reseller_sales_loading.set(false);
                });
            }
        }
    };

    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // let save_reseller_pricing = {
        // to_owned![
            // reseller_basic_price,
            // reseller_pro_price,
            // reseller_advanced_price,
            // reseller_vip_price,
            // reseller_fund_price,
            // reseller_enterprise_price,
            // reseller_discount_tiers,
            // reseller_pricing,
            // reseller_pricing_error,
            // reseller_pricing_status
        // ];
        // move |_| {
            // #[cfg(target_arch = "wasm32")]
            // {
                // reseller_pricing_error.set(None);
                // reseller_pricing_status.set(None);
                // let tiers = match parse_discount_tiers_input(&reseller_discount_tiers.read()) {
                    // Ok(tiers) => tiers,
                    // Err(err) => {
                        // reseller_pricing_error.set(Some(err));
                        // return;
                    // }
                // };
                // let tier_pricing = match parse_reseller_tier_pricing_inputs([
                    // ("basic", reseller_basic_price.read().as_str()),
                    // ("pro", reseller_pro_price.read().as_str()),
                    // ("advanced", reseller_advanced_price.read().as_str()),
                    // ("vip", reseller_vip_price.read().as_str()),
                    // ("fund", reseller_fund_price.read().as_str()),
                    // ("enterprise", reseller_enterprise_price.read().as_str()),
                // ], &tiers) {
                    // Ok(value) => value,
                    // Err(err) => {
                        // reseller_pricing_error.set(Some(err));
                        // return;
                    // }
                // };

                // spawn_local(async move {
                    // match update_reseller_pricing_config(ResellerPricingConfigUpdatePayload {
                        // tier_pricing,
                    // })
                    // .await
                    // {
                        // Ok(updated) => {
                            // reseller_pricing.set(Some(updated));
                            // reseller_pricing_status
                                // .set(Some(t(language, "vault.toast.reseller_pricing_updated").to_string()));
                        // }
                        // Err(err) => reseller_pricing_error.set(Some(err)),
                    // }
                // });
            // }
        // }
    // };

    let refresh_reseller_whitelist = {
        to_owned![reseller_whitelist, reseller_whitelist_error];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                spawn_local(async move {
                    reseller_whitelist_error.set(None);
                    match fetch_reseller_whitelist().await {
                        Ok(rows) => reseller_whitelist.set(rows),
                        Err(err) => reseller_whitelist_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let save_reseller_whitelist = {
        to_owned![
            reseller_whitelist,
            reseller_whitelist_error,
            reseller_whitelist_status,
            reseller_performance,
            reseller_performance_error,
            reseller_whitelist_email,
            reseller_whitelist_wallet,
            reseller_whitelist_email_verified,
            reseller_whitelist_wallet_verified
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                reseller_whitelist_error.set(None);
                reseller_whitelist_status.set(None);
                let email = reseller_whitelist_email.read().trim().to_string();
                if email.is_empty() {
                    reseller_whitelist_error.set(Some(t(language, "errors.vault.reseller_whitelist_email_required").to_string()));
                    return;
                }
                let payload = WhitelistUpsertPayload {
                    email,
                    crypto_wallet: optional_string_signal(&reseller_whitelist_wallet),
                    payout_coin: None,
                    email_verified: *reseller_whitelist_email_verified.read(),
                    wallet_verified: *reseller_whitelist_wallet_verified.read(),
                };
                spawn_local(async move {
                    match upsert_reseller_whitelist(payload).await {
                        Ok(saved) => {
                            let mut rows = reseller_whitelist.read().clone();
                            rows.retain(|row| row.email != saved.email);
                            rows.insert(0, saved);
                            reseller_whitelist.set(rows);
                            match fetch_reseller_performance("score", "desc", 100).await {
                                Ok(rows) => {
                                    reseller_performance.set(rows);
                                    reseller_performance_error.set(None);
                                }
                                Err(err) => reseller_performance_error.set(Some(err)),
                            }
                            reseller_whitelist_status.set(Some(t(language, "vault.toast.reseller_wl_updated").to_string()));
                        }
                        Err(err) => reseller_whitelist_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let delete_reseller_whitelist = {
        to_owned![
            reseller_whitelist,
            reseller_whitelist_error,
            reseller_whitelist_status,
            reseller_performance,
            reseller_performance_error
        ];
        move |email: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let confirmed = web_sys::window()
                    .and_then(|window| {
                        window
                            .confirm_with_message(&format!(
                                "{} {email}?", t(language, "vault.confirm.delete_reseller_wl")
                            ))
                            .ok()
                    })
                    .unwrap_or(false);
                if !confirmed {
                    return;
                }
                spawn_local(async move {
                    reseller_whitelist_error.set(None);
                    reseller_whitelist_status.set(None);
                    match delete_reseller_whitelist_entry(&email).await {
                        Ok(_) => {
                            let updated_rows: Vec<_> = reseller_whitelist
                                .read()
                                .iter()
                                .filter(|row| row.email != email)
                                .cloned()
                                .collect();
                            reseller_whitelist.set(updated_rows);
                            match fetch_reseller_performance("score", "desc", 100).await {
                                Ok(rows) => {
                                    reseller_performance.set(rows);
                                    reseller_performance_error.set(None);
                                }
                                Err(err) => reseller_performance_error.set(Some(err)),
                            }
                            reseller_whitelist_status.set(Some(t(language, "vault.toast.reseller_wl_deleted").to_string()));
                        }
                        Err(err) => reseller_whitelist_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_affiliate_whitelist = {
        to_owned![affiliate_whitelist, affiliate_whitelist_error];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                spawn_local(async move {
                    affiliate_whitelist_error.set(None);
                    match fetch_affiliate_whitelist().await {
                        Ok(rows) => affiliate_whitelist.set(rows),
                        Err(err) => affiliate_whitelist_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_affiliate_owed_by_coin = {
        to_owned![affiliate_owed_by_coin, affiliate_owed_by_coin_error];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                spawn_local(async move {
                    affiliate_owed_by_coin_error.set(None);
                    match fetch_affiliate_owed_by_coin().await {
                        Ok(rows) => affiliate_owed_by_coin.set(rows),
                        Err(err) => affiliate_owed_by_coin_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let save_affiliate_whitelist = {
        to_owned![
            affiliate_whitelist,
            affiliate_whitelist_error,
            affiliate_whitelist_status,
            affiliate_whitelist_email,
            affiliate_whitelist_wallet,
            affiliate_whitelist_coin,
            affiliate_whitelist_email_verified,
            affiliate_whitelist_wallet_verified
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                affiliate_whitelist_error.set(None);
                affiliate_whitelist_status.set(None);
                let email = affiliate_whitelist_email.read().trim().to_string();
                if email.is_empty() {
                    affiliate_whitelist_error.set(Some(t(language, "errors.vault.affiliate_whitelist_email_required").to_string()));
                    return;
                }
                let payload = WhitelistUpsertPayload {
                    email,
                    crypto_wallet: optional_string_signal(&affiliate_whitelist_wallet),
                    payout_coin: optional_string_signal(&affiliate_whitelist_coin),
                    email_verified: *affiliate_whitelist_email_verified.read(),
                    wallet_verified: *affiliate_whitelist_wallet_verified.read(),
                };
                spawn_local(async move {
                    match upsert_affiliate_whitelist(payload).await {
                        Ok(saved) => {
                            let mut rows = affiliate_whitelist.read().clone();
                            rows.retain(|row| row.email != saved.email);
                            rows.insert(0, saved);
                            affiliate_whitelist.set(rows);
                            affiliate_whitelist_status.set(Some(t(language, "vault.toast.affiliate_wl_updated").to_string()));
                        }
                        Err(err) => affiliate_whitelist_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let delete_affiliate_whitelist = {
        to_owned![affiliate_whitelist, affiliate_whitelist_error, affiliate_whitelist_status];
        move |email: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let confirmed = web_sys::window()
                    .and_then(|window| {
                        window
                            .confirm_with_message(&format!(
                                "{} {email}?", t(language, "vault.confirm.delete_affiliate_wl")
                            ))
                            .ok()
                    })
                    .unwrap_or(false);
                if !confirmed {
                    return;
                }
                spawn_local(async move {
                    affiliate_whitelist_error.set(None);
                    affiliate_whitelist_status.set(None);
                    match delete_affiliate_whitelist_entry(&email).await {
                        Ok(_) => {
                            let updated_rows: Vec<_> = affiliate_whitelist
                                .read()
                                .iter()
                                .filter(|row| row.email != email)
                                .cloned()
                                .collect();
                            affiliate_whitelist.set(updated_rows);
                            affiliate_whitelist_status.set(Some(t(language, "vault.toast.affiliate_wl_deleted").to_string()));
                        }
                        Err(err) => affiliate_whitelist_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_managed_users_action = {
        to_owned![
            managed_users,
            managed_users_status,
            managed_selected_user_id,
            managed_username_edit,
            managed_email_edit,
            managed_tier_edit,
            managed_roles_edit,
            managed_billing_model_edit,
            managed_payment_mode_edit,
            managed_default_payment_method_edit,
            managed_allowed_payment_methods_edit,
            managed_performance_fee_bps_edit,
            managed_enterprise_config_edit,
            managed_active_edit,
            managed_email_verified_edit,
            managed_two_factor_edit,
            managed_terms_accepted_edit,
            managed_privacy_accepted_edit,
            managed_risk_acknowledged_edit,
            managed_terms_version_edit,
            managed_privacy_version_edit,
            managed_consent_language_edit,
            managed_consent_ip_edit,
            managed_consent_user_agent_edit
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                managed_users_status.set(Some(t(language, "vault.toast.users_loading").to_string()));
                spawn_local(async move {
                    match fetch_managed_users().await {
                        Ok(list) => {
                            managed_users.set(list.clone());
                            if let Some(first) = list.first() {
                                let user_id = first.user_id.clone();
                                managed_selected_user_id.set(user_id.clone());
                                managed_username_edit
                                    .set(first.username.clone().unwrap_or_default());
                                managed_email_edit.set(first.email.clone().unwrap_or_default());
                                managed_tier_edit.set(tier_label_from_value(first.tier));
                                managed_roles_edit.set(
                                    serde_json::to_string(&first.roles.clone().unwrap_or_default())
                                        .unwrap_or_else(|_| "[]".to_string()),
                                );
                                managed_billing_model_edit.set(
                                    first
                                        .billing_model
                                        .clone()
                                    .unwrap_or_else(|| "none".to_string()),
                                );
                                managed_payment_mode_edit.set(
                                    first
                                        .payment_mode
                                        .clone()
                                        .unwrap_or_else(|| "none".to_string()),
                                );
                                managed_default_payment_method_edit.set(
                                    first
                                        .default_payment_method
                                        .clone()
                                        .unwrap_or_else(|| "none".to_string()),
                                );
                                managed_allowed_payment_methods_edit.set(
                                    first
                                        .allowed_payment_methods
                                        .clone()
                                        .unwrap_or_else(|| json!([]))
                                        .to_string(),
                                );
                                managed_performance_fee_bps_edit
                                    .set(first.performance_fee_bps.unwrap_or(0).to_string());
                                managed_enterprise_config_edit.set(
                                    first
                                        .enterprise_config
                                        .clone()
                                        .unwrap_or(serde_json::Value::Null)
                                        .to_string(),
                                );
                                managed_tier_expires_at_edit
                                    .set(first.tier_expires_at.clone().unwrap_or_default());
                                managed_active_edit.set(first.is_active.unwrap_or(true));
                                managed_email_verified_edit
                                    .set(first.email_verified.unwrap_or(false));
                                managed_two_factor_edit
                                    .set(first.two_factor_enabled.unwrap_or(false));
                                managed_terms_accepted_edit
                                    .set(first.terms_accepted.unwrap_or(false));
                                managed_privacy_accepted_edit
                                    .set(first.privacy_accepted.unwrap_or(false));
                                managed_risk_acknowledged_edit
                                    .set(first.risk_acknowledged.unwrap_or(false));
                                managed_terms_version_edit
                                    .set(first.terms_version.clone().unwrap_or_default());
                                managed_privacy_version_edit
                                    .set(first.privacy_version.clone().unwrap_or_default());
                                managed_consent_language_edit
                                    .set(first.consent_language.clone().unwrap_or_default());
                                managed_consent_ip_edit
                                    .set(first.consent_ip.clone().unwrap_or_default());
                                managed_consent_user_agent_edit
                                    .set(first.consent_user_agent.clone().unwrap_or_default());
                            } else {
                                managed_selected_user_id.set(String::new());
                                managed_username_edit.set(String::new());
                                managed_email_edit.set(String::new());
                                managed_tier_edit.set("free".to_string());
                                managed_roles_edit.set("[\"10001\"]".to_string());
                                managed_billing_model_edit.set("none".to_string());
                                managed_payment_mode_edit.set("none".to_string());
                                managed_default_payment_method_edit.set("none".to_string());
                                managed_allowed_payment_methods_edit.set("[]".to_string());
                                managed_performance_fee_bps_edit.set("0".to_string());
                                managed_enterprise_config_edit.set("null".to_string());
                                managed_tier_expires_at_edit.set(String::new());
                                managed_active_edit.set(true);
                                managed_email_verified_edit.set(false);
                                managed_two_factor_edit.set(false);
                                managed_terms_accepted_edit.set(false);
                                managed_privacy_accepted_edit.set(false);
                                managed_risk_acknowledged_edit.set(false);
                                managed_terms_version_edit.set(String::new());
                                managed_privacy_version_edit.set(String::new());
                                managed_consent_language_edit.set(String::new());
                                managed_consent_ip_edit.set(String::new());
                                managed_consent_user_agent_edit.set(String::new());
                            }
                            managed_users_status.set(Some(t(language, "vault.toast.users_loaded").to_string()));
                        }
                        Err(err) => managed_users_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let load_managed_user_bots_action = {
        to_owned![
            managed_selected_user_id,
            managed_user_bots,
            managed_user_bots_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_user_bots_status.set(Some(t(language, "errors.vault.select_user_first").to_string()));
                    return;
                }
                managed_user_bots_status.set(Some(t(language, "vault.toast.bots_loading").to_string()));
                spawn_local(async move {
                    match fetch_managed_user_bots(&user_id).await {
                        Ok(bots) => {
                            managed_user_bots.set(bots);
                            managed_user_bots_status.set(Some(t(language, "vault.toast.bots_loaded").to_string()));
                        }
                        Err(err) => managed_user_bots_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let load_managed_user_bot_detail_action = {
        to_owned![
            managed_selected_user_id,
            managed_selected_bot,
            managed_selected_bot_status,
            managed_bot_name_edit,
            managed_bot_quantity_edit,
            managed_bot_timeframe_edit,
            managed_bot_margin_type_edit,
            managed_bot_leverage_edit,
            managed_bot_watchlist_edit,
            managed_bot_is_active_edit,
            managed_bot_simulation_mode_edit,
            managed_bot_only_best_signal_edit
        ];
        move |bot_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_selected_bot_status.set(Some(t(language, "errors.vault.select_user_first").to_string()));
                    return;
                }
                managed_selected_bot_status.set(Some(t(language, "vault.toast.bot_details_loading").to_string()));
                spawn_local(async move {
                    match fetch_managed_user_bot_detail(&user_id, &bot_id).await {
                        Ok(bot) => {
                            managed_bot_name_edit.set(bot.name.clone());
                            managed_bot_quantity_edit
                                .set(json_value_to_plain_string(&bot.quantity));
                            managed_bot_timeframe_edit
                                .set(bot.timeframe.clone().unwrap_or_default());
                            managed_bot_margin_type_edit
                                .set(bot.margin_type.clone().unwrap_or_default());
                            managed_bot_leverage_edit
                                .set(bot.leverage.map(|value| value.to_string()).unwrap_or_default());
                            managed_bot_watchlist_edit.set(
                                bot.watchlist.clone().unwrap_or_default().join(", "),
                            );
                            managed_bot_is_active_edit.set(bot.is_active);
                            managed_bot_simulation_mode_edit.set(bot.simulation_mode);
                            managed_bot_only_best_signal_edit
                                .set(bot.only_best_signal.unwrap_or(false));
                            managed_selected_bot.set(Some(bot));
                            managed_selected_bot_status
                                .set(Some(t(language, "vault.toast.bot_details_loaded").to_string()));
                        }
                        Err(err) => managed_selected_bot_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let prime_managed_user_bot_editor_action = {
        to_owned![
            managed_selected_bot,
            managed_selected_bot_status,
            managed_bot_name_edit,
            managed_bot_quantity_edit,
            managed_bot_timeframe_edit,
            managed_bot_margin_type_edit,
            managed_bot_leverage_edit,
            managed_bot_watchlist_edit,
            managed_bot_is_active_edit,
            managed_bot_simulation_mode_edit,
            managed_bot_only_best_signal_edit
        ];
        move |bot: VaultManagedBot| {
            managed_bot_name_edit.set(bot.name.clone());
            managed_bot_quantity_edit.set(String::new());
            managed_bot_timeframe_edit.set(String::new());
            managed_bot_margin_type_edit.set(String::new());
            managed_bot_leverage_edit.set(String::new());
            managed_bot_watchlist_edit.set(String::new());
            managed_bot_is_active_edit.set(bot.is_active);
            managed_bot_simulation_mode_edit.set(true);
            managed_bot_only_best_signal_edit.set(false);
            managed_selected_bot.set(Some(VaultManagedBotDetail {
                id: bot.id.clone(),
                user_id: bot.user_id.clone(),
                name: bot.name.clone(),
                broker: bot.broker.clone(),
                symbol: bot.symbol.clone(),
                is_active: bot.is_active,
                simulation_mode: true,
                quantity: serde_json::Value::Null,
                watchlist: None,
                only_best_signal: Some(false),
                leverage: None,
                margin_type: None,
                timeframe: None,
            }));
            managed_selected_bot_status.set(Some(t(language, "vault.toast.bot_details_loading").to_string()));
        }
    };

    let select_user_for_workspace: Rc<dyn Fn(VaultManagedUser, Option<&'static str>)> = {
        to_owned![
            managed_selected_user_id,
            managed_username_edit,
            managed_email_edit,
            managed_tier_edit,
            managed_roles_edit,
            managed_billing_model_edit,
            managed_payment_mode_edit,
            managed_default_payment_method_edit,
            managed_allowed_payment_methods_edit,
            managed_performance_fee_bps_edit,
            managed_enterprise_config_edit,
            managed_active_edit,
            managed_email_verified_edit,
            managed_two_factor_edit,
            managed_terms_accepted_edit,
            managed_privacy_accepted_edit,
            managed_risk_acknowledged_edit,
            managed_terms_version_edit,
            managed_privacy_version_edit,
            managed_consent_language_edit,
            managed_consent_ip_edit,
            managed_consent_user_agent_edit,
            managed_user_dirty,
            user_workspace_tab
        ];
        Rc::new(move |user: VaultManagedUser, next_tab: Option<&'static str>| {
            let mut managed_selected_user_id = managed_selected_user_id.clone();
            let mut managed_username_edit = managed_username_edit.clone();
            let mut managed_email_edit = managed_email_edit.clone();
            let mut managed_tier_edit = managed_tier_edit.clone();
            let mut managed_roles_edit = managed_roles_edit.clone();
            let mut managed_billing_model_edit = managed_billing_model_edit.clone();
            let mut managed_payment_mode_edit = managed_payment_mode_edit.clone();
            let mut managed_default_payment_method_edit = managed_default_payment_method_edit.clone();
            let mut managed_allowed_payment_methods_edit = managed_allowed_payment_methods_edit.clone();
            let mut managed_performance_fee_bps_edit = managed_performance_fee_bps_edit.clone();
            let mut managed_enterprise_config_edit = managed_enterprise_config_edit.clone();
            let mut managed_tier_expires_at_edit = managed_tier_expires_at_edit.clone();
            let mut managed_active_edit = managed_active_edit.clone();
            let mut managed_email_verified_edit = managed_email_verified_edit.clone();
            let mut managed_two_factor_edit = managed_two_factor_edit.clone();
            let mut managed_terms_accepted_edit = managed_terms_accepted_edit.clone();
            let mut managed_privacy_accepted_edit = managed_privacy_accepted_edit.clone();
            let mut managed_risk_acknowledged_edit = managed_risk_acknowledged_edit.clone();
            let mut managed_terms_version_edit = managed_terms_version_edit.clone();
            let mut managed_privacy_version_edit = managed_privacy_version_edit.clone();
            let mut managed_consent_language_edit = managed_consent_language_edit.clone();
            let mut managed_consent_ip_edit = managed_consent_ip_edit.clone();
            let mut managed_consent_user_agent_edit = managed_consent_user_agent_edit.clone();
            let mut managed_user_dirty = managed_user_dirty.clone();
            let mut user_workspace_tab = user_workspace_tab.clone();

            managed_selected_user_id.set(user.user_id.clone());
            managed_username_edit.set(user.username.clone().unwrap_or_default());
            managed_email_edit.set(user.email.clone().unwrap_or_default());
            managed_tier_edit.set(tier_label_from_value(user.tier));
            managed_roles_edit.set(
                serde_json::to_string(&user.roles.clone().unwrap_or_default())
                    .unwrap_or_else(|_| "[]".to_string()),
            );
            managed_billing_model_edit.set(
                user.billing_model
                    .clone()
                    .unwrap_or_else(|| "none".to_string()),
            );
            managed_payment_mode_edit.set(
                user.payment_mode
                    .clone()
                    .unwrap_or_else(|| "none".to_string()),
            );
            managed_default_payment_method_edit.set(
                user.default_payment_method
                    .clone()
                    .unwrap_or_else(|| "none".to_string()),
            );
            managed_allowed_payment_methods_edit.set(
                user.allowed_payment_methods
                    .clone()
                    .unwrap_or_else(|| json!([]))
                    .to_string(),
            );
            managed_performance_fee_bps_edit
                .set(user.performance_fee_bps.unwrap_or(0).to_string());
            managed_enterprise_config_edit.set(
                user.enterprise_config
                    .clone()
                    .unwrap_or(serde_json::Value::Null)
                    .to_string(),
            );
            managed_tier_expires_at_edit.set(user.tier_expires_at.clone().unwrap_or_default());
            managed_active_edit.set(user.is_active.unwrap_or(true));
            managed_email_verified_edit.set(user.email_verified.unwrap_or(false));
            managed_two_factor_edit.set(user.two_factor_enabled.unwrap_or(false));
            managed_terms_accepted_edit.set(user.terms_accepted.unwrap_or(false));
            managed_privacy_accepted_edit.set(user.privacy_accepted.unwrap_or(false));
            managed_risk_acknowledged_edit.set(user.risk_acknowledged.unwrap_or(false));
            managed_terms_version_edit.set(user.terms_version.clone().unwrap_or_default());
            managed_privacy_version_edit.set(user.privacy_version.clone().unwrap_or_default());
            managed_consent_language_edit.set(user.consent_language.clone().unwrap_or_default());
            managed_consent_ip_edit.set(user.consent_ip.clone().unwrap_or_default());
            managed_consent_user_agent_edit.set(user.consent_user_agent.clone().unwrap_or_default());
            managed_user_dirty.set(false);
            if let Some(tab) = next_tab {
                user_workspace_tab.set(tab.to_string());
            }
        })
    };

    let open_managed_bot_editor: Rc<dyn Fn(VaultManagedBot)> = {
        to_owned![prime_managed_user_bot_editor_action, load_managed_user_bot_detail_action];
        Rc::new(move |bot: VaultManagedBot| {
            let mut prime_managed_user_bot_editor_action =
                prime_managed_user_bot_editor_action.clone();
            let mut load_managed_user_bot_detail_action =
                load_managed_user_bot_detail_action.clone();
            let bot_id = bot.id.clone();
            prime_managed_user_bot_editor_action(bot);
            load_managed_user_bot_detail_action(bot_id);
        })
    };

    let save_managed_user_bot_action = {
        to_owned![
            managed_selected_user_id,
            managed_selected_bot,
            managed_selected_bot_status,
            managed_bot_name_edit,
            managed_bot_quantity_edit,
            managed_bot_timeframe_edit,
            managed_bot_margin_type_edit,
            managed_bot_leverage_edit,
            managed_bot_watchlist_edit,
            managed_bot_is_active_edit,
            managed_bot_simulation_mode_edit,
            managed_bot_only_best_signal_edit,
            managed_user_bots
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                let Some(current_bot) = managed_selected_bot.read().clone() else {
                    managed_selected_bot_status.set(Some(t(language, "errors.vault.select_bot_first").to_string()));
                    return;
                };
                let quantity = match managed_bot_quantity_edit.read().trim().parse::<f64>() {
                    Ok(value) if value > 0.0 => value,
                    _ => {
                        managed_selected_bot_status
                            .set(Some(t(language, "errors.vault.bot_quantity_positive").to_string()));
                        return;
                    }
                };
                let leverage = if managed_bot_leverage_edit.read().trim().is_empty() {
                    None
                } else {
                    match managed_bot_leverage_edit.read().trim().parse::<i32>() {
                        Ok(value) => Some(value),
                        Err(_) => {
                            managed_selected_bot_status
                                .set(Some(t(language, "errors.vault.leverage_valid_integer").to_string()));
                            return;
                        }
                    }
                };
                let payload = VaultUpdateBotPayload {
                    name: Some(managed_bot_name_edit.read().trim().to_string()),
                    is_active: Some(*managed_bot_is_active_edit.read()),
                    quantity: Some(quantity),
                    simulation_mode: Some(*managed_bot_simulation_mode_edit.read()),
                    watchlist: Some(
                        managed_bot_watchlist_edit
                            .read()
                            .split(',')
                            .map(|item| item.trim().to_string())
                            .filter(|item| !item.is_empty())
                            .collect(),
                    ),
                    only_best_signal: Some(*managed_bot_only_best_signal_edit.read()),
                    leverage,
                    margin_type: Some(managed_bot_margin_type_edit.read().trim().to_string()),
                    timeframe: Some(managed_bot_timeframe_edit.read().trim().to_string()),
                };
                managed_selected_bot_status.set(Some(t(language, "vault.toast.bot_saving").to_string()));
                spawn_local(async move {
                    match update_managed_user_bot(&user_id, &current_bot.id, payload).await {
                        Ok(_) => {
                            if let Ok(detail) =
                                fetch_managed_user_bot_detail(&user_id, &current_bot.id).await
                            {
                                managed_selected_bot.set(Some(detail));
                            }
                            if let Ok(bots) = fetch_managed_user_bots(&user_id).await {
                                managed_user_bots.set(bots);
                            }
                            managed_selected_bot_status
                                .set(Some(t(language, "vault.toast.bot_updated").to_string()));
                        }
                        Err(err) => managed_selected_bot_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let save_managed_user_action = {
        to_owned![
            managed_selected_user_id,
            managed_users,
            managed_username_edit,
            managed_email_edit,
            managed_tier_edit,
            managed_roles_edit,
            managed_billing_model_edit,
            managed_payment_mode_edit,
            managed_default_payment_method_edit,
            managed_allowed_payment_methods_edit,
            managed_performance_fee_bps_edit,
            managed_enterprise_config_edit,
            managed_active_edit,
            managed_email_verified_edit,
            managed_two_factor_edit,
            managed_terms_accepted_edit,
            managed_privacy_accepted_edit,
            managed_risk_acknowledged_edit,
            managed_terms_version_edit,
            managed_privacy_version_edit,
            managed_consent_language_edit,
            managed_consent_ip_edit,
            managed_consent_user_agent_edit,
            managed_user_dirty,
            managed_users_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_users_status.set(Some(t(language, "errors.vault.select_user_first").to_string()));
                    return;
                }
                let allowed_payment_methods = match serde_json::from_str::<serde_json::Value>(
                    managed_allowed_payment_methods_edit.read().trim(),
                ) {
                    Ok(value) => value,
                    Err(_) => {
                        managed_users_status.set(Some(
                            t(language, "errors.vault.allowed_payment_methods_json").to_string(),
                        ));
                        return;
                    }
                };
                let performance_fee_bps = match managed_performance_fee_bps_edit
                    .read()
                    .trim()
                    .parse::<i32>()
                {
                    Ok(value) if (0..=10_000).contains(&value) => value,
                    _ => {
                        managed_users_status.set(Some(
                            t(language, "errors.vault.performance_fee_bps_range").to_string(),
                        ));
                        return;
                    }
                };
                let enterprise_config = match serde_json::from_str::<serde_json::Value>(
                    managed_enterprise_config_edit.read().trim(),
                ) {
                    Ok(serde_json::Value::Null) => None,
                    Ok(value) => Some(value),
                    Err(_) => {
                        managed_users_status.set(Some(
                            t(language, "errors.vault.enterprise_config_json").to_string(),
                        ));
                        return;
                    }
                };
                let roles = match serde_json::from_str::<Vec<String>>(managed_roles_edit.read().trim())
                {
                    Ok(value) => value,
                    Err(_) => {
                        managed_users_status.set(Some(
                            t(language, "errors.vault.roles_json_array").to_string(),
                        ));
                        return;
                    }
                };
                let payload = VaultUpdateUserPayload {
                    username: Some(managed_username_edit.read().trim().to_string()),
                    email: Some(managed_email_edit.read().trim().to_string()),
                    tier: Some(managed_tier_edit.read().trim().to_string()),
                    roles: Some(roles),
                    billing_model: Some(managed_billing_model_edit.read().trim().to_string()),
                    payment_mode: Some(managed_payment_mode_edit.read().trim().to_string()),
                    default_payment_method: Some(
                        managed_default_payment_method_edit
                            .read()
                            .trim()
                            .to_string(),
                    ),
                    allowed_payment_methods: Some(allowed_payment_methods),
                    performance_fee_bps: Some(performance_fee_bps),
                    enterprise_config,
                    tier_expires_at: Some(managed_tier_expires_at_edit.read().trim().to_string()),
                    is_active: Some(*managed_active_edit.read()),
                    email_verified: Some(*managed_email_verified_edit.read()),
                    two_factor_enabled: Some(*managed_two_factor_edit.read()),
                    terms_accepted: Some(*managed_terms_accepted_edit.read()),
                    privacy_accepted: Some(*managed_privacy_accepted_edit.read()),
                    risk_acknowledged: Some(*managed_risk_acknowledged_edit.read()),
                };
                managed_users_status.set(Some(t(language, "vault.toast.user_saving").to_string()));
                spawn_local(async move {
                    let save_result = update_managed_user(&user_id, payload).await;
                    // Always refetch the list, success or failure. The
                    // populate effect re-fills the editor from the
                    // canonical server state so the admin sees what's
                    // actually persisted (and notices immediately if the
                    // backend silently rejected fields or partially
                    // applied a write).
                    if let Ok(list) = fetch_managed_users().await {
                        managed_users.set(list);
                    }
                    match save_result {
                        Ok(_) => {
                            managed_user_dirty.set(false);
                            managed_users_status.set(Some(t(language, "vault.toast.user_updated_ok").to_string()));
                        }
                        Err(err) => managed_users_status.set(Some(format!("✗ {err}"))),
                    }
                });
            }
        }
    };

    let delete_managed_user_action = {
        to_owned![
            managed_selected_user_id,
            managed_users,
            managed_user_bots,
            managed_users_status,
            managed_user_bots_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_users_status.set(Some(t(language, "errors.vault.select_user_first").to_string()));
                    return;
                }
                let confirmed = web_sys::window()
                    .and_then(|window| {
                        window
                            .confirm_with_message(
                                "Delete this user account? This action cannot be undone.",
                            )
                            .ok()
                    })
                    .unwrap_or(false);
                if !confirmed {
                    managed_users_status.set(Some(t(language, "vault.toast.user_delete_cancelled").to_string()));
                    return;
                }
                managed_users_status.set(Some(t(language, "vault.toast.user_deleting").to_string()));
                spawn_local(async move {
                    match delete_managed_user(&user_id).await {
                        Ok(_) => {
                            managed_users
                                .with_mut(|users| users.retain(|user| user.user_id != user_id));
                            managed_selected_user_id.set(String::new());
                            managed_user_bots.set(Vec::new());
                            managed_users_status.set(Some(t(language, "vault.toast.user_deleted").to_string()));
                            managed_user_bots_status
                                .set(Some(t(language, "vault.toast.user_deleted_botcleared").to_string()));
                        }
                        Err(err) => managed_users_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let reset_own_login_device_action = {
        to_owned![managed_security_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                managed_security_status
                    .set(Some(t(language, "vault.toast.clearing_device").to_string()));
                spawn_local(async move {
                    match reset_own_admin_device_records().await {
                        Ok(_) => managed_security_status.set(Some(
                            "Cleared. Your next login from a new machine/IP starts from empty baseline.".to_string(),
                        )),
                        Err(err) => managed_security_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let create_managed_user_bot_action = {
        to_owned![
            managed_selected_user_id,
            managed_new_bot_name,
            managed_new_bot_broker,
            managed_new_bot_symbol,
            managed_new_bot_quantity,
            managed_user_bots,
            managed_user_bots_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_user_bots_status.set(Some(t(language, "errors.vault.select_user_first").to_string()));
                    return;
                }
                let quantity = match managed_new_bot_quantity.read().trim().parse::<f64>() {
                    Ok(value) if value > 0.0 => value,
                    _ => {
                        managed_user_bots_status
                            .set(Some(t(language, "errors.vault.quantity_positive").to_string()));
                        return;
                    }
                };
                let payload = VaultCreateBotPayload {
                    name: managed_new_bot_name.read().trim().to_string(),
                    broker: managed_new_bot_broker.read().trim().to_string(),
                    symbol: managed_new_bot_symbol.read().trim().to_string(),
                    quantity,
                    simulation_mode: Some(true),
                };
                if payload.name.is_empty() || payload.broker.is_empty() || payload.symbol.is_empty()
                {
                    managed_user_bots_status
                        .set(Some(t(language, "errors.vault.bot_name_broker_symbol_required").to_string()));
                    return;
                }
                managed_user_bots_status.set(Some(t(language, "vault.toast.bot_creating").to_string()));
                spawn_local(async move {
                    match create_managed_user_bot(&user_id, payload).await {
                        Ok(_) => {
                            match fetch_managed_user_bots(&user_id).await {
                                Ok(bots) => managed_user_bots.set(bots),
                                Err(err) => {
                                    managed_user_bots_status.set(Some(err));
                                    return;
                                }
                            }
                            managed_user_bots_status.set(Some(t(language, "vault.toast.bot_created").to_string()));
                        }
                        Err(err) => managed_user_bots_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let delete_managed_user_bot_action = {
        to_owned![managed_selected_user_id, managed_user_bots, managed_user_bots_status];
        move |_bot_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let bot_id = _bot_id;
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_user_bots_status.set(Some(t(language, "errors.vault.select_user_first").to_string()));
                    return;
                }
                let confirmed = web_sys::window()
                    .and_then(|window| {
                        window
                            .confirm_with_message("Delete this bot from the selected user?")
                            .ok()
                    })
                    .unwrap_or(false);
                if !confirmed {
                    managed_user_bots_status.set(Some(t(language, "vault.toast.bot_delete_cancelled").to_string()));
                    return;
                }
                managed_user_bots_status.set(Some(t(language, "vault.toast.bot_deleting").to_string()));
                spawn_local(async move {
                    match delete_managed_user_bot(&user_id, &bot_id).await {
                        Ok(_) => {
                            match fetch_managed_user_bots(&user_id).await {
                                Ok(bots) => managed_user_bots.set(bots),
                                Err(err) => {
                                    managed_user_bots_status.set(Some(err));
                                    return;
                                }
                            }
                            managed_user_bots_status.set(Some(t(language, "vault.toast.bot_deleted").to_string()));
                        }
                        Err(err) => managed_user_bots_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_hot_leads_action = {
        to_owned![hot_leads, hot_leads_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                hot_leads_status.set(Some(t(language, "vault.toast.leads_loading").to_string()));
                spawn_local(async move {
                    match fetch_hot_leads().await {
                        Ok(response) => {
                            hot_leads.set(response);
                            hot_leads_status.set(Some(t(language, "vault.toast.leads_loaded").to_string()));
                        }
                        Err(err) => hot_leads_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_admin_login_approvals_action = {
        to_owned![admin_login_approvals, admin_login_approvals_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                admin_login_approvals_status
                    .set(Some(t(language, "vault.toast.approvals_loading").to_string()));
                spawn_local(async move {
                    match fetch_admin_login_approvals().await {
                        Ok(list) => {
                            let count = list.len();
                            admin_login_approvals.set(list);
                            admin_login_approvals_status.set(Some(if count == 0 {
                                "No pending admin login approvals.".to_string()
                            } else {
                                format!("{count} pending admin login approval(s).")
                            }));
                        }
                        Err(err) => admin_login_approvals_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let approve_admin_login_action = {
        to_owned![
            admin_login_approvals,
            admin_login_approvals_status,
            approving_request_id,
            confirming_request_id
        ];
        move |request_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                if request_id.trim().is_empty() {
                    return;
                }
                // Ignore re-entrant clicks while any approval is already in flight.
                if approving_request_id.read().is_some() {
                    return;
                }
                confirming_request_id.set(None);
                approving_request_id.set(Some(request_id.clone()));
                admin_login_approvals_status
                    .set(Some(format!("{} {request_id}...", t(language, "vault.toast.approving_request"))));
                spawn_local(async move {
                    match approve_admin_login_request(&request_id).await {
                        Ok(()) => match fetch_admin_login_approvals().await {
                            Ok(list) => {
                                let count = list.len();
                                admin_login_approvals.set(list);
                                admin_login_approvals_status.set(Some(if count == 0 {
                                    "✓ Approved. No more pending requests.".to_string()
                                } else {
                                    format!("✓ Approved. {count} pending request(s) remaining.")
                                }));
                            }
                            Err(err) => admin_login_approvals_status
                                .set(Some(format!("{} {err}", t(language, "errors.vault.approved_reload_failed")))),
                        },
                        Err(err) => admin_login_approvals_status.set(Some(format!("✗ {err}"))),
                    }
                    approving_request_id.set(None);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = request_id;
            }
        }
    };

    let refresh_blog_posts_action = {
        to_owned![blog_posts, blog_error, blog_loading, selected_blog_slug];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                blog_loading.set(true);
                blog_error.set(None);
                spawn_local(async move {
                    match fetch_blog_posts_vault().await {
                        Ok(list) => {
                            let next_slug = list.first().map(|post| post.slug.clone()).unwrap_or_default();
                            selected_blog_slug.set(next_slug);
                            blog_posts.set(list);
                        }
                        Err(err) => blog_error.set(Some(err)),
                    }
                    blog_loading.set(false);
                });
            }
        }
    };

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![blog_posts, blog_error, blog_loading, selected_blog_slug];
            move || {
                spawn_local(async move {
                    blog_loading.set(true);
                    match fetch_blog_posts_vault().await {
                        Ok(list) => {
                            let next_slug = list.first().map(|post| post.slug.clone()).unwrap_or_default();
                            selected_blog_slug.set(next_slug);
                            blog_posts.set(list);
                        }
                        Err(err) => blog_error.set(Some(err)),
                    }
                    blog_loading.set(false);
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                reseller_performance,
                reseller_performance_error,
                reseller_performance_loading,
                reseller_sales,
                reseller_sales_error,
                reseller_sales_loading,
                reseller_sort_by,
                reseller_sort_order,
                reseller_pricing,
                reseller_pricing_error,
                reseller_whitelist,
                reseller_whitelist_error,
                affiliate_whitelist,
                affiliate_whitelist_error,
                affiliate_owed_by_coin,
                affiliate_owed_by_coin_error,
                reseller_basic_price,
                reseller_pro_price,
                reseller_advanced_price,
                reseller_vip_price,
                reseller_enterprise_price,
                reseller_discount_tiers
            ];
            move || {
                spawn_local(async move {
                    reseller_performance_loading.set(true);
                    reseller_performance_error.set(None);
                    let sort_by = reseller_sort_by.read().clone();
                    let sort_order = reseller_sort_order.read().clone();
                    match fetch_reseller_performance(&sort_by, &sort_order, 100).await {
                        Ok(rows) => reseller_performance.set(rows),
                        Err(err) => reseller_performance_error.set(Some(err)),
                    }
                    reseller_performance_loading.set(false);

                    reseller_sales_loading.set(true);
                    reseller_sales_error.set(None);
                    match fetch_reseller_sales(200).await {
                        Ok(rows) => reseller_sales.set(rows),
                        Err(err) => reseller_sales_error.set(Some(err)),
                    }
                    reseller_sales_loading.set(false);

                    match fetch_reseller_pricing_config().await {
                        Ok(config) => {
                            reseller_basic_price.set(
                                reseller_tier_price(&config, "basic").unwrap_or(1470).to_string(),
                            );
                            reseller_pro_price.set(
                                reseller_tier_price(&config, "pro").unwrap_or(3470).to_string(),
                            );
                            reseller_advanced_price.set(
                                reseller_tier_price(&config, "advanced")
                                    .unwrap_or(6970)
                                    .to_string(),
                            );
                            reseller_vip_price.set(
                                reseller_tier_price(&config, "vip").unwrap_or(9970).to_string(),
                            );
                            reseller_fund_price.set(
                                reseller_tier_price(&config, "fund").unwrap_or(16970).to_string(),
                            );
                            reseller_enterprise_price.set(
                                reseller_tier_price(&config, "enterprise")
                                    .unwrap_or(0)
                                    .to_string(),
                            );
                            reseller_discount_tiers.set(
                                config
                                    .tier_pricing
                                    .first()
                                    .map(|entry| format_discount_tiers_input(&entry.discount_tiers))
                                    .unwrap_or_else(|| "5:5,10:10,25:15,50:20".to_string()),
                            );
                            reseller_pricing.set(Some(config));
                        }
                        Err(err) => reseller_pricing_error.set(Some(err)),
                    }

                    match fetch_reseller_whitelist().await {
                        Ok(rows) => reseller_whitelist.set(rows),
                        Err(err) => reseller_whitelist_error.set(Some(err)),
                    }

                    match fetch_affiliate_whitelist().await {
                        Ok(rows) => affiliate_whitelist.set(rows),
                        Err(err) => affiliate_whitelist_error.set(Some(err)),
                    }

                    match fetch_affiliate_owed_by_coin().await {
                        Ok(rows) => affiliate_owed_by_coin.set(rows),
                        Err(err) => affiliate_owed_by_coin_error.set(Some(err)),
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                business_metrics,
                business_metrics_error,
                business_metrics_loading
            ];
            move || {
                spawn_local(async move {
                    business_metrics_loading.set(true);
                    match fetch_business_metrics().await {
                        Ok(list) => business_metrics.set(list),
                        Err(err) => business_metrics_error.set(Some(err)),
                    }
                    business_metrics_loading.set(false);
                });
            }
        });
    }

    rsx! {
        div { class: "container vault-console", style: "padding: 7.5rem 0 3rem;",
            style { {r#"
                .vault-console {
                    position: relative;
                    padding-bottom: 4rem;
                    scroll-margin-top: 6rem;
                }

                .vault-console::before {
                    content: "";
                    position: absolute;
                    inset: 0 0 auto 0;
                    height: 22rem;
                    border-radius: 32px;
                    background:
                        radial-gradient(circle at top left, rgba(0, 178, 252, 0.126), transparent 34%),
                        radial-gradient(circle at top right, rgba(96, 165, 250, 0.18), transparent 30%);
                    pointer-events: none;
                    z-index: 0;
                }

                .vault-console > * {
                    position: relative;
                    z-index: 1;
                }

                .vault-console #overview,
                .vault-console #users,
                .vault-console #coupons,
                .vault-console #resellers,
                .vault-console #content,
                .vault-console #metrics,
                .vault-console #newsletter,
                .vault-console #qr_codes,
                .vault-console #users-admin {
                    scroll-margin-top: 8rem;
                }

                .vault-header {
                    display: flex;
                    align-items: flex-start;
                    justify-content: space-between;
                    gap: 1rem;
                    margin-bottom: 1rem;
                    padding: 1.4rem 1.5rem;
                    border: 1px solid rgba(148, 163, 184, 0.14);
                    border-radius: 24px;
                    background: linear-gradient(145deg, rgba(10, 18, 34, 0.94), rgba(14, 24, 44, 0.9));
                    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.22);
                    overflow: hidden;
                }

                .vault-header::after {
                    content: "";
                    position: absolute;
                    width: 13rem;
                    height: 13rem;
                    right: -5rem;
                    top: -8rem;
                    border-radius: 50%;
                    background: rgba(0, 178, 252, 0.084);
                    filter: blur(2px);
                    pointer-events: none;
                }

                .vault-header > * {
                    position: relative;
                    z-index: 1;
                }

                .vault-eyebrow {
                    color: #67e8f9;
                    font-size: 0.68rem;
                    font-weight: 800;
                    letter-spacing: 0.14em;
                    text-transform: uppercase;
                    margin-bottom: 0.38rem;
                }

                .vault-header-badges,
                .vault-jumpbar {
                    display: flex;
                    flex-wrap: wrap;
                    gap: 0.6rem;
                }

                .vault-jumpbar {
                    position: sticky;
                    top: 6rem;
                    z-index: 5;
                    margin-bottom: 1.25rem;
                    padding: 0.85rem 1rem;
                    border: 1px solid rgba(148, 163, 184, 0.14);
                    border-radius: 18px;
                    background: rgba(7, 12, 24, 0.82);
                    backdrop-filter: blur(14px);
                    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.18);
                    align-items: center;
                }

                .vault-jumpbar button {
                    color: var(--text-light);
                    font-size: 0.84rem;
                    font-weight: 600;
                    letter-spacing: 0.01em;
                    padding: 0.48rem 0.8rem;
                    border: 1px solid rgba(148, 163, 184, 0.16);
                    border-radius: 999px;
                    background: rgba(255, 255, 255, 0.03);
                    cursor: pointer;
                    transition: background 160ms ease, border-color 160ms ease, color 160ms ease, transform 160ms ease;
                    display: inline-flex;
                    align-items: center;
                    gap: 0.48rem;
                }

                .vault-tab-icon {
                    width: 1.45rem;
                    height: 1.45rem;
                    display: inline-grid;
                    place-items: center;
                    border-radius: 0.5rem;
                    color: #99f6e4;
                    background: rgba(0, 178, 252, 0.07);
                    font-size: 0.72rem;
                    font-weight: 800;
                }

                .vault-jumpbar button:hover {
                    border-color: rgba(0, 178, 252, 0.252);
                    background: rgba(0, 178, 252, 0.056);
                    transform: translateY(-1px);
                }

                .vault-jumpbar button:focus-visible {
                    outline: 2px solid #7fd3ff;
                    outline-offset: 2px;
                }

                .vault-jumpbar .is-active {
                    color: #06131b;
                    border-color: #7fd3ff;
                    background: linear-gradient(135deg, #7fd3ff, #67e8f9);
                    box-shadow: 0 8px 18px rgba(0, 178, 252, 0.14);
                }

                .vault-jumpbar .is-active .vault-tab-icon {
                    color: #06222b;
                    background: rgba(6, 34, 43, 0.14);
                }

                .vault-workspace-summary {
                    display: flex;
                    align-items: center;
                    gap: 0.85rem;
                    margin: -0.45rem 0 1.35rem;
                    padding: 0.9rem 1.1rem;
                    border: 1px solid rgba(103, 232, 249, 0.13);
                    border-radius: 16px;
                    background: linear-gradient(90deg, rgba(0, 178, 252, 0.063), rgba(59, 130, 246, 0.05));
                }

                .vault-workspace-symbol {
                    flex: 0 0 auto;
                    display: grid;
                    place-items: center;
                    width: 2.35rem;
                    height: 2.35rem;
                    border-radius: 0.75rem;
                    color: #a5f3fc;
                    background: rgba(0, 178, 252, 0.084);
                    font-weight: 800;
                }

                .vault-workspace-summary h2 {
                    color: var(--text-light);
                    font-size: 0.98rem;
                    margin: 0;
                }

                .vault-workspace-summary p {
                    color: var(--text-muted);
                    font-size: 0.85rem;
                    margin: 0.18rem 0 0;
                }

                .vault-subscription-dashboard {
                    border-color: rgba(96, 165, 250, 0.25) !important;
                    background:
                        radial-gradient(circle at 92% 5%, rgba(96, 165, 250, 0.12), transparent 20rem),
                        linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97)) !important;
                }

                .vault-analytics-highlight {
                    display: flex;
                    align-items: center;
                    gap: 0.7rem;
                    padding: 0.72rem 0.85rem;
                    margin-bottom: 1rem;
                    border-radius: 12px;
                    border: 1px solid rgba(96, 165, 250, 0.18);
                    background: rgba(59, 130, 246, 0.08);
                    color: #dbeafe;
                    font-size: 0.86rem;
                }

                .vault-analytics-highlight strong { color: #93c5fd; }

                .vault-tab-panel {
                    animation: vault-tab-enter 220ms ease-out;
                }

                .vault-task-grid {
                    display: grid;
                    grid-template-columns: minmax(0, 1.45fr) minmax(250px, 0.72fr);
                    gap: 1rem;
                }

                .vault-task-card {
                    display: grid;
                    grid-template-columns: auto minmax(0, 1fr) auto;
                    align-items: center;
                    gap: 0.85rem;
                    padding: 1rem;
                    border: 1px solid rgba(148, 163, 184, 0.14);
                    border-radius: 16px;
                    background: rgba(3, 9, 20, 0.44);
                    margin-top: 0.65rem;
                }

                .vault-task-card.is-urgent {
                    border-color: rgba(251, 191, 36, 0.4);
                    background: linear-gradient(90deg, rgba(120, 74, 8, 0.16), rgba(3, 9, 20, 0.42));
                }

                .vault-task-priority {
                    display: grid;
                    place-items: center;
                    min-width: 2.2rem;
                    height: 2.2rem;
                    border-radius: 0.7rem;
                    color: #cffafe;
                    background: rgba(6, 182, 212, 0.12);
                    font-size: 0.72rem;
                    font-weight: 800;
                    letter-spacing: 0.06em;
                }

                .vault-task-card.is-urgent .vault-task-priority {
                    color: #fef3c7;
                    background: rgba(251, 191, 36, 0.16);
                }

                .vault-task-card h3 { color: var(--text-light); font-size: 0.94rem; margin: 0; }
                .vault-task-card p { color: var(--text-muted); font-size: 0.82rem; margin: 0.22rem 0 0; line-height: 1.45; }
                .vault-task-count { color: #a5f3fc; font-size: 1.15rem; font-weight: 800; text-align: right; }
                .vault-task-count span { display: block; color: var(--text-muted); font-size: 0.65rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; }
                .vault-task-side { padding: 1.1rem; border-radius: 18px; border: 1px solid rgba(103, 232, 249, 0.14); background: linear-gradient(180deg, rgba(8, 22, 35, 0.9), rgba(8, 14, 28, 0.92)); }
                .vault-task-side h3 { color: var(--text-light); font-size: 0.96rem; margin: 0 0 0.8rem; }
                .vault-task-side-row { display: flex; justify-content: space-between; gap: 0.75rem; padding: 0.66rem 0; border-bottom: 1px solid rgba(148, 163, 184, 0.1); color: var(--text-muted); font-size: 0.84rem; }
                .vault-task-side-row:last-of-type { border-bottom: 0; }
                .vault-task-side-row strong { color: var(--text-light); }

                @keyframes vault-tab-enter {
                    from { opacity: 0; transform: translateY(6px); }
                    to { opacity: 1; transform: translateY(0); }
                }

                .vault-stat-card,
                .vault-section-card {
                    border: 1px solid rgba(148, 163, 184, 0.14) !important;
                    background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97)) !important;
                    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.16);
                }

                .vault-stat-card {
                    height: 100%;
                    padding: 1.15rem !important;
                    border-radius: 20px;
                    position: relative;
                    overflow: hidden;
                }

                .vault-stat-card::before {
                    content: "";
                    position: absolute;
                    inset: 0 auto 0 0;
                    width: 3px;
                    background: #7fd3ff;
                }

                .vault-stat-card:nth-child(2)::before { background: #60a5fa; }
                .vault-stat-card:nth-child(3)::before { background: #c4b5fd; }
                }

                .vault-section-card {
                    padding: 1.15rem !important;
                    border-radius: 22px;
                    margin-bottom: 1rem;
                }

                .vault-section-card > h4 {
                    font-size: 1.05rem;
                    letter-spacing: 0.01em;
                }

                @keyframes vault-pulse {
                    0%, 100% { box-shadow: 0 0 0 0 rgba(251, 191, 36, 0.45); }
                    50% { box-shadow: 0 0 0 6px rgba(251, 191, 36, 0); }
                }

                .vault-console .form-control,
                .vault-console select,
                .vault-console textarea {
                    min-height: 44px;
                    color: var(--text-light);
                    background: rgba(6, 11, 22, 0.94);
                    border: 1px solid rgba(148, 163, 184, 0.18);
                    border-radius: 12px;
                    box-shadow: none;
                }

                .vault-console textarea.form-control {
                    min-height: auto;
                }

                .vault-console .form-control:focus,
                .vault-console select:focus,
                .vault-console textarea:focus {
                    border-color: rgba(0, 178, 252, 0.315);
                    box-shadow: 0 0 0 0.2rem rgba(0, 178, 252, 0.084);
                    background: rgba(7, 14, 27, 0.98);
                }

                .vault-console .btn {
                    border-radius: 999px;
                    font-weight: 600;
                    letter-spacing: 0.01em;
                }

                .vault-console .alert {
                    border-radius: 14px;
                    border: 1px solid rgba(148, 163, 184, 0.16);
                    background: rgba(255, 255, 255, 0.04);
                    color: var(--text-light);
                }

                .vault-console .badge {
                    padding: 0.45rem 0.7rem;
                    border-radius: 999px;
                    font-weight: 700;
                }

                .vault-console .table {
                    margin-bottom: 0;
                    --bs-table-bg: transparent;
                    --bs-table-striped-bg: rgba(255, 255, 255, 0.025);
                    --bs-table-color: var(--text-light);
                    --bs-table-border-color: rgba(148, 163, 184, 0.12);
                }

                .vault-console th {
                    color: #dbe7ff;
                    font-size: 0.76rem;
                    text-transform: uppercase;
                    letter-spacing: 0.08em;
                    border-top: none;
                }

                .vault-console td {
                    vertical-align: middle;
                }

                .vault-row-selected > td {
                    background: rgba(0, 178, 252, 0.07) !important;
                }

                .vault-console input[type=\"checkbox\"] {
                    accent-color: #00b2fc;
                    width: 1rem;
                    height: 1rem;
                }

                @media (max-width: 991px) {
                    .vault-header {
                        flex-direction: column;
                    }

                    .vault-jumpbar {
                        top: 5.1rem;
                    }
                    .vault-task-grid { grid-template-columns: 1fr; }
                }

                @media (max-width: 640px) {
                    .vault-console { padding-top: 6.25rem !important; }
                    .vault-header { padding: 1.15rem; border-radius: 20px; }
                    .vault-jumpbar {
                        flex-wrap: nowrap;
                        overflow-x: auto;
                        padding: 0.7rem;
                        border-radius: 15px;
                        scrollbar-width: thin;
                    }
                    .vault-jumpbar button { flex: 0 0 auto; }
                    .vault-workspace-summary { align-items: flex-start; margin-bottom: 1rem; }
                }
            "#} }
            div { class: "vault-header",
                div {
                    div { class: "vault-eyebrow", "Secure operator workspace" }
                    h1 { style: "color: var(--text-light); font-weight: 700; margin: 0;", { t(language, "console.title") } }
                    p { style: "color: var(--text-muted); margin: 0.25rem 0 0;", { t(language, "vault.header.subtitle") } }
                }
                div { class: "vault-header-badges",
                    span { class: "badge badge-warning", { t(language, "vault.header.badge_soc2") } }
                    span { class: "badge badge-success", { t(language, "vault.header.badge_sso") } }
                    button { id: "vault-logout", class: "btn btn-outline-custom", onclick: logout, { t(language, "nav.logout") } }
                }
            }

            div { class: "vault-jumpbar", role: "tablist", aria_label: "Admin workspaces",
                button { r#type: "button", role: "tab", aria_selected: if *active_console_tab.read() == "overview" { "true" } else { "false" }, class: if *active_console_tab.read() == "overview" { "is-active" } else { "" }, onclick: move |_| active_console_tab.set("overview".to_string()), span { class: "vault-tab-icon", "01" } { t(language, "vault.nav.overview") } }
                button { r#type: "button", role: "tab", aria_selected: if *active_console_tab.read() == "tasks" { "true" } else { "false" }, class: if *active_console_tab.read() == "tasks" { "is-active" } else { "" }, onclick: move |_| active_console_tab.set("tasks".to_string()), span { class: "vault-tab-icon", "!" } "Task desk" }
                button { r#type: "button", role: "tab", aria_selected: if *active_console_tab.read() == "users" { "true" } else { "false" }, class: if *active_console_tab.read() == "users" { "is-active" } else { "" }, onclick: move |_| active_console_tab.set("users".to_string()), span { class: "vault-tab-icon", "02" } "Users & bots" }
                button { r#type: "button", role: "tab", aria_selected: if *active_console_tab.read() == "revenue" { "true" } else { "false" }, class: if *active_console_tab.read() == "revenue" { "is-active" } else { "" }, onclick: move |_| active_console_tab.set("revenue".to_string()), span { class: "vault-tab-icon", "03" } "Revenue" }
                button { r#type: "button", role: "tab", aria_selected: if *active_console_tab.read() == "subscriptions" { "true" } else { "false" }, class: if *active_console_tab.read() == "subscriptions" { "is-active" } else { "" }, onclick: move |_| active_console_tab.set("subscriptions".to_string()), span { class: "vault-tab-icon", "04" } "Subscriptions" }
                button { r#type: "button", role: "tab", aria_selected: if *active_console_tab.read() == "operations" { "true" } else { "false" }, class: if *active_console_tab.read() == "operations" { "is-active" } else { "" }, onclick: move |_| active_console_tab.set("operations".to_string()), span { class: "vault-tab-icon", "05" } "Operations" }
                button { r#type: "button", role: "tab", aria_selected: if *active_console_tab.read() == "growth" { "true" } else { "false" }, class: if *active_console_tab.read() == "growth" { "is-active" } else { "" }, onclick: move |_| active_console_tab.set("growth".to_string()), span { class: "vault-tab-icon", "06" } "Growth" }
                button { r#type: "button", role: "tab", aria_selected: if *active_console_tab.read() == "communications" { "true" } else { "false" }, class: if *active_console_tab.read() == "communications" { "is-active" } else { "" }, onclick: move |_| active_console_tab.set("communications".to_string()), span { class: "vault-tab-icon", "07" } { t(language, "vault.nav.notifications") } }
            }

            {match active_console_tab.read().as_str() {
                "tasks" => rsx! { div { class: "vault-workspace-summary", div { class: "vault-workspace-symbol", "!" } div { h2 { "Operator task desk" } p { "A single, prioritized inbox for the live signals that deserve an operator decision." } } } },
                "users" => rsx! { div { class: "vault-workspace-summary", div { class: "vault-workspace-symbol", "02" } div { h2 { "Users & bots" } p { "Manage customer accounts, permissions, security settings, and bot activity in one focused workspace." } } } },
                "revenue" => rsx! { div { class: "vault-workspace-summary", div { class: "vault-workspace-symbol", "03" } div { h2 { "Revenue controls" } p { "Manage promotions, reseller operations, affiliate payouts, and commercial settings." } } } },
                "subscriptions" => rsx! { div { class: "vault-workspace-summary", div { class: "vault-workspace-symbol", "04" } div { h2 { "Subscription analytics" } p { "Track subscription movement, recurring revenue, churn, cohorts, and monthly progression over time." } } } },
                "operations" => rsx! { div { class: "vault-workspace-summary", div { class: "vault-workspace-symbol", "05" } div { h2 { "Operations" } p { "Publish content and review business performance and platform health." } } } },
                "growth" => rsx! { div { class: "vault-workspace-summary", div { class: "vault-workspace-symbol", "06" } div { h2 { "Growth studio" } p { "Create campaign links, QR codes, newsletters, and measure engagement." } } } },
                "communications" => rsx! { div { class: "vault-workspace-summary", div { class: "vault-workspace-symbol", "07" } div { h2 { "Communications & audit" } p { "Send customer updates, manage announcements, and retain an auditable compliance trail." } } } },
                _ => rsx! { div { class: "vault-workspace-summary", div { class: "vault-workspace-symbol", "01" } div { h2 { "Platform overview" } p { "A concise view of account health, current workload, and time-sensitive access approvals." } } } },
            }}

            div { class: "vault-tab-panel", role: "tabpanel", hidden: *active_console_tab.read() != "communications",
                AdminBroadcastPanel { lang: language }
                AnnouncementsPanel { lang: language }
                ComplianceAuditPanel { lang: language }
            }

            div { class: "vault-tab-panel", role: "tabpanel", hidden: *active_console_tab.read() != "tasks",
                div { class: "vault-task-grid",
                    div { class: "vault-section-card", style: "margin-bottom: 0;",
                        div { style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap;",
                            div { h3 { style: "color: var(--text-light); margin: 0;", "Priority queue" } p { style: "color: var(--text-muted); margin: 0.25rem 0 0; font-size: 0.86rem;", "Work is ordered by risk and time sensitivity. Each item opens its existing control surface." } }
                            button { class: "btn btn-outline-custom btn-sm", onclick: refresh_admin_login_approvals_action, "Refresh queue" }
                        }
                        div { class: if pending_login_count > 0 { "vault-task-card is-urgent" } else { "vault-task-card" },
                            div { class: "vault-task-priority", if pending_login_count > 0 { "NOW" } else { "CLEAR" } }
                            div { h3 { "Admin access approvals" } p { if pending_login_count > 0 { "A privileged sign-in is awaiting review. Approve only after independent verification." } else { "No privileged sign-in requests require action." } } }
                            button { class: "vault-task-count btn btn-link", onclick: move |_| active_console_tab.set("overview".to_string()), "{pending_login_count}" span { "pending" } }
                        }
                        div { class: "vault-task-card",
                            div { class: "vault-task-priority", "LEADS" }
                            div { h3 { "High-intent prospects" } p { "Review recently identified users and email prospects, then move the strongest conversations forward." } }
                            button { class: "vault-task-count btn btn-link", onclick: move |_| active_console_tab.set("users".to_string()), "{hot_lead_count}" span { "to review" } }
                        }
                        div { class: "vault-task-card",
                            div { class: "vault-task-priority", "CARE" }
                            div { h3 { "Account health follow-up" } p { "Inspect disabled or dormant accounts before they become a support or retention issue." } }
                            button { class: "vault-task-count btn btn-link", onclick: move |_| active_console_tab.set("users".to_string()), "{inactive_user_count}" span { "inactive" } }
                        }
                        div { class: if admin_without_mfa_count > 0 { "vault-task-card is-urgent" } else { "vault-task-card" },
                            div { class: "vault-task-priority", "MFA" }
                            div { h3 { "Privileged account protection" } p { if admin_without_mfa_count > 0 { "Administrators without two-factor authentication should be secured before routine account work." } else { "Every administrator in the loaded account set has two-factor authentication enabled." } } }
                            button { class: "vault-task-count btn btn-link", onclick: move |_| { user_filter_mode.set("admin_mfa".to_string()); active_console_tab.set("users".to_string()); }, "{admin_without_mfa_count}" span { "at risk" } }
                        }
                        div { class: "vault-task-card",
                            div { class: "vault-task-priority", "LEGAL" }
                            div { h3 { "Consent & risk acknowledgements" } p { "Active accounts missing a terms, privacy, or trading-risk acknowledgement need a documented follow-up." } }
                            button { class: "vault-task-count btn btn-link", onclick: move |_| { user_filter_mode.set("compliance".to_string()); active_console_tab.set("users".to_string()); }, "{compliance_gap_count}" span { "gaps" } }
                        }
                        div { class: "vault-task-card",
                            div { class: "vault-task-priority", "MATCH" }
                            div { h3 { "Possible duplicate identities" } p { "Accounts sharing a normalized email are grouped for review; no automatic enforcement is applied." } }
                            button { class: "vault-task-count btn btn-link", onclick: move |_| { user_filter_mode.set("duplicates".to_string()); active_console_tab.set("users".to_string()); }, "{duplicate_email_groups}" span { "groups" } }
                        }
                        div { class: "vault-task-card",
                            div { class: "vault-task-priority", "PULSE" }
                            div { h3 { "Platform operations" } p { "Review releases, content, audit trail, and current commercial performance in the operations workspace." } }
                            button { class: "btn btn-outline-custom btn-sm", onclick: move |_| active_console_tab.set("operations".to_string()), "Open operations" }
                        }
                    }
                    aside { class: "vault-task-side",
                        h3 { "Today at a glance" }
                        div { class: "vault-task-side-row", span { "Managed users" } strong { "{total_users}" } }
                        div { class: "vault-task-side-row", span { "Active accounts" } strong { "{active_users}" } }
                        div { class: "vault-task-side-row", span { "Verified email" } strong { "{verified_users}" } }
                        div { class: "vault-task-side-row", span { "Email follow-ups" } strong { "{unverified_user_count}" } }
                        div { class: "vault-task-side-row", span { "Duplicate email groups" } strong { "{duplicate_email_groups}" } }
                        div { class: "vault-task-side-row", span { "Bots in focus" } strong { "{total_bots}" } }
                        p { style: "color: var(--text-muted); font-size: 0.8rem; line-height: 1.5; margin: 1rem 0 0;", "Counts are drawn from the same secured feeds used by the detailed admin workspaces." }
                    }
                }
            }

            div { class: "vault-tab-panel", role: "tabpanel", hidden: *active_console_tab.read() != "overview",
            div { class: "row", id: "overview",
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card vault-stat-card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "console.stat.users") } }
                        h3 { style: "color: var(--accent-brand); margin: 0.25rem 0 0;", "{total_users}" }
                        small { style: "color: var(--text-muted);", { t(language, "vault.stat.users_caption") } }
                    }
                }
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card vault-stat-card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "vault.stat.active_users") } }
                        h3 { style: "color: var(--accent-brand); margin: 0.25rem 0 0;", "{active_users}" }
                        small { style: "color: var(--text-muted);", { t(language, "vault.stat.active_users_caption") } }
                    }
                }
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card vault-stat-card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "vault.stat.selected_user_bots") } }
                        h3 { style: "color: var(--accent-brand); margin: 0.25rem 0 0;", "{total_bots}" }
                        small { style: "color: var(--text-muted);", {format!("{} {}", verified_users, t(language, "vault.stat.verified_emails_suffix"))} }
                    }
                }
            }

            // Admin login approvals: pinned at the top of the vault page right
            // after the stats overview. Security-critical and time-sensitive
            // (requests expire), so it lives above the fold. Glows amber when
            // anything is pending; stays compact when empty.
            {
                let pending_count = admin_login_approvals.read().len();
                let has_pending = pending_count > 0;
                rsx! {
            div {
                class: "card vault-section-card",
                id: "vault-admin-login-approvals",
                style: if !has_pending {
                    "background: linear-gradient(160deg, rgba(6,20,24,0.98), rgba(20,20,34,0.96)); padding: 1.1rem; border: 1px solid rgba(0, 178, 252, 0.112); margin-top: 1rem;"
                } else {
                    "background: linear-gradient(160deg, rgba(30,22,8,0.98), rgba(34,24,10,0.96)); padding: 1.1rem; border: 1px solid rgba(251,191,36,0.5); margin-top: 1rem; box-shadow: 0 0 0 2px rgba(251,191,36,0.16), 0 18px 38px rgba(0,0,0,0.22);"
                },
                div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.5rem; gap: 0.75rem; flex-wrap: wrap;",
                    div { style: "display: flex; align-items: center; gap: 0.55rem; flex-wrap: wrap;",
                        span {
                            style: if has_pending {
                                "display: inline-flex; align-items: center; justify-content: center; width: 1.9rem; height: 1.9rem; border-radius: 10px; background: rgba(251,191,36,0.16); border: 1px solid rgba(251,191,36,0.5); font-size: 1rem;"
                            } else {
                                "display: inline-flex; align-items: center; justify-content: center; width: 1.9rem; height: 1.9rem; border-radius: 10px; background: rgba(0, 178, 252, 0.084); border: 1px solid rgba(0, 178, 252, 0.21); font-size: 1rem;"
                            },
                            if has_pending { "🛡️" } else { "🔒" }
                        }
                        h4 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.login_approvals.title") } }
                        if has_pending {
                            span { style: "display: inline-flex; align-items: center; padding: 0.18rem 0.55rem; border-radius: 999px; background: rgba(251,191,36,0.2); border: 1px solid rgba(251,191,36,0.5); color: #fde68a; font-size: 0.72rem; font-weight: 800; letter-spacing: 0.04em; text-transform: uppercase;",
                                {format!("{} {}", pending_count, t(language, "vault.login_approvals.pending_suffix"))}
                            }
                        }
                    }
                    button { class: "btn btn-outline-custom btn-sm", onclick: refresh_admin_login_approvals_action, { t(language, "vault.login_approvals.refresh") } }
                }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem; font-size: 0.86rem;", { t(language, "vault.login_approvals.description") } }
                if has_pending {
                    div { style: "display: flex; gap: 0.5rem; align-items: flex-start; padding: 0.55rem 0.7rem; border-radius: 10px; background: rgba(251,191,36,0.08); border: 1px solid rgba(251,191,36,0.28); color: #fde68a; font-size: 0.82rem; margin-bottom: 0.75rem; line-height: 1.45;",
                        span { style: "flex-shrink: 0;", "⚠️" }
                        span { { t(language, "vault.login_approvals.warning") } }
                    }
                }
                if let Some(status) = admin_login_approvals_status.read().clone() {
                    div { style: if status.starts_with('✓') {
                        "padding: 0.5rem 0.7rem; border-radius: 10px; background: rgba(34,197,94,0.12); border: 1px solid rgba(34,197,94,0.32); color: #bbf7d0; font-size: 0.84rem; margin-bottom: 0.75rem;"
                    } else if status.starts_with('✗') {
                        "padding: 0.5rem 0.7rem; border-radius: 10px; background: rgba(239,68,68,0.12); border: 1px solid rgba(239,68,68,0.36); color: #fecaca; font-size: 0.84rem; margin-bottom: 0.75rem;"
                    } else {
                        "padding: 0.5rem 0.7rem; border-radius: 10px; background: rgba(148,163,184,0.10); border: 1px solid rgba(148,163,184,0.22); color: var(--text-muted); font-size: 0.84rem; margin-bottom: 0.75rem;"
                    }, "{status}" }
                }
                if !has_pending {
                    div { style: "display: flex; gap: 0.5rem; align-items: center; color: var(--text-muted); margin: 0; font-size: 0.86rem;",
                        span { "✓" }
                        span { { t(language, "vault.login_approvals.all_clear") } }
                    }
                } else {
                    div { style: "display: grid; gap: 0.6rem;",
                        for request in admin_login_approvals.read().iter().cloned() {
                            {
                                let mut on_approve = approve_admin_login_action.clone();
                                let mut confirming = confirming_request_id;
                                let request_id = request.request_id.clone();
                                let rid_for_confirm = request_id.clone();
                                let rid_for_review = request_id.clone();
                                let is_confirming =
                                    confirming_request_id.read().as_deref() == Some(request_id.as_str());
                                let is_approving =
                                    approving_request_id.read().as_deref() == Some(request_id.as_str());
                                let busy_elsewhere =
                                    approving_request_id.read().is_some() && !is_approving;
                                let initial = request
                                    .target_username
                                    .chars()
                                    .next()
                                    .map(|c| c.to_uppercase().to_string())
                                    .unwrap_or_else(|| "?".to_string());
                                let ip = request.ip.clone().unwrap_or_else(|| "unknown".to_string());
                                let device = request
                                    .machine_fingerprint
                                    .clone()
                                    .unwrap_or_else(|| "unknown".to_string());
                                let card_style = if is_confirming {
                                    "display: grid; gap: 0.55rem; border: 1px solid rgba(251,191,36,0.6); border-radius: 12px; padding: 0.85rem; background: rgba(40,28,8,0.45);"
                                } else {
                                    "display: grid; gap: 0.55rem; border: 1px solid rgba(251,191,36,0.32); border-radius: 12px; padding: 0.85rem; background: rgba(0,0,0,0.22);"
                                };
                                rsx! {
                                    div { style: "{card_style}",
                                        div { style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                            div { style: "display: flex; gap: 0.6rem; align-items: center; min-width: 0;",
                                                span { style: "flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; width: 2.2rem; height: 2.2rem; border-radius: 10px; background: linear-gradient(135deg, rgba(251,191,36,0.3), rgba(180,120,20,0.25)); border: 1px solid rgba(251,191,36,0.4); color: #fde68a; font-weight: 800; font-size: 0.95rem;",
                                                    "{initial}"
                                                }
                                                div { style: "min-width: 0;",
                                                    div { style: "color: var(--text-light); font-size: 0.95rem; font-weight: 700; overflow: hidden; text-overflow: ellipsis;", "{request.target_username}" }
                                                    div { style: "color: var(--text-muted); font-size: 0.82rem; overflow: hidden; text-overflow: ellipsis;", "{request.target_email}" }
                                                }
                                            }
                                            div { style: "text-align: right; font-size: 0.76rem;",
                                                div { style: "color: var(--text-muted);", {format!("{} {}", t(language, "vault.login_approvals.requested"), request.created_at)} }
                                                div { style: "color: #fbbf24; font-weight: 700;", {format!("{} {}", t(language, "vault.login_approvals.expires"), request.expires_at)} }
                                            }
                                        }
                                        div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap;",
                                            span { style: "display: inline-flex; align-items: center; gap: 0.3rem; padding: 0.22rem 0.55rem; border-radius: 8px; background: rgba(148,163,184,0.1); border: 1px solid rgba(148,163,184,0.2); font-size: 0.76rem; color: var(--text-light); font-family: ui-monospace, SFMono-Regular, Menlo, monospace;",
                                                span { style: "color: var(--text-muted); font-family: inherit;", { t(language, "vault.login_approvals.ip") } }
                                                "{ip}"
                                            }
                                            span { style: "display: inline-flex; align-items: center; gap: 0.3rem; padding: 0.22rem 0.55rem; border-radius: 8px; background: rgba(148,163,184,0.1); border: 1px solid rgba(148,163,184,0.2); font-size: 0.76rem; color: var(--text-light); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                                                span { style: "color: var(--text-muted); font-family: inherit;", { t(language, "vault.login_approvals.device") } }
                                                "{device}"
                                            }
                                        }
                                        div { style: "display: flex; gap: 0.5rem; justify-content: flex-end; align-items: center; flex-wrap: wrap;",
                                            if is_approving {
                                                button {
                                                    r#type: "button",
                                                    class: "btn btn-primary-custom btn-sm",
                                                    disabled: true,
                                                    style: "padding: 0.4rem 0.95rem; font-weight: 700; opacity: 0.7;",
                                                    { t(language, "vault.login_approvals.approving") }
                                                }
                                            } else if is_confirming {
                                                span { style: "color: #fde68a; font-size: 0.8rem; margin-right: auto;", { t(language, "vault.login_approvals.grant_prompt") } }
                                                button {
                                                    r#type: "button",
                                                    class: "btn btn-outline-custom btn-sm",
                                                    style: "padding: 0.4rem 0.85rem;",
                                                    onclick: move |_| confirming.set(None),
                                                    { t(language, "vault.login_approvals.cancel") }
                                                }
                                                button {
                                                    r#type: "button",
                                                    class: "btn btn-primary-custom btn-sm",
                                                    style: "padding: 0.4rem 0.95rem; font-weight: 700;",
                                                    onclick: move |_| on_approve(rid_for_confirm.clone()),
                                                    { t(language, "vault.login_approvals.confirm_grant") }
                                                }
                                            } else {
                                                button {
                                                    r#type: "button",
                                                    class: "btn btn-outline-custom btn-sm",
                                                    disabled: busy_elsewhere,
                                                    style: if busy_elsewhere {
                                                        "padding: 0.4rem 0.95rem; font-weight: 700; opacity: 0.5; cursor: not-allowed;"
                                                    } else {
                                                        "padding: 0.4rem 0.95rem; font-weight: 700;"
                                                    },
                                                    onclick: move |_| confirming.set(Some(rid_for_review.clone())),
                                                    { t(language, "vault.login_approvals.review_approve") }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
                }
            }

            div { class: "card vault-section-card", style: "background: linear-gradient(160deg, rgba(6,20,24,0.98), rgba(20,20,34,0.96)); padding: 1rem; border: 1px solid rgba(0, 178, 252, 0.112); margin-top: 1rem;",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.snapshot.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.snapshot.description") } }
                match selected_managed_user.clone() {
                    Some(user) => rsx! {
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem;" ,
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.user") } }
                                div { style: "color: var(--text-light); font-weight: 700;", "{user.username.clone().unwrap_or_else(|| user.user_id.clone())}" }
                                div { style: "color: var(--text-muted); font-size: 0.9rem; margin-top: 0.15rem;", "{user.email.clone().unwrap_or_else(|| user.user_id.clone())}" }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.tier") } }
                                div { style: "color: var(--text-light); font-weight: 600; display: flex; align-items: center; gap: 0.4rem; flex-wrap: wrap;",
                                    if user_has_admin_role(&user) {
                                        span { style: "display: inline-flex; align-items: center; padding: 0.1rem 0.5rem; border-radius: 999px; border: 1px solid rgba(251,191,36,0.55); background: rgba(251,191,36,0.16); color: #fde68a; font-size: 0.7rem; font-weight: 800; text-transform: uppercase; letter-spacing: 0.08em;", { t(language, "vault.badge.admin") } }
                                    }
                                    span { "{tier_label_from_value(user.tier)}" }
                                }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.account") } }
                                div { style: "color: var(--text-light); font-weight: 600;", if user.is_active.unwrap_or(true) { { t(language, "vault.status.active") } } else { { t(language, "vault.status.disabled") } } }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.email_verified") } }
                                div { style: "color: var(--text-light); font-weight: 600;", if user.email_verified.unwrap_or(false) { { t(language, "vault.common.yes") } } else { { t(language, "vault.common.no") } } }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.twofa") } }
                                div { style: "color: var(--text-light); font-weight: 600;", if user.two_factor_enabled.unwrap_or(false) { { t(language, "vault.status.enabled") } } else { { t(language, "vault.status.disabled") } } }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.bots") } }
                                div { style: "color: var(--text-light); font-weight: 600;", {format!("{} {} / {} {}", active_bot_count, t(language, "vault.snapshot.active_lower"), total_bots, t(language, "vault.snapshot.total_lower"))} }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.roles") } }
                                div { style: "color: var(--text-light); font-weight: 600;", "{user.roles.clone().unwrap_or_default().join(\", \")}" }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.consent") } }
                                div { style: "color: var(--text-light); font-weight: 600;", if user.terms_accepted.unwrap_or(false) && user.privacy_accepted.unwrap_or(false) && user.risk_acknowledged.unwrap_or(false) { { t(language, "vault.consent.complete") } } else { { t(language, "vault.consent.incomplete") } } }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.last_login") } }
                                div { style: "color: var(--text-light); font-weight: 600;", "{user.last_login_at.clone().unwrap_or_else(|| \"-\".to_string())}" }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.billing") } }
                                div { style: "color: var(--text-light); font-weight: 600;", "{user.billing_model.clone().unwrap_or_else(|| \"-\".to_string())}" }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.payment_mode") } }
                                div { style: "color: var(--text-light); font-weight: 600;", "{user.payment_mode.clone().unwrap_or_else(|| \"-\".to_string())}" }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.last_login_ip") } }
                                div { style: "color: var(--text-light); font-weight: 600; word-break: break-word;", "{user.last_login_ip.clone().unwrap_or_else(|| \"-\".to_string())}" }
                            }
                            div {
                                div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.snapshot.machine_fingerprint") } }
                                div { style: "color: var(--text-light); font-weight: 600; word-break: break-word;", "{user.last_machine_fingerprint.clone().unwrap_or_else(|| \"-\".to_string())}" }
                            }
                        }
                    },
                    None => rsx! {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.snapshot.empty") } }
                    },
                }
            }

            }

            div { class: "vault-tab-panel", role: "tabpanel", hidden: *active_console_tab.read() != "users",
            div { class: "card vault-section-card", id: "users", style: "background: linear-gradient(160deg, rgba(7,16,24,0.98), rgba(16,24,34,0.95)); padding: 1.1rem; border: 1px solid rgba(0, 178, 252, 0.098); margin-top: 1rem; box-shadow: 0 18px 40px rgba(0,0,0,0.18);",
                div { style: "display: grid; grid-template-columns: minmax(0, 1.05fr) minmax(340px, 0.95fr); gap: 1rem; align-items: start;",
                    div {
                        div { style: "display: flex; justify-content: space-between; align-items: flex-start; margin-bottom: 0.85rem; gap: 1rem; flex-wrap: wrap;",
                            div {
                                h4 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.workspace.title") } }
                                p { style: "color: var(--text-muted); margin: 0.25rem 0 0;", { t(language, "vault.workspace.description") } }
                            }
                            div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap; justify-content: flex-end;",
                                span { id: "vault-user-count", style: "color: #d9fff5; font-size: 0.85rem; padding: 0.38rem 0.65rem; border-radius: 999px; background: rgba(0, 178, 252, 0.098); border: 1px solid rgba(0, 178, 252, 0.14);", {format!("{} {}", filtered_users.len(), t(language, "vault.workspace.shown_suffix"))} }
                                span { style: "color: var(--text-muted); font-size: 0.85rem; padding: 0.38rem 0.65rem; border-radius: 999px; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08);", {format!("{} {}", total_users, t(language, "vault.workspace.total_suffix"))} }
                                span { style: "color: var(--text-muted); font-size: 0.85rem; padding: 0.38rem 0.65rem; border-radius: 999px; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08);", {format!("{} {}", verified_users, t(language, "vault.workspace.verified_suffix"))} }
                            }
                        }
                        p { id: "vault-user-status", style: "display: none; margin: 0 0 0.75rem;" }
                        div { style: "display: grid; grid-template-columns: minmax(220px, 1.6fr) minmax(170px, 0.9fr); gap: 0.75rem; margin-bottom: 0.85rem;" ,
                            input {
                                id: "vault-user-search",
                                class: "form-control",
                                r#type: "text",
                                placeholder: t(language, "vault.workspace.search_placeholder").to_string(),
                                value: "{user_search_query.read()}",
                                oninput: move |evt| user_search_query.set(evt.value()),
                            }
                            select {
                                id: "vault-user-filter",
                                class: "form-control",
                                value: "{user_filter_mode.read()}",
                                onchange: move |evt| user_filter_mode.set(evt.value()),
                                option { value: "all", { t(language, "vault.workspace.filter_all") } }
                                option { value: "active", { t(language, "vault.workspace.filter_active") } }
                                option { value: "disabled", { t(language, "vault.workspace.filter_disabled") } }
                                option { value: "verified", { t(language, "vault.workspace.filter_verified") } }
                                option { value: "unverified", { t(language, "vault.workspace.filter_unverified") } }
                                option { value: "compliance", "Compliance gaps" }
                                option { value: "admin_mfa", "Admins without MFA" }
                                option { value: "duplicates", "Duplicate emails" }
                            }
                        }
                        div { id: "vault-user-list", style: "display: grid; gap: 0.75rem;" ,
                            for user in filtered_users.iter() {
                                div {
                                    onclick: {
                                        let action = select_user_for_workspace.clone();
                                        let user = user.clone();
                                        move |_| action(user.clone(), None)
                                    },
                                    style: if *managed_selected_user_id.read() == user.user_id {
                                        "cursor: pointer; padding: 0.8rem; border-radius: 20px; border: 1px solid rgba(0, 178, 252, 0.196); background: linear-gradient(145deg, rgba(12,27,31,0.98), rgba(13,17,26,0.98)); box-shadow: 0 18px 34px rgba(0,0,0,0.2), inset 3px 0 0 #00b2fc, inset 0 0 0 1px rgba(0, 178, 252, 0.042);"
                                    } else {
                                        "cursor: pointer; padding: 0.8rem; border-radius: 20px; border: 1px solid rgba(255,255,255,0.08); background: linear-gradient(145deg, rgba(17,18,20,0.98), rgba(15,16,18,0.98)); box-shadow: 0 12px 28px rgba(0,0,0,0.14), inset 3px 0 0 rgba(148,163,184,0.18);"
                                    },
                                    div { style: "display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0.8rem; align-items: start;",
                                        div { style: "display: grid; gap: 0.6rem; min-width: 0;",
                                            div { style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 0.7rem; flex-wrap: wrap;",
                                                div { style: "display: grid; gap: 0.18rem; min-width: 0;",
                                                    div { style: "display: flex; align-items: center; gap: 0.45rem; flex-wrap: wrap;",
                                                        div { style: "color: #f3d7ac; font-weight: 760; font-size: 1rem; line-height: 1.1;", "{user.username.clone().unwrap_or_else(|| t(language, \"vault.workspace.no_username\").to_string())}" }
                                                        if user_has_admin_role(user) {
                                                            span { style: "display: inline-flex; align-items: center; padding: 0.16rem 0.5rem; border-radius: 999px; border: 1px solid rgba(251,191,36,0.55); background: rgba(251,191,36,0.16); color: #fde68a; font-size: 0.66rem; font-weight: 800; text-transform: uppercase; letter-spacing: 0.08em;", { t(language, "vault.badge.admin") } }
                                                        }
                                                        span { style: "display: inline-flex; align-items: center; padding: 0.16rem 0.44rem; border-radius: 999px; border: 1px solid rgba(203,213,225,0.16); background: rgba(148,163,184,0.08); color: #e2e8f0; font-size: 0.66rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.05em;", "{tier_label_from_value(user.tier)}" }
                                                    }
                                                    div { style: "color: rgba(226,232,240,0.7); font-size: 0.83rem; word-break: break-word;", "{user.email.clone().unwrap_or_else(|| user.user_id.clone())}" }
                                                }
                                                div { style: "display: flex; gap: 0.35rem; align-items: center; flex-wrap: wrap; justify-content: flex-end;",
                                                    span { style: if user.is_active.unwrap_or(true) {
                                                        "display: inline-flex; align-items: center; justify-content: center; min-height: 24px; padding: 0.1rem 0.5rem; border-radius: 999px; border: 1px solid rgba(34,197,94,0.28); background: rgba(34,197,94,0.12); color: #dcfce7; font-size: 0.68rem; font-weight: 700;"
                                                    } else {
                                                        "display: inline-flex; align-items: center; justify-content: center; min-height: 24px; padding: 0.1rem 0.5rem; border-radius: 999px; border: 1px solid rgba(239,68,68,0.28); background: rgba(127,29,29,0.22); color: #fee2e2; font-size: 0.68rem; font-weight: 700;"
                                                    }, if user.is_active.unwrap_or(true) { { t(language, "vault.status.active") } } else { { t(language, "vault.status.disabled") } } }
                                                    span { style: if user.email_verified.unwrap_or(false) {
                                                        "display: inline-flex; align-items: center; justify-content: center; min-height: 24px; padding: 0.1rem 0.5rem; border-radius: 999px; border: 1px solid rgba(56,189,248,0.28); background: rgba(8,47,73,0.28); color: #e0f2fe; font-size: 0.68rem; font-weight: 700;"
                                                    } else {
                                                        "display: inline-flex; align-items: center; justify-content: center; min-height: 24px; padding: 0.1rem 0.5rem; border-radius: 999px; border: 1px solid rgba(148,163,184,0.18); background: rgba(51,65,85,0.18); color: #cbd5e1; font-size: 0.68rem; font-weight: 700;"
                                                    }, if user.email_verified.unwrap_or(false) { { t(language, "vault.status.verified") } } else { { t(language, "vault.status.unverified") } } }
                                                }
                                            }
                                            div { style: "display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.45rem;",
                                                div { style: "padding: 0.55rem 0.62rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.03); min-width: 0;" ,
                                                    div { style: "color: rgba(203,213,225,0.52); font-size: 0.63rem; text-transform: uppercase; letter-spacing: 0.08em;", { t(language, "vault.usercard.id") } }
                                                    div { style: "color: #f8fafc; font-size: 0.76rem; margin-top: 0.14rem; word-break: break-word;", "{user.user_id}" }
                                                }
                                                div { style: "padding: 0.55rem 0.62rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.03);" ,
                                                    div { style: "color: rgba(203,213,225,0.52); font-size: 0.63rem; text-transform: uppercase; letter-spacing: 0.08em;", { t(language, "vault.usercard.created") } }
                                                    div { style: "color: #f8fafc; font-size: 0.76rem; margin-top: 0.14rem;", "{format_admin_timestamp_ms(user.created_at)}" }
                                                }
                                                div { style: "padding: 0.55rem 0.62rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.03);" ,
                                                    div { style: "color: rgba(203,213,225,0.52); font-size: 0.63rem; text-transform: uppercase; letter-spacing: 0.08em;", { t(language, "vault.usercard.billing") } }
                                                    div { style: "color: #f8fafc; font-size: 0.76rem; margin-top: 0.14rem;", "{user.billing_model.clone().unwrap_or_else(|| \"standard\".to_string())}" }
                                                }
                                            }
                                        }
                                        div { style: "display: grid; gap: 0.42rem; min-width: 104px;",
                                            button {
                                                class: "btn btn-sm",
                                                style: "padding: 0.38rem 0.58rem; border-radius: 999px; border: 1px solid rgba(56,189,248,0.26); background: rgba(8,47,73,0.24); color: #d9f6ff; font-size: 0.72rem; font-weight: 700; width: 100%; letter-spacing: 0.02em;",
                                                onclick: {
                                                    let action = select_user_for_workspace.clone();
                                                    let user = user.clone();
                                                    move |evt| {
                                                        evt.stop_propagation();
                                                        action(user.clone(), Some("audit"))
                                                    }
                                                },
                                                { t(language, "vault.usercard.audit_log") }
                                            }
                                            button {
                                                class: "btn btn-sm",
                                                style: "padding: 0.38rem 0.58rem; border-radius: 999px; border: 1px solid rgba(0, 178, 252, 0.168); background: linear-gradient(180deg, rgba(0, 178, 252, 0.154), rgba(15,118,110,0.22)); color: #ddfff8; font-size: 0.72rem; font-weight: 800; width: 100%; letter-spacing: 0.02em;",
                                                onclick: {
                                                    let action = select_user_for_workspace.clone();
                                                    let user = user.clone();
                                                    move |evt| {
                                                        evt.stop_propagation();
                                                        action(user.clone(), Some("edit"))
                                                    }
                                                },
                                                { t(language, "vault.usercard.edit_user") }
                                            }
                                        }
                                    }
                                }
                            }
                            if filtered_users.is_empty() {
                                div { style: "color: var(--text-muted); padding: 1rem; border-radius: 16px; border: 1px dashed rgba(255,255,255,0.16); background: rgba(255,255,255,0.02);", { t(language, "vault.workspace.no_match") } }
                            }
                        }

                    }

                div { style: "margin-top: 1rem; padding-top: 1rem; border-top: 1px solid rgba(255,255,255,0.08);" ,
                    div { style: if *managed_user_dirty.read() {
                        "padding: 1rem; border-radius: 22px; background: linear-gradient(165deg, rgba(7,19,29,0.96), rgba(16,23,33,0.92)); border: 1px solid rgba(251,191,36,0.5); margin-bottom: 0.9rem; box-shadow: 0 0 0 2px rgba(251,191,36,0.18), inset 0 1px 0 rgba(255,255,255,0.04); transition: border-color 0.18s ease, box-shadow 0.18s ease;"
                    } else {
                        "padding: 1rem; border-radius: 22px; background: linear-gradient(165deg, rgba(7,19,29,0.96), rgba(16,23,33,0.92)); border: 1px solid rgba(255,255,255,0.08); margin-bottom: 0.9rem; box-shadow: inset 0 1px 0 rgba(255,255,255,0.04); transition: border-color 0.18s ease, box-shadow 0.18s ease;"
                    },
                        div { style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 0.8rem; flex-wrap: wrap;" ,
                            div {
                                div { style: "display: flex; align-items: center; gap: 0.55rem; flex-wrap: wrap;",
                                    h4 { style: "color: var(--text-light); margin: 0 0 0.3rem;", { t(language, "vault.editor.title") } }
                                    if *managed_user_dirty.read() {
                                        span { style: "display: inline-flex; align-items: center; gap: 0.35rem; padding: 0.18rem 0.55rem; border-radius: 999px; background: rgba(251,191,36,0.14); border: 1px solid rgba(251,191,36,0.4); color: #fde68a; font-size: 0.7rem; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase;",
                                            span { style: "width: 6px; height: 6px; border-radius: 50%; background: #fbbf24; animation: vault-pulse 1.4s ease-in-out infinite;" }
                                            { t(language, "vault.editor.unsaved") }
                                        }
                                    }
                                }
                                p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.editor.description") } }
                            }
                            if let Some(user) = selected_managed_user.clone() {
                                div { style: "display: flex; gap: 0.42rem; flex-wrap: wrap; justify-content: flex-end;" ,
                                    span { style: "padding: 0.32rem 0.56rem; border-radius: 999px; background: rgba(0, 178, 252, 0.084); border: 1px solid rgba(0, 178, 252, 0.126); color: #d9fff5; font-size: 0.78rem;", "{user.username.clone().unwrap_or_else(|| user.user_id.clone())}" }
                                    if user_has_admin_role(&user) {
                                        span { style: "padding: 0.32rem 0.56rem; border-radius: 999px; background: rgba(251,191,36,0.16); border: 1px solid rgba(251,191,36,0.55); color: #fde68a; font-size: 0.78rem; font-weight: 800; letter-spacing: 0.04em; text-transform: uppercase;", { t(language, "vault.badge.admin") } }
                                    }
                                    span { style: "padding: 0.32rem 0.56rem; border-radius: 999px; background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.08); color: var(--text-muted); font-size: 0.78rem;", "{tier_label_from_value(user.tier)}" }
                                }
                            }
                        }
                    }
                    p { id: "vault-selected-user-label", style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{selected_managed_user.as_ref().and_then(|user| user.email.clone()).unwrap_or_else(|| t(language, \"vault.editor.select_prompt\").to_string())}" }
                if let Some(status) = managed_users_status.read().clone() {
                    div { style: if status.starts_with("✓") {
                        "padding: 0.55rem 0.75rem; border-radius: 12px; background: rgba(34,197,94,0.12); border: 1px solid rgba(34,197,94,0.32); color: #bbf7d0; font-size: 0.86rem; margin-bottom: 0.75rem;"
                    } else if status.starts_with("✗") {
                        "padding: 0.55rem 0.75rem; border-radius: 12px; background: rgba(239,68,68,0.12); border: 1px solid rgba(239,68,68,0.36); color: #fecaca; font-size: 0.86rem; margin-bottom: 0.75rem;"
                    } else {
                        "padding: 0.55rem 0.75rem; border-radius: 12px; background: rgba(148,163,184,0.10); border: 1px solid rgba(148,163,184,0.22); color: var(--text-muted); font-size: 0.86rem; margin-bottom: 0.75rem;"
                    }, "{status}" }
                }
                if let Some(status) = managed_security_status.read().clone() {
                    div { class: "alert alert-secondary", style: "margin-bottom: 0.75rem;", "{status}" }
                }
                if managed_selected_user_id.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.editor.load_prompt") } }
                }
                // One-click preset for sales-assisted Enterprise upgrades.
                // Fills tier + billing_model + payment defaults +
                // performance_fee_bps + an enterprise_config skeleton in
                // one go so the admin only has to confirm + Save. The
                // values mirror what `billing_profile_for_tier(6)` does
                // server-side, so a Save right after pressing this is
                // already coherent.
                if !managed_selected_user_id.read().is_empty() {
                    div { style: "margin-bottom: 0.75rem; padding: 0.55rem 0.75rem; border-radius: 12px; background: rgba(120, 180, 230,0.08); border: 1px solid rgba(120, 180, 230,0.28); display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap;",
                        span { style: "color: var(--text-muted); font-size: 0.85rem;",
                            { t(language, "vault.editor.enterprise_preset_hint") }
                        }
                        button {
                            r#type: "button",
                            class: "btn btn-outline-custom",
                            style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                            onclick: move |_| {
                                managed_tier_edit.set("enterprise".to_string());
                                managed_billing_model_edit.set("enterprise_custom".to_string());
                                managed_payment_mode_edit.set("manual".to_string());
                                managed_default_payment_method_edit.set("card".to_string());
                                managed_allowed_payment_methods_edit.set(
                                    r#"["card","pix","crypto","bank_transfer"]"#.to_string(),
                                );
                                managed_performance_fee_bps_edit.set("0".to_string());
                                // Only seed the JSON skeleton when the
                                // admin hasn't already filled it in;
                                // otherwise we'd clobber their tweaks.
                                let current = managed_enterprise_config_edit.read().trim().to_string();
                                if current.is_empty() || current == "null" || current == "{}" {
                                    managed_enterprise_config_edit.set(
                                        "{\n  \"custom_infra\": true,\n  \"private_rpc\": true,\n  \"dedicated_execution\": true,\n  \"hybrid_billing\": true,\n  \"performance_fee_bps_min\": 500,\n  \"performance_fee_bps_max\": 1500\n}".to_string()
                                    );
                                }
                                managed_user_dirty.set(true);
                            },
                            { t(language, "vault.editor.apply_enterprise_preset") }
                        }
                    }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.75rem; align-items: end;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.username") } }
                        input {
                            id: "vault-managed-username",
                            class: "form-control",
                            value: "{managed_username_edit.read()}",
                            oninput: move |evt| { managed_username_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.email") } }
                        input {
                            id: "vault-managed-email",
                            class: "form-control",
                            value: "{managed_email_edit.read()}",
                            oninput: move |evt| { managed_email_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.tier") } }
                        select {
                            id: "vault-managed-tier",
                            class: "form-control",
                            value: "{managed_tier_edit.read()}",
                            onchange: move |evt| { managed_tier_edit.set(evt.value()); managed_user_dirty.set(true); },
                            option { value: "free", "free" }
                            option { value: "basic", "basic" }
                            option { value: "pro", "pro" }
                            option { value: "advanced", "advanced" }
                            option { value: "vip", "vip" }
                            option { value: "fund", "fund" }
                            option { value: "enterprise", "enterprise" }
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.billing_model") } }
                        input {
                            id: "vault-managed-billing-model",
                            class: "form-control",
                            value: "{managed_billing_model_edit.read()}",
                            oninput: move |evt| { managed_billing_model_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.payment_mode") } }
                        input {
                            id: "vault-managed-payment-mode",
                            class: "form-control",
                            value: "{managed_payment_mode_edit.read()}",
                            oninput: move |evt| { managed_payment_mode_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.default_payment_method") } }
                        input {
                            id: "vault-managed-default-payment-method",
                            class: "form-control",
                            value: "{managed_default_payment_method_edit.read()}",
                            oninput: move |evt| { managed_default_payment_method_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.performance_fee_bps") } }
                        input {
                            id: "vault-managed-performance-fee-bps",
                            class: "form-control",
                            value: "{managed_performance_fee_bps_edit.read()}",
                            oninput: move |evt| { managed_performance_fee_bps_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                        input {
                            id: "vault-managed-active",
                            r#type: "checkbox",
                            checked: *managed_active_edit.read(),
                            onclick: move |_| {
                                let current = *managed_active_edit.read();
                                managed_active_edit.set(!current);
                                managed_user_dirty.set(true);
                            },
                        }
                        span { style: "color: var(--text-muted);", { t(language, "vault.status.active") } }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                        input {
                            id: "vault-managed-email-verified",
                            r#type: "checkbox",
                            checked: *managed_email_verified_edit.read(),
                            onclick: move |_| {
                                let current = *managed_email_verified_edit.read();
                                managed_email_verified_edit.set(!current);
                                managed_user_dirty.set(true);
                            },
                        }
                        span { style: "color: var(--text-muted);", { t(language, "vault.snapshot.email_verified") } }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                        input {
                            id: "vault-managed-two-factor",
                            r#type: "checkbox",
                            checked: *managed_two_factor_edit.read(),
                            onclick: move |_| {
                                let current = *managed_two_factor_edit.read();
                                managed_two_factor_edit.set(!current);
                                managed_user_dirty.set(true);
                            },
                        }
                        span { style: "color: var(--text-muted);", { t(language, "vault.field.twofa_enabled") } }
                    }
                }
                div { style: "display: grid; gap: 0.75rem; margin-top: 0.75rem;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.roles_json") } }
                        textarea {
                            id: "vault-managed-roles",
                            class: "form-control",
                            rows: "2",
                            value: "{managed_roles_edit.read()}",
                            oninput: move |evt| { managed_roles_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.allowed_payment_methods_json") } }
                        textarea {
                            id: "vault-managed-allowed-payment-methods",
                            class: "form-control",
                            rows: "3",
                            value: "{managed_allowed_payment_methods_edit.read()}",
                            oninput: move |evt| { managed_allowed_payment_methods_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.enterprise_config_json") } }
                        textarea {
                            id: "vault-managed-enterprise-config",
                            class: "form-control",
                            rows: "4",
                            value: "{managed_enterprise_config_edit.read()}",
                            oninput: move |evt| { managed_enterprise_config_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.tier_expires_at") } }
                        input {
                            id: "vault-managed-tier-expires-at",
                            class: "form-control",
                            r#type: "text",
                            placeholder: "2027-06-26 or 2027-06-26T00:00:00Z (blank = no expiry)",
                            value: "{managed_tier_expires_at_edit.read()}",
                            oninput: move |evt| { managed_tier_expires_at_edit.set(evt.value()); managed_user_dirty.set(true); },
                        }
                        div { style: "color: var(--text-muted); font-size: 0.78rem; margin-top: 0.25rem;",
                            { t(language, "vault.field.tier_expires_at_hint") }
                        }
                    }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem;" ,
                        div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 0.5rem;",
                            input {
                                id: "vault-managed-terms-accepted",
                                r#type: "checkbox",
                                checked: *managed_terms_accepted_edit.read(),
                                onclick: move |_| {
                                    let next_value = !*managed_terms_accepted_edit.read();
                                    managed_terms_accepted_edit.set(next_value);
                                    managed_user_dirty.set(true);
                                },
                            }
                            span { style: "color: var(--text-muted);", { t(language, "vault.field.terms_accepted") } }
                        }
                        div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 0.5rem;",
                            input {
                                id: "vault-managed-privacy-accepted",
                                r#type: "checkbox",
                                checked: *managed_privacy_accepted_edit.read(),
                                onclick: move |_| {
                                    let next_value = !*managed_privacy_accepted_edit.read();
                                    managed_privacy_accepted_edit.set(next_value);
                                    managed_user_dirty.set(true);
                                },
                            }
                            span { style: "color: var(--text-muted);", { t(language, "vault.field.privacy_accepted") } }
                        }
                        div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 0.5rem;",
                            input {
                                id: "vault-managed-risk-acknowledged",
                                r#type: "checkbox",
                                checked: *managed_risk_acknowledged_edit.read(),
                                onclick: move |_| {
                                    let next_value = !*managed_risk_acknowledged_edit.read();
                                    managed_risk_acknowledged_edit.set(next_value);
                                    managed_user_dirty.set(true);
                                },
                            }
                            span { style: "color: var(--text-muted);", { t(language, "vault.field.risk_acknowledged") } }
                        }
                    }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem;" ,
                        div {
                            label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.terms_version") } }
                            input { id: "vault-managed-terms-version", class: "form-control", value: "{managed_terms_version_edit.read()}", readonly: true }
                        }
                        div {
                            label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.privacy_version") } }
                            input { id: "vault-managed-privacy-version", class: "form-control", value: "{managed_privacy_version_edit.read()}", readonly: true }
                        }
                        div {
                            label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.consent_language") } }
                            input { id: "vault-managed-consent-language", class: "form-control", value: "{managed_consent_language_edit.read()}", readonly: true }
                        }
                        div {
                            label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.consent_ip") } }
                            input { id: "vault-managed-consent-ip", class: "form-control", value: "{managed_consent_ip_edit.read()}", readonly: true }
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.consent_user_agent") } }
                        textarea {
                            id: "vault-managed-consent-user-agent",
                            class: "form-control",
                            rows: "2",
                            value: "{managed_consent_user_agent_edit.read()}",
                            readonly: true,
                        }
                    }
                }
                div { style: "display: flex; gap: 0.5rem; margin-top: 0.75rem; flex-wrap: wrap;",
                    button { class: "btn btn-outline-custom", onclick: refresh_managed_users_action, { t(language, "vault.editor.refresh_users") } }
                    button {
                        id: "vault-managed-save-user",
                        class: "btn btn-primary-custom",
                        style: if *managed_user_dirty.read() {
                            "font-weight: 700; box-shadow: 0 0 0 2px rgba(251,191,36,0.4); animation: vault-pulse 1.6s ease-in-out infinite;"
                        } else {
                            "font-weight: 600;"
                        },
                        onclick: save_managed_user_action,
                        if *managed_user_dirty.read() { { t(language, "vault.editor.save_changes") } } else { { t(language, "vault.editor.save_user") } }
                    }
                    button { id: "vault-managed-delete-user", class: "btn btn-outline-danger", onclick: delete_managed_user_action, { t(language, "vault.editor.delete_user") } }
                    button {
                        class: "btn btn-outline-custom",
                        onclick: reset_own_login_device_action,
                        { t(language, "vault.editor.reset_device_lock") }
                    }
                }

                div { style: "margin-top: 1rem; border-top: 1px solid var(--border-color); padding-top: 0.75rem;",
                    div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.5rem;",
                        h5 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.leads.title") } }
                        button { class: "btn btn-outline-custom btn-sm", onclick: refresh_hot_leads_action, { t(language, "vault.leads.refresh") } }
                    }
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.leads.description") } }
                    if let Some(status) = hot_leads_status.read().clone() {
                        div { class: "alert alert-secondary", style: "margin-bottom: 0.75rem;", "{status}" }
                    }
                    if hot_leads.read().users.is_empty() && hot_leads.read().emails.is_empty() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.leads.empty") } }
                    } else {
                        div { style: "display: grid; gap: 0.4rem;",
                            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-bottom: 0.25rem;",
                                span { style: "color: #d9fff5; font-size: 0.8rem; padding: 0.25rem 0.55rem; border-radius: 999px; background: rgba(0, 178, 252, 0.098); border: 1px solid rgba(0, 178, 252, 0.154);", {format!("{} {}", hot_leads.read().users.len(), t(language, "vault.leads.registered_suffix"))} }
                                span { style: "color: #d9fff5; font-size: 0.8rem; padding: 0.25rem 0.55rem; border-radius: 999px; background: rgba(59,130,246,0.14); border: 1px solid rgba(59,130,246,0.22);", {format!("{} {}", hot_leads.read().emails.len(), t(language, "vault.leads.email_prospects_suffix"))} }
                                span { style: "color: var(--text-muted); font-size: 0.8rem; padding: 0.25rem 0.55rem; border-radius: 999px; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08);", { t(language, "vault.leads.buckets_note") } }
                            }
                            for lead in hot_leads.read().users.iter().take(15) {
                                div { style: "display: grid; gap: 0.3rem; border: 1px solid var(--border-color); border-radius: 10px; padding: 0.6rem; background: rgba(255,255,255,0.02);",
                                    div { style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                        div {
                                            div { style: "color: var(--text-light); font-size: 0.9rem; font-weight: 600;", "{lead.email.clone().unwrap_or_else(|| lead.user_id.clone())}" }
                                            div { style: "color: var(--text-muted); font-size: 0.82rem;", "{lead_hotness_summary(language, lead)}" }
                                        }
                                        div { style: "color: var(--text-muted); font-size: 0.85rem; text-align: right;", {format!("{} • {} • {} {}/100", lead.tier, lead.lead_bucket, t(language, "vault.leads.score"), lead.lead_score)} }
                                    }
                                }
                            }
                            for lead in hot_leads.read().emails.iter().take(10) {
                                div { style: "display: grid; gap: 0.3rem; border: 1px solid rgba(59,130,246,0.18); border-radius: 10px; padding: 0.6rem; background: rgba(59,130,246,0.04);",
                                    div { style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                        div {
                                            div { style: "color: var(--text-light); font-size: 0.9rem; font-weight: 600;", "{lead.email}" }
                                            div { style: "color: var(--text-muted); font-size: 0.82rem;", "{email_lead_hotness_summary(language, lead)}" }
                                        }
                                        div { style: "color: var(--text-muted); font-size: 0.85rem; text-align: right;", {format!("{} • {} {}/100", lead.lead_bucket, t(language, "vault.leads.score"), lead.lead_score)} }
                                    }
                                }
                            }
                        }
                    }
                }
                }
                    }
            }

            div { class: "card vault-section-card", style: "background: linear-gradient(160deg, rgba(9,14,22,0.98), rgba(18,25,36,0.95)); padding: 1rem; border: 1px solid rgba(59,130,246,0.14); margin-top: 1rem; box-shadow: 0 18px 40px rgba(0,0,0,0.16);",
                div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 0.75rem;",
                    div {
                        h4 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.botworkspace.title") } }
                        p { style: "color: var(--text-muted); margin: 0.25rem 0 0;", { t(language, "vault.botworkspace.description") } }
                    }
                    span { id: "vault-user-bot-count", style: "color: var(--text-muted); font-size: 0.9rem;", match selected_managed_user.clone() {
                        Some(user) => format!("{} {} {} {} {}", filtered_bots.len(), t(language, "vault.botworkspace.count_of"), total_bots, t(language, "vault.botworkspace.count_bots_for"), user.username.clone().unwrap_or_else(|| user.user_id.clone())),
                        None => t(language, "vault.botworkspace.select_inspect").to_string(),
                    } }
                }
                if let Some(status) = managed_user_bots_status.read().clone() {
                    div { id: "vault-user-bot-status", class: "alert alert-secondary", style: "margin-bottom: 0.75rem;", "{status}" }
                }
                div { style: "padding: 0.9rem; border-radius: 18px; background: rgba(255,255,255,0.03); border: 1px solid rgba(255,255,255,0.08); margin-bottom: 0.85rem;" ,
                    div { style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 0.7rem;" ,
                        div {
                            h5 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.createbot.title") } }
                            p { style: "color: var(--text-muted); margin: 0.22rem 0 0;", { t(language, "vault.createbot.description") } }
                        }
                        button { id: "vault-managed-load-bots", class: "btn btn-outline-custom btn-sm", onclick: load_managed_user_bots_action, { t(language, "vault.createbot.reload") } }
                    }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; align-items: end;",
                        div {
                            label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.bot_name") } }
                            input {
                                id: "vault-managed-new-bot-name",
                                class: "form-control",
                                value: "{managed_new_bot_name.read()}",
                                oninput: move |evt| managed_new_bot_name.set(evt.value()),
                            }
                        }
                        div {
                            label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.broker") } }
                            input {
                                id: "vault-managed-new-bot-broker",
                                class: "form-control",
                                value: "{managed_new_bot_broker.read()}",
                                oninput: move |evt| managed_new_bot_broker.set(evt.value()),
                            }
                        }
                        div {
                            label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.symbol") } }
                            input {
                                id: "vault-managed-new-bot-symbol",
                                class: "form-control",
                                value: "{managed_new_bot_symbol.read()}",
                                oninput: move |evt| managed_new_bot_symbol.set(evt.value()),
                            }
                        }
                        div {
                            label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.quantity") } }
                            input {
                                id: "vault-managed-new-bot-quantity",
                                class: "form-control",
                                value: "{managed_new_bot_quantity.read()}",
                                oninput: move |evt| managed_new_bot_quantity.set(evt.value()),
                            }
                        }
                        div {
                            button { id: "vault-managed-create-bot", class: "btn btn-outline-success", onclick: create_managed_user_bot_action, { t(language, "vault.createbot.create") } }
                        }
                    }
                }
                div { style: "display: grid; grid-template-columns: minmax(220px, 1.6fr) minmax(160px, 0.8fr); gap: 0.75rem; margin-bottom: 0.75rem;" ,
                    input {
                        id: "vault-bot-search",
                        class: "form-control",
                        r#type: "text",
                        placeholder: t(language, "vault.botworkspace.search_placeholder").to_string(),
                        value: "{bot_search_query.read()}",
                        oninput: move |evt| bot_search_query.set(evt.value()),
                    }
                    select {
                        id: "vault-bot-filter",
                        class: "form-control",
                        value: "{bot_filter_mode.read()}",
                        onchange: move |evt| bot_filter_mode.set(evt.value()),
                        option { value: "all", { t(language, "vault.botworkspace.filter_all") } }
                        option { value: "active", { t(language, "vault.workspace.filter_active") } }
                        option { value: "inactive", { t(language, "vault.botworkspace.filter_inactive") } }
                    }
                }
                div { id: "vault-user-bot-list", style: "display: flex; flex-direction: column; gap: 0.6rem;" ,
                    match selected_managed_user.clone() {
                        Some(user) => rsx! {
                            if filtered_bots.is_empty() {
                                div { style: "color: var(--text-muted); padding: 0.85rem; border: 1px dashed var(--border-color); border-radius: 12px;", {format!("{} {}.", t(language, "vault.botworkspace.no_match_for"), user.username.clone().unwrap_or_else(|| user.user_id.clone()))} }
                            } else {
                                for bot in filtered_bots.iter() {
                                    div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                        div {
                                            div { style: "color: var(--text-light); font-weight: 600;", "{bot.name}" }
                                            div { style: "color: var(--text-muted); font-size: 0.9rem; margin-top: 0.15rem;", "{bot.symbol}" }
                                            div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap; margin-top: 0.45rem;",
                                                span { class: "badge badge-secondary", "{bot.broker}" }
                                                if bot.is_active {
                                                    span { class: "badge badge-success", { t(language, "vault.status.active") } }
                                                } else {
                                                    span { class: "badge badge-secondary", { t(language, "vault.status.inactive") } }
                                                }
                                            }
                                        }
                                        div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap;",
                                            button {
                                                class: "btn btn-outline-custom btn-sm",
                                                onclick: {
                                                    let action = open_managed_bot_editor.clone();
                                                    let bot = bot.clone();
                                                    move |_| action(bot.clone())
                                                },
                                                { t(language, "vault.common.edit") }
                                            }
                                            button {
                                                class: "btn btn-outline-danger btn-sm",
                                                onclick: {
                                                    let bot_id = bot.id.clone();
                                                    to_owned![delete_managed_user_bot_action];
                                                    move |_| delete_managed_user_bot_action(bot_id.clone())
                                                },
                                                { t(language, "vault.common.delete") }
                                            }
                                        }
                                    }
                                }
                            }
                        },
                        None => rsx! {
                            div { style: "color: var(--text-muted); padding: 0.85rem; border: 1px dashed var(--border-color); border-radius: 12px;", { t(language, "vault.botworkspace.select_user_inspect") } }
                        },
                    }
                }
                div { style: "margin-top: 0.95rem; padding: 0.95rem; border-radius: 18px; background: rgba(255,255,255,0.03); border: 1px solid rgba(255,255,255,0.08);" ,
                    div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.5rem; gap: 0.75rem; flex-wrap: wrap;",
                        h5 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.boteditor.title") } }
                        if let Some(bot) = managed_selected_bot.read().clone() {
                            span { id: "vault-selected-bot-label", style: "color: var(--text-muted); font-size: 0.85rem;", "{bot.name} • {bot.symbol} • {bot.broker}" }
                        }
                    }
                    if let Some(status) = managed_selected_bot_status.read().clone() {
                        div { class: "alert alert-secondary", style: "margin-bottom: 0.75rem;", "{status}" }
                    }
                    if managed_selected_bot.read().is_none() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.boteditor.select_prompt") } }
                    } else {
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem;" ,
                            div {
                                label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.bot_name") } }
                                input { id: "vault-managed-bot-name", class: "form-control", value: "{managed_bot_name_edit.read()}", oninput: move |evt| managed_bot_name_edit.set(evt.value()) }
                            }
                            div {
                                label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.quantity") } }
                                input { id: "vault-managed-bot-quantity", class: "form-control", value: "{managed_bot_quantity_edit.read()}", oninput: move |evt| managed_bot_quantity_edit.set(evt.value()) }
                            }
                            div {
                                label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.timeframe") } }
                                input { id: "vault-managed-bot-timeframe", class: "form-control", value: "{managed_bot_timeframe_edit.read()}", oninput: move |evt| managed_bot_timeframe_edit.set(evt.value()) }
                            }
                            div {
                                label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.margin_type") } }
                                input { id: "vault-managed-bot-margin-type", class: "form-control", value: "{managed_bot_margin_type_edit.read()}", oninput: move |evt| managed_bot_margin_type_edit.set(evt.value()) }
                            }
                            div {
                                label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.leverage") } }
                                input { id: "vault-managed-bot-leverage", class: "form-control", value: "{managed_bot_leverage_edit.read()}", oninput: move |evt| managed_bot_leverage_edit.set(evt.value()) }
                            }
                            div {
                                label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.field.watchlist") } }
                                input { id: "vault-managed-bot-watchlist", class: "form-control", value: "{managed_bot_watchlist_edit.read()}", oninput: move |evt| managed_bot_watchlist_edit.set(evt.value()) }
                            }
                            div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                                input { id: "vault-managed-bot-active", r#type: "checkbox", checked: *managed_bot_is_active_edit.read(), onclick: move |_| { let next_value = !*managed_bot_is_active_edit.read(); managed_bot_is_active_edit.set(next_value); } }
                                span { style: "color: var(--text-muted);", { t(language, "vault.status.active") } }
                            }
                            div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                                input { id: "vault-managed-bot-simulation-mode", r#type: "checkbox", checked: *managed_bot_simulation_mode_edit.read(), onclick: move |_| { let next_value = !*managed_bot_simulation_mode_edit.read(); managed_bot_simulation_mode_edit.set(next_value); } }
                                span { style: "color: var(--text-muted);", { t(language, "vault.field.simulation_mode") } }
                            }
                            div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                                input { id: "vault-managed-bot-only-best-signal", r#type: "checkbox", checked: *managed_bot_only_best_signal_edit.read(), onclick: move |_| { let next_value = !*managed_bot_only_best_signal_edit.read(); managed_bot_only_best_signal_edit.set(next_value); } }
                                span { style: "color: var(--text-muted);", { t(language, "vault.field.only_best_signal") } }
                            }
                        }
                        div { style: "display: flex; gap: 0.5rem; margin-top: 0.75rem;" ,
                            button { id: "vault-managed-save-bot", class: "btn btn-primary-custom", onclick: save_managed_user_bot_action, { t(language, "vault.boteditor.save") } }
                        }
                    }
                }
            }

            }

            div { class: "vault-tab-panel", role: "tabpanel", hidden: *active_console_tab.read() != "revenue",
            div { class: "card vault-section-card", id: "coupons", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "console.section.coupons") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.coupons.description") } }
                p { id: "vault-coupon-status", style: "display: none; margin: 0 0 0.75rem;" }
                if let Some(err) = coupon_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; align-items: end; margin-bottom: 1rem;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.coupons.code") } }
                        input {
                            id: "vault-coupon-new-code",
                            class: "form-control",
                            r#type: "text",
                            placeholder: "agontrade10",
                            value: "{new_coupon_code.read()}",
                            oninput: move |evt| new_coupon_code.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.coupons.discount_pct") } }
                        input {
                            id: "vault-coupon-new-discount",
                            class: "form-control",
                            r#type: "number",
                            min: "1",
                            max: "100",
                            value: "{new_coupon_discount.read()}",
                            oninput: move |evt| {
                                if let Ok(value) = evt.value().parse::<i32>() {
                                    new_coupon_discount.set(value);
                                }
                            },
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.coupons.valid_until") } }
                        input {
                            id: "vault-coupon-new-valid-until",
                            class: "form-control",
                            r#type: "datetime-local",
                            value: "{new_coupon_valid_until.read()}",
                            oninput: move |evt| new_coupon_valid_until.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.coupons.max_redemptions") } }
                        input {
                            id: "vault-coupon-new-max-redemptions",
                            class: "form-control",
                            r#type: "number",
                            min: "1",
                            placeholder: t(language, "vault.coupons.unlimited").to_string(),
                            value: "{new_coupon_max_redemptions.read()}",
                            oninput: move |evt| new_coupon_max_redemptions.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.coupons.allowed_tiers") } }
                        input {
                            id: "vault-coupon-new-allowed-tiers",
                            class: "form-control",
                            r#type: "text",
                            placeholder: "basic,pro,advanced",
                            value: "{new_coupon_allowed_tiers.read()}",
                            oninput: move |evt| new_coupon_allowed_tiers.set(evt.value()),
                        }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                        input {
                            id: "vault-coupon-new-active",
                            r#type: "checkbox",
                            checked: *new_coupon_active.read(),
                            onclick: move |_| {
                                let current = *new_coupon_active.read();
                                new_coupon_active.set(!current);
                            },
                        }
                        span { style: "color: var(--text-muted);", { t(language, "vault.status.active") } }
                    }
                    div { style: "display: flex; gap: 0.5rem; padding-top: 1.5rem;",
                        button {
                            id: "vault-coupon-add-btn",
                            class: "btn btn-primary-custom",
                            onclick: create_coupon_action,
                            { t(language, "vault.coupons.add") }
                        }
                    }
                }
                div { id: "vault-coupon-list",
                    if *coupon_loading.read() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.coupons.loading") } }
                    } else if coupons.read().is_empty() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.coupons.empty") } }
                    } else {
                        div { style: "display: grid; gap: 0.75rem;",
                            {coupons.read().iter().cloned().map(|coupon| {
                                let code = coupon.code.clone();
                                let code_for_discount = code.clone();
                                let code_for_active = code.clone();
                                let code_for_valid = code.clone();
                                let code_for_max = code.clone();
                                let code_for_tiers = code.clone();
                                let code_for_save = code.clone();
                                let code_for_delete = code.clone();
                                let current_discount = coupon.discount_percent;
                                let current_active = coupon.active;
                                let current_valid_until_input = coupon
                                    .valid_until
                                    .as_deref()
                                    .map(format_datetime_for_input)
                                    .unwrap_or_default();
                                let current_max = coupon
                                    .max_redemptions
                                    .map(|v| v.to_string())
                                    .unwrap_or_default();
                                let current_tiers_csv = coupon.allowed_tiers.join(",");
                                let times_redeemed = coupon.times_redeemed;
                                rsx! {
                                    div { style: "display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: end; border: 1px solid var(--border-color); border-radius: 10px; padding: 0.75rem;",
                                        div { style: "min-width: 160px; font-weight: 700; color: var(--text-light);", "{coupon.code}" }
                                        div { style: "display: flex; align-items: center; gap: 0.5rem;",
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.coupons.discount_pct") } }
                                            input {
                                                class: "form-control",
                                                r#type: "number",
                                                min: "1",
                                                max: "100",
                                                value: "{current_discount}",
                                                oninput: move |evt| {
                                                    if let Ok(value) = evt.value().parse::<i32>() {
                                                        set_coupon_discount(code_for_discount.clone(), value);
                                                    }
                                                },
                                                style: "width: 90px;",
                                            }
                                        }
                                        div { style: "display: flex; flex-direction: column; gap: 0.25rem;",
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.coupons.valid_until_utc") } }
                                            input {
                                                class: "form-control",
                                                r#type: "datetime-local",
                                                value: "{current_valid_until_input}",
                                                oninput: move |evt| set_coupon_valid_until(code_for_valid.clone(), evt.value()),
                                                style: "min-width: 200px;",
                                            }
                                        }
                                        div { style: "display: flex; flex-direction: column; gap: 0.25rem;",
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", {format!("{} ({} {})", t(language, "vault.coupons.max_redemptions_short"), times_redeemed, t(language, "vault.coupons.used"))} }
                                            input {
                                                class: "form-control",
                                                r#type: "number",
                                                min: "1",
                                                placeholder: t(language, "vault.coupons.unlimited").to_string(),
                                                value: "{current_max}",
                                                oninput: move |evt| set_coupon_max_redemptions(code_for_max.clone(), evt.value()),
                                                style: "width: 110px;",
                                            }
                                        }
                                        div { style: "display: flex; flex-direction: column; gap: 0.25rem; flex: 1; min-width: 220px;",
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.coupons.allowed_tiers_short") } }
                                            input {
                                                class: "form-control",
                                                r#type: "text",
                                                placeholder: "basic,pro,...",
                                                value: "{current_tiers_csv}",
                                                oninput: move |evt| set_coupon_allowed_tiers(code_for_tiers.clone(), evt.value()),
                                            }
                                        }
                                        div { style: "display: flex; align-items: center; gap: 0.5rem;",
                                            input {
                                                r#type: "checkbox",
                                                checked: current_active,
                                                onclick: move |_| set_coupon_active(code_for_active.clone(), !current_active),
                                            }
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.status.active") } }
                                        }
                                        div { style: "display: flex; gap: 0.5rem;",
                                            button {
                                                class: "btn btn-outline-custom",
                                                onclick: move |_| update_coupon_action(code_for_save.clone()),
                                                { t(language, "vault.common.save") }
                                            }
                                            button {
                                                class: "btn btn-outline-danger",
                                                onclick: move |_| delete_coupon_action(code_for_delete.clone()),
                                                { t(language, "vault.common.remove") }
                                            }
                                        }
                                    }
                                }
                            })}
                        }
                    }
                }
            }

            div { class: "card vault-section-card", id: "reseller-whitelist", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.reseller_wl.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.reseller_wl.description") } }
                if let Some(err) = reseller_whitelist_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                if let Some(status) = reseller_whitelist_status.read().clone() {
                    div { class: "alert alert-success", style: "margin-bottom: 0.75rem;", "{status}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem; align-items: end; margin-bottom: 0.75rem;",
                    input { class: "form-control", r#type: "email", placeholder: "reseller@example.com", value: "{reseller_whitelist_email.read()}", oninput: move |evt| reseller_whitelist_email.set(evt.value()) }
                    input { class: "form-control", r#type: "text", placeholder: t(language, "vault.whitelist.wallet_placeholder").to_string(), value: "{reseller_whitelist_wallet.read()}", oninput: move |evt| reseller_whitelist_wallet.set(evt.value()) }
                    div { style: "display: flex; align-items: center; gap: 0.5rem;",
                        input { r#type: "checkbox", checked: *reseller_whitelist_email_verified.read(), onchange: move |evt| reseller_whitelist_email_verified.set(evt.checked()) }
                        span { style: "color: var(--text-muted);", { t(language, "vault.snapshot.email_verified") } }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem;" ,
                        input { r#type: "checkbox", checked: *reseller_whitelist_wallet_verified.read(), onchange: move |evt| reseller_whitelist_wallet_verified.set(evt.checked()) }
                        span { style: "color: var(--text-muted);", { t(language, "vault.whitelist.wallet_verified") } }
                    }
                    div { style: "display: flex; gap: 0.5rem;" ,
                        button { class: "btn btn-primary-custom", onclick: save_reseller_whitelist, { t(language, "vault.whitelist.save") } }
                        button { class: "btn btn-outline-custom", onclick: refresh_reseller_whitelist, { t(language, "vault.common.refresh") } }
                    }
                }
                if reseller_whitelist.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.reseller_wl.empty") } }
                } else {
                    div { style: "display: grid; gap: 0.5rem;",
                        {reseller_whitelist.read().iter().cloned().map(|entry| {
                            let email_for_delete = entry.email.clone();
                            rsx! {
                                div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; border: 1px solid var(--border-color); border-radius: 10px; padding: 0.75rem;",
                                    div {
                                        div { style: "color: var(--text-light); font-weight: 600;", "{entry.email}" }
                                        div { style: "color: var(--text-muted); font-size: 0.9rem;", "{entry.crypto_wallet.clone().unwrap_or_else(|| t(language, \"vault.whitelist.no_wallet\").to_string())}" }
                                        div { style: "color: var(--text-muted); font-size: 0.85rem;", "email_verified={entry.email_verified} wallet_verified={entry.wallet_verified}" }
                                    }
                                    button { class: "btn btn-outline-danger", onclick: move |_| delete_reseller_whitelist(email_for_delete.clone()), { t(language, "vault.common.delete") } }
                                }
                            }
                        })}
                    }
                }
            }

            div { class: "card vault-section-card", id: "affiliate-owed-by-coin", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "Affiliate balance owed by coin" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Total unpaid affiliate earnings grouped by payout coin — the float you need to hold to pay everyone out. Net of chargeback/refund reversals and committed withdrawals." }
                if let Some(err) = affiliate_owed_by_coin_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "margin-bottom: 0.75rem;",
                    button { class: "btn btn-outline-custom", onclick: refresh_affiliate_owed_by_coin, { t(language, "vault.common.refresh") } }
                }
                if affiliate_owed_by_coin.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", "Nothing owed right now." }
                } else {
                    table { style: "width: 100%; border-collapse: collapse; color: var(--text-light);",
                        thead {
                            tr { style: "text-align: left; color: var(--text-muted); font-size: 0.85rem;",
                                th { style: "padding: 0.3rem;", "Coin" }
                                th { style: "padding: 0.3rem;", "Affiliates" }
                                th { style: "padding: 0.3rem;", "Owed" }
                            }
                        }
                        tbody {
                            {affiliate_owed_by_coin.read().iter().cloned().map(|row| rsx! {
                                tr { style: "border-top: 1px solid var(--border-color);",
                                    td { style: "padding: 0.3rem; font-weight: 600;", "{row.coin}" }
                                    td { style: "padding: 0.3rem;", "{row.affiliates}" }
                                    td { style: "padding: 0.3rem;", "{format_money((row.owed_cents as f64) / 100.0)}" }
                                }
                            })}
                        }
                    }
                }
            }

            div { class: "card vault-section-card", id: "affiliate-whitelist", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.affiliate_wl.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.affiliate_wl.description") } }
                if let Some(err) = affiliate_whitelist_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                if let Some(status) = affiliate_whitelist_status.read().clone() {
                    div { class: "alert alert-success", style: "margin-bottom: 0.75rem;", "{status}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem; align-items: end; margin-bottom: 0.75rem;",
                    input { class: "form-control", r#type: "email", placeholder: "affiliate@example.com", value: "{affiliate_whitelist_email.read()}", oninput: move |evt| affiliate_whitelist_email.set(evt.value()) }
                    input { class: "form-control", r#type: "text", placeholder: t(language, "vault.whitelist.wallet_placeholder").to_string(), value: "{affiliate_whitelist_wallet.read()}", oninput: move |evt| affiliate_whitelist_wallet.set(evt.value()) }
                    input { class: "form-control", r#type: "text", placeholder: "Payout coin (e.g. USDT)", value: "{affiliate_whitelist_coin.read()}", oninput: move |evt| affiliate_whitelist_coin.set(evt.value()) }
                    div { style: "display: flex; align-items: center; gap: 0.5rem;" ,
                        input { r#type: "checkbox", checked: *affiliate_whitelist_email_verified.read(), onchange: move |evt| affiliate_whitelist_email_verified.set(evt.checked()) }
                        span { style: "color: var(--text-muted);", { t(language, "vault.snapshot.email_verified") } }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem;" ,
                        input { r#type: "checkbox", checked: *affiliate_whitelist_wallet_verified.read(), onchange: move |evt| affiliate_whitelist_wallet_verified.set(evt.checked()) }
                        span { style: "color: var(--text-muted);", { t(language, "vault.whitelist.wallet_verified") } }
                    }
                    div { style: "display: flex; gap: 0.5rem;" ,
                        button { class: "btn btn-primary-custom", onclick: save_affiliate_whitelist, { t(language, "vault.whitelist.save") } }
                        button { class: "btn btn-outline-custom", onclick: refresh_affiliate_whitelist, { t(language, "vault.common.refresh") } }
                    }
                }
                if affiliate_whitelist.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.affiliate_wl.empty") } }
                } else {
                    div { style: "display: grid; gap: 0.5rem;",
                        {affiliate_whitelist.read().iter().cloned().map(|entry| {
                            let email_for_delete = entry.email.clone();
                            rsx! {
                                div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; border: 1px solid var(--border-color); border-radius: 10px; padding: 0.75rem;",
                                    div {
                                        div { style: "color: var(--text-light); font-weight: 600;", "{entry.email}" }
                                        div { style: "color: var(--text-muted); font-size: 0.9rem;", "{entry.crypto_wallet.clone().unwrap_or_else(|| t(language, \"vault.whitelist.no_wallet\").to_string())}" }
                                        div { style: "color: var(--text-muted); font-size: 0.85rem;", "coin={entry.payout_coin.clone().unwrap_or_else(|| \"—\".to_string())} email_verified={entry.email_verified} wallet_verified={entry.wallet_verified}" }
                                    }
                                    button { class: "btn btn-outline-danger", onclick: move |_| delete_affiliate_whitelist(email_for_delete.clone()), { t(language, "vault.common.delete") } }
                                }
                            }
                        })}
                    }
                }
            }

            // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
            // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
            // div { class: "card vault-section-card", id: "resellers", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                // h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.reseller_pricing.title") } }
                // p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.reseller_pricing.description") } }
                // if let Some(err) = reseller_pricing_error.read().clone() {
                    // div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                // }
                // if let Some(status) = reseller_pricing_status.read().clone() {
                    // div { class: "alert alert-success", style: "margin-bottom: 0.75rem;", "{status}" }
                // }
                // div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem; align-items: end;",
                    // div {
                        // label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_pricing.basic") } }
                        // input {
                            // class: "form-control",
                            // r#type: "number",
                            // min: "1",
                            // value: "{reseller_basic_price.read()}",
                            // oninput: move |evt| reseller_basic_price.set(evt.value()),
                        // }
                    // }
                    // div {
                        // label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_pricing.pro") } }
                        // input {
                            // class: "form-control",
                            // r#type: "number",
                            // min: "1",
                            // value: "{reseller_pro_price.read()}",
                            // oninput: move |evt| reseller_pro_price.set(evt.value()),
                        // }
                    // }
                    // div {
                        // label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_pricing.advanced") } }
                        // input {
                            // class: "form-control",
                            // r#type: "number",
                            // min: "1",
                            // value: "{reseller_advanced_price.read()}",
                            // oninput: move |evt| reseller_advanced_price.set(evt.value()),
                        // }
                    // }
                    // div {
                        // label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_pricing.vip") } }
                        // input {
                            // class: "form-control",
                            // r#type: "number",
                            // min: "1",
                            // value: "{reseller_vip_price.read()}",
                            // oninput: move |evt| reseller_vip_price.set(evt.value()),
                        // }
                    // }
                    // div {
                        // label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_pricing.fund") } }
                        // input {
                            // class: "form-control",
                            // r#type: "number",
                            // min: "1",
                            // value: "{reseller_fund_price.read()}",
                            // oninput: move |evt| reseller_fund_price.set(evt.value()),
                        // }
                    // }
                    // div {
                        // label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_pricing.enterprise") } }
                        // input {
                            // class: "form-control",
                            // r#type: "number",
                            // min: "1",
                            // value: "{reseller_enterprise_price.read()}",
                            // oninput: move |evt| reseller_enterprise_price.set(evt.value()),
                        // }
                    // }
                    // div {
                        // label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_pricing.bulk_tiers") } }
                        // input {
                            // class: "form-control",
                            // r#type: "text",
                            // placeholder: "5:5,10:10,25:15,50:20",
                            // value: "{reseller_discount_tiers.read()}",
                            // oninput: move |evt| reseller_discount_tiers.set(evt.value()),
                        // }
                    // }
                    // div { style: "display: flex; gap: 0.5rem; padding-top: 1.5rem;",
                        // button {
                            // class: "btn btn-primary-custom",
                            // onclick: save_reseller_pricing,
                            // { t(language, "vault.reseller_pricing.save") }
                        // }
                    // }
                // }
                // if let Some(config) = reseller_pricing.read().clone() {
                    // p { style: "color: var(--text-muted); margin: 0.75rem 0 0;", {format!("{} {}", t(language, "vault.common.last_updated"), config.updated_at.clone().unwrap_or_else(|| "-".to_string()))} }
                // }
            // }

            div { class: "card vault-section-card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.reseller_perf.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.reseller_perf.description") } }
                if let Some(err) = reseller_performance_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; align-items: end; margin-bottom: 0.75rem;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_perf.sort_by") } }
                        select {
                            class: "form-control",
                            value: "{reseller_sort_by.read()}",
                            onchange: move |evt| reseller_sort_by.set(evt.value()),
                            option { value: "score", { t(language, "vault.reseller_perf.sort_score") } }
                            option { value: "sold", { t(language, "vault.reseller_perf.sort_sold") } }
                            option { value: "conversions", { t(language, "vault.reseller_perf.sort_conversions") } }
                            option { value: "sales", { t(language, "vault.reseller_perf.sort_sales") } }
                            option { value: "licenses", { t(language, "vault.reseller_perf.sort_licenses") } }
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.reseller_perf.order") } }
                        select {
                            class: "form-control",
                            value: "{reseller_sort_order.read()}",
                            onchange: move |evt| reseller_sort_order.set(evt.value()),
                            option { value: "desc", { t(language, "vault.reseller_perf.desc") } }
                            option { value: "asc", { t(language, "vault.reseller_perf.asc") } }
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem; padding-top: 1.5rem;",
                        button {
                            class: "btn btn-outline-custom",
                            onclick: refresh_reseller_performance,
                            { t(language, "vault.common.refresh") }
                        }
                    }
                }
                if *reseller_performance_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.reseller_perf.loading") } }
                } else if reseller_performance.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.reseller_perf.empty") } }
                } else {
                    {
                        let perf_bars: Vec<BarDatum> = reseller_performance
                            .read()
                            .iter()
                            .take(20)
                            .map(|r| BarDatum { label: r.username.clone(), value: r.total_conversions as f64 })
                            .collect();
                        rsx! {
                            div { style: "margin-bottom: 0.85rem;",
                                BarChartSvg { bars: perf_bars, title: Some("Conversions by reseller (top 20)".to_string()), height: Some(190) }
                            }
                        }
                    }
                    div { style: "overflow-x: auto;",
                        table { class: "table table-dark table-striped", style: "margin: 0;",
                            thead {
                                tr {
                                    th { { t(language, "vault.reseller_perf.col_reseller") } }
                                    th { { t(language, "vault.field.email") } }
                                    th { { t(language, "vault.reseller_perf.col_approved") } }
                                    th { { t(language, "vault.reseller_perf.col_score") } }
                                    th { { t(language, "vault.reseller_perf.col_conversions") } }
                                    th { { t(language, "vault.reseller_perf.col_sold") } }
                                    th { { t(language, "vault.reseller_perf.col_sales") } }
                                    th { { t(language, "vault.reseller_perf.col_licenses") } }
                                }
                            }
                            tbody {
                                for row in reseller_performance.read().iter().take(100) {
                                    tr {
                                        td { "{row.username}" }
                                        td { "{row.email}" }
                                        td { if row.approved { { t(language, "vault.common.yes") } } else { { t(language, "vault.common.no") } } }
                                        td { "{row.conversion_score}" }
                                        td { "{row.total_conversions}" }
                                        td { "${format_cents(row.total_sold_cents)}" }
                                        td { "{row.total_sales_count}" }
                                        td { "{row.total_licenses_purchased}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "card vault-section-card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.reseller_sales.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.reseller_sales.description") } }
                if let Some(err) = reseller_sales_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: flex; gap: 0.5rem; margin-bottom: 0.75rem;",
                    button {
                        class: "btn btn-outline-custom",
                        onclick: refresh_reseller_sales,
                        { t(language, "vault.reseller_sales.refresh") }
                    }
                }
                if *reseller_sales_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.reseller_sales.loading") } }
                } else if reseller_sales.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.reseller_sales.empty") } }
                } else {
                    div { style: "overflow-x: auto;",
                        table { class: "table table-dark table-striped", style: "margin: 0;",
                            thead {
                                tr {
                                    th { { t(language, "vault.usercard.created") } }
                                    th { { t(language, "vault.reseller_perf.col_reseller") } }
                                    th { { t(language, "vault.reseller_sales.col_buyer_email") } }
                                    th { { t(language, "vault.reseller_sales.col_type") } }
                                    th { { t(language, "vault.reseller_sales.col_amount") } }
                                    th { { t(language, "vault.reseller_sales.col_payout_pct") } }
                                    th { { t(language, "vault.reseller_sales.col_payout") } }
                                }
                            }
                            tbody {
                                for row in reseller_sales.read().iter().take(200) {
                                    tr {
                                        td { "{row.created_at}" }
                                        td { "{row.reseller_id}" }
                                        td { "{row.user_email.clone().unwrap_or_else(|| \"-\".to_string())}" }
                                        td { "{row.sale_type}" }
                                        td { "${format_cents(row.amount_cents)}" }
                                        td { "{row.payout_percent}" }
                                        td { "${format_cents(row.payout_cents)}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            }

            div { class: "vault-tab-panel", role: "tabpanel", hidden: *active_console_tab.read() != "operations",
            div { class: "card vault-section-card", id: "content", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.blog.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.blog.description") } }
                p { id: "vault-blog-status", style: "display: none; margin: 0 0 0.75rem;" }
                if let Some(err) = blog_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: grid; gap: 0.75rem; margin-bottom: 1rem; padding: 0.9rem; border: 1px solid var(--border-color); border-radius: 14px; background: rgba(255,255,255,0.02);",
                    div { style: "display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; justify-content: space-between;",
                        div {
                            h5 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.blog.new_post") } }
                            p { style: "color: var(--text-muted); margin: 0.2rem 0 0;", { t(language, "vault.blog.new_post_hint") } }
                        }
                    }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem;",
                        input {
                            id: "vault-blog-new-slug",
                            class: "form-control",
                            r#type: "text",
                            placeholder: t(language, "vault.blog.ph_slug").to_string(),
                            value: "{new_post_slug.read()}",
                            oninput: move |evt| new_post_slug.set(evt.value()),
                        }
                        input {
                            id: "vault-blog-new-title",
                            class: "form-control",
                            r#type: "text",
                            placeholder: t(language, "vault.blog.ph_title").to_string(),
                            value: "{new_post_title.read()}",
                            oninput: move |evt| new_post_title.set(evt.value()),
                        }
                        input {
                            id: "vault-blog-new-image",
                            class: "form-control",
                            r#type: "text",
                            placeholder: t(language, "vault.blog.ph_image").to_string(),
                            value: "{new_post_image.read()}",
                            oninput: move |evt| new_post_image.set(evt.value()),
                        }
                    }
                    textarea {
                        id: "vault-blog-new-excerpt",
                        class: "form-control",
                        rows: "3",
                        placeholder: t(language, "vault.blog.ph_excerpt").to_string(),
                        value: "{new_post_excerpt.read()}",
                        oninput: move |evt| new_post_excerpt.set(evt.value()),
                    }
                    textarea {
                        id: "vault-blog-new-content",
                        class: "form-control",
                        rows: "5",
                        placeholder: t(language, "vault.blog.ph_content").to_string(),
                        value: "{new_post_content.read()}",
                        oninput: move |evt| new_post_content.set(evt.value()),
                    }
                    p { style: "color: var(--text-muted); margin: 0; font-size: 0.9rem;", { t(language, "vault.blog.rich_text_hint") } }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.75rem; align-items: center;",
                        input {
                            id: "vault-blog-new-tags",
                            class: "form-control",
                            r#type: "text",
                            placeholder: t(language, "vault.blog.ph_tags").to_string(),
                            value: "{new_post_tags.read()}",
                            oninput: move |evt| new_post_tags.set(evt.value()),
                        }
                        div { style: "display: flex; align-items: center; gap: 0.5rem;",
                            input {
                                id: "vault-blog-new-published",
                                r#type: "checkbox",
                                checked: *new_post_published.read(),
                                onclick: move |_| {
                                    let current = *new_post_published.read();
                                    new_post_published.set(!current);
                                },
                            }
                            span { style: "color: var(--text-muted);", { t(language, "vault.blog.published") } }
                        }
                        button {
                            id: "vault-blog-add-btn",
                            class: "btn btn-primary-custom",
                            onclick: create_blog_post_action,
                            { t(language, "vault.blog.add_post") }
                        }
                    }
                }
                div { style: "display: grid; gap: 0.75rem; margin-bottom: 1rem; padding: 0.9rem; border: 1px solid var(--border-color); border-radius: 14px; background: rgba(255,255,255,0.02);",
                    div { style: "display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; justify-content: space-between;",
                        div {
                            h5 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.blog.library") } }
                            p { id: "vault-blog-count", style: "color: var(--text-muted); margin: 0.2rem 0 0;", {format!("{} {} {} {}, {} {}", filtered_blog_posts.len(), t(language, "vault.botworkspace.count_of"), blog_posts.read().len(), t(language, "vault.workspace.shown_suffix"), published_blog_post_count, t(language, "vault.blog.published_lower"))} }
                        }
                        button {
                            id: "vault-blog-refresh-btn",
                            class: "btn btn-outline-custom",
                            onclick: refresh_blog_posts_action,
                            { t(language, "vault.blog.refresh") }
                        }
                    }
                    div { style: "display: grid; grid-template-columns: minmax(260px, 2fr) minmax(180px, 1fr); gap: 0.75rem;",
                        input {
                            id: "vault-blog-search",
                            class: "form-control",
                            r#type: "text",
                            placeholder: t(language, "vault.blog.search_placeholder").to_string(),
                            value: "{blog_search_query.read()}",
                            oninput: move |evt| blog_search_query.set(evt.value()),
                        }
                        select {
                            id: "vault-blog-filter",
                            class: "form-select",
                            value: "{blog_filter_mode.read()}",
                            onchange: move |evt| blog_filter_mode.set(evt.value()),
                            option { value: "all", { t(language, "vault.blog.filter_all") } }
                            option { value: "published", { t(language, "vault.blog.published") } }
                            option { value: "drafts", { t(language, "vault.blog.filter_drafts") } }
                        }
                    }
                }
                div { id: "vault-blog-list",
                    if *blog_loading.read() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.blog.loading") } }
                    } else if !blog_library_revealed {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.blog.hidden_hint") } }
                    } else if blog_posts.read().is_empty() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.blog.empty") } }
                    } else if filtered_blog_posts.is_empty() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.blog.no_match") } }
                    } else {
                        div { style: "display: grid; grid-template-columns: minmax(240px, 0.9fr) minmax(0, 1.5fr); gap: 1rem; align-items: start;",
                            div { style: "display: grid; gap: 0.55rem;",
                                {filtered_blog_posts.iter().cloned().map(|post| {
                                    let slug = post.slug.clone();
                                    let is_selected = selected_blog_post
                                        .as_ref()
                                        .map(|selected| selected.slug == post.slug)
                                        .unwrap_or(false);
                                    rsx!(
                                        button {
                                            key: "{post.slug}",
                                            class: "btn",
                                            style: format!(
                                                "text-align: left; border-radius: 14px; padding: 0.85rem 0.95rem; border: 1px solid {}; background: {};",
                                                if is_selected { "rgba(0, 178, 252, 0.245)" } else { "var(--border-color)" },
                                                if is_selected { "rgba(0, 178, 252, 0.07)" } else { "rgba(255,255,255,0.015)" },
                                            ),
                                            onclick: {
                                                to_owned![selected_blog_slug];
                                                move |_| selected_blog_slug.set(slug.clone())
                                            },
                                            div { style: "display: flex; justify-content: space-between; gap: 0.75rem; align-items: center;",
                                                span { style: "color: var(--text-light); font-weight: 600;", "{post.title}" }
                                                span { style: "color: var(--text-muted); font-size: 0.8rem;", if post.published { { t(language, "vault.blog.published") } } else { { t(language, "vault.blog.draft") } } }
                                            }
                                            div { style: "color: var(--text-muted); font-size: 0.82rem; margin-top: 0.2rem;", "{post.slug}" }
                                        }
                                    )
                                })}
                            }
                            match selected_blog_post.clone() {
                                Some(post) => {
                                    let slug = post.slug.clone();
                                    let slug_for_title = slug.clone();
                                    let slug_for_excerpt = slug.clone();
                                    let slug_for_content = slug.clone();
                                    let slug_for_tags = slug.clone();
                                    let slug_for_image = slug.clone();
                                    let slug_for_publish = slug.clone();
                                    let slug_for_save = slug.clone();
                                    let slug_for_delete = slug.clone();
                                    let tags_value = post.tags.join(", ");
                                    rsx!(
                                        div { style: "border: 1px solid var(--border-color); border-radius: 14px; padding: 1rem; display: grid; gap: 0.7rem; background: rgba(255,255,255,0.015);",
                                            div { style: "display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; justify-content: space-between;",
                                                div {
                                                    h5 { style: "color: var(--text-light); margin: 0;", "{post.title}" }
                                                    p { style: "color: var(--text-muted); margin: 0.2rem 0 0;", "{post.slug}" }
                                                }
                                                span { style: "color: var(--text-muted); font-size: 0.85rem;", if post.published { { t(language, "vault.blog.published") } } else { { t(language, "vault.blog.draft") } } }
                                            }
                                            input {
                                                class: "form-control",
                                                r#type: "text",
                                                value: "{post.title}",
                                                oninput: move |evt| set_blog_post_field(slug_for_title.clone(), "title", evt.value()),
                                            }
                                            textarea {
                                                class: "form-control",
                                                rows: "3",
                                                value: "{post.excerpt}",
                                                oninput: move |evt| set_blog_post_field(slug_for_excerpt.clone(), "excerpt", evt.value()),
                                            }
                                            textarea {
                                                class: "form-control",
                                                rows: "8",
                                                value: "{post.content}",
                                                oninput: move |evt| set_blog_post_field(slug_for_content.clone(), "content", evt.value()),
                                            }
                                            input {
                                                class: "form-control",
                                                r#type: "text",
                                                placeholder: t(language, "vault.blog.ph_cover").to_string(),
                                                value: "{post.image_url.clone().unwrap_or_default()}",
                                                oninput: move |evt| set_blog_post_field(slug_for_image.clone(), "image_url", evt.value()),
                                            }
                                            p { style: "color: var(--text-muted); margin: 0; font-size: 0.9rem;", { t(language, "vault.blog.cover_hint") } }
                                            input {
                                                class: "form-control",
                                                r#type: "text",
                                                placeholder: t(language, "vault.blog.ph_tags").to_string(),
                                                value: "{tags_value}",
                                                oninput: move |evt| set_blog_post_field(slug_for_tags.clone(), "tags", evt.value()),
                                            }
                                            div { style: "display: flex; align-items: center; gap: 0.5rem;",
                                                input {
                                                    r#type: "checkbox",
                                                    checked: post.published,
                                                    onclick: move |_| set_blog_post_published(slug_for_publish.clone(), !post.published),
                                                }
                                                span { style: "color: var(--text-muted);", { t(language, "vault.blog.published") } }
                                            }
                                            div { style: "display: flex; gap: 0.5rem;",
                                                button {
                                                    class: "btn btn-outline-custom",
                                                    onclick: move |_| update_blog_post_action(slug_for_save.clone()),
                                                    { t(language, "vault.common.save") }
                                                }
                                                button {
                                                    class: "btn btn-outline-danger",
                                                    onclick: move |_| delete_blog_post_action(slug_for_delete.clone()),
                                                    { t(language, "vault.common.delete") }
                                                }
                                            }
                                        }
                                    )
                                }
                                None => rsx!(
                                    div { style: "border: 1px dashed var(--border-color); border-radius: 14px; padding: 1rem; color: var(--text-muted);",
                                        { t(language, "vault.blog.choose_post") }
                                    }
                                ),
                            }
                        }
                    }
                }
            }

            div { class: "card vault-section-card", id: "metrics", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.metrics.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.metrics.description") } }
                if let Some(err) = business_metrics_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                if let Some(status) = business_metrics_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-bottom: 1rem;",
                    button { class: "btn btn-outline-custom", onclick: refresh_business_metrics_action, { t(language, "vault.metrics.refresh") } }
                }
                if *business_metrics_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.metrics.loading") } }
                } else if business_metrics.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.metrics.empty") } }
                } else {
                    div { style: "display: grid; gap: 0.75rem;",
                        {business_metrics.read().iter().cloned().map(|metric| {
                            let tier_summary = format_tier_purchases(&metric.tier_purchases);
                            let total_purchases = total_tier_purchases(&metric.tier_purchases);
                            let trial_conversion_rate =
                                safe_ratio_percent(metric.trials_converted, metric.trials_started);
                            let net_collection_rate = safe_money_ratio(metric.revenue_net, metric.revenue_gross)
                                .map(|value| value * 100.0);
                            let refund_rate = safe_money_ratio(
                                metric.refunds + metric.chargebacks,
                                metric.revenue_gross,
                            )
                            .map(|value| value * 100.0);
                            let arpa = if metric.active_subscriptions > 0 {
                                Some(metric.revenue_net / metric.active_subscriptions as f64)
                            } else {
                                None
                            };
                            let net_subscriber_change = metric.new_subscriptions
                                + metric.reactivated_subscriptions
                                - metric.canceled_subscriptions;
                            rsx! {
                                div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.9rem; display: grid; gap: 0.6rem;",
                                    div { style: "display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 0.5rem;",
                                        div { style: "font-weight: 700; color: var(--text-light);", "{metric.month}" }
                                        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                            if let Some(updated_at) = metric.updated_at.clone() {
                                                span { style: "color: var(--text-muted); font-size: 0.85rem;", {format!("{} {}", t(language, "vault.metrics.updated"), updated_at)} }
                                            }
                                        }
                                    }
                                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 0.5rem;",
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.revenue") } }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{format_money(metric.revenue_gross)} / {format_money(metric.revenue_net)}" }
                                            if let Some(net_collection_rate) = net_collection_rate {
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} {}", t(language, "vault.metrics.collection_rate"), format_percent(net_collection_rate))} }
                                            }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.mrr_arr") } }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{format_money(metric.mrr)} / {format_money(metric.arr)}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.churn_rate") } }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{format_percent(metric.churn_rate)}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.active_subs") } }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{metric.active_subscriptions}" }
                                            if let Some(arpa) = arpa {
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} {}", t(language, "vault.metrics.net_rev_per_sub"), format_money(arpa))} }
                                            }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.new_canceled_net") } }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{metric.new_subscriptions} / {metric.canceled_subscriptions} / {net_subscriber_change}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.reactivated") } }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{metric.reactivated_subscriptions}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.trials_start_convert") } }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{metric.trials_started} / {metric.trials_converted}" }
                                            if let Some(trial_conversion_rate) = trial_conversion_rate {
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} {}", t(language, "vault.metrics.trial_conversion"), format_percent(trial_conversion_rate))} }
                                            }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.refunds_chargebacks") } }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{format_money(metric.refunds)} / {format_money(metric.chargebacks)}" }
                                            if let Some(refund_rate) = refund_rate {
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} {}", t(language, "vault.metrics.revenue_lost"), format_percent(refund_rate))} }
                                            }
                                        }
                                        if let Some(arpu) = metric.arpu {
                                            div {
                                                span { style: "color: var(--text-muted); font-size: 0.85rem;", "ARPU" }
                                                div { style: "color: var(--text-light); font-weight: 600;", "{format_money(arpu)}" }
                                            }
                                        }
                                        if let Some(ltv) = metric.ltv {
                                            div {
                                                span { style: "color: var(--text-muted); font-size: 0.85rem;", "LTV" }
                                                div { style: "color: var(--text-light); font-weight: 600;", "{format_money(ltv)}" }
                                            }
                                        }
                                        if let Some(gross_margin) = metric.gross_margin {
                                            div {
                                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.gross_margin") } }
                                                div { style: "color: var(--text-light); font-weight: 600;", "{format_percent(gross_margin)}" }
                                            }
                                        }
                                    }
                                    if !tier_summary.is_empty() {
                                        div { style: "color: var(--text-muted); font-size: 0.85rem;", {format!("{} ({}): {}", t(language, "vault.metrics.tier_purchases"), total_purchases, tier_summary)} }
                                    }
                                    if let Some(notes) = metric.notes.clone() {
                                        div { style: "color: var(--text-light); font-size: 0.9rem;", "{notes}" }
                                    }
                                }
                            }
                        })}
                    }
                }
            }

            }

            div { class: "vault-tab-panel", role: "tabpanel", hidden: *active_console_tab.read() != "subscriptions",
            div { class: "card vault-section-card vault-subscription-dashboard", id: "analytics", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.analytics.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.analytics.description") } }
                div { class: "vault-analytics-highlight",
                    span { "↗" }
                    span { strong { "Progression view" } " — compare recurring revenue, subscriber movement, churn, and retention month by month." }
                }
                if let Some(err) = analytics_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-bottom: 1rem;",
                    button { class: "btn btn-outline-custom", onclick: load_analytics_action, { t(language, "vault.analytics.load") } }
                }
                if *analytics_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.analytics.computing") } }
                } else if let Some(data) = analytics.read().clone() {
                    div { style: "display: grid; gap: 1rem;",
                        // Headline snapshot cards
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.5rem;",
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.active_paying") } }
                                div { style: "color: var(--text-light); font-weight: 700; font-size: 1.2rem;", "{data.snapshot.active_paying}" }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.metrics.mrr_arr") } }
                                div { style: "color: var(--text-light); font-weight: 700;", "{format_money((data.snapshot.mrr_cents as f64) / 100.0)} / {format_money((data.snapshot.arr_cents as f64) / 100.0)}" }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.arpu") } }
                                div { style: "color: var(--text-light); font-weight: 700;", "{format_money((data.snapshot.arpu_cents as f64) / 100.0)}" }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.new_customers_30d") } }
                                div { style: "color: var(--text-light); font-weight: 700; font-size: 1.2rem;", "{data.snapshot.new_customers_30d}" }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.churned_30d") } }
                                div { style: "color: var(--text-light); font-weight: 700; font-size: 1.2rem;", "{data.snapshot.churned_30d}" }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.new_signups_30d") } }
                                div { style: "color: var(--text-light); font-weight: 700; font-size: 1.2rem;", "{data.snapshot.new_signups_30d}" }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.total_free_users") } }
                                div { style: "color: var(--text-light); font-weight: 700;", "{data.snapshot.total_users} / {data.snapshot.free_users}" }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.active_trials") } }
                                div { style: "color: var(--text-light); font-weight: 700; font-size: 1.2rem;", "{data.snapshot.active_trials}" }
                            }
                        }

                        // Lifetime & retention
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.5rem;",
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.avg_lifetime_churned") } }
                                {
                                    match data.lifetime.avg_lifetime_days_churned {
                                        Some(days) => {
                                            let text = format!("{:.0} {} ({:.1} {})", days, t(language, "vault.analytics.days"), days / 30.0, t(language, "vault.analytics.months_abbr"));
                                            rsx! { div { style: "color: var(--text-light); font-weight: 600;", "{text}" } }
                                        }
                                        None => rsx! { div { style: "color: var(--text-muted);", { t(language, "vault.analytics.no_churn") } } },
                                    }
                                }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.avg_tenure_active") } }
                                {
                                    match data.lifetime.avg_tenure_days_active {
                                        Some(days) => {
                                            let text = format!("{:.0} {} ({:.1} {})", days, t(language, "vault.analytics.days"), days / 30.0, t(language, "vault.analytics.months_abbr"));
                                            rsx! { div { style: "color: var(--text-light); font-weight: 600;", "{text}" } }
                                        }
                                        None => rsx! { div { style: "color: var(--text-muted);", "—" } },
                                    }
                                }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.estimated_ltv") } }
                                if let Some(ltv) = data.lifetime.ltv_cents {
                                    div { style: "color: var(--text-light); font-weight: 600;", "{format_money((ltv as f64) / 100.0)}" }
                                } else {
                                    div { style: "color: var(--text-muted);", "—" }
                                }
                            }
                            div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;",
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.analytics.trials_start_convert") } }
                                div { style: "color: var(--text-light); font-weight: 600;", "{data.lifetime.trials_started} / {data.lifetime.trials_converted}" }
                                if let Some(rate) = data.lifetime.trial_conversion_rate {
                                    div { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} {}", t(language, "vault.analytics.conversion"), format_percent(rate))} }
                                }
                            }
                        }

                        // Monthly time series
                        if !data.monthly.is_empty() {
                            div {
                                h5 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.analytics.monthly_trend") } }
                                div { style: "overflow-x: auto;",
                                    table { style: "width: 100%; border-collapse: collapse; color: var(--text-light); font-size: 0.85rem;",
                                        thead {
                                            tr { style: "color: var(--text-muted); text-align: right;",
                                                th { style: "text-align: left; padding: 0.3rem;", { t(language, "vault.analytics.col_month") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_new") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_reactivated") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_churned") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_net") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_active") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_churn_pct") } }
                                            }
                                        }
                                        tbody {
                                            {data.monthly.iter().rev().cloned().map(|m| rsx! {
                                                tr { style: "text-align: right; border-top: 1px solid var(--border-color);",
                                                    td { style: "text-align: left; padding: 0.3rem;", "{m.month}" }
                                                    td { style: "padding: 0.3rem;", "{m.new_customers}" }
                                                    td { style: "padding: 0.3rem;", "{m.reactivated}" }
                                                    td { style: "padding: 0.3rem;", "{m.churned}" }
                                                    td { style: "padding: 0.3rem;", "{m.net_change}" }
                                                    td { style: "padding: 0.3rem;", "{m.active_end}" }
                                                    td { style: "padding: 0.3rem;", "{format_percent(m.churn_rate)}" }
                                                }
                                            })}
                                        }
                                    }
                                }
                            }
                        }

                        // Visual charts (additive — reuse the existing structs)
                        {
                            let active_pts: Vec<(f64, f64)> = data
                                .monthly
                                .iter()
                                .enumerate()
                                .map(|(i, m)| (i as f64, m.active_end as f64))
                                .collect();
                            let net_bars: Vec<BarDatum> = data
                                .monthly
                                .iter()
                                .map(|m| BarDatum { label: m.month.clone(), value: m.net_change as f64 })
                                .collect();
                            let churn_pts: Vec<(f64, f64)> = data
                                .monthly
                                .iter()
                                .enumerate()
                                .map(|(i, m)| (i as f64, m.churn_rate))
                                .collect();
                            let tier_slices: Vec<DonutSlice> = data
                                .tier_breakdown
                                .iter()
                                .map(|tr| DonutSlice { label: tr.name.clone(), value: tr.customers as f64, color: None })
                                .collect();
                            let total_paying: i64 = data.tier_breakdown.iter().map(|tr| tr.customers).sum();
                            let source_slices: Vec<DonutSlice> = data
                                .source_breakdown
                                .iter()
                                .map(|s| DonutSlice { label: s.source.clone(), value: s.subscribe_events as f64, color: None })
                                .collect();
                            let acquisition_funnel = vec![
                                FunnelStage { label: "Signups (30d)".to_string(), value: data.snapshot.new_signups_30d as f64 },
                                FunnelStage { label: "New customers (30d)".to_string(), value: data.snapshot.new_customers_30d as f64 },
                                FunnelStage { label: "Active paying".to_string(), value: data.snapshot.active_paying as f64 },
                            ];
                            let trial_funnel = vec![
                                FunnelStage { label: "Trials started".to_string(), value: data.lifetime.trials_started as f64 },
                                FunnelStage { label: "Trials converted".to_string(), value: data.lifetime.trials_converted as f64 },
                            ];
                            rsx! {
                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 0.85rem;",
                                    LineChartSvg { points: active_pts, title: Some("Active customers".to_string()), color: None, height: Some(200), fill_area: Some(true) }
                                    BarChartSvg { bars: net_bars, title: Some("Monthly net change".to_string()), height: Some(200) }
                                    LineChartSvg { points: churn_pts, title: Some("Monthly churn rate (%)".to_string()), color: Some("#ea3943".to_string()), height: Some(200), fill_area: Some(false) }
                                    DonutChartSvg { slices: tier_slices, title: Some("Tier distribution".to_string()), center_label: Some(format!("{}", total_paying)), height: Some(220) }
                                    DonutChartSvg { slices: source_slices, title: Some("Revenue by source (subscribes)".to_string()), center_label: None, height: Some(220) }
                                    FunnelSvg { stages: acquisition_funnel, title: Some("Acquisition funnel (30d)".to_string()), height: Some(180) }
                                    FunnelSvg { stages: trial_funnel, title: Some("Trial funnel".to_string()), height: Some(140) }
                                }
                            }
                        }

                        // Affiliate program analytics (admin view of the whole affiliate program)
                        if let Some(aff) = affiliate_analytics.read().clone() {
                            {
                                let signup_pts: Vec<(f64, f64)> = aff
                                    .monthly
                                    .iter()
                                    .enumerate()
                                    .map(|(i, m)| (i as f64, m.signups as f64))
                                    .collect();
                                let conv_bars: Vec<BarDatum> = aff
                                    .monthly
                                    .iter()
                                    .map(|m| BarDatum { label: m.month.clone(), value: m.conversions as f64 })
                                    .collect();
                                let aff_tier_slices: Vec<DonutSlice> = aff
                                    .tier_breakdown
                                    .iter()
                                    .map(|tr| DonutSlice { label: tr.label.clone(), value: tr.customers as f64, color: None })
                                    .collect();
                                let aff_funnel = vec![
                                    FunnelStage { label: "Signups".to_string(), value: aff.totals.signups as f64 },
                                    FunnelStage { label: "Conversions".to_string(), value: aff.totals.conversions as f64 },
                                    FunnelStage { label: "Active subs".to_string(), value: aff.totals.active_subscriptions as f64 },
                                ];
                                let total_aff_customers: i64 = aff.tier_breakdown.iter().map(|t| t.customers).sum();
                                rsx! {
                                    div { style: "margin-top: 1.5rem; border-top: 1px solid var(--border-color); padding-top: 1rem;",
                                        h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", "Affiliate program" }
                                        // KPI tiles
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.6rem; margin-bottom: 0.85rem;",
                                            div { style: "background: var(--bg-darker); border-radius: 8px; padding: 0.6rem;",
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", "Affiliates (active)" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{aff.totals.total_affiliates} ({aff.totals.active_affiliates})" }
                                            }
                                            div { style: "background: var(--bg-darker); border-radius: 8px; padding: 0.6rem;",
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", "Referred signups" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{aff.totals.signups}" }
                                            }
                                            div { style: "background: var(--bg-darker); border-radius: 8px; padding: 0.6rem;",
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", "Conversions" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{aff.totals.conversions}" }
                                            }
                                            div { style: "background: var(--bg-darker); border-radius: 8px; padding: 0.6rem;",
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", "Conversion rate" }
                                                div { style: "color: var(--text-light); font-weight: 700;", {format!("{:.1}%", aff.totals.conversion_rate * 100.0)} }
                                            }
                                            div { style: "background: var(--bg-darker); border-radius: 8px; padding: 0.6rem;",
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", "Est. referred MRR" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{format_money((aff.totals.revenue_cents as f64) / 100.0)}" }
                                            }
                                        }
                                        // Charts
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 0.85rem;",
                                            LineChartSvg { points: signup_pts, title: Some("Affiliate signups / month".to_string()), color: None, height: Some(200), fill_area: Some(true) }
                                            BarChartSvg { bars: conv_bars, title: Some("Affiliate conversions / month".to_string()), height: Some(200) }
                                            FunnelSvg { stages: aff_funnel, title: Some("Affiliate funnel".to_string()), height: Some(160) }
                                            DonutChartSvg { slices: aff_tier_slices, title: Some("Referred customers by tier".to_string()), center_label: Some(format!("{}", total_aff_customers)), height: Some(220) }
                                        }
                                        // Leaderboard
                                        if !aff.leaderboard.is_empty() {
                                            div { style: "margin-top: 0.85rem; overflow-x: auto;",
                                                h5 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "Top affiliates" }
                                                table { style: "width: 100%; border-collapse: collapse; color: var(--text-light); font-size: 0.85rem;",
                                                    thead {
                                                        tr { style: "color: var(--text-muted); text-align: right;",
                                                            th { style: "text-align: left; padding: 0.3rem;", "Affiliate" }
                                                            th { style: "padding: 0.3rem;", "Signups" }
                                                            th { style: "padding: 0.3rem;", "Conversions" }
                                                            th { style: "padding: 0.3rem;", "Est. MRR" }
                                                        }
                                                    }
                                                    tbody {
                                                        {aff.leaderboard.iter().cloned().map(|row| {
                                                            let who = row.label.clone().unwrap_or_else(|| row.affiliate.clone());
                                                            rsx! {
                                                                tr { style: "text-align: right; border-top: 1px solid var(--border-color);",
                                                                    td { style: "text-align: left; padding: 0.3rem;", title: "{row.affiliate}", "{who}" }
                                                                    td { style: "padding: 0.3rem;", "{row.signups}" }
                                                                    td { style: "padding: 0.3rem;", "{row.conversions}" }
                                                                    td { style: "padding: 0.3rem;", "{format_money((row.revenue_cents as f64) / 100.0)}" }
                                                                }
                                                            }
                                                        })}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Breakdowns
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 1rem;",
                            div {
                                h5 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.analytics.by_tier") } }
                                {data.tier_breakdown.iter().cloned().map(|t| rsx! {
                                    div { style: "display: flex; justify-content: space-between; padding: 0.25rem 0; color: var(--text-light); font-size: 0.85rem;",
                                        span { "{t.name}" }
                                        span { {format!("{} · {}/{}", t.customers, format_money((t.mrr_cents as f64) / 100.0), crate::i18n::t(language, "vault.analytics.per_month_abbr"))} }
                                    }
                                })}
                            }
                            div {
                                h5 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.analytics.by_source") } }
                                {data.source_breakdown.iter().cloned().map(|s| rsx! {
                                    div { style: "display: flex; justify-content: space-between; padding: 0.25rem 0; color: var(--text-light); font-size: 0.85rem;",
                                        span { "{s.source}" }
                                        span { {format!("{} {} · {} {}", s.subscribe_events, t(language, "vault.analytics.subs"), s.cancel_events, t(language, "vault.analytics.cancels"))} }
                                    }
                                })}
                            }
                            div {
                                h5 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.analytics.resellers") } }
                                div { style: "color: var(--text-light); font-size: 0.85rem;",
                                    div { {format!("{} {}", t(language, "vault.analytics.sales"), data.reseller.total_sales)} }
                                    div { {format!("{} {}", t(language, "vault.analytics.revenue"), format_money((data.reseller.revenue_cents as f64) / 100.0))} }
                                    div { {format!("{} {}", t(language, "vault.analytics.active_subscriptions"), data.reseller.active_subscriptions)} }
                                }
                            }
                        }

                        if !data.origin_breakdown.is_empty() {
                            {
                                let origin_mrr_bars: Vec<BarDatum> = data.origin_breakdown.iter().map(|origin| BarDatum {
                                    label: origin.origin.clone(),
                                    value: (origin.mrr_cents as f64) / 100.0,
                                }).collect();
                                let origin_subscription_bars: Vec<BarDatum> = data.origin_breakdown.iter().map(|origin| BarDatum {
                                    label: origin.origin.clone(),
                                    value: origin.active_subscriptions as f64,
                                }).collect();
                                rsx! {
                                    div { style: "margin-top: 0.35rem; border-top: 1px solid var(--border-color); padding-top: 1rem;",
                                        h5 { style: "color: var(--text-light); margin: 0 0 0.25rem;", "Subscription & revenue by origin" }
                                        p { style: "color: var(--text-muted); font-size: 0.84rem; margin: 0 0 0.8rem;", "Origins are captured from a tracked campaign link or a direct registration URL using ?origin=partner_name (or ?utm_source=partner_name)." }
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 0.85rem;",
                                            BarChartSvg { bars: origin_mrr_bars, title: Some("Estimated monthly recurring revenue by origin".to_string()), height: Some(210) }
                                            BarChartSvg { bars: origin_subscription_bars, title: Some("Active subscriptions by origin".to_string()), height: Some(210) }
                                        }
                                        div { style: "overflow-x: auto; margin-top: 0.85rem;",
                                            table { style: "width: 100%; border-collapse: collapse; color: var(--text-light); font-size: 0.85rem;",
                                                thead { tr { style: "color: var(--text-muted); text-align: right;",
                                                    th { style: "text-align: left; padding: 0.35rem;", "Origin" }
                                                    th { style: "padding: 0.35rem;", "Signups" }
                                                    th { style: "padding: 0.35rem;", "Active subscriptions" }
                                                    th { style: "padding: 0.35rem;", "Estimated MRR" }
                                                } }
                                                tbody { {data.origin_breakdown.iter().cloned().map(|origin| rsx! {
                                                    tr { style: "text-align: right; border-top: 1px solid var(--border-color);",
                                                        td { style: "text-align: left; padding: 0.42rem 0.35rem; font-weight: 600;", "{origin.origin}" }
                                                        td { style: "padding: 0.42rem 0.35rem;", "{origin.signups}" }
                                                        td { style: "padding: 0.42rem 0.35rem;", "{origin.active_subscriptions}" }
                                                        td { style: "padding: 0.42rem 0.35rem; color: #99f6e4; font-weight: 700;", "{format_money((origin.mrr_cents as f64) / 100.0)}" }
                                                    }
                                                })} }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Self-reported discovery ("How did you hear about us?")
                        {
                            let discovery = data.discovery.clone();
                            let answered_pct = if discovery.eligible_signups > 0 {
                                format!("{:.0}%", (discovery.responses as f64) * 100.0 / (discovery.eligible_signups as f64))
                            } else {
                                "—".to_string()
                            };
                            let since_label = discovery
                                .since
                                .as_deref()
                                .map(|value| value.chars().take(10).collect::<String>())
                                .unwrap_or_else(|| "—".to_string());
                            let discovery_bars: Vec<BarDatum> = discovery.breakdown.iter().map(|stat| BarDatum {
                                label: discovery_source_label(&stat.source).to_string(),
                                value: stat.signups as f64,
                            }).collect();
                            rsx! {
                                div { style: "margin-top: 0.35rem; border-top: 1px solid var(--border-color); padding-top: 1rem;",
                                    h5 { style: "color: var(--text-light); margin: 0 0 0.25rem;", "How did you hear about us? (self-reported)" }
                                    p { style: "color: var(--text-muted); font-size: 0.84rem; margin: 0 0 0.8rem;",
                                        "{discovery.responses} of {discovery.eligible_signups} new accounts answered ({answered_pct}) since {since_label}. Optional question on the register form. Answers are what people remember, not proof of where they came from: read them next to the tracked origins above, never added to them."
                                    }
                                    if discovery.breakdown.is_empty() {
                                        p { style: "color: var(--text-muted); font-size: 0.85rem; margin: 0;", "No answers yet." }
                                    } else {
                                        BarChartSvg { bars: discovery_bars, title: Some("Signups by self-reported discovery source".to_string()), height: Some(210) }
                                        div { style: "overflow-x: auto; margin-top: 0.85rem;",
                                            table { style: "width: 100%; border-collapse: collapse; color: var(--text-light); font-size: 0.85rem;",
                                                thead { tr { style: "color: var(--text-muted); text-align: right;",
                                                    th { style: "text-align: left; padding: 0.35rem;", "Answer" }
                                                    th { style: "padding: 0.35rem;", "Signups" }
                                                    th { style: "padding: 0.35rem;", "Active subscriptions" }
                                                    th { style: "padding: 0.35rem;", "Estimated MRR" }
                                                } }
                                                tbody { {discovery.breakdown.iter().cloned().map(|stat| rsx! {
                                                    tr { style: "text-align: right; border-top: 1px solid var(--border-color);",
                                                        td { style: "text-align: left; padding: 0.42rem 0.35rem; font-weight: 600;", { discovery_source_label(&stat.source) } }
                                                        td { style: "padding: 0.42rem 0.35rem;", "{stat.signups}" }
                                                        td { style: "padding: 0.42rem 0.35rem;", "{stat.active_subscriptions}" }
                                                        td { style: "padding: 0.42rem 0.35rem; color: #99f6e4; font-weight: 700;", "{format_money((stat.mrr_cents as f64) / 100.0)}" }
                                                    }
                                                })} }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Retention cohorts
                        if !data.lifetime.cohorts.is_empty() {
                            div {
                                h5 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.analytics.retention_cohort") } }
                                {
                                    let retention_bars: Vec<BarDatum> = data
                                        .lifetime
                                        .cohorts
                                        .iter()
                                        .map(|c| BarDatum { label: c.cohort_month.clone(), value: c.retention_rate })
                                        .collect();
                                    rsx! { BarChartSvg { bars: retention_bars, title: Some("Retention by cohort (%)".to_string()), height: Some(190) } }
                                }
                                div { style: "overflow-x: auto; margin-top: 0.6rem;",
                                    table { style: "width: 100%; border-collapse: collapse; color: var(--text-light); font-size: 0.85rem;",
                                        thead {
                                            tr { style: "color: var(--text-muted); text-align: right;",
                                                th { style: "text-align: left; padding: 0.3rem;", { t(language, "vault.analytics.col_cohort") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_customers") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_still_active") } }
                                                th { style: "padding: 0.3rem;", { t(language, "vault.analytics.col_retention_pct") } }
                                            }
                                        }
                                        tbody {
                                            {data.lifetime.cohorts.iter().rev().cloned().map(|c| rsx! {
                                                tr { style: "text-align: right; border-top: 1px solid var(--border-color);",
                                                    td { style: "text-align: left; padding: 0.3rem;", "{c.cohort_month}" }
                                                    td { style: "padding: 0.3rem;", "{c.customers}" }
                                                    td { style: "padding: 0.3rem;", "{c.retained}" }
                                                    td { style: "padding: 0.3rem;", "{format_percent(c.retention_rate)}" }
                                                }
                                            })}
                                        }
                                    }
                                }
                            }
                        }

                        p { style: "color: var(--text-muted); font-size: 0.78rem; margin: 0;", "{data.note}" }
                        p { style: "color: var(--text-muted); font-size: 0.72rem; margin: 0;", {format!("{} {}", t(language, "vault.analytics.generated"), data.generated_at)} }
                    }
                } else {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.analytics.empty_prompt") } }
                }
            }

            }

            div { class: "vault-tab-panel", role: "tabpanel", hidden: *active_console_tab.read() != "growth",
            div { class: "card vault-section-card", id: "qr_codes", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "vault.qr.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.qr.description") } }
                if let Some(err) = qr_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                if let Some(status) = qr_status.read().clone() {
                    div { class: "alert alert-success", style: "margin-bottom: 0.75rem;", "{status}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.75rem; align-items: end; margin-bottom: 1rem;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.qr.campaign_name") } }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: t(language, "vault.qr.ph_campaign").to_string(),
                            value: "{qr_new_name.read()}",
                            oninput: move |evt| qr_new_name.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.qr.target") } }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "/register",
                            value: "{qr_new_target.read()}",
                            oninput: move |evt| qr_new_target.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "vault.qr.custom_code") } }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: t(language, "vault.qr.ph_auto").to_string(),
                            value: "{qr_new_code.read()}",
                            oninput: move |evt| qr_new_code.set(evt.value()),
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem;",
                        button {
                            class: "btn btn-primary-custom",
                            onclick: create_qr_action,
                            { t(language, "vault.qr.create") }
                        }
                        button {
                            class: "btn btn-outline-custom",
                            onclick: load_qr_action,
                            { t(language, "vault.common.refresh") }
                        }
                    }
                }
                if *qr_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.qr.loading") } }
                } else if qr_codes.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.qr.empty") } }
                } else {
                    div { style: "display: grid; gap: 0.75rem;",
                        {qr_codes.read().iter().cloned().map(|qr| {
                            let rate_pct = format!("{:.1}%", qr.conversion_rate * 100.0);
                            let svg_href = vault_api(&format!("qr-codes/{}/svg", qr.code));
                            let download_name = format!("qr-{}.svg", qr.code);
                            let is_open = qr_preview.read().as_deref() == Some(qr.code.as_str());
                            let code_for_toggle = qr.code.clone();
                            let id_for_delete = qr.id.clone();
                            let code_for_label = qr.code.clone();
                            rsx! {
                                div { style: "border: 1px solid var(--border-color); border-radius: 10px; padding: 0.75rem;",
                                    div { style: "display: flex; flex-wrap: wrap; gap: 1rem; align-items: center; justify-content: space-between;",
                                        div { style: "min-width: 200px;",
                                            div { style: "color: var(--text-light); font-weight: 700;", "{qr.name}" }
                                            div { style: "color: var(--text-muted); font-size: 0.82rem;", {format!("{} {} → {}", t(language, "vault.qr.code_label"), code_for_label, qr.target_path)} }
                                            if !qr.is_active {
                                                span { class: "badge badge-warning", { t(language, "vault.qr.inactive") } }
                                            }
                                        }
                                        div { style: "display: flex; gap: 1.25rem; text-align: center;",
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", { t(language, "vault.qr.scans") } }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{qr.scan_count}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", { t(language, "vault.qr.conversions") } }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{qr.conversion_count}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.78rem;", { t(language, "vault.qr.rate") } }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{rate_pct}" }
                                            }
                                        }
                                        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                            button {
                                                class: "btn btn-outline-custom btn-sm",
                                                onclick: move |_| {
                                                    let mut qr_preview = qr_preview;
                                                    if qr_preview.read().as_deref() == Some(code_for_toggle.as_str()) {
                                                        qr_preview.set(None);
                                                    } else {
                                                        qr_preview.set(Some(code_for_toggle.clone()));
                                                    }
                                                },
                                                if is_open { { t(language, "vault.qr.hide") } } else { { t(language, "vault.qr.show") } }
                                            }
                                            a {
                                                class: "btn btn-outline-custom btn-sm",
                                                href: "{svg_href}",
                                                download: "{download_name}",
                                                target: "_blank",
                                                { t(language, "vault.qr.download_svg") }
                                            }
                                            button {
                                                class: "btn btn-outline-danger btn-sm",
                                                onclick: move |_| {
                                                    let id = id_for_delete.clone();
                                                    let mut qr_codes = qr_codes;
                                                    let mut qr_error = qr_error;
                                                    let mut qr_status = qr_status;
                                                    #[cfg(target_arch = "wasm32")]
                                                    spawn_local(async move {
                                                        match delete_qr_code(id).await {
                                                            Ok(()) => {
                                                                qr_status.set(Some(t(language, "vault.qr.deleted").to_string()));
                                                                match fetch_qr_codes().await {
                                                                    Ok(list) => qr_codes.set(list),
                                                                    Err(err) => qr_error.set(Some(err)),
                                                                }
                                                            }
                                                            Err(err) => qr_error.set(Some(err)),
                                                        }
                                                    });
                                                },
                                                { t(language, "vault.common.delete") }
                                            }
                                        }
                                    }
                                    div { style: "margin-top: 0.6rem; display: flex; align-items: center; gap: 0.5rem;",
                                        span { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "vault.qr.link") } }
                                        input {
                                            class: "form-control",
                                            style: "font-size: 0.8rem;",
                                            readonly: true,
                                            value: "{qr.tracking_url}",
                                        }
                                    }
                                    if is_open {
                                        div { style: "margin-top: 0.75rem; background: #fff; display: inline-block; padding: 0.5rem; border-radius: 8px;",
                                            img {
                                                src: "{svg_href}",
                                                alt: t(language, "vault.qr.alt").to_string(),
                                                width: "200",
                                                height: "200",
                                            }
                                        }
                                    }
                                }
                            }
                        })}
                    }
                }
            }

            div { class: "card vault-section-card", id: "marketing_links", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "Marketing links" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;",
                    "Generate trackable campaign links and follow the whole funnel per link: clicks served, people whose browser actually reached the page, signups attributed to the link, and how many of those are paying — with the drop-off at each step, MRR per link and a daily trend. Links are grouped by origin (Google Ads, Facebook, Twitter, …) and rolled up alongside the affiliate and reseller programs."
                }
                if let Some(err) = ml_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                if let Some(status) = ml_status.read().clone() {
                    div { class: "alert alert-success", style: "margin-bottom: 0.75rem;", "{status}" }
                }

                // Create form
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; align-items: end; margin-bottom: 1rem;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Campaign name" }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Spring promo",
                            value: "{ml_new_name.read()}",
                            oninput: move |evt| ml_new_name.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Target" }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "/register",
                            value: "{ml_new_target.read()}",
                            oninput: move |evt| ml_new_target.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Origin / channel" }
                        input {
                            class: "form-control",
                            r#type: "text",
                            list: "ml_origin_suggestions",
                            placeholder: "google_ads",
                            value: "{ml_new_origin.read()}",
                            oninput: move |evt| ml_new_origin.set(evt.value()),
                        }
                        datalist { id: "ml_origin_suggestions",
                            option { value: "google_ads" }
                            option { value: "facebook_ads" }
                            option { value: "instagram" }
                            option { value: "twitter" }
                            option { value: "youtube" }
                            option { value: "tiktok" }
                            option { value: "linkedin" }
                            option { value: "reddit" }
                            option { value: "telegram" }
                            option { value: "newsletter" }
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Medium (optional)" }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "cpc",
                            value: "{ml_new_medium.read()}",
                            oninput: move |evt| ml_new_medium.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Campaign tag (optional)" }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "spring2026",
                            value: "{ml_new_campaign.read()}",
                            oninput: move |evt| ml_new_campaign.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Custom code (optional)" }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "auto-generated",
                            value: "{ml_new_code.read()}",
                            oninput: move |evt| ml_new_code.set(evt.value()),
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem;",
                        button { class: "btn btn-primary-custom", onclick: create_ml_action, "Create" }
                        button { class: "btn btn-outline-custom", onclick: load_ml_action, { t(language, "vault.common.refresh") } }
                    }
                }

                // Account-wide funnel. The headline question this panel answers
                // is "of the people who reached the page, how many converted",
                // so the aggregate funnel and its rates lead, before any
                // per-channel or per-link detail.
                {
                    let totals = ml_overview.read().totals.clone();
                    if totals.click_count == 0 && totals.signup_count == 0 {
                        rsx! {}
                    } else {
                        let stages: Vec<FunnelStage> = totals
                            .funnel
                            .iter()
                            .map(|step| FunnelStage {
                                label: step.label.clone(),
                                value: step.count as f64,
                            })
                            .collect();
                        rsx! {
                            div { style: "margin-bottom: 1rem;",
                                div { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;",
                                    "Funnel — all tracked links"
                                }
                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 0.75rem; align-items: start;",
                                    FunnelSvg {
                                        stages: stages,
                                        title: Some("Clicks → page → signup → paid".to_string()),
                                        height: Some(210),
                                    }
                                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); gap: 0.6rem;",
                                        {[
                                            ("Clicks".to_string(), totals.click_count.to_string(), format!("{} unique", totals.unique_visitors)),
                                            ("Reached page".to_string(), totals.landing_count.to_string(), format!("{} of clicks", format_ratio_pct(totals.landing_rate))),
                                            ("People reached".to_string(), totals.unique_landings.to_string(), "distinct browsers".to_string()),
                                            ("Signups".to_string(), totals.signup_count.to_string(), format!("{} of people reached", format_ratio_pct(totals.visitor_conversion_rate))),
                                            ("Paid".to_string(), totals.subscription_count.to_string(), format!("{} of signups", format_ratio_pct(totals.conversion_rate))),
                                            ("Click → paid".to_string(), format_ratio_pct(totals.click_to_paid_rate), "end-to-end".to_string()),
                                            ("MRR".to_string(), format_cents_compact(totals.mrr_cents), format!("{} ARR", format_cents_compact(totals.arr_cents))),
                                            ("Links".to_string(), totals.link_count.to_string(), format!("{} active", totals.active_link_count)),
                                        ].iter().cloned().map(|(label, value, hint)| rsx! {
                                            div { style: "border: 1px solid var(--border-color); border-radius: 10px; padding: 0.55rem 0.65rem;",
                                                div { style: "color: var(--text-muted); font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.05em;", "{label}" }
                                                div { style: "color: var(--text-light); font-weight: 800; font-size: 1.15rem; line-height: 1.2;", "{value}" }
                                                div { style: "color: var(--text-muted); font-size: 0.7rem;", "{hint}" }
                                            }
                                        })}
                                    }
                                }
                                // Landings are only recorded once the visitor's
                                // browser runs our beacon. Saying so explicitly
                                // stops the gap from reading as lost traffic on
                                // links that predate the beacon.
                                if totals.landing_count == 0 && totals.click_count > 0 {
                                    p { style: "color: var(--text-muted); font-size: 0.78rem; margin: 0.5rem 0 0;",
                                        "No page arrivals recorded yet. Arrivals are counted when a visitor's browser renders the campaign target, so only clicks from now on will appear here; conversion falls back to clicks until then."
                                    }
                                }
                            }
                        }
                    }
                }

                // Per-origin rollup: which acquisition channel the spend should
                // move to. Same four-step funnel, summed over that origin's links.
                if !ml_overview.read().origins.is_empty() {
                    div { style: "margin-bottom: 1rem;",
                        div { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;", "By origin" }
                        div { style: "overflow-x: auto;",
                            table { class: "table", style: "width: 100%; color: var(--text-light); font-size: 0.82rem;",
                                thead {
                                    tr {
                                        th { "Origin" }
                                        th { style: "text-align: right;", "Links" }
                                        th { style: "text-align: right;", "Clicks" }
                                        th { style: "text-align: right;", "Reached page" }
                                        th { style: "text-align: right;", "Signups" }
                                        th { style: "text-align: right;", "Paid" }
                                        th { style: "text-align: right;", "Page → signup" }
                                        th { style: "text-align: right;", "Click → paid" }
                                        th { style: "text-align: right;", "MRR" }
                                    }
                                }
                                tbody {
                                    {ml_overview.read().origins.iter().cloned().map(|origin| {
                                        // Prefer arrivals as the denominator, and
                                        // fall back to clicks so an origin whose
                                        // links predate the beacon still shows a
                                        // rate instead of a bare dash.
                                        let page_to_signup = if origin.landing_count > 0 {
                                            format_ratio_pct(origin.signup_count as f64 / origin.landing_count as f64)
                                        } else if origin.click_count > 0 {
                                            format_ratio_pct(origin.signup_count as f64 / origin.click_count as f64)
                                        } else {
                                            "—".to_string()
                                        };
                                        let click_to_paid = if origin.click_count > 0 {
                                            format_ratio_pct(origin.subscription_count as f64 / origin.click_count as f64)
                                        } else {
                                            "—".to_string()
                                        };
                                        rsx! {
                                            tr {
                                                td { "{origin.origin}" }
                                                td { style: "text-align: right;", "{origin.link_count}" }
                                                td { style: "text-align: right;", "{origin.click_count}" }
                                                td { style: "text-align: right;", "{origin.landing_count}" }
                                                td { style: "text-align: right;", "{origin.signup_count}" }
                                                td { style: "text-align: right;", "{origin.subscription_count}" }
                                                td { style: "text-align: right;", "{page_to_signup}" }
                                                td { style: "text-align: right;", "{click_to_paid}" }
                                                td { style: "text-align: right;", {format_cents_compact(origin.mrr_cents)} }
                                            }
                                        }
                                    })}
                                }
                            }
                        }
                    }
                }

                // Channel rollup: marketing links + affiliates + resellers
                if !ml_overview.read().channels.is_empty() {
                    div { style: "margin-bottom: 1rem;",
                        div { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;", "Acquisition channels" }
                        {
                            let chan_bars: Vec<BarDatum> = ml_overview
                                .read()
                                .channels
                                .iter()
                                .map(|ch| BarDatum { label: ch.label.clone(), value: ch.subscription_count as f64 })
                                .collect();
                            rsx! {
                                div { style: "margin-bottom: 0.75rem;",
                                    BarChartSvg { bars: chan_bars, title: Some("Subscribers by channel".to_string()), height: Some(190) }
                                }
                            }
                        }
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.75rem;",
                            {ml_overview.read().channels.iter().cloned().map(|ch| {
                                rsx! {
                                    div { style: "border: 1px solid var(--border-color); border-radius: 10px; padding: 0.75rem;",
                                        div { style: "color: var(--text-light); font-weight: 700;", "{ch.label}" }
                                        div { style: "display: flex; flex-wrap: wrap; gap: 1.25rem; margin: 0.4rem 0;",
                                            // Clicks and arrivals only exist for
                                            // tracked links; the affiliate and
                                            // reseller programs have no click log,
                                            // so their cards start at signups
                                            // rather than showing a misleading 0.
                                            if ch.click_count > 0 {
                                                div {
                                                    div { style: "color: var(--text-muted); font-size: 0.75rem;", "Clicks" }
                                                    div { style: "color: var(--text-light); font-weight: 700;", "{ch.click_count}" }
                                                }
                                                div {
                                                    div { style: "color: var(--text-muted); font-size: 0.75rem;", "Reached" }
                                                    div { style: "color: var(--text-light); font-weight: 700;", "{ch.landing_count}" }
                                                }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Signups" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{ch.signup_count}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Subscribed" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{ch.subscription_count}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Conv." }
                                                div { style: "color: var(--text-light); font-weight: 700;", {format_ratio_pct(ch.conversion_rate)} }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "MRR" }
                                                div { style: "color: var(--text-light); font-weight: 700;", {format_cents_compact(ch.mrr_cents)} }
                                            }
                                        }
                                        if !ch.tier_breakdown.is_empty() {
                                            div { style: "display: flex; flex-wrap: wrap; gap: 0.3rem; margin-bottom: 0.4rem;",
                                                {ch.tier_breakdown.iter().filter(|t| t.tier > 0).cloned().map(|t| rsx! {
                                                    span { class: "badge", style: "background: rgba(255,255,255,0.08); color: var(--text-light);", {format!("{}: {}", t.tier_name, t.count)} }
                                                })}
                                            }
                                        }
                                        {ch.entries.iter().take(5).cloned().map(|e| rsx! {
                                            div { style: "color: var(--text-muted); font-size: 0.78rem;",
                                                {format!(
                                                    "{} — {} signups, {} paid ({}), {} MRR",
                                                    e.label,
                                                    e.signup_count,
                                                    e.subscription_count,
                                                    format_ratio_pct(e.conversion_rate),
                                                    format_cents_compact(e.mrr_cents),
                                                )}
                                            }
                                        })}
                                    }
                                }
                            })}
                        }
                    }
                }

                // Per-link list
                if *ml_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", "Loading…" }
                } else if ml_overview.read().links.is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", "No marketing links yet. Create one above." }
                } else {
                    {
                        let link_bars: Vec<BarDatum> = ml_overview
                            .read()
                            .links
                            .iter()
                            .map(|link| BarDatum { label: link.name.clone(), value: link.subscription_count as f64 })
                            .collect();
                        rsx! {
                            div { style: "margin-bottom: 0.85rem;",
                                BarChartSvg { bars: link_bars, title: Some("Subscribers by link".to_string()), height: Some(190) }
                            }
                        }
                    }
                    div { style: "display: grid; gap: 0.75rem;",
                        {ml_overview.read().links.iter().cloned().map(|link| {
                            let signup_pct = format!("{:.1}%", link.signup_rate * 100.0);
                            let conv_pct = format!("{:.1}%", link.conversion_rate * 100.0);
                            let unique_pct = format!("{:.0}%", link.unique_rate * 100.0);
                            let landing_pct = format_ratio_pct(link.landing_rate);
                            let page_conv_pct = format_ratio_pct(link.visitor_conversion_rate);
                            let click_paid_pct = format_ratio_pct(link.click_to_paid_rate);
                            let drop_off_pct = format_ratio_pct(link.drop_off_rate);
                            let last_click = format_relative_millis(language, link.last_click_ms);
                            let last_landing = format_relative_millis(language, link.last_landing_ms);
                            let last_signup = format_relative_millis(language, link.last_signup_ms);
                            let created_rel = format_relative_millis(language, Some(link.created_at_ms));
                            let device_split = format!(
                                "📱 {} · 🖥 {} · 🤖 {}",
                                link.mobile_clicks, link.desktop_clicks, link.bot_clicks
                            );
                            let top_ref = link.top_referrer.clone().unwrap_or_else(|| "—".to_string());
                            let tier_badges: Vec<(String, i64)> = link
                                .tier_breakdown
                                .iter()
                                .filter(|t| t.tier > 0 && t.count > 0)
                                .map(|t| (t.tier_name.clone(), t.count))
                                .collect();
                            let code_for_visitors = link.code.clone();
                            let code_for_trend = link.code.clone();
                            let id_for_delete = link.id.clone();
                            let is_open = ml_visitors_for.read().as_deref() == Some(link.code.as_str());
                            let trend_open = ml_trend_for.read().as_deref() == Some(link.code.as_str());
                            let funnel_stages: Vec<FunnelStage> = link
                                .funnel
                                .iter()
                                .map(|step| FunnelStage {
                                    label: step.label.clone(),
                                    value: step.count as f64,
                                })
                                .collect();
                            let medium_campaign = match (&link.medium, &link.campaign) {
                                (Some(m), Some(c)) => format!(" · {m}/{c}"),
                                (Some(m), None) => format!(" · {m}"),
                                (None, Some(c)) => format!(" · {c}"),
                                (None, None) => String::new(),
                            };
                            rsx! {
                                div { style: "border: 1px solid var(--border-color); border-radius: 10px; padding: 0.75rem;",
                                    div { style: "display: flex; flex-wrap: wrap; gap: 1rem; align-items: center; justify-content: space-between;",
                                        div { style: "min-width: 200px;",
                                            div { style: "color: var(--text-light); font-weight: 700;",
                                                "{link.name} "
                                                span { class: "badge", style: "background: var(--accent-color, #2b6); color: #fff;", "{link.origin}" }
                                            }
                                            div { style: "color: var(--text-muted); font-size: 0.82rem;", {format!("code {} → {}{}", link.code, link.target_path, medium_campaign)} }
                                            if !link.is_active {
                                                span { class: "badge badge-warning", "inactive" }
                                            }
                                        }
                                        div { style: "display: flex; gap: 1.1rem; text-align: center; flex-wrap: wrap;",
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Clicks" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{link.click_count}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Unique" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{link.unique_visitors}" }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;", "{unique_pct}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Clicks 7d" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{link.clicks_7d}" }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;", "30d {link.clicks_30d}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Reached page" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{link.landing_count}" }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;", "{landing_pct} of clicks" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "People reached" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{link.unique_landings}" }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;", "7d {link.landings_7d} · 30d {link.landings_30d}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Signups" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{link.signup_count}" }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;", "7d {link.signups_7d} · 30d {link.signups_30d}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Subscribed" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{link.subscription_count}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Signup %" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{signup_pct}" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Conv. %" }
                                                div { style: "color: var(--text-light); font-weight: 700;", "{conv_pct}" }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;", "of signups" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Page → signup" }
                                                div { style: "color: #60a5fa; font-weight: 700;", "{page_conv_pct}" }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;", "of people reached" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "Click → paid" }
                                                div { style: "color: #4ade80; font-weight: 700;", "{click_paid_pct}" }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;", "end-to-end" }
                                            }
                                            div {
                                                div { style: "color: var(--text-muted); font-size: 0.75rem;", "MRR" }
                                                div { style: "color: var(--text-light); font-weight: 700;", {format_cents_compact(link.mrr_cents)} }
                                                div { style: "color: var(--text-muted); font-size: 0.68rem;",
                                                    {format!("{} / click", format_money(link.revenue_per_click_cents as f64 / 100.0))}
                                                }
                                            }
                                        }
                                        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                            button {
                                                class: "btn btn-outline-custom btn-sm",
                                                onclick: move |_| {
                                                    let code = code_for_visitors.clone();
                                                    let mut ml_visitors = ml_visitors;
                                                    let mut ml_visitors_for = ml_visitors_for;
                                                    let mut ml_error = ml_error;
                                                    if ml_visitors_for.read().as_deref() == Some(code.as_str()) {
                                                        ml_visitors_for.set(None);
                                                        ml_visitors.set(Vec::new());
                                                    } else {
                                                        #[cfg(target_arch = "wasm32")]
                                                        spawn_local(async move {
                                                            match fetch_link_visitors(code.clone()).await {
                                                                Ok(list) => {
                                                                    ml_visitors.set(list);
                                                                    ml_visitors_for.set(Some(code));
                                                                }
                                                                Err(err) => ml_error.set(Some(err)),
                                                            }
                                                        });
                                                    }
                                                },
                                                if is_open { "Hide visitors" } else { "Visitors" }
                                            }
                                            button {
                                                class: "btn btn-outline-custom btn-sm",
                                                onclick: move |_| {
                                                    let code = code_for_trend.clone();
                                                    let mut ml_trend = ml_trend;
                                                    let mut ml_trend_for = ml_trend_for;
                                                    let mut ml_error = ml_error;
                                                    let days = *ml_trend_days.read();
                                                    if ml_trend_for.read().as_deref() == Some(code.as_str()) {
                                                        ml_trend_for.set(None);
                                                        ml_trend.set(MlTimeseries::default());
                                                    } else {
                                                        #[cfg(target_arch = "wasm32")]
                                                        spawn_local(async move {
                                                            match fetch_link_timeseries(code.clone(), days).await {
                                                                Ok(series) => {
                                                                    ml_trend.set(series);
                                                                    ml_trend_for.set(Some(code));
                                                                }
                                                                Err(err) => ml_error.set(Some(err)),
                                                            }
                                                        });
                                                    }
                                                },
                                                if trend_open { "Hide trend" } else { "Trend" }
                                            }
                                            button {
                                                class: "btn btn-outline-danger btn-sm",
                                                onclick: move |_| {
                                                    let id = id_for_delete.clone();
                                                    let mut ml_overview = ml_overview;
                                                    let mut ml_error = ml_error;
                                                    let mut ml_status = ml_status;
                                                    #[cfg(target_arch = "wasm32")]
                                                    spawn_local(async move {
                                                        match delete_marketing_link(id).await {
                                                            Ok(()) => {
                                                                ml_status.set(Some("Link deleted.".to_string()));
                                                                match fetch_marketing_links().await {
                                                                    Ok(overview) => ml_overview.set(overview),
                                                                    Err(err) => ml_error.set(Some(err)),
                                                                }
                                                            }
                                                            Err(err) => ml_error.set(Some(err)),
                                                        }
                                                    });
                                                },
                                                { t(language, "vault.common.delete") }
                                            }
                                        }
                                    }
                                    div { style: "margin-top: 0.6rem; display: flex; align-items: center; gap: 0.5rem;",
                                        span { style: "color: var(--text-muted); font-size: 0.8rem;", "Link" }
                                        input {
                                            class: "form-control",
                                            style: "font-size: 0.8rem;",
                                            readonly: true,
                                            value: "{link.tracking_url}",
                                        }
                                    }
                                    div { style: "margin-top: 0.5rem; display: flex; flex-wrap: wrap; gap: 0.4rem 1.1rem; color: var(--text-muted); font-size: 0.78rem;",
                                        span { "Last click: " span { style: "color: var(--text-light);", "{last_click}" } }
                                        span { "Last page view: " span { style: "color: var(--text-light);", "{last_landing}" } }
                                        span { "Last signup: " span { style: "color: var(--text-light);", "{last_signup}" } }
                                        span { "Devices: " span { style: "color: var(--text-light);", "{device_split}" } }
                                        span { "Top referrer: " span { style: "color: var(--text-light);", "{top_ref}" } }
                                        span { "Created: " span { style: "color: var(--text-light);", "{created_rel}" } }
                                        if link.landing_count > 0 {
                                            span { "Lost before page: " span { style: "color: #fbbf24;", "{drop_off_pct}" } }
                                        }
                                    }
                                    // Per-link funnel: the same four steps as the
                                    // account rollup, so a weak campaign can be
                                    // read against the average at a glance.
                                    if link.click_count > 0 || link.signup_count > 0 {
                                        div { style: "margin-top: 0.6rem;",
                                            FunnelSvg {
                                                stages: funnel_stages,
                                                title: Some(format!("{} — funnel", link.name)),
                                                height: Some(190),
                                            }
                                        }
                                    }
                                    // Daily trend, loaded on demand by the Trend
                                    // button above.
                                    if trend_open {
                                        {
                                            let series = ml_trend.read().clone();
                                            // Index on the x axis rather than the
                                            // epoch: the spine is contiguous days,
                                            // so positions are already even and the
                                            // chart needs no date scale.
                                            let click_points: Vec<(f64, f64)> = series
                                                .points
                                                .iter()
                                                .enumerate()
                                                .map(|(i, pt)| (i as f64, pt.clicks as f64))
                                                .collect();
                                            let landing_points: Vec<(f64, f64)> = series
                                                .points
                                                .iter()
                                                .enumerate()
                                                .map(|(i, pt)| (i as f64, pt.landings as f64))
                                                .collect();
                                            let signup_points: Vec<(f64, f64)> = series
                                                .points
                                                .iter()
                                                .enumerate()
                                                .map(|(i, pt)| (i as f64, pt.signups as f64))
                                                .collect();
                                            let window_label = format!("last {} days", series.days.max(1));
                                            let selected_days = *ml_trend_days.read();
                                            let code_for_window = link.code.clone();
                                            rsx! {
                                                div { style: "margin-top: 0.6rem; display: flex; align-items: center; gap: 0.4rem;",
                                                    span { style: "color: var(--text-muted); font-size: 0.78rem;", "Window" }
                                                    {[7_i64, 30, 90].iter().copied().map(|days| {
                                                        let code = code_for_window.clone();
                                                        let active = days == selected_days;
                                                        rsx! {
                                                            button {
                                                                class: if active { "btn btn-primary-custom btn-sm" } else { "btn btn-outline-custom btn-sm" },
                                                                onclick: move |_| {
                                                                    let code = code.clone();
                                                                    let mut ml_trend = ml_trend;
                                                                    let mut ml_trend_for = ml_trend_for;
                                                                    let mut ml_error = ml_error;
                                                                    ml_trend_days.set(days);
                                                                    #[cfg(target_arch = "wasm32")]
                                                                    spawn_local(async move {
                                                                        match fetch_link_timeseries(code.clone(), days).await {
                                                                            Ok(series) => {
                                                                                ml_trend.set(series);
                                                                                ml_trend_for.set(Some(code));
                                                                            }
                                                                            Err(err) => ml_error.set(Some(err)),
                                                                        }
                                                                    });
                                                                },
                                                                {format!("{days}d")}
                                                            }
                                                        }
                                                    })}
                                                }
                                                div { style: "margin-top: 0.5rem; display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 0.6rem;",
                                                    LineChartSvg {
                                                        points: click_points,
                                                        title: Some(format!("Clicks / day ({window_label})")),
                                                        color: Some("#60a5fa".to_string()),
                                                        height: Some(170),
                                                        fill_area: Some(true),
                                                    }
                                                    LineChartSvg {
                                                        points: landing_points,
                                                        title: Some(format!("Page views / day ({window_label})")),
                                                        color: Some("#a78bfa".to_string()),
                                                        height: Some(170),
                                                        fill_area: Some(true),
                                                    }
                                                    LineChartSvg {
                                                        points: signup_points,
                                                        title: Some(format!("Signups / day ({window_label})")),
                                                        color: Some("#4ade80".to_string()),
                                                        height: Some(170),
                                                        fill_area: Some(true),
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    if !tier_badges.is_empty() {
                                        div { style: "margin-top: 0.4rem; display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center;",
                                            span { style: "color: var(--text-muted); font-size: 0.78rem;", "Paid tiers:" }
                                            {tier_badges.iter().cloned().map(|(name, count)| rsx! {
                                                span {
                                                    class: "badge",
                                                    style: "background: rgba(74,222,128,0.15); color: #4ade80; font-size: 0.72rem;",
                                                    "{name} · {count}"
                                                }
                                            })}
                                        }
                                    }
                                    if is_open {
                                        div { style: "margin-top: 0.75rem;",
                                            if ml_visitors.read().is_empty() {
                                                p { style: "color: var(--text-muted); margin: 0; font-size: 0.82rem;", "No attributed signups yet." }
                                            } else {
                                                div { style: "display: grid; gap: 0.3rem;",
                                                    {ml_visitors.read().iter().cloned().map(|v| {
                                                        let who = v.email.clone().or(v.username.clone()).unwrap_or_else(|| "(unknown)".to_string());
                                                        let tier_badge = if v.subscribed { v.tier_name.clone() } else { "Free".to_string() };
                                                        rsx! {
                                                            div { style: "display: flex; justify-content: space-between; gap: 1rem; font-size: 0.82rem; border-bottom: 1px solid rgba(255,255,255,0.06); padding-bottom: 0.2rem;",
                                                                span { style: "color: var(--text-light);", "{who}" }
                                                                span { style: if v.subscribed { "color: #4ade80; font-weight: 700;" } else { "color: var(--text-muted);" }, "{tier_badge}" }
                                                            }
                                                        }
                                                    })}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        })}
                    }
                }
            }

            div { class: "card vault-section-card", id: "newsletter", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", { t(language, "vault.newsletter.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", { t(language, "vault.newsletter.description") } }
                if let Some(status) = newsletter_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                div { style: "display: grid; gap: 0.75rem;",
                    label { style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-light);",
                        input {
                            r#type: "checkbox",
                            checked: *newsletter_ab_test_enabled.read(),
                            onclick: move |_| {
                                let next_value = !*newsletter_ab_test_enabled.read();
                                newsletter_ab_test_enabled.set(next_value);
                            },
                        }
                        { t(language, "vault.newsletter.enable_ab") }
                    }
                    if *newsletter_ab_test_enabled.read() {
                        div { style: "display: grid; gap: 0.75rem; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));",
                            div { style: "display: grid; gap: 0.5rem; padding: 0.85rem; border: 1px solid rgba(255,255,255,0.08); border-radius: 0.75rem;",
                                h5 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.newsletter.variant_a") } }
                                input {
                                    class: "form-control",
                                    r#type: "text",
                                    placeholder: t(language, "vault.newsletter.ph_subject_a").to_string(),
                                    value: "{newsletter_variant_a_subject.read()}",
                                    oninput: move |evt| newsletter_variant_a_subject.set(evt.value()),
                                }
                                input {
                                    class: "form-control",
                                    r#type: "number",
                                    min: "0",
                                    max: "100",
                                    placeholder: t(language, "vault.newsletter.ph_allocation").to_string(),
                                    value: "{newsletter_variant_a_allocation.read()}",
                                    oninput: move |evt| newsletter_variant_a_allocation.set(evt.value()),
                                }
                                textarea {
                                    class: "form-control",
                                    rows: "6",
                                    placeholder: "<h1>Variant A</h1><p>...</p>",
                                    value: "{newsletter_variant_a_html.read()}",
                                    oninput: move |evt| newsletter_variant_a_html.set(evt.value()),
                                }
                            }
                            div { style: "display: grid; gap: 0.5rem; padding: 0.85rem; border: 1px solid rgba(255,255,255,0.08); border-radius: 0.75rem;",
                                h5 { style: "color: var(--text-light); margin: 0;", { t(language, "vault.newsletter.variant_b") } }
                                input {
                                    class: "form-control",
                                    r#type: "text",
                                    placeholder: t(language, "vault.newsletter.ph_subject_b").to_string(),
                                    value: "{newsletter_variant_b_subject.read()}",
                                    oninput: move |evt| newsletter_variant_b_subject.set(evt.value()),
                                }
                                input {
                                    class: "form-control",
                                    r#type: "number",
                                    min: "0",
                                    max: "100",
                                    placeholder: t(language, "vault.newsletter.ph_allocation").to_string(),
                                    value: "{newsletter_variant_b_allocation.read()}",
                                    oninput: move |evt| newsletter_variant_b_allocation.set(evt.value()),
                                }
                                textarea {
                                    class: "form-control",
                                    rows: "6",
                                    placeholder: "<h1>Variant B</h1><p>...</p>",
                                    value: "{newsletter_variant_b_html.read()}",
                                    oninput: move |evt| newsletter_variant_b_html.set(evt.value()),
                                }
                            }
                        }
                    } else {
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: t(language, "vault.newsletter.ph_subject").to_string(),
                            value: "{newsletter_subject.read()}",
                            oninput: move |evt| newsletter_subject.set(evt.value()),
                        }
                        textarea {
                            class: "form-control",
                            rows: "6",
                            placeholder: "<h1>Monthly update</h1><p>...</p>",
                            value: "{newsletter_html.read()}",
                            oninput: move |evt| newsletter_html.set(evt.value()),
                        }
                    }
                    div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap;",
                        button {
                            class: "btn btn-primary-custom",
                            onclick: send_newsletter_action,
                            if *newsletter_ab_test_enabled.read() {
                                { t(language, "vault.newsletter.send_ab") }
                            } else {
                                { t(language, "vault.newsletter.send") }
                            }
                        }
                        button {
                            class: "btn btn-outline-custom",
                            onclick: refresh_campaign_results_action,
                            { t(language, "vault.newsletter.refresh_results") }
                        }
                    }
                }
            }

            div { class: "card vault-section-card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", { t(language, "vault.campaign.title") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;",
                    { t(language, "vault.campaign.description") }
                }
                if let Some(status) = campaign_results_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                if recent_campaigns.is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "vault.campaign.empty") } }
                } else {
                    div { style: "display: grid; gap: 0.75rem;",
                        {recent_campaigns.iter().map(|campaign| {
                            let report = campaign_variant_reports_snapshot.get(&campaign.id).cloned();
                            rsx! {
                                div { style: "padding: 0.9rem; border-radius: 0.75rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.02);",
                                    div { style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; align-items: center;",
                                        div {
                                            div { style: "color: var(--text-light); font-weight: 600;", "{campaign.name}" }
                                            div { style: "color: var(--text-muted); font-size: 0.9rem;", "{campaign.subject}" }
                                        }
                                        div { style: "color: var(--text-muted); font-size: 0.9rem;",
                                            {format!("{} {} • {} {}", t(language, "vault.campaign.status"), campaign.status, t(language, "vault.campaign.recipients"), campaign.recipient_count)}
                                        }
                                    }
                                    if let Some(report) = report {
                                        if let Some(winner) = report.winner_label.clone() {
                                            p { style: "color: #9ee6b4; margin: 0.75rem 0 0.5rem;",
                                                {format!("{} {} ({})", t(language, "vault.campaign.best_performer"), winner, report.winner_basis.replace('_', " "))}
                                            }
                                        } else {
                                            p { style: "color: var(--text-muted); margin: 0.75rem 0 0.5rem;",
                                                { t(language, "vault.campaign.no_winner") }
                                            }
                                        }
                                        div { style: "display: grid; gap: 0.5rem; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));",
                                            {report.variants.iter().map(|variant| rsx! {
                                                div { style: "padding: 0.75rem; border-radius: 0.65rem; background: rgba(255,255,255,0.03); border: 1px solid rgba(255,255,255,0.06);",
                                                    div { style: "color: var(--text-light); font-weight: 600;", {format!("{} {}", t(language, "vault.campaign.variant"), variant.label)} }
                                                    div { style: "color: var(--text-muted); font-size: 0.9rem; margin-top: 0.25rem;", "{variant.subject}" }
                                                    div { style: "color: var(--text-muted); font-size: 0.9rem; margin-top: 0.4rem;",
                                                        {format!("{} {}% • {} {}", t(language, "vault.campaign.allocation"), variant.allocation_percent, t(language, "vault.campaign.delivered_to"), variant.recipient_count)}
                                                    }
                                                    div { style: "color: var(--text-muted); font-size: 0.9rem;", {format!("{} {}", t(language, "vault.campaign.status"), variant.status)} }
                                                }
                                            })}
                                        }
                                    } else {
                                        p { style: "color: var(--text-muted); margin: 0.75rem 0 0;", { t(language, "vault.campaign.standard") } }
                                    }
                                }
                            }
                        })}
                    }
                }
            }
            }
        }
    }
}

fn parse_optional_f64(input: &str) -> Option<f64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        None
    } else {
        trimmed.parse::<f64>().ok()
    }
}

fn parse_optional_string(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn optional_string_signal(signal: &Signal<String>) -> Option<String> {
    parse_optional_string(signal.read().as_str())
}

fn parse_optional_i32(input: &str) -> Option<i32> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        None
    } else {
        trimmed.parse::<i32>().ok()
    }
}

fn format_optional_f64(value: Option<f64>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

fn format_optional_i32(value: Option<i32>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

fn parse_tier_purchases(input: &str) -> Option<HashMap<String, i32>> {
    let mut map = HashMap::new();
    for raw in input.split(',') {
        let item = raw.trim();
        if item.is_empty() {
            continue;
        }
        let (tier, count) = if let Some((left, right)) = item.split_once('=') {
            (left, right)
        } else if let Some((left, right)) = item.split_once(':') {
            (left, right)
        } else {
            continue;
        };
        let tier = tier.trim();
        let count = count.trim();
        if tier.is_empty() {
            continue;
        }
        if let Ok(value) = count.parse::<i32>() {
            map.insert(tier.to_string(), value);
        }
    }
    if map.is_empty() {
        None
    } else {
        Some(map)
    }
}

fn format_tier_purchases(value: &HashMap<String, i32>) -> String {
    let mut items: Vec<_> = value.iter().collect();
    items.sort_by(|(a, _), (b, _)| a.cmp(b));
    items
        .into_iter()
        .map(|(tier, count)| format!("{tier}={count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_money(value: f64) -> String {
    format!("${:.2}", value)
}

fn format_percent(value: f64) -> String {
    format!("{:.2}%", value)
}

/// Render a 0..1 fraction as a percentage. Funnel and conversion rates come
/// off the wire as fractions, so every call site would otherwise repeat the
/// `* 100.0` and risk one of them forgetting it.
fn format_ratio_pct(value: f64) -> String {
    format!("{:.1}%", value * 100.0)
}

/// Whole-dollar money for a KPI tile, with thousands separators. Campaign MRR
/// is read at a glance and compared between links, so the cents are noise.
fn format_cents_compact(cents: i64) -> String {
    let negative = cents < 0;
    let dollars = cents.abs() / 100;
    let digits = dollars.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    if negative {
        format!("-${grouped}")
    } else {
        format!("${grouped}")
    }
}

fn format_relative_millis(lang: Language, timestamp_ms: Option<i64>) -> String {
    let Some(timestamp_ms) = timestamp_ms else {
        return t(lang, "vault.time.unavailable").to_string();
    };

    #[cfg(target_arch = "wasm32")]
    let now_ms = js_sys::Date::now() as i64;
    #[cfg(not(target_arch = "wasm32"))]
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(timestamp_ms);

    let delta_ms = (now_ms - timestamp_ms).max(0);
    let minutes = delta_ms / 60_000;
    if minutes < 60 {
        return format!("{minutes}{}", t(lang, "vault.time.minutes_ago"));
    }

    let hours = minutes / 60;
    if hours < 48 {
        return format!("{hours}{}", t(lang, "vault.time.hours_ago"));
    }

    let days = hours / 24;
    format!("{days}{}", t(lang, "vault.time.days_ago"))
}

fn lead_hotness_summary(lang: Language, lead: &VaultHotLeadUser) -> String {
    let mut drivers: Vec<String> = Vec::new();
    if lead.tier == "free" {
        drivers.push(t(lang, "vault.leads.driver.free_prospect").to_string());
    } else {
        drivers.push(t(lang, "vault.leads.driver.existing_customer").to_string());
    }
    if let Some(email) = &lead.email {
        if !email.is_empty() {
            drivers.push(t(lang, "vault.leads.driver.contactable").to_string());
        }
    }
    drivers.push(
        t(lang, match lead.lead_bucket.as_str() {
            "very_hot" => "vault.leads.bucket.very_hot",
            "hot" => "vault.leads.bucket.hot",
            "warm" => "vault.leads.bucket.warm",
            "customer" => "vault.leads.bucket.customer",
            _ => "vault.leads.bucket.low",
        })
        .to_string(),
    );
    drivers.push(format_relative_millis(lang, lead.last_activity_at));
    drivers.join(" • ")
}

fn email_lead_hotness_summary(lang: Language, lead: &VaultHotLeadEmail) -> String {
    let mut drivers: Vec<String> = Vec::new();
    if lead.newsletter_subscribed {
        drivers.push(t(lang, "vault.leads.driver.newsletter").to_string());
    }
    if lead.free_trial_started {
        drivers.push(t(lang, "vault.leads.driver.trial").to_string());
    }
    if lead.business_requests > 0 {
        drivers.push(t(lang, "vault.leads.driver.business_request").to_string());
    }
    if drivers.is_empty() {
        drivers.push(t(lang, "vault.leads.driver.pricing_interest").to_string());
    }
    drivers.push(format_relative_millis(lang, lead.last_activity_at));
    drivers.join(" • ")
}

fn safe_ratio_percent(numerator: i32, denominator: i32) -> Option<f64> {
    if denominator <= 0 {
        None
    } else {
        Some(numerator as f64 * 100.0 / denominator as f64)
    }
}

fn safe_money_ratio(numerator: f64, denominator: f64) -> Option<f64> {
    if denominator <= 0.0 {
        None
    } else {
        Some(numerator / denominator)
    }
}

fn total_tier_purchases(value: &HashMap<String, i32>) -> i32 {
    value.values().copied().sum()
}

fn parse_margin_types(input: &str) -> Option<Vec<String>> {
    let items: Vec<String> = input
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    if items.is_empty() {
        None
    } else {
        Some(items)
    }
}

fn format_margin_types(value: Option<Vec<String>>) -> String {
    value.unwrap_or_default().join(", ")
}

#[cfg(target_arch = "wasm32")]
async fn verify_vault_access() -> Result<(), VaultAccessError> {
    let url = vault_api("status");
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("GET", &url, None).await.map_err(|err| {
                let lower = err.to_lowercase();
                if lower.contains("http 401")
                    || lower.contains("unauthorized")
                    || lower.contains("missing auth token")
                    || lower.contains("missing authentication")
                {
                    VaultAccessError::NotAuthenticated
                } else if lower.contains("http 404") || lower.contains("not found") {
                    VaultAccessError::NotAdmin
                } else {
                    VaultAccessError::Backend(err)
                }
            })?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("GET", &url, None).await.map_err(|err| {
                let lower = err.to_lowercase();
                if lower.contains("http 401") || lower.contains("unauthorized") {
                    VaultAccessError::NotAuthenticated
                } else if lower.contains("http 404") || lower.contains("not found") {
                    VaultAccessError::NotAdmin
                } else {
                    VaultAccessError::Backend(err)
                }
            })?;
            Ok(())
        }
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct VaultStatusData {
                vault_status: serde_json::Value,
            }
            let endpoint = vault_graphql_endpoint();
            let data: VaultStatusData = graphql_request(
                &endpoint,
                "query VaultStatus { vault_status: vaultStatus }",
                json!({}),
            )
            .await
            .map_err(VaultAccessError::Backend)?;
            let _ = data.vault_status;
            Ok(())
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_coupons() -> Result<Vec<Coupon>, String> {
    let url = vault_api("coupons");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CouponsData {
                coupons: Vec<Coupon>,
            }
            let endpoint = vault_graphql_endpoint();
            // GraphQL schema in this build does not yet expose the
            // valid_until / max_redemptions / allowed_tiers / times_redeemed
            // fields; if that transport is selected, those fields fall back to
            // Default::default() on the client. REST stays the source of truth.
            let data: CouponsData = graphql_request(
                &endpoint,
                "query VaultCoupons { coupons { code discount_percent: discountPercent active } }",
                json!({}),
            )
            .await?;
            Ok(data.coupons)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_coupons() -> Result<Vec<Coupon>, String> {
    Err("Coupon fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_coupon(payload: CouponUpsertPayload) -> Result<Coupon, String> {
    let url = vault_api("coupons");
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("POST", &url, Some(body)).await,
        ApiTransport::Rest => rest_json("POST", &url, Some(body)).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CouponUpsertData {
                upsert_coupon: Coupon,
            }
            let endpoint = vault_graphql_endpoint();
            let data: CouponUpsertData = graphql_request(
                &endpoint,
                "mutation UpsertCoupon($code: String!, $discount_percent: Int!, $active: Boolean!) { upsert_coupon: upsertCoupon(input: { code: $code, discountPercent: $discount_percent, active: $active }) { code discount_percent: discountPercent active } }",
                json!({
                    "code": payload.code,
                    "discount_percent": payload.discount_percent,
                    "active": payload.active
                }),
            )
            .await?;
            Ok(data.upsert_coupon)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_coupon(_payload: CouponUpsertPayload) -> Result<Coupon, String> {
    Err("Coupon create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_coupon(code: String, payload: CouponUpdatePayload) -> Result<Coupon, String> {
    let url = vault_api(&format!("coupons/{code}"));
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("PUT", &url, Some(body)).await,
        ApiTransport::Rest => rest_json("PUT", &url, Some(body)).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CouponUpdateData {
                update_coupon: Coupon,
            }
            let endpoint = vault_graphql_endpoint();
            let data: CouponUpdateData = graphql_request(
                &endpoint,
                "mutation UpdateCoupon($code: String!, $discount_percent: Int, $active: Boolean) { update_coupon: updateCoupon(code: $code, input: { discountPercent: $discount_percent, active: $active }) { code discount_percent: discountPercent active } }",
                json!({
                    "code": code,
                    "discount_percent": payload.discount_percent,
                    "active": payload.active
                }),
            )
            .await?;
            Ok(data.update_coupon)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_coupon(_code: String, _payload: CouponUpdatePayload) -> Result<Coupon, String> {
    Err("Coupon update only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_coupon(code: String) -> Result<(), String> {
    let url = vault_api(&format!("coupons/{code}"));
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CouponDeleteData {
                delete_coupon: bool,
            }
            let endpoint = vault_graphql_endpoint();
            let _ = graphql_request::<CouponDeleteData>(
                &endpoint,
                "mutation DeleteCoupon($code: String!) { delete_coupon: deleteCoupon(code: $code) }",
                json!({ "code": code }),
            )
            .await?;
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_coupon(_code: String) -> Result<(), String> {
    Err("Coupon delete only supported in web build.".into())
}

/// Converts the `<input type="datetime-local">` value (e.g. `2026-12-31T23:59`)
/// into the RFC3339 string the backend expects, or `None` if blank.
/// The browser format is local time without timezone; we treat it as UTC.
fn parse_admin_datetime_input(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if trimmed.matches(':').count() >= 2 {
        trimmed.to_string()
    } else {
        format!("{trimmed}:00")
    };
    Some(format!("{normalized}Z"))
}

fn parse_admin_optional_positive_int(raw: &str) -> Option<i32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<i32>().ok().filter(|v| *v >= 1)
}

fn parse_admin_tier_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Converts an RFC3339 timestamp from the server (e.g. `2026-12-31T23:59:00Z`)
/// into the `YYYY-MM-DDTHH:MM` form a `<input type="datetime-local">` accepts.
fn format_datetime_for_input(raw: &str) -> String {
    raw.split('.').next().unwrap_or(raw)
        .trim_end_matches('Z')
        .chars()
        .take(16)
        .collect()
}

#[cfg(target_arch = "wasm32")]
async fn fetch_blog_posts_vault() -> Result<Vec<BlogPostAdmin>, String> {
    let url = vault_api("blog/posts");
    match preferred_transport() {
        ApiTransport::Grpc => match grpc_json::<Vec<BlogPostAdmin>>("GET", &url, None).await {
            Ok(list) if !list.is_empty() => Ok(list),
            Ok(_) | Err(_) => rest_json("GET", &url, None).await,
        },
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct BlogPostsData {
                blog_posts: Vec<BlogPostAdmin>,
            }
            let endpoint = vault_graphql_endpoint();
            let data: BlogPostsData = graphql_request(
                &endpoint,
                "query VaultBlogPosts { blog_posts: blogPosts { slug title excerpt content image_url: imageUrl tags published } }",
                json!({}),
            )
            .await?;
            Ok(data.blog_posts)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_blog_posts_vault() -> Result<Vec<BlogPostAdmin>, String> {
    Err("Blog console fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_blog_post(payload: BlogPostCreatePayload) -> Result<BlogPostAdmin, String> {
    let url = vault_api("blog/posts");
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => match grpc_json::<BlogPostAdmin>("POST", &url, Some(body.clone())).await {
            Ok(post) => Ok(post),
            Err(_) => rest_json("POST", &url, Some(body)).await,
        },
        ApiTransport::Rest => rest_json("POST", &url, Some(body)).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct BlogPostCreateData {
                create_blog_post: BlogPostAdmin,
            }
            let endpoint = vault_graphql_endpoint();
            let data: BlogPostCreateData = graphql_request(
                &endpoint,
                "mutation CreateBlogPost($input: BlogPostInput!) { create_blog_post: createBlogPost(input: $input) { slug title excerpt content image_url: imageUrl tags published } }",
                json!({
                    "input": {
                        "slug": payload.slug,
                        "title": payload.title,
                        "excerpt": payload.excerpt,
                        "content": payload.content,
                        "imageUrl": payload.image_url,
                        "tags": payload.tags,
                        "published": payload.published
                    }
                }),
            )
            .await?;
            Ok(data.create_blog_post)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_blog_post(_payload: BlogPostCreatePayload) -> Result<BlogPostAdmin, String> {
    Err("Blog post create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_blog_post(
    slug: String,
    payload: BlogPostUpdatePayload,
) -> Result<BlogPostAdmin, String> {
    let url = vault_api(&format!("blog/posts/{slug}"));
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => match grpc_json::<BlogPostAdmin>("PUT", &url, Some(body.clone())).await {
            Ok(post) => Ok(post),
            Err(_) => rest_json("PUT", &url, Some(body)).await,
        },
        ApiTransport::Rest => rest_json("PUT", &url, Some(body)).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct BlogPostUpdateData {
                update_blog_post: BlogPostAdmin,
            }
            let endpoint = vault_graphql_endpoint();
            let data: BlogPostUpdateData = graphql_request(
                &endpoint,
                "mutation UpdateBlogPost($slug: String!, $input: BlogPostUpdateInput!) { update_blog_post: updateBlogPost(slug: $slug, input: $input) { slug title excerpt content image_url: imageUrl tags published } }",
                json!({
                    "slug": slug,
                    "input": {
                        "title": payload.title,
                        "excerpt": payload.excerpt,
                        "content": payload.content,
                        "imageUrl": payload.image_url,
                        "tags": payload.tags,
                        "published": payload.published
                    }
                }),
            )
            .await?;
            Ok(data.update_blog_post)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_blog_post(
    _slug: String,
    _payload: BlogPostUpdatePayload,
) -> Result<BlogPostAdmin, String> {
    Err("Blog post update only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_blog_post(slug: String) -> Result<(), String> {
    let url = vault_api(&format!("blog/posts/{slug}"));
    match preferred_transport() {
        ApiTransport::Grpc => {
            match grpc_text("DELETE", &url, None).await {
                Ok(_) => {}
                Err(_) => {
                    let _ = rest_text("DELETE", &url, None).await?;
                }
            }
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct BlogPostDeleteData {
                delete_blog_post: bool,
            }
            let endpoint = vault_graphql_endpoint();
            let _ = graphql_request::<BlogPostDeleteData>(
                &endpoint,
                "mutation DeleteBlogPost($slug: String!) { delete_blog_post: deleteBlogPost(slug: $slug) }",
                json!({ "slug": slug }),
            )
            .await?;
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_blog_post(_slug: String) -> Result<(), String> {
    Err("Blog post delete only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_business_metrics() -> Result<Vec<BusinessMetricsMonth>, String> {
    let url = vault_api("business-metrics");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Business metrics not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_business_metrics() -> Result<Vec<BusinessMetricsMonth>, String> {
    Err("Business metrics fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_analytics() -> Result<AnalyticsOverview, String> {
    // Computed analytics is a plain REST admin endpoint (no gRPC/GraphQL handler).
    let url = vault_api("analytics?months=12");
    rest_json("GET", &url, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_analytics() -> Result<AnalyticsOverview, String> {
    Err("Analytics fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_affiliate_analytics() -> Result<AdminAffiliateAnalytics, String> {
    // Program-wide affiliate analytics — plain REST admin endpoint.
    rest_json("GET", &vault_api("analytics/affiliates"), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_affiliate_analytics() -> Result<AdminAffiliateAnalytics, String> {
    Err("Affiliate analytics fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_qr_codes() -> Result<Vec<QrCodeSummary>, String> {
    // Plain REST admin endpoint (no gRPC/GraphQL handler), like analytics.
    rest_json("GET", &vault_api("qr-codes"), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_qr_codes() -> Result<Vec<QrCodeSummary>, String> {
    Err("QR codes fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_qr_code(
    name: String,
    target_path: String,
    code: Option<String>,
) -> Result<QrCodeSummary, String> {
    let body = serde_json::to_string(&json!({
        "name": name,
        "target_path": target_path,
        "code": code,
    }))
    .map_err(|e| format!("{e:?}"))?;
    let value: serde_json::Value = rest_json("POST", &vault_api("qr-codes"), Some(body)).await?;
    if value.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
        serde_json::from_value(value.get("qr_code").cloned().unwrap_or(serde_json::Value::Null))
            .map_err(|e| format!("{e}"))
    } else {
        Err(value
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Failed to create QR code.")
            .to_string())
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_qr_code(
    _name: String,
    _target_path: String,
    _code: Option<String>,
) -> Result<QrCodeSummary, String> {
    Err("QR code create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_qr_code(id: String) -> Result<(), String> {
    let _ = rest_text("DELETE", &vault_api(&format!("qr-codes/{id}")), None).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_qr_code(_id: String) -> Result<(), String> {
    Err("QR code delete only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_marketing_links() -> Result<MlOverview, String> {
    rest_json("GET", &vault_api("marketing-links"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_link_timeseries(code: String, days: i64) -> Result<MlTimeseries, String> {
    rest_json(
        "GET",
        &vault_api(&format!("marketing-links/{code}/timeseries?days={days}")),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_link_timeseries(_code: String, _days: i64) -> Result<MlTimeseries, String> {
    Err("Marketing link trend fetch only supported in web build.".into())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_marketing_links() -> Result<MlOverview, String> {
    Err("Marketing links fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_marketing_link(
    name: String,
    target_path: String,
    origin: String,
    medium: Option<String>,
    campaign: Option<String>,
    code: Option<String>,
) -> Result<MarketingLink, String> {
    let body = serde_json::to_string(&json!({
        "name": name,
        "target_path": target_path,
        "origin": origin,
        "medium": medium,
        "campaign": campaign,
        "code": code,
    }))
    .map_err(|e| format!("{e:?}"))?;
    let value: serde_json::Value =
        rest_json("POST", &vault_api("marketing-links"), Some(body)).await?;
    if value.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
        serde_json::from_value(value.get("link").cloned().unwrap_or(serde_json::Value::Null))
            .map_err(|e| format!("{e}"))
    } else {
        Err(value
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Failed to create marketing link.")
            .to_string())
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_marketing_link(
    _name: String,
    _target_path: String,
    _origin: String,
    _medium: Option<String>,
    _campaign: Option<String>,
    _code: Option<String>,
) -> Result<MarketingLink, String> {
    Err("Marketing link create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_marketing_link(id: String) -> Result<(), String> {
    let _ = rest_text("DELETE", &vault_api(&format!("marketing-links/{id}")), None).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_marketing_link(_id: String) -> Result<(), String> {
    Err("Marketing link delete only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_link_visitors(code: String) -> Result<Vec<MlVisitor>, String> {
    rest_json(
        "GET",
        &vault_api(&format!("marketing-links/{code}/visitors")),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_link_visitors(_code: String) -> Result<Vec<MlVisitor>, String> {
    Err("Marketing link visitors fetch only supported in web build.".into())
}


#[cfg(target_arch = "wasm32")]
fn format_admin_timestamp_ms(value: Option<i64>) -> String {
    value
        .map(|ms| {
            let date = Date::new(&JsValue::from_f64(ms as f64));
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                date.get_full_year(),
                date.get_month() + 1,
                date.get_date(),
                date.get_hours(),
                date.get_minutes()
            )
        })
        .unwrap_or_else(|| "-".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn format_admin_timestamp_ms(value: Option<i64>) -> String {
    value.map(|ms| ms.to_string()).unwrap_or_else(|| "-".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_managed_users() -> Result<Vec<VaultManagedUser>, String> {
    let url = vault_api("users?limit=200");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Managed users not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_managed_users() -> Result<Vec<VaultManagedUser>, String> {
    Err("Managed users only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_managed_user(user_id: &str, payload: VaultUpdateUserPayload) -> Result<(), String> {
    let url = vault_api(&format!("users/{user_id}"));
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _: serde_json::Value = grpc_json("PUT", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _: serde_json::Value = rest_json("PUT", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Managed user update not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_managed_user(
    _user_id: &str,
    _payload: VaultUpdateUserPayload,
) -> Result<(), String> {
    Err("Managed user update only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_managed_user(user_id: &str) -> Result<(), String> {
    let url = vault_api(&format!("users/{user_id}"));
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Managed user delete not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_managed_user(_user_id: &str) -> Result<(), String> {
    Err("Managed user delete only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn reset_own_admin_device_records() -> Result<(), String> {
    let url = vault_api("security/self/reset-login-device");
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("POST", &url, Some("{}".to_string())).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("POST", &url, Some("{}".to_string())).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Security reset not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn reset_own_admin_device_records() -> Result<(), String> {
    Err("Security reset only supported in web build.".into())
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AdminLoginApprovalRow {
    #[serde(default)]
    request_id: String,
    #[serde(default)]
    target_admin_id: String,
    #[serde(default)]
    target_username: String,
    #[serde(default)]
    target_email: String,
    #[serde(default)]
    ip: Option<String>,
    #[serde(default)]
    machine_fingerprint: Option<String>,
    #[serde(default)]
    status: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    expires_at: String,
}

#[derive(Deserialize)]
struct AdminLoginApprovalsResponse {
    #[serde(default)]
    requests: Vec<AdminLoginApprovalRow>,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_admin_login_approvals() -> Result<Vec<AdminLoginApprovalRow>, String> {
    let url = vault_api("security/admin-login-approvals");
    let response: AdminLoginApprovalsResponse = match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await?,
        ApiTransport::Rest => rest_json("GET", &url, None).await?,
        ApiTransport::Graphql => {
            return Err("Admin login approvals not available via GraphQL.".into());
        }
    };
    Ok(response.requests)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_admin_login_approvals() -> Result<Vec<AdminLoginApprovalRow>, String> {
    Err("Admin login approvals only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn approve_admin_login_request(request_id: &str) -> Result<(), String> {
    let url = vault_api(&format!("security/admin-login-approvals/{request_id}/approve"));
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("POST", &url, Some("{}".to_string())).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("POST", &url, Some("{}".to_string())).await?;
            Ok(())
        }
        ApiTransport::Graphql => {
            Err("Admin login approval not available via GraphQL.".into())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn approve_admin_login_request(_request_id: &str) -> Result<(), String> {
    Err("Admin login approval only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_managed_user_bots(user_id: &str) -> Result<Vec<VaultManagedBot>, String> {
    let url = vault_api(&format!("users/{user_id}/bots"));
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Managed bots not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_managed_user_bots(_user_id: &str) -> Result<Vec<VaultManagedBot>, String> {
    Err("Managed user bots only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_managed_user_bot_detail(
    user_id: &str,
    bot_id: &str,
) -> Result<VaultManagedBotDetail, String> {
    let url = vault_api(&format!("users/{user_id}/bots/{bot_id}"));
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Managed bot detail not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_managed_user_bot_detail(
    _user_id: &str,
    _bot_id: &str,
) -> Result<VaultManagedBotDetail, String> {
    Err("Managed user bot detail only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_managed_user_audit_events(user_id: &str) -> Result<Vec<AuditEvent>, String> {
    let url = vault_api(&format!("users/{user_id}/audit-events?limit=150"));
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Managed user audit is not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_managed_user_audit_events(_user_id: &str) -> Result<Vec<AuditEvent>, String> {
    Err("Managed user audit only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_managed_user_bot(
    user_id: &str,
    payload: VaultCreateBotPayload,
) -> Result<(), String> {
    let url = vault_api(&format!("users/{user_id}/bots"));
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("POST", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _: serde_json::Value = rest_json("POST", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Managed bot create not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_managed_user_bot(
    _user_id: &str,
    _payload: VaultCreateBotPayload,
) -> Result<(), String> {
    Err("Managed bot create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_managed_user_bot(user_id: &str, bot_id: &str) -> Result<(), String> {
    let url = vault_api(&format!("users/{user_id}/bots/{bot_id}"));
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Managed bot delete not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_managed_user_bot(_user_id: &str, _bot_id: &str) -> Result<(), String> {
    Err("Managed bot delete only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_managed_user_bot(
    user_id: &str,
    bot_id: &str,
    payload: VaultUpdateBotPayload,
) -> Result<(), String> {
    let url = vault_api(&format!("users/{user_id}/bots/{bot_id}"));
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _: serde_json::Value = grpc_json("PUT", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _: serde_json::Value = rest_json("PUT", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Managed bot update not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_managed_user_bot(
    _user_id: &str,
    _bot_id: &str,
    _payload: VaultUpdateBotPayload,
) -> Result<(), String> {
    Err("Managed bot update only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_hot_leads() -> Result<VaultHotLeadsResponse, String> {
    async fn fetch_hot_lead_bucket(bucket: &str) -> Result<VaultHotLeadsResponse, String> {
        let url = vault_api(&format!("leads/hot?bucket={bucket}&limit=100"));
        match preferred_transport() {
            ApiTransport::Grpc => grpc_json("GET", &url, None).await,
            ApiTransport::Rest => rest_json("GET", &url, None).await,
            ApiTransport::Graphql => Err("Hot leads not available via GraphQL.".into()),
        }
    }

    let mut very_hot = fetch_hot_lead_bucket("very_hot").await?;
    let mut hot = fetch_hot_lead_bucket("hot").await?;

    very_hot.users.append(&mut hot.users);
    very_hot.emails.append(&mut hot.emails);
    very_hot
        .users
        .sort_by(|a, b| b.lead_score.cmp(&a.lead_score).then_with(|| b.last_activity_at.cmp(&a.last_activity_at)));
    very_hot
        .emails
        .sort_by(|a, b| b.lead_score.cmp(&a.lead_score).then_with(|| b.last_activity_at.cmp(&a.last_activity_at)));
    very_hot.bucket = "very_hot+hot".to_string();

    Ok(very_hot)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_hot_leads() -> Result<VaultHotLeadsResponse, String> {
    Err("Hot leads only supported in web build.".into())
}

fn format_cents(value: i64) -> String {
    format!("{:.2}", value as f64 / 100.0)
}

fn format_discount_tiers_input(tiers: &[ResellerDiscountTier]) -> String {
    tiers
        .iter()
        .map(|tier| format!("{}:{}", tier.min_quantity, tier.discount_percent))
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_discount_tiers_input(raw: &str) -> Result<Vec<ResellerDiscountTier>, String> {
    let mut tiers = Vec::new();
    for entry in raw
        .split(',')
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
    {
        let mut fields = entry.split(':');
        let min_quantity = fields
            .next()
            .and_then(|v| v.trim().parse::<i32>().ok())
            .ok_or_else(|| format!("Invalid tier '{entry}'. Expected min:discount"))?;
        let discount_percent = fields
            .next()
            .and_then(|v| v.trim().parse::<i32>().ok())
            .ok_or_else(|| format!("Invalid tier '{entry}'. Expected min:discount"))?;
        if min_quantity <= 0 {
            return Err("Tier min quantity must be greater than zero.".to_string());
        }
        if !(0..=100).contains(&discount_percent) {
            return Err("Tier discount must be between 0 and 100.".to_string());
        }
        tiers.push(ResellerDiscountTier {
            min_quantity,
            discount_percent,
        });
    }
    if tiers.is_empty() {
        return Err("At least one discount tier is required.".to_string());
    }
    tiers.sort_by_key(|tier| tier.min_quantity);
    Ok(tiers)
}

fn parse_reseller_tier_pricing_inputs<'a>(
    values: [(&'a str, &'a str); 6],
    discount_tiers: &[ResellerDiscountTier],
) -> Result<Vec<ResellerTierPricing>, String> {
    values
        .into_iter()
        .map(|(tier, raw_price)| {
            let base_license_price_cents = raw_price.trim().parse::<i64>().map_err(|_| {
                format!("{tier} price must be a positive integer amount in cents.")
            })?;
            if base_license_price_cents <= 0 {
                return Err(format!(
                    "{tier} price must be a positive integer amount in cents."
                ));
            }
            Ok(ResellerTierPricing {
                tier: tier.to_string(),
                base_license_price_cents,
                discount_tiers: discount_tiers.to_vec(),
            })
        })
        .collect()
}

fn reseller_tier_price(config: &ResellerPricingConfig, tier: &str) -> Option<i64> {
    config
        .tier_pricing
        .iter()
        .find(|entry| entry.tier == tier)
        .map(|entry| entry.base_license_price_cents)
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_performance(
    sort_by: &str,
    sort_order: &str,
    limit: usize,
) -> Result<Vec<ResellerPerformanceRow>, String> {
    let url = vault_api(&format!(
        "resellers/performance?sort_by={}&sort_order={}&limit={}",
        sort_by, sort_order, limit
    ));
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Reseller performance not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_reseller_performance(
    _sort_by: &str,
    _sort_order: &str,
    _limit: usize,
) -> Result<Vec<ResellerPerformanceRow>, String> {
    Err("Reseller performance only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_sales(limit: usize) -> Result<Vec<ResellerSaleRow>, String> {
    let url = vault_api(&format!("resellers/sales?limit={limit}"));
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Reseller sales not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_reseller_sales(_limit: usize) -> Result<Vec<ResellerSaleRow>, String> {
    Err("Reseller sales only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_pricing_config() -> Result<ResellerPricingConfig, String> {
    let url = vault_api("resellers/pricing-config");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Reseller pricing not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_reseller_pricing_config() -> Result<ResellerPricingConfig, String> {
    Err("Reseller pricing only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_whitelist() -> Result<Vec<WhitelistEntry>, String> {
    let url = vault_api("resellers/whitelist");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Reseller whitelist not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_reseller_whitelist() -> Result<Vec<WhitelistEntry>, String> {
    Err("Reseller whitelist only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn upsert_reseller_whitelist(payload: WhitelistUpsertPayload) -> Result<WhitelistEntry, String> {
    let url = vault_api("resellers/whitelist");
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("POST", &url, Some(body)).await,
        ApiTransport::Rest => rest_json("POST", &url, Some(body)).await,
        ApiTransport::Graphql => Err("Reseller whitelist not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn upsert_reseller_whitelist(_payload: WhitelistUpsertPayload) -> Result<WhitelistEntry, String> {
    Err("Reseller whitelist only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_reseller_whitelist_entry(email: &str) -> Result<(), String> {
    let url = vault_api("resellers/whitelist/delete");
    let body = serde_json::json!({ "email": email }).to_string();
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("POST", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("POST", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Reseller whitelist not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_reseller_whitelist_entry(_email: &str) -> Result<(), String> {
    Err("Reseller whitelist only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_affiliate_whitelist() -> Result<Vec<WhitelistEntry>, String> {
    let url = vault_api("affiliates/whitelist");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Affiliate whitelist not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_affiliate_whitelist() -> Result<Vec<WhitelistEntry>, String> {
    Err("Affiliate whitelist only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_affiliate_owed_by_coin() -> Result<Vec<AffiliateOwedByCoin>, String> {
    let url = vault_api("affiliates/owed-by-coin");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Affiliate owed-by-coin not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_affiliate_owed_by_coin() -> Result<Vec<AffiliateOwedByCoin>, String> {
    Err("Affiliate owed-by-coin only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn upsert_affiliate_whitelist(payload: WhitelistUpsertPayload) -> Result<WhitelistEntry, String> {
    let url = vault_api("affiliates/whitelist");
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("POST", &url, Some(body)).await,
        ApiTransport::Rest => rest_json("POST", &url, Some(body)).await,
        ApiTransport::Graphql => Err("Affiliate whitelist not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn upsert_affiliate_whitelist(_payload: WhitelistUpsertPayload) -> Result<WhitelistEntry, String> {
    Err("Affiliate whitelist only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_affiliate_whitelist_entry(email: &str) -> Result<(), String> {
    let url = vault_api("affiliates/whitelist/delete");
    let body = serde_json::json!({ "email": email }).to_string();
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("POST", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("POST", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Affiliate whitelist not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_affiliate_whitelist_entry(_email: &str) -> Result<(), String> {
    Err("Affiliate whitelist only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_reseller_pricing_config(
    payload: ResellerPricingConfigUpdatePayload,
) -> Result<ResellerPricingConfig, String> {
    let url = vault_api("resellers/pricing-config");
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("PUT", &url, Some(body)).await,
        ApiTransport::Rest => rest_json("PUT", &url, Some(body)).await,
        ApiTransport::Graphql => Err("Reseller pricing not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_reseller_pricing_config(
    _payload: ResellerPricingConfigUpdatePayload,
) -> Result<ResellerPricingConfig, String> {
    Err("Reseller pricing update only supported in web build.".into())
}

fn parse_tags(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|tag| tag.trim())
        .filter(|tag| !tag.is_empty())
        .map(|tag| tag.to_string())
        .collect()
}

fn normalize_optional_input(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
async fn send_campaign(payload: CampaignPayload) -> Result<CampaignSummary, String> {
    let url = vault_api("email/campaigns");
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    rest_json("POST", &url, Some(body)).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_campaign(_payload: CampaignPayload) -> Result<CampaignSummary, String> {
    Err("Campaign send only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_campaigns() -> Result<Vec<CampaignSummary>, String> {
    let url = vault_api("email/campaigns");
    rest_json("GET", &url, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_campaigns() -> Result<Vec<CampaignSummary>, String> {
    Err("Campaign fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_campaign_variant_report(campaign_id: &str) -> Result<CampaignVariantReport, String> {
    let url = vault_api(&format!("email/campaigns/{campaign_id}/variants"));
    rest_json("GET", &url, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_campaign_variant_report(_campaign_id: &str) -> Result<CampaignVariantReport, String> {
    Err("Campaign variant fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_credentials() -> Result<Vec<CredentialRow>, String> {
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", "/api/credentials", None).await,
        ApiTransport::Rest => rest_json("GET", "/api/credentials", None).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CredentialListData {
                credentials: Vec<CredentialRow>,
            }
            let data: CredentialListData = graphql_request(
                core_graphql_endpoint(),
                "query Credentials { credentials { credential_id: credentialId broker label is_active: isActive } }",
                json!({}),
            )
            .await?;
            Ok(data.credentials)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_credentials() -> Result<Vec<CredentialRow>, String> {
    Err("Credential fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_credential(payload: CredentialCreatePayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("POST", "/api/credentials", Some(body)).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("POST", "/api/credentials", Some(body)).await?;
            Ok(())
        }
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CredentialCreateData {
                create_credential: bool,
            }
            let _ = graphql_request::<CredentialCreateData>(
                core_graphql_endpoint(),
                "mutation CreateCredential($input: CredentialInput!) { create_credential: createCredential(input: $input) }",
                json!({
                    "input": {
                        "broker": payload.broker,
                        "label": payload.label,
                        "apiKey": payload.api_key,
                        "secretKey": payload.secret_key,
                        "passphrase": payload.passphrase
                    }
                }),
            )
            .await?;
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_credential(_payload: CredentialCreatePayload) -> Result<(), String> {
    Err("Credential create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn rotate_credential(
    credential_id: &str,
    payload: CredentialRotatePayload,
) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    let url = format!("/api/credentials/{credential_id}/rotate");
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("POST", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("POST", &url, Some(body)).await?;
            Ok(())
        }
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CredentialRotateData {
                rotate_credential: bool,
            }
            let _ = graphql_request::<CredentialRotateData>(
                core_graphql_endpoint(),
                "mutation RotateCredential($credential_id: String!, $input: CredentialRotateInput!) { rotate_credential: rotateCredential(credentialId: $credential_id, input: $input) }",
                json!({
                    "credential_id": credential_id,
                    "input": {
                        "apiKey": payload.api_key,
                        "secretKey": payload.secret_key,
                        "passphrase": payload.passphrase
                    }
                }),
            )
            .await?;
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn rotate_credential(
    _credential_id: &str,
    _payload: CredentialRotatePayload,
) -> Result<(), String> {
    Err("Credential rotate only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn revoke_credential(credential_id: &str) -> Result<(), String> {
    let url = format!("/api/credentials/{credential_id}");
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CredentialRevokeData {
                revoke_credential: bool,
            }
            let _ = graphql_request::<CredentialRevokeData>(
                core_graphql_endpoint(),
                "mutation RevokeCredential($credential_id: String!) { revoke_credential: revokeCredential(credentialId: $credential_id) }",
                json!({ "credential_id": credential_id }),
            )
            .await?;
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn revoke_credential(_credential_id: &str) -> Result<(), String> {
    Err("Credential revoke only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn upsert_risk_limits(payload: RiskLimitPayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("POST", "/api/risk/limits", Some(body)).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("POST", "/api/risk/limits", Some(body)).await?;
            Ok(())
        }
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct RiskLimitUpsertData {
                upsert_risk_limits: bool,
            }
            let _ = graphql_request::<RiskLimitUpsertData>(
                core_graphql_endpoint(),
                "mutation UpsertRiskLimits($input: RiskLimitInput!) { upsert_risk_limits: upsertRiskLimits(input: $input) }",
                json!({
                    "input": {
                        "orgId": payload.org_id,
                        "scopeType": payload.scope_type,
                        "scopeId": payload.scope_id,
                        "maxPositionSize": payload.max_position_size,
                        "maxDailyLoss": payload.max_daily_loss,
                        "maxNotionalPerOrder": payload.max_notional_per_order,
                        "maxDailyNotional": payload.max_daily_notional,
                        "maxOpenOrders": payload.max_open_orders,
                        "maxLeverage": payload.max_leverage,
                        "allowedMarginTypes": payload.allowed_margin_types,
                        "killSwitch": payload.kill_switch,
                        "isPaused": payload.is_paused
                    }
                }),
            )
            .await?;
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn upsert_risk_limits(_payload: RiskLimitPayload) -> Result<(), String> {
    Err("Risk limits update only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_risk_limits(
    scope_type: &str,
    scope_id: &str,
    org_id: &str,
) -> Result<RiskLimitResponse, String> {
    let url = if org_id.is_empty() {
        format!("/api/risk/limits?scope_type={scope_type}&scope_id={scope_id}")
    } else {
        format!("/api/risk/limits?scope_type={scope_type}&scope_id={scope_id}&org_id={org_id}")
    };
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct RiskLimitData {
                risk_limits: RiskLimitResponse,
            }
            let data: RiskLimitData = graphql_request(
                core_graphql_endpoint(),
                "query RiskLimits($scope_type: String!, $scope_id: String!, $org_id: String) { risk_limits: riskLimits(scopeType: $scope_type, scopeId: $scope_id, orgId: $org_id) { max_position_size: maxPositionSize max_daily_loss: maxDailyLoss max_notional_per_order: maxNotionalPerOrder max_daily_notional: maxDailyNotional max_open_orders: maxOpenOrders max_leverage: maxLeverage allowed_margin_types: allowedMarginTypes kill_switch: killSwitch is_paused: isPaused } }",
                json!({
                    "scope_type": scope_type,
                    "scope_id": scope_id,
                    "org_id": if org_id.is_empty() { serde_json::Value::Null } else { json!(org_id) }
                }),
            )
            .await?;
            Ok(data.risk_limits)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_risk_limits(
    _scope_type: &str,
    _scope_id: &str,
    _org_id: &str,
) -> Result<RiskLimitResponse, String> {
    Err("Risk limits fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_audit_events() -> Result<Vec<AuditEvent>, String> {
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", "/api/audit/events", None).await,
        ApiTransport::Rest => rest_json("GET", "/api/audit/events", None).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct AuditEventsData {
                audit_events: Vec<AuditEvent>,
            }
            let data: AuditEventsData = graphql_request(
                core_graphql_endpoint(),
                "query AuditEvents { audit_events: auditEvents { event_id: eventId actor_id: actorId action resource metadata created_at: createdAt } }",
                json!({}),
            )
            .await?;
            Ok(data.audit_events)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_audit_events() -> Result<Vec<AuditEvent>, String> {
    Err("Audit fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_order_lifecycle(order_id: &str) -> Result<Vec<OrderEvent>, String> {
    let url = format!("/api/orders/{order_id}/lifecycle");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct OrderLifecycleData {
                order_lifecycle: Vec<OrderEvent>,
            }
            let data: OrderLifecycleData = graphql_request(
                core_graphql_endpoint(),
                "query OrderLifecycle($order_id: String!) { order_lifecycle: orderLifecycle(orderId: $order_id) { event_id: eventId status reason metadata created_at: createdAt } }",
                json!({ "order_id": order_id }),
            )
            .await?;
            Ok(data.order_lifecycle)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_order_lifecycle(_order_id: &str) -> Result<Vec<OrderEvent>, String> {
    Err("Order lifecycle fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_report_json(bot_id: &str) -> Result<String, String> {
    let url = format!("/api/reports/trades?bot_id={bot_id}");
    match preferred_transport() {
        ApiTransport::Grpc => {
            let value: serde_json::Value = grpc_json("GET", &url, None).await?;
            serde_json::to_string_pretty(&value).map_err(|e| format!("{e:?}"))
        }
        ApiTransport::Rest => {
            let value: serde_json::Value = rest_json("GET", &url, None).await?;
            serde_json::to_string_pretty(&value).map_err(|e| format!("{e:?}"))
        }
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct ReportJsonData {
                report_json: serde_json::Value,
            }
            let data: ReportJsonData = graphql_request(
                core_graphql_endpoint(),
                "query TradeReportJson($bot_id: String!) { report_json: tradeReportJson(botId: $bot_id) }",
                json!({ "bot_id": bot_id }),
            )
            .await?;
            serde_json::to_string_pretty(&data.report_json).map_err(|e| format!("{e:?}"))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_report_json(_bot_id: &str) -> Result<String, String> {
    Err("Report fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn download_report_csv(bot_id: &str) -> Result<(), String> {
    use wasm_bindgen::JsCast;

    let url = format!("/api/reports/trades.csv?bot_id={bot_id}");
    let bytes = match preferred_transport() {
        ApiTransport::Grpc => grpc_bytes("GET", &url).await?,
        ApiTransport::Rest => rest_request_bytes("GET", &url, None).await?,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct ReportCsvData {
                report_csv: String,
            }
            let data: ReportCsvData = graphql_request(
                core_graphql_endpoint(),
                "query TradeReportCsv($bot_id: String!) { report_csv: tradeReportCsv(botId: $bot_id) }",
                json!({ "bot_id": bot_id }),
            )
            .await?;
            data.report_csv.into_bytes()
        }
    };
    let array = js_sys::Uint8Array::from(bytes.as_slice());
    let blob = web_sys::Blob::new_with_u8_array_sequence(&js_sys::Array::of1(&array.into()))
        .map_err(|e| format!("{e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| format!("{e:?}"))?;
    let window = web_sys::window().ok_or("No window")?;
    let document = window.document().ok_or("No document")?;
    let element = document
        .create_element("a")
        .map_err(|_| "Failed to create element")?;
    let anchor: web_sys::HtmlAnchorElement = element.dyn_into().map_err(|_| "Bad anchor")?;
    anchor.set_href(&url);
    anchor.set_download("trades.csv");
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn download_report_csv(_bot_id: &str) -> Result<(), String> {
    Err("Report download only supported in web build.".into())
}
