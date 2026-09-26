//! Paddle (Billing) implementation of [`crate::billing_provider::BillingProvider`].
//!
//! Paddle is a merchant-of-record: it owns the buyer relationship, charges in
//! its own currencies, and absorbs most chargebacks. This adapter therefore
//! covers the *core lifecycle* only — checkout, the webhook → tier lifecycle,
//! and the customer portal. Coupons, annual installments, and per-region price
//! tables remain Stripe-only (see PADDLE_INTEGRATION.md).
//!
//! Pure `reqwest` REST against the Paddle API (no SDK crate). Reconciliation to
//! a local user is carried in the transaction's `custom_data`, which Paddle
//! propagates to the subscription created from that transaction.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::HeaderMap;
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

const PADDLE_API_PRODUCTION: &str = "https://api.paddle.com";
const PADDLE_API_SANDBOX: &str = "https://sandbox-api.paddle.com";

#[derive(Clone)]
pub struct PaddleService {
    api_key: String,
    webhook_secret: String,
    api_base: String,
    app_base_url: String,
    client: reqwest::Client,
}

impl PaddleService {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let api_key = std::env::var("PADDLE_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));
        let webhook_secret = std::env::var("PADDLE_WEBHOOK_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));

        let (Some(api_key), Some(webhook_secret)) = (api_key, webhook_secret) else {
            return Err("PADDLE_API_KEY and PADDLE_WEBHOOK_SECRET required".into());
        };

        let api_base = match std::env::var("PADDLE_ENV")
            .unwrap_or_else(|_| "sandbox".to_string())
            .trim()
            .to_lowercase()
            .as_str()
        {
            "production" | "live" => PADDLE_API_PRODUCTION.to_string(),
            _ => PADDLE_API_SANDBOX.to_string(),
        };

        // Same base-URL resolution as the Stripe service so success/return URLs
        // point at the live domain.
        let domain = std::env::var("REPLIT_DEV_DOMAIN")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                std::env::var("APP_BASE_URL")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or_else(|| "localhost:5000".to_string());
        let app_base_url = if domain.starts_with("http") {
            domain
        } else {
            format!("https://{}", domain)
        };

        Ok(Self {
            api_key,
            webhook_secret,
            api_base,
            app_base_url,
            client: reqwest::Client::new(),
        })
    }
}

pub struct PaddleProvider {
    service: Arc<PaddleService>,
}

impl PaddleProvider {
    pub fn new(service: Arc<PaddleService>) -> Self {
        Self { service }
    }
}

/// Resolve the Paddle price id for a tier/period from
/// `PADDLE_PRICE_<TIER>_<MONTHLY|YEARLY>` (e.g. `PADDLE_PRICE_PRO_MONTHLY`).
fn resolve_paddle_price_id(tier: &str, billing_period: &str) -> Option<String> {
    let period = match billing_period {
        "annual" | "annual_installments" => "YEARLY",
        _ => "MONTHLY",
    };
    let key = format!(
        "PADDLE_PRICE_{}_{}",
        tier.trim().to_ascii_uppercase(),
        period
    );
    let value = std::env::var(&key).ok()?;
    let trimmed = value.trim();
    if trimmed.is_empty() || !trimmed.starts_with("pri_") {
        return None;
    }
    Some(trimmed.to_string())
}

impl PaymentGateway for PaddleProvider {
    fn name(&self) -> &'static str {
        "paddle"
    }

    /// Paddle is a global card MoR — it's the default-card fallback, so it claims
    /// any card checkout the registry doesn't route to a local rail first.
    fn handles(&self, sel: &GatewaySelector) -> bool {
        sel.method == PaymentMethod::Card
    }

    fn create_checkout<'a>(
        &'a self,
        ctx: &'a CheckoutContext<'a>,
    ) -> BoxFuture<'a, Result<CheckoutOutcome, BillingError>> {
        Box::pin(async move { self.create_paddle_checkout(ctx).await })
    }

    fn parse_webhook<'a>(
        &'a self,
        req: &'a WebhookRequest,
    ) -> BoxFuture<'a, Result<Vec<ParsedWebhookEvent>, BillingError>> {
        // Verification is pure/sync; wrap the already-parsed result in a future.
        let result = self.parse_paddle_webhook(&req.headers, &req.body);
        Box::pin(async move { result })
    }

    fn billing_portal_url<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<String, BillingError>> {
        Box::pin(async move { self.paddle_portal_url(email).await })
    }

    fn create_marketplace_checkout<'a>(
        &'a self,
        purchase_id: &'a str,
        title: &'a str,
        amount_cents: i64,
    ) -> BoxFuture<'a, Result<(String, String), BillingError>> {
        Box::pin(async move {
            self.create_paddle_marketplace_checkout(purchase_id, title, amount_cents)
                .await
        })
    }
}

