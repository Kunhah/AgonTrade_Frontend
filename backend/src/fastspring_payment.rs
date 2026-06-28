//! FastSpring implementation of [`crate::billing_provider::PaymentGateway`].
//!
//! FastSpring is a merchant-of-record (like Paddle): it owns the buyer
//! relationship, charges in its own currencies, and absorbs sales-tax/VAT and
//! most chargebacks. This adapter therefore covers the *core lifecycle* only —
//! checkout, the webhook → tier lifecycle, and the account-management portal.
//! Coupons, annual installments, and per-region price tables remain Stripe-only
//! (see FASTSPRING_INTEGRATION.md).
//!
//! Pure `reqwest` REST against the FastSpring API (no SDK crate). Reconciliation
//! to a local user is carried in the session's `tags`, which FastSpring echoes
//! back on every webhook event for the resulting order/subscription.
//!
//! Differences from the Paddle adapter worth noting:
//!   * Auth is HTTP Basic (API username/password), not a bearer token.
//!   * Checkout is a *session*: POST `/sessions` returns an id, and the hosted
//!     URL is `https://{storefront}/session/{id}` (no URL in the response).
//!   * Webhooks arrive **batched** as `{ "events": [...] }`, so `parse_webhook`
//!     returns one [`ParsedWebhookEvent`] per element.
//!   * The `X-FS-Signature` header is `base64(HMAC-SHA256(raw_body, secret))`.
//!   * Money is decimal currency units (e.g. `77.70`), converted to cents here.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::HeaderMap;
use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use futures::future::BoxFuture;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

use crate::billing_provider::{
    month_from_unix, ActivationData, BillingError, BillingEvent, CheckoutContext, CheckoutOutcome,
    GatewaySelector, ParsedWebhookEvent, PaymentGateway, PaymentMethod, RecurringData,
    WebhookRequest,
};
use crate::stripe_payment::get_tier_price;

type HmacSha256 = Hmac<Sha256>;

const FASTSPRING_API_BASE: &str = "https://api.fastspring.com";

#[derive(Clone)]
pub struct FastSpringService {
    api_username: String,
    api_password: String,
    webhook_secret: String,
    /// Storefront host used to build the hosted checkout URL from a session id,
    /// e.g. `mystore.onfastspring.com` (or `mystore.test.onfastspring.com`).
    storefront: String,
    client: reqwest::Client,
}

impl FastSpringService {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let non_placeholder = |s: String| {
            let t = s.trim();
            (!t.is_empty() && !t.starts_with("placeholder")).then(|| t.to_string())
        };

        let api_username = std::env::var("FASTSPRING_USERNAME")
            .ok()
            .and_then(non_placeholder);
        let api_password = std::env::var("FASTSPRING_PASSWORD")
            .ok()
            .and_then(non_placeholder);
        let webhook_secret = std::env::var("FASTSPRING_WEBHOOK_SECRET")
            .ok()
            .and_then(non_placeholder);
        let storefront = std::env::var("FASTSPRING_STOREFRONT")
            .ok()
            .and_then(non_placeholder);

        let (Some(api_username), Some(api_password), Some(webhook_secret), Some(storefront)) =
            (api_username, api_password, webhook_secret, storefront)
        else {
            return Err("FASTSPRING_USERNAME, FASTSPRING_PASSWORD, FASTSPRING_WEBHOOK_SECRET and FASTSPRING_STOREFRONT required".into());
        };

        // Accept either a bare host or a full URL; normalize to a bare host so we
        // can build `https://{storefront}/session/{id}`.
        let storefront = storefront
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_string();

        Ok(Self {
            api_username,
            api_password,
            webhook_secret,
            storefront,
            client: reqwest::Client::new(),
        })
    }
}

pub struct FastSpringProvider {
    service: Arc<FastSpringService>,
}

impl FastSpringProvider {
    pub fn new(service: Arc<FastSpringService>) -> Self {
        Self { service }
    }
}

