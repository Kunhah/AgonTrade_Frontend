use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

use crate::{
    i18n::{t, Language},
    seo::{admin_seo, apply_seo},
};

const AUTH_TOKEN_KEY: &str = "epochalquant_auth_token";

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

#[component]
pub fn AdminPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = admin_seo(language);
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
    let token = use_signal(|| Option::<String>::None);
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

    use_effect(move || {
        if let Some(tok) = get_local_storage_item(AUTH_TOKEN_KEY) {
            token.set(Some(tok));
        }
    });

    let total_users = users.read().len();
    let locked_accounts = users.read().iter().filter(|u| u.access == AccessLevel::Suspended).count();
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
        to_owned![token, credentials, credential_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let token = token.read().clone();
                if let Some(token) = token {
                    credential_status.set(Some("Loading credentials...".to_string()));
                    spawn_local(async move {
                        match fetch_credentials(&token).await {
                            Ok(list) => {
                                credentials.set(list);
                                credential_status.set(Some("Credentials loaded.".to_string()));
                            }
                            Err(err) => credential_status.set(Some(err)),
                        }
                    });
                } else {
                    credential_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let create_credential_action = {
        to_owned![
            token,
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
                let token = token.read().clone();
                if let Some(token) = token {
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
                        match create_credential(&token, payload).await {
                            Ok(_) => credential_status.set(Some("Credential created.".to_string())),
                            Err(err) => credential_status.set(Some(err)),
                        }
                    });
                } else {
                    credential_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let rotate_credential_action = {
        to_owned![
            token,
            rotate_credential_id,
            rotate_api_key,
            rotate_secret_key,
            rotate_passphrase,
            credential_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let token = token.read().clone();
                let credential_id = rotate_credential_id.read().trim().to_string();
                if let Some(token) = token {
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
                        match rotate_credential(&token, &credential_id, payload).await {
                            Ok(_) => credential_status.set(Some("Credential rotated.".to_string())),
                            Err(err) => credential_status.set(Some(err)),
                        }
                    });
                } else {
                    credential_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let revoke_credential_action = {
        to_owned![token, credential_status];
        move |credential_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let token = token.read().clone();
                if let Some(token) = token {
                    credential_status.set(Some("Revoking credential...".to_string()));
                    spawn_local(async move {
                        match revoke_credential(&token, &credential_id).await {
                            Ok(_) => credential_status.set(Some("Credential revoked.".to_string())),
                            Err(err) => credential_status.set(Some(err)),
                        }
                    });
                } else {
                    credential_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let save_risk_limits_action = {
        to_owned![
            token,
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
                let token = token.read().clone();
                if let Some(token) = token {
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
                        match upsert_risk_limits(&token, payload).await {
                            Ok(_) => risk_status.set(Some("Risk limits saved.".to_string())),
                            Err(err) => risk_status.set(Some(err)),
                        }
                    });
                } else {
                    risk_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let load_risk_limits_action = {
        to_owned![
            token,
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
                let token = token.read().clone();
                let scope_type = risk_scope_type.read().trim().to_string();
                let scope_id = risk_scope_id.read().trim().to_string();
                let org_id = risk_org_id.read().trim().to_string();
                if let Some(token) = token {
                    if scope_id.is_empty() {
                        risk_status.set(Some("Scope ID is required.".to_string()));
                        return;
                    }
                    risk_status.set(Some("Loading risk limits...".to_string()));
                    spawn_local(async move {
                        match fetch_risk_limits(&token, &scope_type, &scope_id, &org_id).await {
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
                } else {
                    risk_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let refresh_audit_action = {
        to_owned![token, audit_events, audit_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let token = token.read().clone();
                if let Some(token) = token {
                    audit_status.set(Some("Loading audit events...".to_string()));
                    spawn_local(async move {
                        match fetch_audit_events(&token).await {
                            Ok(events) => {
                                audit_events.set(events);
                                audit_status.set(Some("Audit events loaded.".to_string()));
                            }
                            Err(err) => audit_status.set(Some(err)),
                        }
                    });
                } else {
                    audit_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let load_lifecycle_action = {
        to_owned![token, lifecycle_order_id, lifecycle_events, lifecycle_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let token = token.read().clone();
                let order_id = lifecycle_order_id.read().trim().to_string();
                if let Some(token) = token {
                    if order_id.is_empty() {
                        lifecycle_status.set(Some("Order ID is required.".to_string()));
                        return;
                    }
                    lifecycle_status.set(Some("Loading order lifecycle...".to_string()));
                    spawn_local(async move {
                        match fetch_order_lifecycle(&token, &order_id).await {
                            Ok(events) => {
                                lifecycle_events.set(events);
                                lifecycle_status.set(Some("Order lifecycle loaded.".to_string()));
                            }
                            Err(err) => lifecycle_status.set(Some(err)),
                        }
                    });
                } else {
                    lifecycle_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let fetch_report_action = {
        to_owned![token, report_bot_id, report_json, report_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let token = token.read().clone();
                let bot_id = report_bot_id.read().trim().to_string();
                if let Some(token) = token {
                    if bot_id.is_empty() {
                        report_status.set(Some("Bot ID is required.".to_string()));
                        return;
                    }
                    report_status.set(Some("Loading report...".to_string()));
                    spawn_local(async move {
                        match fetch_report_json(&token, &bot_id).await {
                            Ok(json) => {
                                report_json.set(Some(json));
                                report_status.set(Some("Report loaded.".to_string()));
                            }
                            Err(err) => report_status.set(Some(err)),
                        }
                    });
                } else {
                    report_status.set(Some("Login required.".to_string()));
                }
            }
        }
    };

    let download_report_action = {
        to_owned![token, report_bot_id, report_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let token = token.read().clone();
                let bot_id = report_bot_id.read().trim().to_string();
                if let Some(token) = token {
                    if bot_id.is_empty() {
                        report_status.set(Some("Bot ID is required.".to_string()));
                        return;
                    }
                    report_status.set(Some("Preparing CSV download...".to_string()));
                    spawn_local(async move {
                        match download_report_csv(&token, &bot_id).await {
                            Ok(_) => report_status.set(Some("CSV download started.".to_string())),
                            Err(err) => report_status.set(Some(err)),
                        }
                    });
                } else {
                    report_status.set(Some("Login required.".to_string()));
                }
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
            to_owned![blog_posts, blog_error, blog_loading];
            move || {
                spawn_local(async move {
                    blog_loading.set(true);
                    match fetch_blog_posts_admin().await {
                        Ok(list) => blog_posts.set(list),
                        Err(err) => blog_error.set(Some(err)),
                    }
                    blog_loading.set(false);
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
                    h1 { style: "color: var(--text-light); font-weight: 700; margin: 0;", { t(language, "admin.title") } }
                    p { style: "color: var(--text-muted); margin: 0.25rem 0 0;", { t(language, "admin.subtitle") } }
                }
                div { style: "display: flex; gap: 0.5rem;",
                    span { class: "badge badge-warning", "SOC2-ready" }
                    span { class: "badge badge-success", "SSO + MFA enforced" }
                }
            }

            div { class: "row",
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "admin.stat.users") } }
                        h3 { style: "color: var(--accent-green); margin: 0.25rem 0 0;", "{total_users}" }
                        small { style: "color: var(--text-muted);", "Provisioned accounts" }
                    }
                }
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "admin.stat.locked") } }
                        h3 { style: "color: #ff8b8b; margin: 0.25rem 0 0;", "{locked_accounts}" }
                        small { style: "color: var(--text-muted);", "Auto-lock after 3 failed logins" }
                    }
                }
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "admin.stat.bot_sessions") } }
                        h3 { style: "color: var(--accent-green); margin: 0.25rem 0 0;", "{total_bots}" }
                        small { style: "color: var(--text-muted);", "Live trading processes" }
                    }
                }
            }

            div { class: "row", style: "margin-top: 1rem;",
                div { class: "col-lg-7 mb-4",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.75rem;",
                            h4 { style: "color: var(--text-light); margin: 0;", { t(language, "admin.section.access") } }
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
                                                        { t(language, "admin.action.cycle_access") }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-warning",
                                                        onclick: {
                                                            let id = user.id.to_string();
                                                            to_owned![suspend_user];
                                                            move |evt| { evt.stop_propagation(); suspend_user(id.clone()); }
                                                        },
                                                        { t(language, "admin.action.suspend") }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-success",
                                                        onclick: {
                                                            let id = user.id.to_string();
                                                            to_owned![promote_user];
                                                            move |evt| { evt.stop_propagation(); promote_user(id.clone()); }
                                                        },
                                                        { t(language, "admin.action.promote") }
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
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", { t(language, "admin.section.bots") } }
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
                                            { t(language, "admin.action.terminate_all") }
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
                                                        { t(language, "admin.action.terminate_bot") }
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

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "admin.section.coupons") } }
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
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", { t(language, "admin.section.audit") } }
                if audit_log.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "admin.audit.empty") } }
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
                            input { r#type: "checkbox", checked: *risk_kill_switch.read(), onclick: move |_| risk_kill_switch.set(!*risk_kill_switch.read()) }
                            "Kill switch"
                        }
                        label { style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-muted);",
                            input { r#type: "checkbox", checked: *risk_paused.read(), onclick: move |_| risk_paused.set(!*risk_paused.read()) }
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
                    if !credentials.read().is_empty() {
                        ul { style: "list-style: none; padding: 0; margin: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem;",
                            for cred in credentials.read().iter() {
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
fn get_local_storage_item(key: &str) -> Option<String> {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(key).ok().flatten())
}

#[cfg(not(target_arch = "wasm32"))]
fn get_local_storage_item(_key: &str) -> Option<String> {
    None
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
        vec![BotSession { id: "b-701", name: "BNB Breakout", status: "Frozen by admin", risk_score: 35 }],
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
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let request = Request::new_with_str_and_init("/api/admin/coupons", &opts)
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Vec<Coupon> = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_coupons() -> Result<Vec<Coupon>, String> {
    Err("Coupon fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_coupon(payload: CouponUpsertPayload) -> Result<Coupon, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let request = Request::new_with_str_and_init("/api/admin/coupons", &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Content-Type", "application/json")
        .ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Coupon = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_coupon(_payload: CouponUpsertPayload) -> Result<Coupon, String> {
    Err("Coupon create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_coupon(code: String, payload: CouponUpdatePayload) -> Result<Coupon, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("PUT");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let url = format!("/api/admin/coupons/{code}");
    let request = Request::new_with_str_and_init(&url, &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Content-Type", "application/json")
        .ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Coupon = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_coupon(_code: String, _payload: CouponUpdatePayload) -> Result<Coupon, String> {
    Err("Coupon update only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_coupon(code: String) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("DELETE");
    opts.set_mode(RequestMode::Cors);

    let url = format!("/api/admin/coupons/{code}");
    let request = Request::new_with_str_and_init(&url, &opts)
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_coupon(_code: String) -> Result<(), String> {
    Err("Coupon delete only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_blog_posts_admin() -> Result<Vec<BlogPostAdmin>, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let request = Request::new_with_str_and_init("/api/admin/blog/posts", &opts)
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Vec<BlogPostAdmin> = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_blog_posts_admin() -> Result<Vec<BlogPostAdmin>, String> {
    Err("Blog admin fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_blog_post(payload: BlogPostCreatePayload) -> Result<BlogPostAdmin, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let request = Request::new_with_str_and_init("/api/admin/blog/posts", &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Content-Type", "application/json")
        .ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: BlogPostAdmin = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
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
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("PUT");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let url = format!("/api/admin/blog/posts/{slug}");
    let request = Request::new_with_str_and_init(&url, &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Content-Type", "application/json")
        .ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: BlogPostAdmin = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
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
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("DELETE");
    opts.set_mode(RequestMode::Cors);

    let url = format!("/api/admin/blog/posts/{slug}");
    let request = Request::new_with_str_and_init(&url, &opts)
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_blog_post(_slug: String) -> Result<(), String> {
    Err("Blog post delete only supported in web build.".into())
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
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let request = Request::new_with_str_and_init("/api/admin/email/campaigns", &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Content-Type", "application/json")
        .ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: CampaignSummary = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_campaign(_payload: CampaignPayload) -> Result<CampaignSummary, String> {
    Err("Campaign send only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_credentials(token: &str) -> Result<Vec<CredentialRow>, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let request = Request::new_with_str_and_init("/api/credentials", &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Vec<CredentialRow> = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_credentials(_token: &str) -> Result<Vec<CredentialRow>, String> {
    Err("Credential fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_credential(token: &str, payload: CredentialCreatePayload) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let request = Request::new_with_str_and_init("/api/credentials", &opts)
        .map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").ok();
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_credential(_token: &str, _payload: CredentialCreatePayload) -> Result<(), String> {
    Err("Credential create only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn rotate_credential(token: &str, credential_id: &str, payload: CredentialRotatePayload) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let url = format!("/api/credentials/{credential_id}/rotate");
    let request = Request::new_with_str_and_init(&url, &opts).map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").ok();
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn rotate_credential(_token: &str, _credential_id: &str, _payload: CredentialRotatePayload) -> Result<(), String> {
    Err("Credential rotate only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn revoke_credential(token: &str, credential_id: &str) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("DELETE");
    opts.set_mode(RequestMode::Cors);

    let url = format!("/api/credentials/{credential_id}");
    let request = Request::new_with_str_and_init(&url, &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn revoke_credential(_token: &str, _credential_id: &str) -> Result<(), String> {
    Err("Credential revoke only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn upsert_risk_limits(token: &str, payload: RiskLimitPayload) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let request = Request::new_with_str_and_init("/api/risk/limits", &opts)
        .map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").ok();
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn upsert_risk_limits(_token: &str, _payload: RiskLimitPayload) -> Result<(), String> {
    Err("Risk limits update only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_risk_limits(token: &str, scope_type: &str, scope_id: &str, org_id: &str) -> Result<RiskLimitResponse, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let url = if org_id.is_empty() {
        format!("/api/risk/limits?scope_type={scope_type}&scope_id={scope_id}")
    } else {
        format!("/api/risk/limits?scope_type={scope_type}&scope_id={scope_id}&org_id={org_id}")
    };
    let request = Request::new_with_str_and_init(&url, &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: RiskLimitResponse = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_risk_limits(_token: &str, _scope_type: &str, _scope_id: &str, _org_id: &str) -> Result<RiskLimitResponse, String> {
    Err("Risk limits fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_audit_events(token: &str) -> Result<Vec<AuditEvent>, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let request = Request::new_with_str_and_init("/api/audit/events", &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Vec<AuditEvent> = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_audit_events(_token: &str) -> Result<Vec<AuditEvent>, String> {
    Err("Audit fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_order_lifecycle(token: &str, order_id: &str) -> Result<Vec<OrderEvent>, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let url = format!("/api/orders/{order_id}/lifecycle");
    let request = Request::new_with_str_and_init(&url, &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Vec<OrderEvent> = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_order_lifecycle(_token: &str, _order_id: &str) -> Result<Vec<OrderEvent>, String> {
    Err("Order lifecycle fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_report_json(token: &str, bot_id: &str) -> Result<String, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let url = format!("/api/reports/trades?bot_id={bot_id}");
    let request = Request::new_with_str_and_init(&url, &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let pretty = serde_json::to_string_pretty(&json).map_err(|e| format!("{e:?}"))?;
    Ok(pretty)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_report_json(_token: &str, _bot_id: &str) -> Result<String, String> {
    Err("Report fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn download_report_csv(token: &str, bot_id: &str) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let url = format!("/api/reports/trades.csv?bot_id={bot_id}");
    let request = Request::new_with_str_and_init(&url, &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let blob_value = JsFuture::from(resp.blob().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let blob: web_sys::Blob = blob_value.dyn_into().map_err(|_| "Invalid blob")?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| format!("{e:?}"))?;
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
async fn download_report_csv(_token: &str, _bot_id: &str) -> Result<(), String> {
    Err("Report download only supported in web build.".into())
}