impl PaddleProvider {
    async fn create_paddle_checkout(
        &self,
        ctx: &CheckoutContext<'_>,
    ) -> Result<CheckoutOutcome, BillingError> {
        // Reseller links carry a bespoke price that has no Paddle price object
        // in the core-lifecycle scope; reject rather than silently misprice.
        if ctx.reseller.is_some() {
            return Err(BillingError::Unsupported);
        }

        let tier = ctx.request.tier.as_str();
        let billing_period = ctx.request.billing_period.as_str();
        let price_id = resolve_paddle_price_id(tier, billing_period).ok_or_else(|| {
            BillingError::upstream(format!(
                "No Paddle price configured for {tier}/{billing_period}"
            ))
        })?;
        let (amount_cents, tier_name, tier_number) = get_tier_price(tier, billing_period);
        if amount_cents == 0 {
            return Err(BillingError::bad_request("Invalid tier/amount"));
        }

        let payload = serde_json::json!({
            "items": [{ "price_id": price_id, "quantity": 1 }],
            "custom_data": {
                "user_id": ctx.identity.user_id.to_string(),
                "user_email": ctx.identity.email,
                "tier": tier_number.to_string(),
                "tier_name": tier_name,
                "billing_period": billing_period,
                "tier_amount_cents": amount_cents.to_string(),
            }
        });

        let resp = self
            .service
            .client
            .post(format!("{}/transactions", self.service.api_base))
            .bearer_auth(&self.service.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                BillingError::upstream(format!("Paddle transaction request failed: {e}"))
            })?;

        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("Paddle response parse failed: {e}")))?;
        if !status.is_success() {
            tracing::error!("Paddle create transaction failed ({status}): {body}");
            return Err(BillingError::upstream("Paddle rejected the transaction"));
        }

        let id = body
            .pointer("/data/id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let url = body
            .pointer("/data/checkout/url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                BillingError::upstream(
                    "Paddle returned no checkout URL — configure a default payment link",
                )
            })?;

        Ok(CheckoutOutcome::Hosted { id, url })
    }

    /// One-off marketplace strategy checkout via a non-catalog (ad-hoc) price.
    /// `custom_data` carries `checkout_kind` + `purchase_id` so the webhook can
    /// resolve it back to `complete_purchase`. Returns `(transaction_id, url)`.
    async fn create_paddle_marketplace_checkout(
        &self,
        purchase_id: &str,
        title: &str,
        amount_cents: i64,
    ) -> Result<(String, String), BillingError> {
        if amount_cents <= 0 {
            return Err(BillingError::bad_request("Invalid strategy price"));
        }
        let payload = serde_json::json!({
            "items": [{
                "quantity": 1,
                "price": {
                    "description": format!("EpochalQuant Strategy — {title}"),
                    "product": { "name": "EpochalQuant Strategy", "tax_category": "standard" },
                    "unit_price": {
                        "amount": amount_cents.to_string(),
                        "currency_code": "USD"
                    }
                }
            }],
            "custom_data": {
                "checkout_kind": "marketplace_strategy",
                "purchase_id": purchase_id,
            }
        });

        let resp = self
            .service
            .client
            .post(format!("{}/transactions", self.service.api_base))
            .bearer_auth(&self.service.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                BillingError::upstream(format!("Paddle transaction request failed: {e}"))
            })?;
        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("Paddle response parse failed: {e}")))?;
        if !status.is_success() {
            tracing::error!("Paddle create marketplace transaction failed ({status}): {body}");
            return Err(BillingError::upstream("Paddle rejected the transaction"));
        }
        let id = body
            .pointer("/data/id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let url = body
            .pointer("/data/checkout/url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                BillingError::upstream(
                    "Paddle returned no checkout URL — configure a default payment link",
                )
            })?;
        Ok((id, url))
    }

    async fn paddle_portal_url(&self, email: &str) -> Result<String, BillingError> {
        let lookup = self
            .service
            .client
            .get(format!("{}/customers", self.service.api_base))
            .bearer_auth(&self.service.api_key)
            .query(&[("email", email)])
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("Paddle customer lookup failed: {e}")))?;
        let body: Value = lookup
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("Paddle customer parse failed: {e}")))?;
        let customer_id = body
            .pointer("/data/0/id")
            .and_then(Value::as_str)
            .ok_or_else(|| BillingError::bad_request("No Paddle customer for this account"))?;

        let resp = self
            .service
            .client
            .post(format!(
                "{}/customers/{}/portal-sessions",
                self.service.api_base, customer_id
            ))
            .bearer_auth(&self.service.api_key)
            .json(&serde_json::json!({}))
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("Paddle portal session failed: {e}")))?;
        let body: Value = resp
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("Paddle portal parse failed: {e}")))?;
        body.pointer("/data/urls/general/overview")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| BillingError::upstream("Paddle returned no portal URL"))
    }

    fn parse_paddle_webhook(
        &self,
        headers: &HeaderMap,
        body: &str,
    ) -> Result<Vec<ParsedWebhookEvent>, BillingError> {
        let signature = headers
            .get("paddle-signature")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| BillingError::bad_request("Missing Paddle-Signature header"))?;
        verify_paddle_signature(signature, body, &self.service.webhook_secret)?;

        let payload: Value = serde_json::from_str(body)
            .map_err(|e| BillingError::bad_request(format!("Invalid Paddle JSON: {e}")))?;

        let event_id = payload
            .get("event_id")
            .and_then(Value::as_str)
            .ok_or_else(|| BillingError::bad_request("Paddle event missing event_id"))?
            .to_string();
        let event_type = payload
            .get("event_type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let month = payload
            .get("occurred_at")
            .and_then(Value::as_str)
            .filter(|s| s.len() >= 7)
            .map(|s| s[..7].to_string())
            .unwrap_or_else(|| {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                month_from_unix(now)
            });
        let data = payload.get("data").cloned().unwrap_or(Value::Null);

        let kind = map_paddle_event(event_type, &data);
        Ok(vec![ParsedWebhookEvent {
            id: event_id,
            month,
            kind,
        }])
    }
}