/// Resolve the FastSpring product path for a tier/period from
/// `FASTSPRING_PRODUCT_<TIER>_<MONTHLY|YEARLY>` (e.g. `FASTSPRING_PRODUCT_PRO_MONTHLY`).
fn resolve_fastspring_product(tier: &str, billing_period: &str) -> Option<String> {
    let period = match billing_period {
        "annual" | "annual_installments" => "YEARLY",
        _ => "MONTHLY",
    };
    let key = format!(
        "FASTSPRING_PRODUCT_{}_{}",
        tier.trim().to_ascii_uppercase(),
        period
    );
    let value = std::env::var(&key).ok()?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

impl PaymentGateway for FastSpringProvider {
    fn name(&self) -> &'static str {
        "fastspring"
    }

    /// FastSpring is a global card MoR — it's the default-card fallback, so it
    /// claims any card checkout the registry doesn't route to a local rail first.
    fn handles(&self, sel: &GatewaySelector) -> bool {
        sel.method == PaymentMethod::Card
    }

    fn create_checkout<'a>(
        &'a self,
        ctx: &'a CheckoutContext<'a>,
    ) -> BoxFuture<'a, Result<CheckoutOutcome, BillingError>> {
        Box::pin(async move { self.create_fastspring_checkout(ctx).await })
    }

    fn parse_webhook<'a>(
        &'a self,
        req: &'a WebhookRequest,
    ) -> BoxFuture<'a, Result<Vec<ParsedWebhookEvent>, BillingError>> {
        // Verification is pure/sync; wrap the already-parsed result in a future.
        let result = self.parse_fastspring_webhook(&req.headers, &req.body);
        Box::pin(async move { result })
    }

    fn billing_portal_url<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<String, BillingError>> {
        Box::pin(async move { self.fastspring_portal_url(email).await })
    }

    fn create_marketplace_checkout<'a>(
        &'a self,
        purchase_id: &'a str,
        title: &'a str,
        amount_cents: i64,
    ) -> BoxFuture<'a, Result<(String, String), BillingError>> {
        Box::pin(async move {
            self.create_fastspring_marketplace_checkout(purchase_id, title, amount_cents)
                .await
        })
    }
}

impl FastSpringProvider {
    fn session_url(&self, session_id: &str) -> String {
        format!("https://{}/session/{}", self.service.storefront, session_id)
    }

