#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
#[cfg(target_arch = "wasm32")]
use dioxus_router::use_navigator;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
use serde::de::DeserializeOwned;
#[cfg(target_arch = "wasm32")]
use serde_json::json;
#[cfg(target_arch = "wasm32")]
use js_sys::Uint8Array;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::JsFuture;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use web_sys::{Headers, Request, RequestInit, Response};

use crate::{
    app::VAULT_API_PREFIX,
    i18n::{t, Language},
    seo::{apply_seo, console_seo},
};
#[cfg(target_arch = "wasm32")]
use crate::app::Route;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_bytes, grpc_json, grpc_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{set_credentials, set_csrf_header};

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
    let request = Request::new_with_str_and_init(url, &opts).map_err(|_| "Failed to build request")?;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AccessLevel {
    Full,
    ReadOnly,
    Suspended,
}

impl AccessLevel {
    fn label(&self) -> &'static str {
        match self {
            AccessLevel::Full => "Full",
            AccessLevel::ReadOnly => "Read-only",
            AccessLevel::Suspended => "Suspended",
        }
    }

    fn badge_class(&self) -> &'static str {
        match self {
            AccessLevel::Full => "badge badge-success",
            AccessLevel::ReadOnly => "badge badge-info",
            AccessLevel::Suspended => "badge badge-danger",
        }
    }

    fn cycle(&self) -> Self {
        match self {
            AccessLevel::Full => AccessLevel::ReadOnly,
            AccessLevel::ReadOnly => AccessLevel::Suspended,
            AccessLevel::Suspended => AccessLevel::Full,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct AdminUser {
    id: &'static str,
    name: &'static str,
    email: &'static str,
    role: &'static str,
    access: AccessLevel,
    active_bots: usize,
    flagged: bool,
    last_seen: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
struct BotSession {
    id: &'static str,
    name: &'static str,
    status: &'static str,
    risk_score: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct VaultManagedUser {
    user_id: String,
    username: Option<String>,
    email: Option<String>,
    tier: Option<String>,
    is_active: Option<bool>,
    email_verified: Option<bool>,
    two_factor_enabled: Option<bool>,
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
    tier: Option<String>,
    is_active: Option<bool>,
    email_verified: Option<bool>,
    two_factor_enabled: Option<bool>,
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
struct VaultHotLeadsResponse {
    bucket: String,
    users: Vec<VaultHotLeadUser>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Coupon {
    code: String,
    discount_percent: i32,
    active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CouponUpsertPayload {
    code: String,
    discount_percent: i32,
    active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CouponUpdatePayload {
    discount_percent: Option<i32>,
    active: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CampaignPayload {
    name: String,
    subject: String,
    html: String,
    recipients: Option<Vec<String>>,
    send_to_newsletter: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct CampaignSummary {
    id: String,
    name: String,
    subject: String,
    status: String,
    recipient_count: i32,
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

#[derive(Clone, Debug, PartialEq, Serialize)]
struct BusinessMetricsUpsertPayload {
    month: String,
    revenue_gross: Option<f64>,
    revenue_net: Option<f64>,
    refunds: Option<f64>,
    chargebacks: Option<f64>,
    mrr: Option<f64>,
    arr: Option<f64>,
    churn_rate: Option<f64>,
    active_subscriptions: Option<i32>,
    new_subscriptions: Option<i32>,
    canceled_subscriptions: Option<i32>,
    reactivated_subscriptions: Option<i32>,
    trials_started: Option<i32>,
    trials_converted: Option<i32>,
    tier_purchases: Option<HashMap<String, i32>>,
    arpu: Option<f64>,
    ltv: Option<f64>,
    gross_margin: Option<f64>,
    notes: Option<String>,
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
    base_license_price_cents: i64,
    discount_tiers: Vec<ResellerDiscountTier>,
    updated_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct ResellerPricingConfigUpdatePayload {
    base_license_price_cents: i64,
    discount_tiers: Vec<ResellerDiscountTier>,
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

    let users = use_signal(seed_users);
    let bot_sessions = use_signal(seed_bot_sessions);
    let audit_log = use_signal(seed_audit_log);
    let selected_user = use_signal(|| users.read().first().map(|u| u.id.to_string()));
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
    let mut reseller_base_price = use_signal(|| "7900".to_string());
    let mut reseller_discount_tiers = use_signal(|| "5:5,10:10,25:15,50:20".to_string());
    let mut new_coupon_code = use_signal(String::new);
    let mut new_coupon_discount = use_signal(|| 10_i32);
    let mut new_coupon_active = use_signal(|| true);
    let mut newsletter_subject = use_signal(String::new);
    let mut newsletter_html = use_signal(String::new);
    let newsletter_status = use_signal(|| Option::<String>::None);
    let blog_posts = use_signal(|| Vec::<BlogPostAdmin>::new());
    let blog_error = use_signal(|| Option::<String>::None);
    let blog_loading = use_signal(|| false);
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
    let mut metrics_month = use_signal(String::new);
    let mut metrics_revenue_gross = use_signal(String::new);
    let mut metrics_revenue_net = use_signal(String::new);
    let mut metrics_refunds = use_signal(String::new);
    let mut metrics_chargebacks = use_signal(String::new);
    let mut metrics_mrr = use_signal(String::new);
    let mut metrics_arr = use_signal(String::new);
    let mut metrics_churn_rate = use_signal(String::new);
    let mut metrics_active_subscriptions = use_signal(String::new);
    let mut metrics_new_subscriptions = use_signal(String::new);
    let mut metrics_canceled_subscriptions = use_signal(String::new);
    let mut metrics_reactivated_subscriptions = use_signal(String::new);
    let mut metrics_trials_started = use_signal(String::new);
    let mut metrics_trials_converted = use_signal(String::new);
    let mut metrics_arpu = use_signal(String::new);
    let mut metrics_ltv = use_signal(String::new);
    let mut metrics_gross_margin = use_signal(String::new);
    let mut metrics_tier_purchases = use_signal(String::new);
    let mut metrics_notes = use_signal(String::new);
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
    let managed_users = use_signal(|| Vec::<VaultManagedUser>::new());
    let managed_users_status = use_signal(|| Option::<String>::None);
    let managed_security_status = use_signal(|| Option::<String>::None);
    let mut managed_selected_user_id = use_signal(String::new);
    let managed_user_bots = use_signal(|| Vec::<VaultManagedBot>::new());
    let managed_user_bots_status = use_signal(|| Option::<String>::None);
    let mut managed_tier_edit = use_signal(|| "free".to_string());
    let mut managed_active_edit = use_signal(|| true);
    let mut managed_email_verified_edit = use_signal(|| false);
    let mut managed_two_factor_edit = use_signal(|| false);
    let mut managed_new_bot_name = use_signal(String::new);
    let mut managed_new_bot_broker = use_signal(|| "binance".to_string());
    let mut managed_new_bot_symbol = use_signal(|| "BTCUSDT".to_string());
    let mut managed_new_bot_quantity = use_signal(|| "0.001".to_string());
    let hot_leads = use_signal(|| Vec::<VaultHotLeadUser>::new());
    let hot_leads_status = use_signal(|| Option::<String>::None);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![navigator, auth_checked];
            move || {
                spawn_local(async move {
                    if verify_vault_access().await.is_err() {
                        navigator.replace(Route::HomeRoute { lang: language });
                        return;
                    }
                    auth_checked.set(true);
                });
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        auth_checked.set(true);
    }

    if !*auth_checked.read() {
        return rsx! {
            div { class: "gradient-bg",
                div { class: "container", style: "padding: 6rem 0; text-align: center; color: var(--text-muted);",
                    "Checking access..."
                }
            }
        };
    }

    let total_users = users.read().len();
    let locked_accounts = users.read().iter().filter(|u| u.access == AccessLevel::Suspended).count();
    let risk_kill_switch_checked = *risk_kill_switch.read();
    let risk_paused_checked = *risk_paused.read();
    let credentials_snapshot = credentials.read().clone();
    let total_bots: usize = bot_sessions
        .read()
        .values()
        .map(|sessions| sessions.len())
        .sum();

    let push_audit = {
        to_owned![audit_log];
        move |entry: String| {
            let mut log = audit_log.write();
            log.insert(0, entry);
            if log.len() > 20 {
                log.pop();
            }
        }
    };

    let cycle_access = {
        to_owned![users, push_audit];
        move |user_id: String| {
            let mut list = users.write();
            if let Some(user) = list.iter_mut().find(|u| u.id == user_id) {
                user.access = user.access.cycle();
                push_audit(format!("{} -> access set to {}", user.name, user.access.label()));
            }
        }
    };

    let suspend_user = {
        to_owned![users, push_audit];
        move |user_id: String| {
            let mut list = users.write();
            if let Some(user) = list.iter_mut().find(|u| u.id == user_id) {
                user.access = AccessLevel::Suspended;
                user.flagged = true;
                push_audit(format!("{} suspended and flagged", user.name));
            }
        }
    };

    let promote_user = {
        to_owned![users, push_audit];
        move |user_id: String| {
            let mut list = users.write();
            if let Some(user) = list.iter_mut().find(|u| u.id == user_id) {
                user.role = "Admin";
                user.access = AccessLevel::Full;
                push_audit(format!("{} promoted to Admin", user.name));
            }
        }
    };

    let terminate_bot = {
        to_owned![bot_sessions, push_audit];
        move |user_id: String, bot_id: String| {
            let mut sessions = bot_sessions.write();
            if let Some(list) = sessions.get_mut(&user_id) {
                list.retain(|b| b.id != bot_id);
                push_audit(format!("Terminated bot {} for user {}", bot_id, user_id));
            }
        }
    };

    let terminate_all_bots = {
        to_owned![bot_sessions, push_audit];
        move |user_id: String| {
            let mut sessions = bot_sessions.write();
            if let Some(list) = sessions.get_mut(&user_id) {
                let count = list.len();
                list.clear();
                push_audit(format!("Terminated {} bot sessions for {}", count, user_id));
            }
        }
    };

    let create_coupon_action = {
        to_owned![coupons, new_coupon_code, new_coupon_discount, new_coupon_active, coupon_error];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let code = new_coupon_code.read().trim().to_string();
                let discount = *new_coupon_discount.read();
                let active = *new_coupon_active.read();
                if code.is_empty() {
                    coupon_error.set(Some("Coupon code is required.".to_string()));
                    return;
                }
                coupon_error.set(None);
                spawn_local(async move {
                    let payload = CouponUpsertPayload {
                        code,
                        discount_percent: discount,
                        active,
                    };
                    match create_coupon(payload).await {
                        Ok(coupon) => {
                            let mut list = coupons.write();
                            if let Some(existing) = list.iter_mut().find(|c| c.code == coupon.code) {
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
                let (discount_percent, active) = {
                    let list = coupons.read();
                    match list.iter().find(|c| c.code == code) {
                        Some(coupon) => (coupon.discount_percent, coupon.active),
                        None => return,
                    }
                };
                spawn_local(async move {
                    let payload = CouponUpdatePayload {
                        discount_percent: Some(discount_percent),
                        active: Some(active),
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

    let send_newsletter_action = {
        to_owned![newsletter_subject, newsletter_html, newsletter_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let subject = newsletter_subject.read().trim().to_string();
                let html = newsletter_html.read().trim().to_string();
                if subject.is_empty() || html.is_empty() {
                    newsletter_status.set(Some("Subject and HTML are required.".to_string()));
                    return;
                }
                newsletter_status.set(Some("Sending...".to_string()));
                spawn_local(async move {
                    let payload = CampaignPayload {
                        name: "newsletter".to_string(),
                        subject,
                        html,
                        recipients: None,
                        send_to_newsletter: Some(true),
                    };
                    match send_campaign(payload).await {
                        Ok(summary) => {
                            newsletter_status.set(Some(format!(
                                "Sent campaign to {} subscribers. Status: {}",
                                summary.recipient_count, summary.status
                            )));
                        }
                        Err(err) => newsletter_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_credentials = {
        to_owned![credentials, credential_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                credential_status.set(Some("Loading credentials...".to_string()));
                spawn_local(async move {
                    match fetch_credentials().await {
                        Ok(list) => {
                            credentials.set(list);
                            credential_status.set(Some("Credentials loaded.".to_string()));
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
        move |_| {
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
                credential_status.set(Some("Creating credential...".to_string()));
                spawn_local(async move {
                    match create_credential(payload).await {
                        Ok(_) => credential_status.set(Some("Credential created.".to_string())),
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
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let credential_id = rotate_credential_id.read().trim().to_string();
                if credential_id.is_empty() {
                    credential_status.set(Some("Credential ID is required.".to_string()));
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
                credential_status.set(Some("Rotating credential...".to_string()));
                spawn_local(async move {
                    match rotate_credential(&credential_id, payload).await {
                        Ok(_) => credential_status.set(Some("Credential rotated.".to_string())),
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
                credential_status.set(Some("Revoking credential...".to_string()));
                spawn_local(async move {
                    match revoke_credential(&credential_id).await {
                        Ok(_) => credential_status.set(Some("Credential revoked.".to_string())),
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
        move |_| {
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
                    allowed_margin_types: parse_margin_types(risk_allowed_margin_types.read().as_str()),
                    kill_switch: Some(*risk_kill_switch.read()),
                    is_paused: Some(*risk_paused.read()),
                };
                risk_status.set(Some("Saving risk limits...".to_string()));
                spawn_local(async move {
                    match upsert_risk_limits(payload).await {
                        Ok(_) => risk_status.set(Some("Risk limits saved.".to_string())),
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
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let scope_type = risk_scope_type.read().trim().to_string();
                let scope_id = risk_scope_id.read().trim().to_string();
                let org_id = risk_org_id.read().trim().to_string();
                if scope_id.is_empty() {
                    risk_status.set(Some("Scope ID is required.".to_string()));
                    return;
                }
                risk_status.set(Some("Loading risk limits...".to_string()));
                spawn_local(async move {
                    match fetch_risk_limits(&scope_type, &scope_id, &org_id).await {
                        Ok(limits) => {
                            risk_max_position_size.set(format_optional_f64(limits.max_position_size));
                            risk_max_daily_loss.set(format_optional_f64(limits.max_daily_loss));
                            risk_max_notional.set(format_optional_f64(limits.max_notional_per_order));
                            risk_max_daily_notional.set(format_optional_f64(limits.max_daily_notional));
                            risk_max_open_orders.set(format_optional_i32(limits.max_open_orders));
                            risk_max_leverage.set(format_optional_i32(limits.max_leverage));
                            risk_allowed_margin_types.set(format_margin_types(limits.allowed_margin_types));
                            risk_kill_switch.set(limits.kill_switch.unwrap_or(false));
                            risk_paused.set(limits.is_paused.unwrap_or(false));
                            risk_status.set(Some("Risk limits loaded.".to_string()));
                        }
                        Err(err) => risk_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_audit_action = {
        to_owned![audit_events, audit_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                audit_status.set(Some("Loading audit events...".to_string()));
                spawn_local(async move {
                    match fetch_audit_events().await {
                        Ok(events) => {
                            audit_events.set(events);
                            audit_status.set(Some("Audit events loaded.".to_string()));
                        }
                        Err(err) => audit_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let load_lifecycle_action = {
        to_owned![lifecycle_order_id, lifecycle_events, lifecycle_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let order_id = lifecycle_order_id.read().trim().to_string();
                if order_id.is_empty() {
                    lifecycle_status.set(Some("Order ID is required.".to_string()));
                    return;
                }
                lifecycle_status.set(Some("Loading order lifecycle...".to_string()));
                spawn_local(async move {
                    match fetch_order_lifecycle(&order_id).await {
                        Ok(events) => {
                            lifecycle_events.set(events);
                            lifecycle_status.set(Some("Order lifecycle loaded.".to_string()));
                        }
                        Err(err) => lifecycle_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let fetch_report_action = {
        to_owned![report_bot_id, report_json, report_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let bot_id = report_bot_id.read().trim().to_string();
                if bot_id.is_empty() {
                    report_status.set(Some("Bot ID is required.".to_string()));
                    return;
                }
                report_status.set(Some("Loading report...".to_string()));
                spawn_local(async move {
                    match fetch_report_json(&bot_id).await {
                        Ok(json) => {
                            report_json.set(Some(json));
                            report_status.set(Some("Report loaded.".to_string()));
                        }
                        Err(err) => report_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let download_report_action = {
        to_owned![report_bot_id, report_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let bot_id = report_bot_id.read().trim().to_string();
                if bot_id.is_empty() {
                    report_status.set(Some("Bot ID is required.".to_string()));
                    return;
                }
                report_status.set(Some("Preparing CSV download...".to_string()));
                spawn_local(async move {
                    match download_report_csv(&bot_id).await {
                        Ok(_) => report_status.set(Some("CSV download started.".to_string())),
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
                    blog_error.set(Some("Slug, title, and excerpt are required.".to_string()));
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
        to_owned![blog_posts, blog_error];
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
        to_owned![blog_posts, blog_error];
        move |slug: String| {
            #[cfg(target_arch = "wasm32")]
            {
                spawn_local(async move {
                    match delete_blog_post(slug.clone()).await {
                        Ok(()) => {
                            let mut list = blog_posts.write();
                            list.retain(|p| p.slug != slug);
                        }
                        Err(err) => blog_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let save_business_metrics_action = {
        to_owned![
            business_metrics,
            business_metrics_error,
            business_metrics_status,
            metrics_month,
            metrics_revenue_gross,
            metrics_revenue_net,
            metrics_refunds,
            metrics_chargebacks,
            metrics_mrr,
            metrics_arr,
            metrics_churn_rate,
            metrics_active_subscriptions,
            metrics_new_subscriptions,
            metrics_canceled_subscriptions,
            metrics_reactivated_subscriptions,
            metrics_trials_started,
            metrics_trials_converted,
            metrics_arpu,
            metrics_ltv,
            metrics_gross_margin,
            metrics_tier_purchases,
            metrics_notes
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let month = metrics_month.read().trim().to_string();
                if month.is_empty() {
                    business_metrics_error.set(Some("Month is required (YYYY-MM).".to_string()));
                    return;
                }
                business_metrics_error.set(None);
                business_metrics_status.set(Some("Saving metrics...".to_string()));
                let payload = BusinessMetricsUpsertPayload {
                    month,
                    revenue_gross: parse_optional_f64(metrics_revenue_gross.read().as_str()),
                    revenue_net: parse_optional_f64(metrics_revenue_net.read().as_str()),
                    refunds: parse_optional_f64(metrics_refunds.read().as_str()),
                    chargebacks: parse_optional_f64(metrics_chargebacks.read().as_str()),
                    mrr: parse_optional_f64(metrics_mrr.read().as_str()),
                    arr: parse_optional_f64(metrics_arr.read().as_str()),
                    churn_rate: parse_optional_f64(metrics_churn_rate.read().as_str()),
                    active_subscriptions: parse_optional_i32(metrics_active_subscriptions.read().as_str()),
                    new_subscriptions: parse_optional_i32(metrics_new_subscriptions.read().as_str()),
                    canceled_subscriptions: parse_optional_i32(metrics_canceled_subscriptions.read().as_str()),
                    reactivated_subscriptions: parse_optional_i32(metrics_reactivated_subscriptions.read().as_str()),
                    trials_started: parse_optional_i32(metrics_trials_started.read().as_str()),
                    trials_converted: parse_optional_i32(metrics_trials_converted.read().as_str()),
                    tier_purchases: parse_tier_purchases(metrics_tier_purchases.read().as_str()),
                    arpu: parse_optional_f64(metrics_arpu.read().as_str()),
                    ltv: parse_optional_f64(metrics_ltv.read().as_str()),
                    gross_margin: parse_optional_f64(metrics_gross_margin.read().as_str()),
                    notes: parse_optional_string(metrics_notes.read().as_str()),
                };
                spawn_local(async move {
                    match upsert_business_metrics(payload).await {
                        Ok(updated) => {
                            let mut list = business_metrics.write();
                            if let Some(existing) = list.iter_mut().find(|m| m.month == updated.month) {
                                *existing = updated;
                            } else {
                                list.push(updated);
                            }
                            list.sort_by(|a, b| b.month.cmp(&a.month));
                            business_metrics_status.set(Some("Metrics saved.".to_string()));
                        }
                        Err(err) => business_metrics_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let refresh_business_metrics_action = {
        to_owned![business_metrics, business_metrics_error, business_metrics_loading];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                business_metrics_loading.set(true);
                spawn_local(async move {
                    match fetch_business_metrics().await {
                        Ok(list) => business_metrics.set(list),
                        Err(err) => business_metrics_error.set(Some(err)),
                    }
                    business_metrics_loading.set(false);
                });
            }
        }
    };

    let delete_business_metrics_action = {
        to_owned![business_metrics, business_metrics_error];
        move |_month: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let month = _month.clone();
                let month_for_retain = month.clone();
                spawn_local(async move {
                    match delete_business_metrics(&month).await {
                        Ok(()) => {
                            let mut list = business_metrics.write();
                            list.retain(|m| m.month != month_for_retain);
                        }
                        Err(err) => business_metrics_error.set(Some(err)),
                    }
                });
            }
        }
    };

    let load_metrics_form = {
        to_owned![
            metrics_month,
            metrics_revenue_gross,
            metrics_revenue_net,
            metrics_refunds,
            metrics_chargebacks,
            metrics_mrr,
            metrics_arr,
            metrics_churn_rate,
            metrics_active_subscriptions,
            metrics_new_subscriptions,
            metrics_canceled_subscriptions,
            metrics_reactivated_subscriptions,
            metrics_trials_started,
            metrics_trials_converted,
            metrics_arpu,
            metrics_ltv,
            metrics_gross_margin,
            metrics_tier_purchases,
            metrics_notes
        ];
        move |metric: BusinessMetricsMonth| {
            metrics_month.set(metric.month);
            metrics_revenue_gross.set(metric.revenue_gross.to_string());
            metrics_revenue_net.set(metric.revenue_net.to_string());
            metrics_refunds.set(metric.refunds.to_string());
            metrics_chargebacks.set(metric.chargebacks.to_string());
            metrics_mrr.set(metric.mrr.to_string());
            metrics_arr.set(metric.arr.to_string());
            metrics_churn_rate.set(metric.churn_rate.to_string());
            metrics_active_subscriptions.set(metric.active_subscriptions.to_string());
            metrics_new_subscriptions.set(metric.new_subscriptions.to_string());
            metrics_canceled_subscriptions.set(metric.canceled_subscriptions.to_string());
            metrics_reactivated_subscriptions.set(metric.reactivated_subscriptions.to_string());
            metrics_trials_started.set(metric.trials_started.to_string());
            metrics_trials_converted.set(metric.trials_converted.to_string());
            metrics_arpu.set(format_optional_f64(metric.arpu));
            metrics_ltv.set(format_optional_f64(metric.ltv));
            metrics_gross_margin.set(format_optional_f64(metric.gross_margin));
            metrics_tier_purchases.set(format_tier_purchases(&metric.tier_purchases));
            metrics_notes.set(metric.notes.unwrap_or_default());
        }
    };

    let clear_metrics_form = {
        to_owned![
            metrics_month,
            metrics_revenue_gross,
            metrics_revenue_net,
            metrics_refunds,
            metrics_chargebacks,
            metrics_mrr,
            metrics_arr,
            metrics_churn_rate,
            metrics_active_subscriptions,
            metrics_new_subscriptions,
            metrics_canceled_subscriptions,
            metrics_reactivated_subscriptions,
            metrics_trials_started,
            metrics_trials_converted,
            metrics_arpu,
            metrics_ltv,
            metrics_gross_margin,
            metrics_tier_purchases,
            metrics_notes
        ];
        move |_| {
            metrics_month.set(String::new());
            metrics_revenue_gross.set(String::new());
            metrics_revenue_net.set(String::new());
            metrics_refunds.set(String::new());
            metrics_chargebacks.set(String::new());
            metrics_mrr.set(String::new());
            metrics_arr.set(String::new());
            metrics_churn_rate.set(String::new());
            metrics_active_subscriptions.set(String::new());
            metrics_new_subscriptions.set(String::new());
            metrics_canceled_subscriptions.set(String::new());
            metrics_reactivated_subscriptions.set(String::new());
            metrics_trials_started.set(String::new());
            metrics_trials_converted.set(String::new());
            metrics_arpu.set(String::new());
            metrics_ltv.set(String::new());
            metrics_gross_margin.set(String::new());
            metrics_tier_purchases.set(String::new());
            metrics_notes.set(String::new());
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
            to_owned![
                managed_users,
                managed_users_status,
                managed_selected_user_id,
                managed_tier_edit,
                managed_active_edit,
                managed_email_verified_edit,
                managed_two_factor_edit
            ];
            move || {
                spawn_local(async move {
                    match fetch_managed_users().await {
                        Ok(list) => {
                            managed_users.set(list.clone());
                            if let Some(first) = list.first() {
                                managed_selected_user_id.set(first.user_id.clone());
                                managed_tier_edit.set(first.tier.clone().unwrap_or_else(|| "free".to_string()).to_lowercase());
                                managed_active_edit.set(first.is_active.unwrap_or(true));
                                managed_email_verified_edit.set(first.email_verified.unwrap_or(false));
                                managed_two_factor_edit.set(first.two_factor_enabled.unwrap_or(false));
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
            to_owned![hot_leads, hot_leads_status];
            move || {
                spawn_local(async move {
                    match fetch_hot_leads().await {
                        Ok(response) => hot_leads.set(response.users),
                        Err(err) => hot_leads_status.set(Some(err)),
                    }
                });
            }
        });
    }

    let refresh_reseller_performance = {
        to_owned![reseller_performance, reseller_performance_error, reseller_performance_loading, reseller_sort_by, reseller_sort_order];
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

    let save_reseller_pricing = {
        to_owned![
            reseller_base_price,
            reseller_discount_tiers,
            reseller_pricing,
            reseller_pricing_error,
            reseller_pricing_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                reseller_pricing_error.set(None);
                reseller_pricing_status.set(None);
                let base_price = match reseller_base_price.read().trim().parse::<i64>() {
                    Ok(value) if value > 0 => value,
                    _ => {
                        reseller_pricing_error.set(Some("Base license price must be a positive integer (cents).".to_string()));
                        return;
                    }
                };
                let tiers = match parse_discount_tiers_input(&reseller_discount_tiers.read()) {
                    Ok(tiers) => tiers,
                    Err(err) => {
                        reseller_pricing_error.set(Some(err));
                        return;
                    }
                };

                spawn_local(async move {
                    match update_reseller_pricing_config(ResellerPricingConfigUpdatePayload {
                        base_license_price_cents: base_price,
                        discount_tiers: tiers,
                    }).await {
                        Ok(updated) => {
                            reseller_pricing.set(Some(updated));
                            reseller_pricing_status.set(Some("Reseller pricing updated.".to_string()));
                        }
                        Err(err) => reseller_pricing_error.set(Some(err)),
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
            managed_tier_edit,
            managed_active_edit,
            managed_email_verified_edit,
            managed_two_factor_edit
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                managed_users_status.set(Some("Loading users...".to_string()));
                spawn_local(async move {
                    match fetch_managed_users().await {
                        Ok(list) => {
                            managed_users.set(list.clone());
                            if let Some(first) = list.first() {
                                let user_id = first.user_id.clone();
                                managed_selected_user_id.set(user_id.clone());
                                managed_tier_edit.set(first.tier.clone().unwrap_or_else(|| "free".to_string()).to_lowercase());
                                managed_active_edit.set(first.is_active.unwrap_or(true));
                                managed_email_verified_edit.set(first.email_verified.unwrap_or(false));
                                managed_two_factor_edit.set(first.two_factor_enabled.unwrap_or(false));
                            }
                            managed_users_status.set(Some("Users loaded.".to_string()));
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
                    managed_user_bots_status.set(Some("Select a user first.".to_string()));
                    return;
                }
                managed_user_bots_status.set(Some("Loading bots...".to_string()));
                spawn_local(async move {
                    match fetch_managed_user_bots(&user_id).await {
                        Ok(bots) => {
                            managed_user_bots.set(bots);
                            managed_user_bots_status.set(Some("Bots loaded.".to_string()));
                        }
                        Err(err) => managed_user_bots_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let save_managed_user_action = {
        to_owned![
            managed_selected_user_id,
            managed_tier_edit,
            managed_active_edit,
            managed_email_verified_edit,
            managed_two_factor_edit,
            managed_users_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_users_status.set(Some("Select a user first.".to_string()));
                    return;
                }
                let payload = VaultUpdateUserPayload {
                    tier: Some(managed_tier_edit.read().trim().to_string()),
                    is_active: Some(*managed_active_edit.read()),
                    email_verified: Some(*managed_email_verified_edit.read()),
                    two_factor_enabled: Some(*managed_two_factor_edit.read()),
                };
                managed_users_status.set(Some("Saving user changes...".to_string()));
                spawn_local(async move {
                    match update_managed_user(&user_id, payload).await {
                        Ok(_) => managed_users_status.set(Some("User updated.".to_string())),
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
                managed_security_status.set(Some("Clearing your saved device/IP records...".to_string()));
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
            managed_user_bots_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_user_bots_status.set(Some("Select a user first.".to_string()));
                    return;
                }
                let quantity = match managed_new_bot_quantity.read().trim().parse::<f64>() {
                    Ok(value) if value > 0.0 => value,
                    _ => {
                        managed_user_bots_status.set(Some("Quantity must be a positive number.".to_string()));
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
                if payload.name.is_empty() || payload.broker.is_empty() || payload.symbol.is_empty() {
                    managed_user_bots_status.set(Some("Name, broker, and symbol are required.".to_string()));
                    return;
                }
                managed_user_bots_status.set(Some("Creating bot...".to_string()));
                spawn_local(async move {
                    match create_managed_user_bot(&user_id, payload).await {
                        Ok(_) => managed_user_bots_status.set(Some("Bot created.".to_string())),
                        Err(err) => managed_user_bots_status.set(Some(err)),
                    }
                });
            }
        }
    };

    let delete_managed_user_bot_action = {
        to_owned![managed_selected_user_id, managed_user_bots_status];
        move |_bot_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let bot_id = _bot_id;
                let user_id = managed_selected_user_id.read().trim().to_string();
                if user_id.is_empty() {
                    managed_user_bots_status.set(Some("Select a user first.".to_string()));
                    return;
                }
                managed_user_bots_status.set(Some("Deleting bot...".to_string()));
                spawn_local(async move {
                    match delete_managed_user_bot(&user_id, &bot_id).await {
                        Ok(_) => managed_user_bots_status.set(Some("Bot deleted.".to_string())),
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
                hot_leads_status.set(Some("Loading hot leads...".to_string()));
                spawn_local(async move {
                    match fetch_hot_leads().await {
                        Ok(response) => {
                            hot_leads.set(response.users);
                            hot_leads_status.set(Some("Hot leads loaded.".to_string()));
                        }
                        Err(err) => hot_leads_status.set(Some(err)),
                    }
                });
            }
        }
    };

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![blog_posts, blog_error, blog_loading];
            move || {
                spawn_local(async move {
                    blog_loading.set(true);
                    match fetch_blog_posts_vault().await {
                        Ok(list) => blog_posts.set(list),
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
                reseller_base_price,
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
                            reseller_base_price.set(config.base_license_price_cents.to_string());
                            reseller_discount_tiers.set(format_discount_tiers_input(&config.discount_tiers));
                            reseller_pricing.set(Some(config));
                        }
                        Err(err) => reseller_pricing_error.set(Some(err)),
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![business_metrics, business_metrics_error, business_metrics_loading];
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

    let selected = selected_user.read().clone();
    let selected_user_data = selected
        .as_ref()
        .and_then(|id| users.read().iter().find(|u| u.id == id).cloned());
    let selected_sessions = {
        let sessions = bot_sessions.read();
        selected
            .as_ref()
            .and_then(|id| sessions.get(id).cloned())
            .unwrap_or_default()
    };

    rsx! {
        div { class: "container", style: "padding: 2rem 0 3rem;",
            div { style: "display: flex; align-items: center; justify-content: space-between; margin-bottom: 1.5rem;",
                div {
                    h1 { style: "color: var(--text-light); font-weight: 700; margin: 0;", { t(language, "console.title") } }
                    p { style: "color: var(--text-muted); margin: 0.25rem 0 0;", { t(language, "console.subtitle") } }
                }
                div { style: "display: flex; gap: 0.5rem;",
                    span { class: "badge badge-warning", "SOC2-ready" }
                    span { class: "badge badge-success", "SSO + MFA enforced" }
                }
            }

            div { class: "row",
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "console.stat.users") } }
                        h3 { style: "color: var(--accent-green); margin: 0.25rem 0 0;", "{total_users}" }
                        small { style: "color: var(--text-muted);", "Provisioned accounts" }
                    }
                }
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "console.stat.locked") } }
                        h3 { style: "color: #ff8b8b; margin: 0.25rem 0 0;", "{locked_accounts}" }
                        small { style: "color: var(--text-muted);", "Auto-lock after 3 failed logins" }
                    }
                }
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "console.stat.bot_sessions") } }
                        h3 { style: "color: var(--accent-green); margin: 0.25rem 0 0;", "{total_bots}" }
                        small { style: "color: var(--text-muted);", "Live trading processes" }
                    }
                }
            }

            div { class: "row", style: "margin-top: 1rem;",
                div { class: "col-lg-7 mb-4",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.75rem;",
                            h4 { style: "color: var(--text-light); margin: 0;", { t(language, "console.section.access") } }
                            span { style: "color: var(--text-muted); font-size: 0.9rem;", "{total_users} users" }
                        }
                        div { style: "overflow-x: auto;",
                            table { class: "table table-dark table-striped", style: "margin: 0;",
                                thead {
                                    tr {
                                        th { "Name" }
                                        th { "Role" }
                                        th { "Access" }
                                        th { "Bots" }
                                        th { "Actions" }
                                    }
                                }
                                tbody {
                                    for user in users.read().iter() {
                                        tr {
                                            onclick: {
                                                let id = user.id.to_string();
                                                to_owned![selected_user];
                                                move |_| selected_user.set(Some(id.clone()))
                                            },
                                            style: "cursor: pointer;",
                                            td { strong { "{user.name}" } br {} small { style: "color: var(--text-muted);", "{user.email}" } }
                                            td { span { class: "badge badge-secondary", "{user.role}" } }
                                            td {
                                                span { class: user.access.badge_class(), "{user.access.label()}" }
                                                if user.flagged {
                                                    span { class: "badge badge-warning ml-2", "Flagged" }
                                                }
                                            }
                                            td { "{user.active_bots}" }
                                            td {
                                                div { class: "btn-group btn-group-sm", role: "group",
                                                    button {
                                                        class: "btn btn-outline-light",
                                                        onclick: {
                                                            let id = user.id.to_string();
                                                            to_owned![cycle_access];
                                                            move |evt| { evt.stop_propagation(); cycle_access(id.clone()); }
                                                        },
                                                        { t(language, "console.action.cycle_access") }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-warning",
                                                        onclick: {
                                                            let id = user.id.to_string();
                                                            to_owned![suspend_user];
                                                            move |evt| { evt.stop_propagation(); suspend_user(id.clone()); }
                                                        },
                                                        { t(language, "console.action.suspend") }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-success",
                                                        onclick: {
                                                            let id = user.id.to_string();
                                                            to_owned![promote_user];
                                                            move |evt| { evt.stop_propagation(); promote_user(id.clone()); }
                                                        },
                                                        { t(language, "console.action.promote") }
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
                div { class: "col-lg-5 mb-4",
            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", { t(language, "console.section.bots") } }
                match selected_user_data {
                            Some(user) => rsx! {
                                div {
                                    div { style: "display: flex; justify-content: space-between; align-items: center;",
                                        div {
                                            strong { style: "color: var(--text-light);", "{user.name}" }
                                            p { style: "color: var(--text-muted); margin: 0;", "Last seen {user.last_seen}" }
                                        }
                                        button {
                                            class: "btn btn-outline-danger btn-sm",
                                            onclick: {
                                                let id = user.id.to_string();
                                                to_owned![terminate_all_bots];
                                                move |_| terminate_all_bots(id.clone())
                                            },
                                            { t(language, "console.action.terminate_all") }
                                        }
                                    }
                                    div { style: "margin-top: 0.75rem; display: flex; flex-direction: column; gap: 0.5rem;",
                                        if selected_sessions.is_empty() {
                                            div { style: "color: var(--text-muted);", "No live bots for this user." }
                                        } else {
                                            for session in selected_sessions.iter() {
                                                div { style: "display: flex; justify-content: space-between; align-items: center; background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 8px; padding: 0.75rem;",
                                                    div {
                                                        div { style: "color: var(--text-light); font-weight: 600;", "{session.name}" }
                                                        div { style: "color: var(--text-muted); font-size: 0.9rem;", "Risk {session.risk_score} • {session.status}" }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-danger btn-sm",
                                                        onclick: {
                                                            let user_id = user.id.to_string();
                                                            let bot_id = session.id.to_string();
                                                            to_owned![terminate_bot];
                                                            move |_| terminate_bot(user_id.clone(), bot_id.clone())
                                                        },
                                                        { t(language, "console.action.terminate_bot") }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                            None => rsx! {
                                p { style: "color: var(--text-muted); margin: 0;", "Select a user to manage bot sessions." }
                            },
                        }
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color); margin-bottom: 1rem;",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "User Admin (Real Data)" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Owner-or-admin enforcement: edit user tier/status and create/delete bots per user." }
                if let Some(status) = managed_users_status.read().clone() {
                    div { class: "alert alert-secondary", style: "margin-bottom: 0.75rem;", "{status}" }
                }
                if let Some(status) = managed_security_status.read().clone() {
                    div { class: "alert alert-secondary", style: "margin-bottom: 0.75rem;", "{status}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.75rem; align-items: end;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "User" }
                        select {
                            class: "form-control",
                            value: "{managed_selected_user_id.read()}",
                            onchange: move |evt| {
                                let next_id = evt.value();
                                managed_selected_user_id.set(next_id.clone());
                                if let Some(user) = managed_users.read().iter().find(|u| u.user_id == next_id) {
                                    managed_tier_edit.set(user.tier.clone().unwrap_or_else(|| "free".to_string()).to_lowercase());
                                    managed_active_edit.set(user.is_active.unwrap_or(true));
                                    managed_email_verified_edit.set(user.email_verified.unwrap_or(false));
                                    managed_two_factor_edit.set(user.two_factor_enabled.unwrap_or(false));
                                }
                            },
                            option { value: "", "Select user..." }
                            for user in managed_users.read().iter() {
                                option {
                                    value: "{user.user_id}",
                                    "{user.username.clone().unwrap_or_else(|| \"(no username)\".to_string())} • {user.user_id}"
                                }
                            }
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Tier" }
                        select {
                            class: "form-control",
                            value: "{managed_tier_edit.read()}",
                            onchange: move |evt| managed_tier_edit.set(evt.value()),
                            option { value: "free", "free" }
                            option { value: "basic", "basic" }
                            option { value: "pro", "pro" }
                            option { value: "advanced", "advanced" }
                            option { value: "vip", "vip" }
                            option { value: "enterprise", "enterprise" }
                        }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                        input {
                            r#type: "checkbox",
                            checked: *managed_active_edit.read(),
                            onclick: move |_| {
                                let current = *managed_active_edit.read();
                                managed_active_edit.set(!current);
                            },
                        }
                        span { style: "color: var(--text-muted);", "Active" }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                        input {
                            r#type: "checkbox",
                            checked: *managed_email_verified_edit.read(),
                            onclick: move |_| {
                                let current = *managed_email_verified_edit.read();
                                managed_email_verified_edit.set(!current);
                            },
                        }
                        span { style: "color: var(--text-muted);", "Email verified" }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                        input {
                            r#type: "checkbox",
                            checked: *managed_two_factor_edit.read(),
                            onclick: move |_| {
                                let current = *managed_two_factor_edit.read();
                                managed_two_factor_edit.set(!current);
                            },
                        }
                        span { style: "color: var(--text-muted);", "2FA enabled" }
                    }
                }
                div { style: "display: flex; gap: 0.5rem; margin-top: 0.75rem; flex-wrap: wrap;",
                    button { class: "btn btn-outline-custom", onclick: refresh_managed_users_action, "Refresh users" }
                    button { class: "btn btn-primary-custom", onclick: save_managed_user_action, "Save user" }
                    button { class: "btn btn-outline-custom", onclick: load_managed_user_bots_action, "Load user bots" }
                    button {
                        class: "btn btn-outline-custom",
                        onclick: reset_own_login_device_action,
                        "Reset my device/IP lock"
                    }
                }

                if let Some(status) = managed_user_bots_status.read().clone() {
                    div { class: "alert alert-secondary", style: "margin: 0.75rem 0 0.75rem;", "{status}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; align-items: end; margin-top: 0.5rem;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Bot name" }
                        input {
                            class: "form-control",
                            value: "{managed_new_bot_name.read()}",
                            oninput: move |evt| managed_new_bot_name.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Broker" }
                        input {
                            class: "form-control",
                            value: "{managed_new_bot_broker.read()}",
                            oninput: move |evt| managed_new_bot_broker.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Symbol" }
                        input {
                            class: "form-control",
                            value: "{managed_new_bot_symbol.read()}",
                            oninput: move |evt| managed_new_bot_symbol.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Quantity" }
                        input {
                            class: "form-control",
                            value: "{managed_new_bot_quantity.read()}",
                            oninput: move |evt| managed_new_bot_quantity.set(evt.value()),
                        }
                    }
                    div {
                        button { class: "btn btn-outline-success", onclick: create_managed_user_bot_action, "Create bot" }
                    }
                }
                if managed_user_bots.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0.75rem 0 0;", "No bots loaded for selected user." }
                } else {
                    div { style: "display: grid; gap: 0.5rem; margin-top: 0.75rem;",
                        for bot in managed_user_bots.read().iter() {
                            div { style: "display: flex; justify-content: space-between; align-items: center; border: 1px solid var(--border-color); border-radius: 8px; padding: 0.6rem;",
                                div {
                                    div { style: "color: var(--text-light); font-weight: 600;", "{bot.name} ({bot.symbol})" }
                                    div { style: "color: var(--text-muted); font-size: 0.85rem;", "{bot.id} • {bot.broker} • active={bot.is_active}" }
                                }
                                button {
                                    class: "btn btn-outline-danger btn-sm",
                                    onclick: {
                                        let bot_id = bot.id.clone();
                                        to_owned![delete_managed_user_bot_action];
                                        move |_| delete_managed_user_bot_action(bot_id.clone())
                                    },
                                    "Delete"
                                }
                            }
                        }
                    }
                }

                div { style: "margin-top: 1rem; border-top: 1px solid var(--border-color); padding-top: 0.75rem;",
                    div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.5rem;",
                        h5 { style: "color: var(--text-light); margin: 0;", "Lead Hotness" }
                        button { class: "btn btn-outline-custom btn-sm", onclick: refresh_hot_leads_action, "Refresh hot leads" }
                    }
                    if let Some(status) = hot_leads_status.read().clone() {
                        div { class: "alert alert-secondary", style: "margin-bottom: 0.75rem;", "{status}" }
                    }
                    if hot_leads.read().is_empty() {
                        p { style: "color: var(--text-muted); margin: 0;", "No hot lead data loaded." }
                    } else {
                        div { style: "display: grid; gap: 0.4rem;",
                            for lead in hot_leads.read().iter().take(25) {
                                div { style: "display: flex; justify-content: space-between; gap: 0.75rem; border: 1px solid var(--border-color); border-radius: 8px; padding: 0.5rem;",
                                    div { style: "color: var(--text-light); font-size: 0.9rem;", "{lead.user_id}" }
                                    div { style: "color: var(--text-muted); font-size: 0.9rem;", "{lead.tier} • {lead.lead_bucket} • score={lead.lead_score}" }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "console.section.coupons") } }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Create, activate, and adjust coupon discounts." }
                if let Some(err) = coupon_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; align-items: end; margin-bottom: 1rem;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Code" }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "EPOCHALQUANT10",
                            value: "{new_coupon_code.read()}",
                            oninput: move |evt| new_coupon_code.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Discount %" }
                        input {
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
                    div { style: "display: flex; align-items: center; gap: 0.5rem; padding-top: 1.5rem;",
                        input {
                            r#type: "checkbox",
                            checked: *new_coupon_active.read(),
                            onclick: move |_| {
                                let current = *new_coupon_active.read();
                                new_coupon_active.set(!current);
                            },
                        }
                        span { style: "color: var(--text-muted);", "Active" }
                    }
                    div { style: "display: flex; gap: 0.5rem; padding-top: 1.5rem;",
                        button {
                            class: "btn btn-primary-custom",
                            onclick: create_coupon_action,
                            "Add coupon"
                        }
                    }
                }
                if *coupon_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", "Loading coupons..." }
                } else if coupons.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", "No coupons yet." }
                } else {
                    div { style: "display: grid; gap: 0.75rem;",
                        {coupons.read().iter().cloned().map(|coupon| {
                            let code = coupon.code.clone();
                            let code_for_discount = code.clone();
                            let code_for_active = code.clone();
                            let code_for_save = code.clone();
                            let code_for_delete = code.clone();
                            let current_discount = coupon.discount_percent;
                            let current_active = coupon.active;
                            rsx! {
                                div { style: "display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; border: 1px solid var(--border-color); border-radius: 10px; padding: 0.75rem;",
                                    div { style: "min-width: 160px; font-weight: 700; color: var(--text-light);", "{coupon.code}" }
                                    div { style: "display: flex; align-items: center; gap: 0.5rem;",
                                        span { style: "color: var(--text-muted); font-size: 0.85rem;", "Discount %" }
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
                                    div { style: "display: flex; align-items: center; gap: 0.5rem;",
                                        input {
                                            r#type: "checkbox",
                                            checked: current_active,
                                            onclick: move |_| set_coupon_active(code_for_active.clone(), !current_active),
                                        }
                                        span { style: "color: var(--text-muted); font-size: 0.85rem;", "Active" }
                                    }
                                    div { style: "display: flex; gap: 0.5rem;",
                                        button {
                                            class: "btn btn-outline-custom",
                                            onclick: move |_| update_coupon_action(code_for_save.clone()),
                                            "Save"
                                        }
                                        button {
                                            class: "btn btn-outline-danger",
                                            onclick: move |_| delete_coupon_action(code_for_delete.clone()),
                                            "Remove"
                                        }
                                    }
                                }
                            }
                        })}
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "Reseller Pricing" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Set base price and bulk discount tiers used for reseller license purchases." }
                if let Some(err) = reseller_pricing_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                if let Some(status) = reseller_pricing_status.read().clone() {
                    div { class: "alert alert-success", style: "margin-bottom: 0.75rem;", "{status}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem; align-items: end;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Base license price (cents)" }
                        input {
                            class: "form-control",
                            r#type: "number",
                            min: "1",
                            value: "{reseller_base_price.read()}",
                            oninput: move |evt| reseller_base_price.set(evt.value()),
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Discount tiers (min:discount, comma-separated)" }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "5:5,10:10,25:15,50:20",
                            value: "{reseller_discount_tiers.read()}",
                            oninput: move |evt| reseller_discount_tiers.set(evt.value()),
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem; padding-top: 1.5rem;",
                        button {
                            class: "btn btn-primary-custom",
                            onclick: save_reseller_pricing,
                            "Save pricing"
                        }
                    }
                }
                if let Some(config) = reseller_pricing.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0.75rem 0 0;", "Last updated: {config.updated_at.clone().unwrap_or_else(|| \"-\".to_string())}" }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "Reseller Performance" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Review reseller performance and sort by top performers." }
                if let Some(err) = reseller_performance_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; align-items: end; margin-bottom: 0.75rem;",
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Sort by" }
                        select {
                            class: "form-control",
                            value: "{reseller_sort_by.read()}",
                            onchange: move |evt| reseller_sort_by.set(evt.value()),
                            option { value: "score", "Performance score" }
                            option { value: "sold", "Total sold" }
                            option { value: "conversions", "Conversions" }
                            option { value: "sales", "Sales count" }
                            option { value: "licenses", "Licenses purchased" }
                        }
                    }
                    div {
                        label { style: "color: var(--text-muted); font-size: 0.85rem;", "Order" }
                        select {
                            class: "form-control",
                            value: "{reseller_sort_order.read()}",
                            onchange: move |evt| reseller_sort_order.set(evt.value()),
                            option { value: "desc", "Descending" }
                            option { value: "asc", "Ascending" }
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem; padding-top: 1.5rem;",
                        button {
                            class: "btn btn-outline-custom",
                            onclick: refresh_reseller_performance,
                            "Refresh"
                        }
                    }
                }
                if *reseller_performance_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", "Loading reseller performance..." }
                } else if reseller_performance.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", "No reseller data yet." }
                } else {
                    div { style: "overflow-x: auto;",
                        table { class: "table table-dark table-striped", style: "margin: 0;",
                            thead {
                                tr {
                                    th { "Reseller" }
                                    th { "Email" }
                                    th { "Approved" }
                                    th { "Score" }
                                    th { "Conversions" }
                                    th { "Sold" }
                                    th { "Sales" }
                                    th { "Licenses" }
                                }
                            }
                            tbody {
                                for row in reseller_performance.read().iter().take(100) {
                                    tr {
                                        td { "{row.username}" }
                                        td { "{row.email}" }
                                        td { if row.approved { "Yes" } else { "No" } }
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

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "Reseller Sales Ledger" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Business-wide reseller sales records (initial and renewal payments)." }
                if let Some(err) = reseller_sales_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: flex; gap: 0.5rem; margin-bottom: 0.75rem;",
                    button {
                        class: "btn btn-outline-custom",
                        onclick: refresh_reseller_sales,
                        "Refresh sales ledger"
                    }
                }
                if *reseller_sales_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", "Loading reseller sales..." }
                } else if reseller_sales.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", "No reseller sales found." }
                } else {
                    div { style: "overflow-x: auto;",
                        table { class: "table table-dark table-striped", style: "margin: 0;",
                            thead {
                                tr {
                                    th { "Created" }
                                    th { "Reseller" }
                                    th { "Buyer email" }
                                    th { "Type" }
                                    th { "Amount" }
                                    th { "Payout %" }
                                    th { "Payout" }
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

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "Blog Posts" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Create, edit, and publish blog posts with custom images." }
                if let Some(err) = blog_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                div { style: "display: grid; gap: 0.75rem; margin-bottom: 1rem;",
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem;",
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Slug (e.g. market-volatility)",
                            value: "{new_post_slug.read()}",
                            oninput: move |evt| new_post_slug.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Title",
                            value: "{new_post_title.read()}",
                            oninput: move |evt| new_post_title.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Image URL (optional)",
                            value: "{new_post_image.read()}",
                            oninput: move |evt| new_post_image.set(evt.value()),
                        }
                    }
                    textarea {
                        class: "form-control",
                        rows: "3",
                        placeholder: "Excerpt",
                        value: "{new_post_excerpt.read()}",
                        oninput: move |evt| new_post_excerpt.set(evt.value()),
                    }
                    textarea {
                        class: "form-control",
                        rows: "5",
                        placeholder: "Content",
                        value: "{new_post_content.read()}",
                        oninput: move |evt| new_post_content.set(evt.value()),
                    }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.75rem; align-items: center;",
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Tags (comma separated)",
                            value: "{new_post_tags.read()}",
                            oninput: move |evt| new_post_tags.set(evt.value()),
                        }
                        div { style: "display: flex; align-items: center; gap: 0.5rem;",
                            input {
                                r#type: "checkbox",
                                checked: *new_post_published.read(),
                                onclick: move |_| {
                                    let current = *new_post_published.read();
                                    new_post_published.set(!current);
                                },
                            }
                            span { style: "color: var(--text-muted);", "Published" }
                        }
                        button {
                            class: "btn btn-primary-custom",
                            onclick: create_blog_post_action,
                            "Add post"
                        }
                    }
                }
                if *blog_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", "Loading posts..." }
                } else if blog_posts.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", "No blog posts yet." }
                } else {
                    div { style: "display: grid; gap: 0.9rem;",
                        {blog_posts.read().iter().cloned().map(|post| {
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
                                div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.9rem; display: grid; gap: 0.6rem;",
                                    div { style: "display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center;",
                                        span { style: "font-weight: 700; color: var(--text-light);", "{post.slug}" }
                                        span { style: "color: var(--text-muted); font-size: 0.85rem;", if post.published { "Published" } else { "Draft" } }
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
                                        rows: "5",
                                        value: "{post.content}",
                                        oninput: move |evt| set_blog_post_field(slug_for_content.clone(), "content", evt.value()),
                                    }
                                    input {
                                        class: "form-control",
                                        r#type: "text",
                                        placeholder: "Image URL (optional)",
                                        value: "{post.image_url.clone().unwrap_or_default()}",
                                        oninput: move |evt| set_blog_post_field(slug_for_image.clone(), "image_url", evt.value()),
                                    }
                                    input {
                                        class: "form-control",
                                        r#type: "text",
                                        placeholder: "Tags (comma separated)",
                                        value: "{tags_value}",
                                        oninput: move |evt| set_blog_post_field(slug_for_tags.clone(), "tags", evt.value()),
                                    }
                                    div { style: "display: flex; align-items: center; gap: 0.5rem;",
                                        input {
                                            r#type: "checkbox",
                                            checked: post.published,
                                            onclick: move |_| set_blog_post_published(slug_for_publish.clone(), !post.published),
                                        }
                                        span { style: "color: var(--text-muted);", "Published" }
                                    }
                                    div { style: "display: flex; gap: 0.5rem;",
                                        button {
                                            class: "btn btn-outline-custom",
                                            onclick: move |_| update_blog_post_action(slug_for_save.clone()),
                                            "Save"
                                        }
                                        button {
                                            class: "btn btn-outline-danger",
                                            onclick: move |_| delete_blog_post_action(slug_for_delete.clone()),
                                            "Delete"
                                        }
                                    }
                                }
                            )
                        })}
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", { t(language, "console.section.audit") } }
                if audit_log.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "console.audit.empty") } }
                } else {
                    ul { style: "list-style: none; padding: 0; margin: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.75rem;",
                        for entry in audit_log.read().iter() {
                            li { style: "background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 8px; padding: 0.75rem; color: var(--text-light);",
                                i { class: "fas fa-shield-alt", style: "margin-right: 0.5rem; color: var(--accent-green);" }
                                "{entry}"
                            }
                        }
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", "Business Metrics (Monthly)" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Track revenue, churn, subscriptions, and tier purchases per month." }
                if let Some(err) = business_metrics_error.read().clone() {
                    div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
                }
                if let Some(status) = business_metrics_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                div { style: "display: grid; gap: 0.75rem; margin-bottom: 1rem;",
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 0.5rem;",
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Month (YYYY-MM)",
                            value: "{metrics_month.read()}",
                            oninput: move |evt| metrics_month.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "Revenue gross",
                            value: "{metrics_revenue_gross.read()}",
                            oninput: move |evt| metrics_revenue_gross.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "Revenue net",
                            value: "{metrics_revenue_net.read()}",
                            oninput: move |evt| metrics_revenue_net.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "MRR",
                            value: "{metrics_mrr.read()}",
                            oninput: move |evt| metrics_mrr.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "ARR",
                            value: "{metrics_arr.read()}",
                            oninput: move |evt| metrics_arr.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "Churn rate (%)",
                            value: "{metrics_churn_rate.read()}",
                            oninput: move |evt| metrics_churn_rate.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Active recurring subs",
                            value: "{metrics_active_subscriptions.read()}",
                            oninput: move |evt| metrics_active_subscriptions.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "New subscriptions",
                            value: "{metrics_new_subscriptions.read()}",
                            oninput: move |evt| metrics_new_subscriptions.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Canceled subscriptions",
                            value: "{metrics_canceled_subscriptions.read()}",
                            oninput: move |evt| metrics_canceled_subscriptions.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Reactivated subscriptions",
                            value: "{metrics_reactivated_subscriptions.read()}",
                            oninput: move |evt| metrics_reactivated_subscriptions.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Trials started",
                            value: "{metrics_trials_started.read()}",
                            oninput: move |evt| metrics_trials_started.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Trials converted",
                            value: "{metrics_trials_converted.read()}",
                            oninput: move |evt| metrics_trials_converted.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "Refunds",
                            value: "{metrics_refunds.read()}",
                            oninput: move |evt| metrics_refunds.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "Chargebacks",
                            value: "{metrics_chargebacks.read()}",
                            oninput: move |evt| metrics_chargebacks.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "ARPU",
                            value: "{metrics_arpu.read()}",
                            oninput: move |evt| metrics_arpu.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "LTV",
                            value: "{metrics_ltv.read()}",
                            oninput: move |evt| metrics_ltv.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            step: "0.01",
                            placeholder: "Gross margin (%)",
                            value: "{metrics_gross_margin.read()}",
                            oninput: move |evt| metrics_gross_margin.set(evt.value()),
                        }
                    }
                    textarea {
                        class: "form-control",
                        rows: "2",
                        placeholder: "Tier purchases (e.g. Starter=120, Pro=45)",
                        value: "{metrics_tier_purchases.read()}",
                        oninput: move |evt| metrics_tier_purchases.set(evt.value()),
                    }
                    textarea {
                        class: "form-control",
                        rows: "2",
                        placeholder: "Notes (optional)",
                        value: "{metrics_notes.read()}",
                        oninput: move |evt| metrics_notes.set(evt.value()),
                    }
                    div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                        button { class: "btn btn-primary-custom", onclick: save_business_metrics_action, "Save metrics" }
                        button { class: "btn btn-outline-custom", onclick: refresh_business_metrics_action, "Refresh list" }
                        button { class: "btn btn-outline-custom", onclick: clear_metrics_form, "Clear form" }
                    }
                }
                if *business_metrics_loading.read() {
                    p { style: "color: var(--text-muted); margin: 0;", "Loading business metrics..." }
                } else if business_metrics.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", "No monthly metrics yet." }
                } else {
                    div { style: "display: grid; gap: 0.75rem;",
                        {business_metrics.read().iter().cloned().map(|metric| {
                            let month = metric.month.clone();
                            let metric_clone = metric.clone();
                            let tier_summary = format_tier_purchases(&metric.tier_purchases);
                            rsx! {
                                div { style: "border: 1px solid var(--border-color); border-radius: 12px; padding: 0.9rem; display: grid; gap: 0.6rem;",
                                    div { style: "display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 0.5rem;",
                                        div { style: "font-weight: 700; color: var(--text-light);", "{metric.month}" }
                                        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                            if let Some(updated_at) = metric.updated_at.clone() {
                                                span { style: "color: var(--text-muted); font-size: 0.85rem;", "Updated {updated_at}" }
                                            }
                                            button {
                                                class: "btn btn-outline-custom btn-sm",
                                                onclick: {
                                                    let metric_clone = metric_clone.clone();
                                                    to_owned![load_metrics_form];
                                                    move |_| load_metrics_form(metric_clone.clone())
                                                },
                                                "Load"
                                            }
                                            button {
                                                class: "btn btn-outline-danger btn-sm",
                                                onclick: {
                                                    let month = month.clone();
                                                    to_owned![delete_business_metrics_action];
                                                    move |_| delete_business_metrics_action(month.clone())
                                                },
                                                "Delete"
                                            }
                                        }
                                    }
                                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 0.5rem;",
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "Revenue (gross/net)" }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{format_money(metric.revenue_gross)} / {format_money(metric.revenue_net)}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "MRR / ARR" }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{format_money(metric.mrr)} / {format_money(metric.arr)}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "Churn rate" }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{format_percent(metric.churn_rate)}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "Active subs" }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{metric.active_subscriptions}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "New / Canceled" }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{metric.new_subscriptions} / {metric.canceled_subscriptions}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "Reactivated" }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{metric.reactivated_subscriptions}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "Trials (start/convert)" }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{metric.trials_started} / {metric.trials_converted}" }
                                        }
                                        div {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "Refunds / Chargebacks" }
                                            div { style: "color: var(--text-light); font-weight: 600;", "{format_money(metric.refunds)} / {format_money(metric.chargebacks)}" }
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
                                                span { style: "color: var(--text-muted); font-size: 0.85rem;", "Gross margin" }
                                                div { style: "color: var(--text-light); font-weight: 600;", "{format_percent(gross_margin)}" }
                                            }
                                        }
                                    }
                                    if !tier_summary.is_empty() {
                                        div { style: "color: var(--text-muted); font-size: 0.85rem;", "Tier purchases: {tier_summary}" }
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

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", "Risk & Control Layer" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Set enforceable risk limits per user, bot, or strategy." }
                if let Some(status) = risk_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                div { style: "display: grid; gap: 0.75rem;",
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 0.5rem;",
                        select {
                            class: "form-control",
                            value: "{risk_scope_type.read()}",
                            onchange: move |evt| risk_scope_type.set(evt.value()),
                            option { value: "user", "user" }
                            option { value: "bot", "bot" }
                            option { value: "strategy", "strategy" }
                        }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Scope ID (uuid)",
                            value: "{risk_scope_id.read()}",
                            oninput: move |evt| risk_scope_id.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Org ID (optional)",
                            value: "{risk_org_id.read()}",
                            oninput: move |evt| risk_org_id.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Max position size",
                            value: "{risk_max_position_size.read()}",
                            oninput: move |evt| risk_max_position_size.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Max daily loss",
                            value: "{risk_max_daily_loss.read()}",
                            oninput: move |evt| risk_max_daily_loss.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Max notional/order",
                            value: "{risk_max_notional.read()}",
                            oninput: move |evt| risk_max_notional.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Max daily notional",
                            value: "{risk_max_daily_notional.read()}",
                            oninput: move |evt| risk_max_daily_notional.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Max open orders",
                            value: "{risk_max_open_orders.read()}",
                            oninput: move |evt| risk_max_open_orders.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "number",
                            placeholder: "Max leverage",
                            value: "{risk_max_leverage.read()}",
                            oninput: move |evt| risk_max_leverage.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Allowed margin types (comma)",
                            value: "{risk_allowed_margin_types.read()}",
                            oninput: move |evt| risk_allowed_margin_types.set(evt.value()),
                        }
                    }
                    div { style: "display: flex; align-items: center; gap: 1rem;",
                        label { style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-muted);",
                            input { r#type: "checkbox", checked: risk_kill_switch_checked, onclick: move |_| {
                                let current = *risk_kill_switch.read();
                                risk_kill_switch.set(!current);
                            } }
                            "Kill switch"
                        }
                        label { style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-muted);",
                            input { r#type: "checkbox", checked: risk_paused_checked, onclick: move |_| {
                                let current = *risk_paused.read();
                                risk_paused.set(!current);
                            } }
                            "Paused"
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem;",
                        button { class: "btn btn-outline-custom", onclick: load_risk_limits_action, "Load limits" }
                        button { class: "btn btn-primary-custom", onclick: save_risk_limits_action, "Save limits" }
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", "Credential Vault" }
                if let Some(status) = credential_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                div { style: "display: grid; gap: 0.75rem;",
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 0.5rem;",
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Broker (binance_spot)",
                            value: "{credential_broker.read()}",
                            oninput: move |evt| credential_broker.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Label",
                            value: "{credential_label.read()}",
                            oninput: move |evt| credential_label.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "password",
                            placeholder: "API key",
                            value: "{credential_api_key.read()}",
                            oninput: move |evt| credential_api_key.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "password",
                            placeholder: "Secret key",
                            value: "{credential_secret_key.read()}",
                            oninput: move |evt| credential_secret_key.set(evt.value()),
                        }
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Passphrase (optional)",
                            value: "{credential_passphrase.read()}",
                            oninput: move |evt| credential_passphrase.set(evt.value()),
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem;",
                        button { class: "btn btn-primary-custom", onclick: create_credential_action, "Create credential" }
                        button { class: "btn btn-outline-custom", onclick: refresh_credentials, "Refresh list" }
                    }
                    if !credentials_snapshot.is_empty() {
                        ul { style: "list-style: none; padding: 0; margin: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem;",
                            for cred in credentials_snapshot.clone().into_iter() {
                                li { style: "background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 8px; padding: 0.75rem; color: var(--text-light);",
                                    div { style: "font-weight: 600;", "{cred.label}" }
                                    div { style: "color: var(--text-muted); font-size: 0.85rem;", "{cred.broker}" }
                                    div { style: "color: var(--text-muted); font-size: 0.85rem;", "{cred.credential_id}" }
                                    div { style: "display: flex; gap: 0.5rem; margin-top: 0.5rem;",
                                        if cred.is_active {
                                            button {
                                                class: "btn btn-outline-danger",
                                                onclick: move |_| revoke_credential_action(cred.credential_id.clone()),
                                                "Revoke"
                                            }
                                        } else {
                                            span { style: "color: var(--text-muted); font-size: 0.85rem;", "Inactive" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { style: "display: grid; gap: 0.5rem; margin-top: 0.5rem;",
                        h5 { style: "color: var(--text-light); margin: 0;", "Rotate credential" }
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 0.5rem;",
                            input {
                                class: "form-control",
                                r#type: "text",
                                placeholder: "Credential ID",
                                value: "{rotate_credential_id.read()}",
                                oninput: move |evt| rotate_credential_id.set(evt.value()),
                            }
                            input {
                                class: "form-control",
                                r#type: "password",
                                placeholder: "New API key",
                                value: "{rotate_api_key.read()}",
                                oninput: move |evt| rotate_api_key.set(evt.value()),
                            }
                            input {
                                class: "form-control",
                                r#type: "password",
                                placeholder: "New secret key",
                                value: "{rotate_secret_key.read()}",
                                oninput: move |evt| rotate_secret_key.set(evt.value()),
                            }
                            input {
                                class: "form-control",
                                r#type: "text",
                                placeholder: "New passphrase (optional)",
                                value: "{rotate_passphrase.read()}",
                                oninput: move |evt| rotate_passphrase.set(evt.value()),
                            }
                        }
                        button { class: "btn btn-outline-custom", onclick: rotate_credential_action, "Rotate credential" }
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", "Compliance & Reporting" }
                if let Some(status) = report_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                div { style: "display: grid; gap: 0.75rem;",
                    input {
                        class: "form-control",
                        r#type: "text",
                        placeholder: "Bot ID (uuid)",
                        value: "{report_bot_id.read()}",
                        oninput: move |evt| report_bot_id.set(evt.value()),
                    }
                    div { style: "display: flex; gap: 0.5rem;",
                        button { class: "btn btn-outline-custom", onclick: fetch_report_action, "View JSON" }
                        button { class: "btn btn-primary-custom", onclick: download_report_action, "Download CSV" }
                    }
                    if let Some(json) = report_json.read().clone() {
                        textarea {
                            class: "form-control",
                            rows: "6",
                            readonly: true,
                            value: "{json}",
                        }
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", "Audit & Order Lifecycle" }
                if let Some(status) = audit_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                div { style: "display: grid; gap: 0.75rem;",
                    button { class: "btn btn-outline-custom", onclick: refresh_audit_action, "Refresh audit log" }
                    if !audit_events.read().is_empty() {
                        ul { style: "list-style: none; padding: 0; margin: 0; display: grid; gap: 0.5rem;",
                            for event in audit_events.read().iter() {
                                li { style: "background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 8px; padding: 0.75rem; color: var(--text-light);",
                                    div { style: "font-weight: 600;", "{event.action}" }
                                    div { style: "color: var(--text-muted); font-size: 0.85rem;", "{event.resource} • {event.created_at}" }
                                    div { style: "color: var(--text-muted); font-size: 0.85rem;", "{event.event_id}" }
                                }
                            }
                        }
                    }
                    if let Some(status) = lifecycle_status.read().clone() {
                        p { style: "color: var(--text-muted); margin: 0;", "{status}" }
                    }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.5rem;",
                        input {
                            class: "form-control",
                            r#type: "text",
                            placeholder: "Order ID",
                            value: "{lifecycle_order_id.read()}",
                            oninput: move |evt| lifecycle_order_id.set(evt.value()),
                        }
                        button { class: "btn btn-outline-custom", onclick: load_lifecycle_action, "Fetch lifecycle" }
                    }
                    if !lifecycle_events.read().is_empty() {
                        ul { style: "list-style: none; padding: 0; margin: 0; display: grid; gap: 0.5rem;",
                            for event in lifecycle_events.read().iter() {
                                li { style: "background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 8px; padding: 0.75rem; color: var(--text-light);",
                                    div { style: "font-weight: 600;", "{event.status}" }
                                    div { style: "color: var(--text-muted); font-size: 0.85rem;", "{event.created_at}" }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", "Newsletter Broadcast" }
                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Write an email and send it to all newsletter subscribers." }
                if let Some(status) = newsletter_status.read().clone() {
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "{status}" }
                }
                div { style: "display: grid; gap: 0.75rem;",
                    input {
                        class: "form-control",
                        r#type: "text",
                        placeholder: "Subject",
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
                    button {
                        class: "btn btn-primary-custom",
                        onclick: send_newsletter_action,
                        "Send newsletter"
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
    if map.is_empty() { None } else { Some(map) }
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

fn parse_margin_types(input: &str) -> Option<Vec<String>> {
    let items: Vec<String> = input
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    if items.is_empty() { None } else { Some(items) }
}

fn format_margin_types(value: Option<Vec<String>>) -> String {
    value.unwrap_or_default().join(", ")
}

#[cfg(target_arch = "wasm32")]
async fn verify_vault_access() -> Result<(), String> {
    let url = vault_api("status");
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("GET", &url, None).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("GET", &url, None).await?;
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
            .await?;
            let _ = data.vault_status;
            Ok(())
        }
    }
}

fn seed_users() -> Vec<AdminUser> {
    vec![
        AdminUser {
            id: "u-101",
            name: "Ava Li",
            email: "ava.li@epochalquant.ai",
            role: "Admin",
            access: AccessLevel::Full,
            active_bots: 4,
            flagged: false,
            last_seen: "3m ago",
        },
        AdminUser {
            id: "u-102",
            name: "Marcus Silva",
            email: "marcus@contoso.io",
            role: "Manager",
            access: AccessLevel::ReadOnly,
            active_bots: 2,
            flagged: false,
            last_seen: "12m ago",
        },
        AdminUser {
            id: "u-103",
            name: "Priya Nair",
            email: "priya@venture.capital",
            role: "Trader",
            access: AccessLevel::Suspended,
            active_bots: 1,
            flagged: true,
            last_seen: "1h ago",
        },
        AdminUser {
            id: "u-104",
            name: "Diego Alvarez",
            email: "diego@markets.tech",
            role: "Analyst",
            access: AccessLevel::Full,
            active_bots: 3,
            flagged: false,
            last_seen: "4m ago",
        },
    ]
}

fn seed_bot_sessions() -> HashMap<String, Vec<BotSession>> {
    let mut map = HashMap::new();
    map.insert(
        "u-101".to_string(),
        vec![
            BotSession { id: "b-501", name: "BTC/USDT Scalper", status: "Live", risk_score: 18 },
            BotSession { id: "b-502", name: "ETH Swing", status: "Cooling down", risk_score: 24 },
            BotSession { id: "b-503", name: "SOL Momentum", status: "Live", risk_score: 30 },
            BotSession { id: "b-504", name: "Arb Matrix", status: "Live", risk_score: 12 },
        ],
    );
    map.insert(
        "u-102".to_string(),
        vec![
            BotSession { id: "b-601", name: "BTC Grid", status: "Paused", risk_score: 10 },
            BotSession { id: "b-602", name: "ETH Trend", status: "Live", risk_score: 22 },
        ],
    );
    map.insert(
        "u-103".to_string(),
        vec![BotSession { id: "b-701", name: "BNB Breakout", status: "Frozen by policy", risk_score: 35 }],
    );
    map.insert(
        "u-104".to_string(),
        vec![
            BotSession { id: "b-801", name: "ATOM Hedge", status: "Live", risk_score: 16 },
            BotSession { id: "b-802", name: "AVAX Scout", status: "Live", risk_score: 21 },
            BotSession { id: "b-803", name: "SOL Scalper", status: "Cooling down", risk_score: 19 },
        ],
    );
    map
}

fn seed_audit_log() -> Vec<String> {
    vec![
        "MFA reset approved for u-102".to_string(),
        "API key rotated for u-101".to_string(),
        "KYC revalidation requested for u-103".to_string(),
        "Permissions synced with IAM provider".to_string(),
    ]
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

#[cfg(target_arch = "wasm32")]
async fn fetch_blog_posts_vault() -> Result<Vec<BlogPostAdmin>, String> {
    let url = vault_api("blog/posts");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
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
        ApiTransport::Grpc => grpc_json("POST", &url, Some(body)).await,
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
        ApiTransport::Grpc => grpc_json("PUT", &url, Some(body)).await,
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
            let _ = grpc_text("DELETE", &url, None).await?;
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
async fn upsert_business_metrics(
    payload: BusinessMetricsUpsertPayload,
) -> Result<BusinessMetricsMonth, String> {
    let url = vault_api("business-metrics");
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("POST", &url, Some(body)).await,
        ApiTransport::Rest => rest_json("POST", &url, Some(body)).await,
        ApiTransport::Graphql => Err("Business metrics not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn upsert_business_metrics(
    _payload: BusinessMetricsUpsertPayload,
) -> Result<BusinessMetricsMonth, String> {
    Err("Business metrics upsert only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_business_metrics(month: &str) -> Result<(), String> {
    let url = vault_api(&format!("business-metrics/{month}"));
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _ = grpc_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _ = rest_text("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Graphql => Err("Business metrics not available via GraphQL.".into()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_business_metrics(_month: &str) -> Result<(), String> {
    Err("Business metrics delete only supported in web build.".into())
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
async fn update_managed_user(_user_id: &str, _payload: VaultUpdateUserPayload) -> Result<(), String> {
    Err("Managed user update only supported in web build.".into())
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
async fn create_managed_user_bot(user_id: &str, payload: VaultCreateBotPayload) -> Result<(), String> {
    let url = vault_api(&format!("users/{user_id}/bots"));
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _: serde_json::Value = grpc_json("POST", &url, Some(body)).await?;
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
async fn create_managed_user_bot(_user_id: &str, _payload: VaultCreateBotPayload) -> Result<(), String> {
    Err("Managed bot create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_managed_user_bot(user_id: &str, bot_id: &str) -> Result<(), String> {
    let url = vault_api(&format!("users/{user_id}/bots/{bot_id}"));
    match preferred_transport() {
        ApiTransport::Grpc => {
            let _: serde_json::Value = grpc_json("DELETE", &url, None).await?;
            Ok(())
        }
        ApiTransport::Rest => {
            let _: serde_json::Value = rest_json("DELETE", &url, None).await?;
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
async fn fetch_hot_leads() -> Result<VaultHotLeadsResponse, String> {
    let url = vault_api("leads/hot?bucket=hot&limit=100");
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("GET", &url, None).await,
        ApiTransport::Rest => rest_json("GET", &url, None).await,
        ApiTransport::Graphql => Err("Hot leads not available via GraphQL.".into()),
    }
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
    for entry in raw.split(',').map(|part| part.trim()).filter(|part| !part.is_empty()) {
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
    match preferred_transport() {
        ApiTransport::Grpc => grpc_json("POST", &url, Some(body)).await,
        ApiTransport::Rest => rest_json("POST", &url, Some(body)).await,
        ApiTransport::Graphql => {
            #[derive(Deserialize)]
            struct CampaignSendData {
                send_campaign: CampaignSummary,
            }
            let endpoint = vault_graphql_endpoint();
            let data: CampaignSendData = graphql_request(
                &endpoint,
                "mutation SendCampaign($input: CampaignInput!) { send_campaign: sendCampaign(input: $input) { id name subject status recipient_count: recipientCount } }",
                json!({
                    "input": {
                        "name": payload.name,
                        "subject": payload.subject,
                        "html": payload.html,
                        "recipients": payload.recipients,
                        "sendToNewsletter": payload.send_to_newsletter
                    }
                }),
            )
            .await?;
            Ok(data.send_campaign)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_campaign(_payload: CampaignPayload) -> Result<CampaignSummary, String> {
    Err("Campaign send only supported in web build.".into())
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
async fn rotate_credential(credential_id: &str, payload: CredentialRotatePayload) -> Result<(), String> {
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
async fn rotate_credential(_credential_id: &str, _payload: CredentialRotatePayload) -> Result<(), String> {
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
async fn fetch_risk_limits(scope_type: &str, scope_id: &str, org_id: &str) -> Result<RiskLimitResponse, String> {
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
async fn fetch_risk_limits(_scope_type: &str, _scope_id: &str, _org_id: &str) -> Result<RiskLimitResponse, String> {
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