/// Verify a `Paddle-Signature` header of the form `ts=<unix>;h1=<hex hmac>`.
/// The signed payload is `"{ts}:{body}"`, HMAC-SHA256 with the webhook secret.
fn verify_paddle_signature(
    signature_header: &str,
    body: &str,
    secret: &str,
) -> Result<(), BillingError> {
    let mut ts: Option<&str> = None;
    let mut h1: Option<&str> = None;
    for part in signature_header.split(';') {
        let mut kv = part.splitn(2, '=');
        match (kv.next(), kv.next()) {
            (Some("ts"), Some(v)) => ts = Some(v.trim()),
            (Some("h1"), Some(v)) => h1 = Some(v.trim()),
            _ => {}
        }
    }
    let (ts, h1) = match (ts, h1) {
        (Some(ts), Some(h1)) => (ts, h1),
        _ => return Err(BillingError::bad_request("Malformed Paddle-Signature")),
    };
    let expected = hex::decode(h1)
        .map_err(|_| BillingError::bad_request("Malformed Paddle signature hash"))?;

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| BillingError::internal("Invalid Paddle webhook secret"))?;
    mac.update(ts.as_bytes());
    mac.update(b":");
    mac.update(body.as_bytes());
    // Constant-time comparison.
    mac.verify_slice(&expected)
        .map_err(|_| BillingError::bad_request("Paddle signature mismatch"))
}