    async fn create_fastspring_checkout(
        &self,
        ctx: &CheckoutContext<'_>,
    ) -> Result<CheckoutOutcome, BillingError> {
        // Reseller links carry a bespoke price that has no FastSpring product in
        // the core-lifecycle scope; reject rather than silently misprice.
        if ctx.reseller.is_some() {
            return Err(BillingError::Unsupported);
        }

        let tier = ctx.request.tier.as_str();
        let billing_period = ctx.request.billing_period.as_str();
        let product = resolve_fastspring_product(tier, billing_period).ok_or_else(|| {
            BillingError::upstream(format!(
                "No FastSpring product configured for {tier}/{billing_period}"
            ))
        })?;
        let (amount_cents, tier_name, tier_number) = get_tier_price(tier, billing_period);
        if amount_cents == 0 {
            return Err(BillingError::bad_request("Invalid tier/amount"));
        }

        let payload = serde_json::json!({
            "items": [{ "product": product, "quantity": 1 }],
            "paymentContact": { "email": ctx.identity.email },
            "tags": {
                "user_id": ctx.identity.user_id.to_string(),
                "user_email": ctx.identity.email,
                "tier": tier_number.to_string(),
                "tier_name": tier_name,
                "billing_period": billing_period,
                "tier_amount_cents": amount_cents.to_string(),
            }
        });

        let session = self.post_session(&payload).await?;
        let id = session
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| BillingError::upstream("FastSpring returned no session id"))?
            .to_string();
        let url = self.session_url(&id);
        Ok(CheckoutOutcome::Hosted { id, url })
    }

    /// One-off marketplace strategy checkout. FastSpring needs an existing
    /// product, so we use a generic marketplace product (`FASTSPRING_MARKETPLACE_PRODUCT`)
    /// and override its price for this order. `tags` carry `checkout_kind` +
    /// `purchase_id` so the webhook resolves it back to `complete_purchase`.
    /// Returns `(session_id, url)`.
    async fn create_fastspring_marketplace_checkout(
        &self,
        purchase_id: &str,
        title: &str,
        amount_cents: i64,
    ) -> Result<(String, String), BillingError> {
        if amount_cents <= 0 {
            return Err(BillingError::bad_request("Invalid strategy price"));
        }
        let product = std::env::var("FASTSPRING_MARKETPLACE_PRODUCT")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .ok_or(BillingError::Unsupported)?;
        let price = amount_cents as f64 / 100.0;

        let payload = serde_json::json!({
            "items": [{
                "product": product.trim(),
                "quantity": 1,
                "pricing": { "price": { "USD": price } }
            }],
            "tags": {
                "checkout_kind": "marketplace_strategy",
                "purchase_id": purchase_id,
                "strategy_title": title,
            }
        });

        let session = self.post_session(&payload).await?;
        let id = session
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| BillingError::upstream("FastSpring returned no session id"))?
            .to_string();
        let url = self.session_url(&id);
        Ok((id, url))
    }

    /// POST a session payload to `/sessions`, returning the parsed JSON body.
    async fn post_session(&self, payload: &Value) -> Result<Value, BillingError> {
        let resp = self
            .service
            .client
            .post(format!("{}/sessions", FASTSPRING_API_BASE))
            .basic_auth(
                &self.service.api_username,
                Some(&self.service.api_password),
            )
            .json(payload)
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("FastSpring session request failed: {e}")))?;

        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("FastSpring response parse failed: {e}")))?;
        if !status.is_success() {
            tracing::error!("FastSpring create session failed ({status}): {body}");
            return Err(BillingError::upstream("FastSpring rejected the session"));
        }
        Ok(body)
    }

    async fn fastspring_portal_url(&self, email: &str) -> Result<String, BillingError> {
        let lookup = self
            .service
            .client
            .get(format!("{}/accounts", FASTSPRING_API_BASE))
            .basic_auth(
                &self.service.api_username,
                Some(&self.service.api_password),
            )
            .query(&[("email", email)])
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("FastSpring account lookup failed: {e}")))?;
        let body: Value = lookup
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("FastSpring account parse failed: {e}")))?;

        // The account-management URL is on the account object. The list endpoint
        // returns `{ "accounts": [ { ..., "url": ... } ] }`.
        body.pointer("/accounts/0/url")
            .or_else(|| body.pointer("/account/0/url"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| BillingError::bad_request("No FastSpring account for this address"))
    }

    fn parse_fastspring_webhook(
        &self,
        headers: &HeaderMap,
        body: &str,
    ) -> Result<Vec<ParsedWebhookEvent>, BillingError> {
        let signature = headers
            .get("x-fs-signature")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| BillingError::bad_request("Missing X-FS-Signature header"))?;
        verify_fastspring_signature(signature, body, &self.service.webhook_secret)?;

        let payload: Value = serde_json::from_str(body)
            .map_err(|e| BillingError::bad_request(format!("Invalid FastSpring JSON: {e}")))?;

        // FastSpring batches events: `{ "events": [ {id, type, created, data}, ... ] }`.
        let events = payload
            .get("events")
            .and_then(Value::as_array)
            .ok_or_else(|| BillingError::bad_request("FastSpring payload missing events array"))?;

        let mut parsed = Vec::with_capacity(events.len());
        for event in events {
            let event_id = match event.get("id").and_then(Value::as_str) {
                Some(id) => id.to_string(),
                None => {
                    tracing::error!("FastSpring event missing id, skipping");
                    continue;
                }
            };
            let event_type = event.get("type").and_then(Value::as_str).unwrap_or_default();
            // `created` is epoch milliseconds.
            let month = event
                .get("created")
                .and_then(Value::as_i64)
                .map(|ms| month_from_unix(ms / 1000))
                .unwrap_or_else(|| {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    month_from_unix(now)
                });
            let data = event.get("data").cloned().unwrap_or(Value::Null);

            parsed.push(ParsedWebhookEvent {
                id: event_id,
                month,
                kind: map_fastspring_event(event_type, &data),
            });
        }
        Ok(parsed)
    }
}

/// Verify an `X-FS-Signature` header: `base64(HMAC-SHA256(raw_body, secret))`.
fn verify_fastspring_signature(
    signature_header: &str,
    body: &str,
    secret: &str,
) -> Result<(), BillingError> {
    let expected = BASE64_STANDARD
        .decode(signature_header.trim())
        .map_err(|_| BillingError::bad_request("Malformed FastSpring signature"))?;

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| BillingError::internal("Invalid FastSpring webhook secret"))?;
    mac.update(body.as_bytes());
    // Constant-time comparison.
    mac.verify_slice(&expected)
        .map_err(|_| BillingError::bad_request("FastSpring signature mismatch"))
}

/// Read a `tags` string field from a FastSpring event's `data` object. Tags set
/// on the checkout session are echoed on every resulting order/subscription event.
fn tag(data: &Value, key: &str) -> Option<String> {
    data.pointer(&format!("/tags/{key}"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Convert a FastSpring decimal money field (e.g. `77.70`) to integer cents.
fn money_cents(data: &Value, ptr: &str) -> Option<i64> {
    data.pointer(ptr)
        .and_then(Value::as_f64)
        .map(|v| (v * 100.0).round() as i64)
}

/// Pre-tax amount charged, used as the revenue + affiliate/reseller commission
/// basis. FastSpring is a merchant-of-record: the tax it collects and remits on
/// our behalf is never ours to keep, so commissions are computed on the subtotal
/// (net of tax), matching the pre-tax basis used at activation. Falls back to the
/// tax-inclusive total only if subtotal is absent.
fn charge_total_cents(data: &Value) -> i64 {
    money_cents(data, "/subtotalInPayoutCurrency")
        .or_else(|| money_cents(data, "/subtotal"))
        .or_else(|| money_cents(data, "/totalInPayoutCurrency"))
        .or_else(|| money_cents(data, "/total"))
        .unwrap_or(0)
}

/// Resolve the buyer email: prefer the tag we set at checkout, else the account
/// contact FastSpring attaches to the event.
fn event_email(data: &Value) -> Option<String> {
    tag(data, "user_email").or_else(|| {
        data.pointer("/account/contact/email")
            .or_else(|| data.pointer("/customer/email"))
            .and_then(Value::as_str)
            .map(str::to_string)
    })
}

fn map_fastspring_event(event_type: &str, data: &Value) -> BillingEvent {
    // Marketplace one-off purchases short-circuit the subscription lifecycle: on
    // a completed order carrying our marketplace marker, grant the copy + credit
    // the creator. Checked first so it never falls into a subscription branch.
    if event_type == "order.completed"
        && tag(data, "checkout_kind").as_deref() == Some("marketplace_strategy")
    {
        if let Some(purchase_id) = tag(data, "purchase_id") {
            let provider_ref = data
                .pointer("/order")
                .or_else(|| data.pointer("/id"))
                .or_else(|| data.pointer("/reference"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            return BillingEvent::MarketplaceStrategyPurchase {
                purchase_id,
                provider: "fastspring",
                provider_ref,
            };
        }
        tracing::error!("FastSpring marketplace_strategy order missing purchase_id");
        return BillingEvent::Ignored;
    }

    let email = event_email(data);
    let billing_period = tag(data, "billing_period").unwrap_or_else(|| "monthly".to_string());
    let tier_number = tag(data, "tier")
        .and_then(|t| t.parse::<i32>().ok())
        .unwrap_or(0);
    let stored_amount_cents = tag(data, "tier_amount_cents").and_then(|s| s.parse::<i64>().ok());

    match event_type {
        // First subscription created/activated → provision tier + new-subscription
        // metrics. Mirrors Paddle's subscription.activated.
        "subscription.activated" => {
            let amount = stored_amount_cents.unwrap_or(0);
            let monthly_amount = monthly_from(amount, &billing_period);
            BillingEvent::SubscriptionActivated(ActivationData {
                email,
                tier_number,
                tier_name: tag(data, "tier_name").unwrap_or_else(|| "EpochalQuant Plan".to_string()),
                tier_label: tag(data, "tier_name").unwrap_or_else(|| "Unknown".to_string()),
                billing_period,
                amount_total_cents: stored_amount_cents,
                coupon_code: None,
                coupon_percent: None,
                monthly_amount,
                reseller_id: None,
                reseller_link_id: None,
                subscription_ref: data
                    .pointer("/id")
                    .or_else(|| data.pointer("/subscription"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        }
        // Each successful subscription charge (initial + renewals) → revenue +
        // affiliate. Mirrors Paddle's transaction.completed.
        "subscription.charge.completed" => BillingEvent::RecurringPaymentSucceeded(RecurringData {
            email,
            amount_cents: charge_total_cents(data),
            tier_label: tag(data, "tier_name"),
            affiliate_address: tag(data, "affiliate_address"),
            subscription_id: data
                .pointer("/subscription")
                .or_else(|| data.pointer("/subscriptionId"))
                .and_then(Value::as_str)
                .map(str::to_string),
            reseller_id: tag(data, "reseller_id"),
            reseller_link_id: tag(data, "reseller_link_id"),
        }),
        // FastSpring distinguishes a scheduled-to-cancel ("canceled") from the
        // terminal end-of-access event ("deactivated"). Access ends at
        // deactivation, so that is the downgrade trigger.
        "subscription.deactivated" => BillingEvent::SubscriptionCanceled {
            email,
            monthly_amount: stored_amount_cents.map(|a| monthly_from(a, &billing_period)),
        },
        // A previously-canceled subscription was reactivated before deactivation.
        "subscription.uncanceled" => BillingEvent::SubscriptionReactivated {
            monthly_amount: stored_amount_cents.map(|a| monthly_from(a, &billing_period)),
        },
        // Refund. FastSpring (MoR) handles disputes; we record the refund and
        // downgrade only on an explicitly total refund of a subscription charge.
        // A marketplace purchase is reversed instead (matched on provider_ref).
        "return.created" => {
            let refunded_cents = charge_total_cents(data);
            // FastSpring flags a full return on the event; absent that flag we
            // treat it as partial and do NOT downgrade (subscription downgrades
            // come through subscription.deactivated).
            let full = data
                .pointer("/totalReturn")
                .and_then(Value::as_bool)
                .or_else(|| {
                    data.pointer("/full")
                        .and_then(Value::as_bool)
                })
                .unwrap_or(false);
            BillingEvent::Refunded {
                email,
                full,
                refunded_cents,
                monthly_amount: stored_amount_cents.map(|a| monthly_from(a, &billing_period)),
                purchase_id: tag(data, "purchase_id"),
                // The originating order reference, matched against
                // marketplace_purchases.provider_ref to recognize a marketplace
                // refund and reverse the sale rather than downgrade a tier.
                provider_ref: data
                    .pointer("/original")
                    .or_else(|| data.pointer("/order"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
            }
        }
        other => {
            tracing::info!("Unhandled FastSpring event type: {}", other);
            BillingEvent::Ignored
        }
    }
}

fn monthly_from(amount_cents: i64, billing_period: &str) -> f64 {
    let dollars = amount_cents as f64 / 100.0;
    if billing_period == "annual" || billing_period == "annual_installments" {
        dollars / 12.0
    } else {
        dollars
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(body: &str, secret: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(body.as_bytes());
        let bytes = mac.finalize().into_bytes();
        BASE64_STANDARD.encode(bytes)
    }

    #[test]
    fn verifies_a_valid_signature() {
        let body = r#"{"events":[{"id":"evt_1","type":"subscription.activated"}]}"#;
        let secret = "fs_hmac_secret";
        let header = sign(body, secret);
        assert!(verify_fastspring_signature(&header, body, secret).is_ok());
    }

    #[test]
    fn rejects_a_tampered_body() {
        let secret = "fs_hmac_secret";
        let header = sign("original", secret);
        assert!(verify_fastspring_signature(&header, "tampered", secret).is_err());
    }

    #[test]
    fn rejects_malformed_header() {
        assert!(verify_fastspring_signature("!!!not base64!!!", "body", "secret").is_err());
    }

    #[test]
    fn maps_activation_with_tags() {
        let data = serde_json::json!({
            "id": "sub_123",
            "tags": {
                "user_email": "u@example.com",
                "tier": "2",
                "tier_name": "Pro",
                "billing_period": "monthly",
                "tier_amount_cents": "7770"
            }
        });
        match map_fastspring_event("subscription.activated", &data) {
            BillingEvent::SubscriptionActivated(a) => {
                assert_eq!(a.email.as_deref(), Some("u@example.com"));
                assert_eq!(a.tier_number, 2);
                assert_eq!(a.tier_label, "Pro");
                assert_eq!(a.amount_total_cents, Some(7770));
                assert!((a.monthly_amount - 77.70).abs() < 0.001);
                assert_eq!(a.subscription_ref.as_deref(), Some("sub_123"));
            }
            _ => panic!("expected SubscriptionActivated"),
        }
    }

    #[test]
    fn maps_charge_completed_to_recurring() {
        let data = serde_json::json!({
            "subscription": "sub_123",
            "subtotal": 77.70,
            "total": 84.70,
            "tags": { "user_email": "u@example.com", "tier_name": "Pro" }
        });
        match map_fastspring_event("subscription.charge.completed", &data) {
            BillingEvent::RecurringPaymentSucceeded(r) => {
                // subtotal (net of tax), not total.
                assert_eq!(r.amount_cents, 7770);
                assert_eq!(r.email.as_deref(), Some("u@example.com"));
                assert_eq!(r.subscription_id.as_deref(), Some("sub_123"));
            }
            _ => panic!("expected RecurringPaymentSucceeded"),
        }
    }

    #[test]
    fn marketplace_order_maps_to_purchase() {
        let data = serde_json::json!({
            "order": "ORD-123",
            "tags": { "checkout_kind": "marketplace_strategy", "purchase_id": "p-1" }
        });
        match map_fastspring_event("order.completed", &data) {
            BillingEvent::MarketplaceStrategyPurchase {
                purchase_id,
                provider,
                provider_ref,
            } => {
                assert_eq!(purchase_id, "p-1");
                assert_eq!(provider, "fastspring");
                assert_eq!(provider_ref, "ORD-123");
            }
            _ => panic!("expected MarketplaceStrategyPurchase"),
        }
    }

    #[test]
    fn full_return_carries_order_ref_and_downgrades() {
        let data = serde_json::json!({
            "totalReturn": true,
            "original": "ORD-marketplace-1",
            "total": 25.00
        });
        match map_fastspring_event("return.created", &data) {
            BillingEvent::Refunded {
                full,
                refunded_cents,
                provider_ref,
                ..
            } => {
                assert!(full);
                assert_eq!(refunded_cents, 2500);
                assert_eq!(provider_ref.as_deref(), Some("ORD-marketplace-1"));
            }
            _ => panic!("expected Refunded"),
        }
    }

    #[test]
    fn partial_return_does_not_downgrade() {
        let data = serde_json::json!({ "original": "ORD-1", "total": 5.00 });
        match map_fastspring_event("return.created", &data) {
            BillingEvent::Refunded { full, .. } => assert!(!full),
            _ => panic!("expected Refunded"),
        }
    }

    #[test]
    fn order_completed_without_marketplace_tag_is_ignored() {
        // A subscription's initial order also fires order.completed; revenue is
        // booked from subscription.charge.completed, so this must not double-count.
        let data = serde_json::json!({ "order": "ORD-9", "tags": {} });
        assert!(matches!(
            map_fastspring_event("order.completed", &data),
            BillingEvent::Ignored
        ));
    }
}