/// Read a `custom_data` string field from a Paddle event payload, checking the
/// transaction-level and (subscription) top-level `custom_data` objects.
fn custom(data: &Value, key: &str) -> Option<String> {
    data.pointer(&format!("/custom_data/{key}"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Pre-tax amount charged, used as the revenue + affiliate/reseller commission
/// basis. Paddle is a merchant-of-record: `totals.total` includes the sales
/// tax/VAT Paddle collects and remits on our behalf, which we never keep, so
/// commissions must be computed on `subtotal` (net of tax). This also matches
/// the pre-tax basis used at activation (`tier_amount_cents`). Falls back to
/// the tax-inclusive total only if `subtotal` is absent.
fn transaction_total_cents(data: &Value) -> i64 {
    data.pointer("/details/totals/subtotal")
        .or_else(|| data.pointer("/details/totals/total"))
        .or_else(|| data.pointer("/details/totals/grand_total"))
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
}

fn map_paddle_event(event_type: &str, data: &Value) -> BillingEvent {
    // Marketplace one-off purchases short-circuit the subscription lifecycle:
    // on a completed/paid transaction carrying our marketplace marker, grant
    // the copy + credit the creator. Checked first so it never falls into the
    // recurring-subscription branch below.
    if matches!(event_type, "transaction.completed" | "transaction.paid")
        && custom(data, "checkout_kind").as_deref() == Some("marketplace_strategy")
    {
        if let Some(purchase_id) = custom(data, "purchase_id") {
            let provider_ref = data
                .pointer("/id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            return BillingEvent::MarketplaceStrategyPurchase {
                purchase_id,
                provider: "paddle",
                provider_ref,
            };
        }
        tracing::error!("Paddle marketplace_strategy transaction missing purchase_id");
        return BillingEvent::Ignored;
    }

    let email = custom(data, "user_email").or_else(|| {
        data.pointer("/customer/email")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let billing_period = custom(data, "billing_period").unwrap_or_else(|| "monthly".to_string());
    let tier_number = custom(data, "tier")
        .and_then(|t| t.parse::<i32>().ok())
        .unwrap_or(0);
    let stored_amount_cents = custom(data, "tier_amount_cents").and_then(|s| s.parse::<i64>().ok());

    match event_type {
        // First subscription created → provision tier + new-subscription metrics.
        // Mirrors Stripe's checkout.session.completed.
        "subscription.activated" | "subscription.created" => {
            let amount = stored_amount_cents.unwrap_or(0);
            let monthly_amount = monthly_from(amount, &billing_period);
            BillingEvent::SubscriptionActivated(ActivationData {
                email,
                tier_number,
                tier_name: custom(data, "tier_name")
                    .unwrap_or_else(|| "EpochalQuant Plan".to_string()),
                tier_label: custom(data, "tier_name").unwrap_or_else(|| "Unknown".to_string()),
                billing_period,
                amount_total_cents: stored_amount_cents,
                coupon_code: None,
                coupon_percent: None,
                monthly_amount,
                reseller_id: None,
                reseller_link_id: None,
                subscription_ref: data
                    .pointer("/id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        }
        // Each successful payment (initial + renewals) → revenue + affiliate.
        // Mirrors Stripe's invoice.paid.
        "transaction.completed" | "transaction.paid" => {
            BillingEvent::RecurringPaymentSucceeded(RecurringData {
                email,
                amount_cents: transaction_total_cents(data),
                tier_label: custom(data, "tier_name"),
                affiliate_address: custom(data, "affiliate_address"),
                subscription_id: data
                    .pointer("/subscription_id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                reseller_id: custom(data, "reseller_id"),
                reseller_link_id: custom(data, "reseller_link_id"),
            })
        }
        "subscription.canceled" => BillingEvent::SubscriptionCanceled {
            email,
            monthly_amount: stored_amount_cents.map(|a| monthly_from(a, &billing_period)),
        },
        "subscription.resumed" => BillingEvent::SubscriptionReactivated {
            monthly_amount: stored_amount_cents.map(|a| monthly_from(a, &billing_period)),
        },
        // Refund adjustment. Paddle (MoR) handles disputes; we record the refund
        // and downgrade only on an explicitly full refund.
        "adjustment.created" | "adjustment.updated" => {
            let action = data
                .pointer("/action")
                .and_then(Value::as_str)
                .unwrap_or("");
            if action != "refund" {
                return BillingEvent::Ignored;
            }
            let refunded_cents = data
                .pointer("/totals/total")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let full = data
                .pointer("/type")
                .and_then(Value::as_str)
                .map(|t| t.eq_ignore_ascii_case("full"))
                .unwrap_or(false);
            BillingEvent::Refunded {
                email,
                full,
                refunded_cents,
                monthly_amount: stored_amount_cents.map(|a| monthly_from(a, &billing_period)),
                // A refund adjustment references its original transaction. We
                // stored that transaction id as `provider_ref` at completion, so
                // the handler can recognize a marketplace purchase and reverse it
                // (rather than downgrade a subscription). `purchase_id` is also
                // forwarded when Paddle echoes the transaction's custom_data.
                purchase_id: custom(data, "purchase_id"),
                provider_ref: data
                    .pointer("/transaction_id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            }
        }
        other => {
            tracing::info!("Unhandled Paddle event type: {}", other);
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

    fn sign(ts: &str, body: &str, secret: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(ts.as_bytes());
        mac.update(b":");
        mac.update(body.as_bytes());
        let bytes = mac.finalize().into_bytes();
        hex::encode(bytes)
    }

    #[test]
    fn verifies_a_valid_signature() {
        let body = r#"{"event_id":"evt_1","event_type":"subscription.activated"}"#;
        let secret = "pdl_ntfset_secret";
        let h1 = sign("1718000000", body, secret);
        let header = format!("ts=1718000000;h1={h1}");
        assert!(verify_paddle_signature(&header, body, secret).is_ok());
    }

    #[test]
    fn rejects_a_tampered_body() {
        let secret = "pdl_ntfset_secret";
        let h1 = sign("1718000000", "original", secret);
        let header = format!("ts=1718000000;h1={h1}");
        assert!(verify_paddle_signature(&header, "tampered", secret).is_err());
    }

    #[test]
    fn rejects_malformed_header() {
        assert!(verify_paddle_signature("garbage", "body", "secret").is_err());
    }

    #[test]
    fn maps_activation_with_custom_data() {
        let data = serde_json::json!({
            "id": "sub_123",
            "custom_data": {
                "user_email": "u@example.com",
                "tier": "2",
                "tier_name": "Pro",
                "billing_period": "monthly",
                "tier_amount_cents": "7770"
            }
        });
        match map_paddle_event("subscription.activated", &data) {
            BillingEvent::SubscriptionActivated(a) => {
                assert_eq!(a.email.as_deref(), Some("u@example.com"));
                assert_eq!(a.tier_number, 2);
                assert_eq!(a.tier_label, "Pro");
                assert_eq!(a.amount_total_cents, Some(7770));
                assert!((a.monthly_amount - 77.70).abs() < 0.001);
            }
            _ => panic!("expected SubscriptionActivated"),
        }
    }

    #[test]
    fn maps_transaction_completed_to_recurring() {
        let data = serde_json::json!({
            "subscription_id": "sub_123",
            "details": { "totals": { "total": "7770" } },
            "custom_data": { "user_email": "u@example.com", "tier_name": "Pro" }
        });
        match map_paddle_event("transaction.completed", &data) {
            BillingEvent::RecurringPaymentSucceeded(r) => {
                assert_eq!(r.amount_cents, 7770);
                assert_eq!(r.email.as_deref(), Some("u@example.com"));
                assert_eq!(r.subscription_id.as_deref(), Some("sub_123"));
            }
            _ => panic!("expected RecurringPaymentSucceeded"),
        }
    }

    #[test]
    fn refund_carries_transaction_ref_for_marketplace_match() {
        // A refund adjustment must forward the originating transaction id as
        // provider_ref so the handler can recognize a marketplace purchase
        // (matched on marketplace_purchases.provider_ref) and reverse the sale
        // rather than downgrade a subscription.
        let data = serde_json::json!({
            "action": "refund",
            "type": "full",
            "transaction_id": "txn_marketplace_1",
            "totals": { "total": "2500" }
        });
        match map_paddle_event("adjustment.created", &data) {
            BillingEvent::Refunded {
                full,
                refunded_cents,
                provider_ref,
                ..
            } => {
                assert!(full);
                assert_eq!(refunded_cents, 2500);
                assert_eq!(provider_ref.as_deref(), Some("txn_marketplace_1"));
            }
            _ => panic!("expected Refunded"),
        }
    }

    #[test]
    fn non_refund_adjustment_is_ignored() {
        let data = serde_json::json!({ "action": "credit", "transaction_id": "txn_1" });
        assert!(matches!(
            map_paddle_event("adjustment.created", &data),
            BillingEvent::Ignored
        ));
    }
}
