//! dLocal Go (LatAm merchant-of-record) — PIX / boleto / OXXO / local cards
//! across Brazil, Mexico, Colombia, Chile, Peru and Argentina.
//!
//! Implements the unified [`PaymentGateway`] trait, structured like the Paddle
//! adapter (REST via `reqwest`, no SDK) but following the *local-rail* event
//! model used by Asaas/MercadoPago: dLocal Go is payment-centric (PIX/boleto are
//! not auto-charged), so a confirmed payment grants the tier with a *local
//! expiry* (source `"dlocal"`, registered in `auth::is_expiring_source`) and a
//! lapse auto-downgrades through the shared expiry sweep. Each renewal is a
//! fresh payment.
//!
//! Unlike Paddle, as a Merchant of Record dLocal registers/collects/remits local
//! VAT and issues the local invoice (nota fiscal / CFDI) itself — nothing to do
//! on our side (see LATAM_MOR_PLAN.md).
//!
//! dLocal Go specifics:
//!   - Auth: `Authorization: Bearer <API_KEY>:<SECRET_KEY>`.
//!   - Amounts are **decimal in the major unit** (e.g. 97.70), not cents.
//!   - Create payment `POST /v1/payments` returns `{ id, redirect_url, ... }`.
//!   - The webhook POSTs only `{ "payment_id": "DP-…" }`; we GET the payment to
//!     resolve its status + `order_id`. Reconciliation rides in `order_id`
//!     (`"email|tier|period"`), reusing the shared local-rail helpers.
//!   - Notifications are signed `Authorization: V2-HMAC-SHA256, Signature: <hex>`
//!     where `hex = HMAC_SHA256(secret_key, api_key + raw_body)`.

use std::sync::Arc;

use futures::future::BoxFuture;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

use crate::billing_provider::{
    month_from_unix, BillingError, BillingEvent, CheckoutContext, CheckoutOutcome, GatewaySelector,
    ParsedWebhookEvent, PaymentGateway, PaymentMethod, WebhookRequest,
};
use crate::local_gateway::{local_activation, local_revoke, parse_external_reference};
use crate::stripe_payment::{get_tier_price, PricingRegion};

type HmacSha256 = Hmac<Sha256>;

const DLOCAL_API_PRODUCTION: &str = "https://api.dlocalgo.com";
const DLOCAL_API_SANDBOX: &str = "https://api-sbx.dlocalgo.com";

#[derive(Clone)]
pub struct DlocalService {
    api_key: String,
    secret_key: String,
    /// Pre-concatenated `"<api_key>:<secret_key>"` used as the Bearer token.
    bearer: String,
    api_base: String,
    app_base_url: String,
    client: reqwest::Client,
}

impl DlocalService {
    /// Build from `DLOCAL_API_KEY` + `DLOCAL_SECRET_KEY`. `DLOCAL_ENV`
    /// (`sandbox` default | `production`) selects the host. Returns `Err` when
    /// secrets are absent so LatAm simply falls back to the next rail / default
    /// card gateway.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let api_key = std::env::var("DLOCAL_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));
        let secret_key = std::env::var("DLOCAL_SECRET_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));

        let (Some(api_key), Some(secret_key)) = (api_key, secret_key) else {
            return Err("DLOCAL_API_KEY and DLOCAL_SECRET_KEY required".into());
        };

        let api_base = match std::env::var("DLOCAL_ENV")
            .unwrap_or_else(|_| "sandbox".to_string())
            .trim()
            .to_lowercase()
            .as_str()
        {
            "production" | "live" => DLOCAL_API_PRODUCTION.to_string(),
            _ => DLOCAL_API_SANDBOX.to_string(),
        };

        // Same base-URL resolution as the Stripe/Paddle services so the
        // success/notification URLs point at the live domain.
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

        let bearer = format!("{api_key}:{secret_key}");
        Ok(Self {
            api_key,
            secret_key,
            bearer,
            api_base,
            app_base_url,
            client: reqwest::Client::new(),
        })
    }

    async fn create_dlocal_checkout(
        &self,
        ctx: &CheckoutContext<'_>,
    ) -> Result<CheckoutOutcome, BillingError> {
        // Reseller links carry a bespoke price with no dLocal price object in
        // the core-lifecycle scope; reject rather than silently misprice.
        if ctx.reseller.is_some() {
            return Err(BillingError::Unsupported);
        }

        let (country, local_currency) = region_market(ctx.region)
            .ok_or_else(|| BillingError::bad_request("dLocal does not serve this region"))?;

        let tier = ctx.request.tier.as_str();
        let billing_period = ctx.request.billing_period.as_str();
        let (usd_cents, tier_name, tier_number) = get_tier_price(tier, billing_period);
        if tier_number <= 0 || usd_cents <= 0 {
            return Err(BillingError::bad_request("Invalid tier/amount"));
        }
        let (amount, currency) =
            resolve_amount(tier, billing_period, country, local_currency, usd_cents);

        // Reconciliation: stamped on order_id, echoed by dLocal onto the payment
        // we GET from the webhook. Mirrors the Asaas/MercadoPago convention.
        let external_reference =
            format!("{}|{}|{}", ctx.identity.email, tier_number, billing_period);

        let payload = serde_json::json!({
            "amount": amount,
            "currency": currency,
            "country": country,
            "order_id": external_reference,
            "description": format!("EpochalQuant — {tier_name} ({billing_period})"),
            "success_url": format!("{}/payment/success", self.app_base_url),
            "back_url": format!("{}/payment/cancel", self.app_base_url),
            "notification_url": format!("{}/api/payment/webhook/dlocal", self.app_base_url),
            "payer": { "email": ctx.identity.email },
            // Enables a reusable token for future one-click renewals; harmless
            // for the hosted, manual-renewal flow we use today.
            "allow_recurring": true,
        });

        let resp = self
            .client
            .post(format!("{}/v1/payments", self.api_base))
            .bearer_auth(&self.bearer)
            .json(&payload)
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("dLocal payment request failed: {e}")))?;
        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("dLocal response parse failed: {e}")))?;
        if !status.is_success() {
            tracing::error!("dLocal create payment failed ({status}): {body}");
            return Err(BillingError::upstream("dLocal rejected the payment"));
        }

        let id = body
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let url = body
            .get("redirect_url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| BillingError::upstream("dLocal returned no redirect_url"))?;

        Ok(CheckoutOutcome::Hosted { id, url })
    }

    /// GET a payment by id to resolve its status + `order_id` (the webhook body
    /// only carries `payment_id`).
    async fn get_payment(&self, payment_id: &str) -> Result<Value, BillingError> {
        let resp = self
            .client
            .get(format!("{}/v1/payments/{}", self.api_base, payment_id))
            .bearer_auth(&self.bearer)
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("dLocal payment fetch failed: {e}")))?;
        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("dLocal payment parse failed: {e}")))?;
        if !status.is_success() {
            return Err(BillingError::upstream(format!(
                "dLocal payment {payment_id} fetch rejected ({status})"
            )));
        }
        Ok(body)
    }

    async fn parse_dlocal_webhook(
        &self,
        req: &WebhookRequest,
    ) -> Result<Vec<ParsedWebhookEvent>, BillingError> {
        let auth = req
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        verify_dlocal_signature(auth, &req.body, &self.api_key, &self.secret_key)?;

        let payload: Value = serde_json::from_str(&req.body)
            .map_err(|e| BillingError::bad_request(format!("Invalid dLocal JSON: {e}")))?;
        let payment_id = payload
            .get("payment_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if payment_id.is_empty() {
            return Ok(vec![]); // non-payment notification — ack, no-op.
        }

        let payment = self.get_payment(&payment_id).await?;
        let status = payment
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_uppercase();
        let order_id = payment
            .get("order_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some((email, tier, billing_period)) = parse_external_reference(order_id) else {
            tracing::warn!(
                "dLocal payment {payment_id}: unresolvable order_id {order_id:?}; manual review"
            );
            return Ok(vec![]);
        };

        let Some(kind) = status_to_event(&status, email, tier, billing_period) else {
            tracing::info!("dLocal payment {payment_id} status {status}: no-op");
            return Ok(vec![]);
        };

        Ok(vec![ParsedWebhookEvent {
            // Status-scoped so a PENDING→PAID sequence claims distinct ids (the
            // shared idempotency claim is per event id).
            id: format!("dlocal:{status}:{payment_id}"),
            month: month_from_unix(chrono::Utc::now().timestamp()),
            kind,
        }])
    }
}

impl PaymentGateway for DlocalService {
    fn name(&self) -> &'static str {
        "dlocal"
    }

    /// dLocal is the LatAm card MoR — it claims card checkouts for the LatAm
    /// pricing regions, ahead of the global default card gateway.
    fn handles(&self, sel: &GatewaySelector) -> bool {
        sel.method == PaymentMethod::Card && region_market(sel.region).is_some()
    }

    fn create_checkout<'a>(
        &'a self,
        ctx: &'a CheckoutContext<'a>,
    ) -> BoxFuture<'a, Result<CheckoutOutcome, BillingError>> {
        Box::pin(async move { self.create_dlocal_checkout(ctx).await })
    }

    fn parse_webhook<'a>(
        &'a self,
        req: &'a WebhookRequest,
    ) -> BoxFuture<'a, Result<Vec<ParsedWebhookEvent>, BillingError>> {
        Box::pin(async move { self.parse_dlocal_webhook(req).await })
    }
}

/// Country (ISO-3166-1 alpha-2) + default local currency (ISO-4217) for each
/// LatAm pricing region dLocal serves. `None` ⇒ not a dLocal market.
fn region_market(region: PricingRegion) -> Option<(&'static str, &'static str)> {
    match region {
        PricingRegion::BrazilBrl => Some(("BR", "BRL")),
        PricingRegion::MexicoMxn => Some(("MX", "MXN")),
        PricingRegion::ColombiaCop => Some(("CO", "COP")),
        PricingRegion::ChileClp => Some(("CL", "CLP")),
        PricingRegion::PeruPen => Some(("PE", "PEN")),
        PricingRegion::ArgentinaUsd => Some(("AR", "USD")),
        _ => None,
    }
}

/// Resolve the charge amount (major-unit decimal) + currency. Prefers a local
/// price from `DLOCAL_PRICE_<TIER>_<MONTHLY|YEARLY>_<COUNTRY>` (e.g.
/// `DLOCAL_PRICE_PRO_MONTHLY_BR=97.70`); falls back to the USD catalog price so
/// the integration works before per-market prices are configured.
fn resolve_amount(
    tier: &str,
    billing_period: &str,
    country: &str,
    local_currency: &str,
    usd_cents: i64,
) -> (f64, String) {
    let period = match billing_period {
        "annual" | "annual_installments" => "YEARLY",
        _ => "MONTHLY",
    };
    let key = format!(
        "DLOCAL_PRICE_{}_{}_{}",
        tier.trim().to_ascii_uppercase(),
        period,
        country
    );
    if let Some(local) = std::env::var(&key)
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| *v > 0.0)
    {
        return (local, local_currency.to_string());
    }
    (usd_cents as f64 / 100.0, "USD".to_string())
}

/// Map a dLocal payment status to a normalized event. PAID grants the tier
/// (local expiry); a refund/chargeback revokes it. Other statuses are no-ops.
fn status_to_event(
    status: &str,
    email: String,
    tier: i32,
    billing_period: String,
) -> Option<BillingEvent> {
    match status {
        "PAID" => Some(local_activation(email, tier, billing_period)),
        "REFUNDED" | "CHARGEBACK" | "CANCELLED_REVERSAL" => Some(local_revoke(email)),
        _ => None,
    }
}

/// Verify a dLocal Go notification `Authorization` header of the form
/// `V2-HMAC-SHA256, Signature: <hex>`. The signed payload is `api_key + body`,
/// HMAC-SHA256 keyed by the secret key.
fn verify_dlocal_signature(
    auth_header: &str,
    body: &str,
    api_key: &str,
    secret_key: &str,
) -> Result<(), BillingError> {
    let sig_hex = auth_header
        .split("Signature:")
        .nth(1)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| BillingError::bad_request("Malformed dLocal Authorization header"))?;
    let expected = hex::decode(sig_hex)
        .map_err(|_| BillingError::bad_request("Malformed dLocal signature hash"))?;

    let mut mac = HmacSha256::new_from_slice(secret_key.as_bytes())
        .map_err(|_| BillingError::internal("Invalid dLocal secret key"))?;
    mac.update(api_key.as_bytes());
    mac.update(body.as_bytes());
    mac.verify_slice(&expected)
        .map_err(|_| BillingError::bad_request("dLocal signature mismatch"))
}

/// Keep the `Arc<DlocalService>` constructor ergonomic for the registry.
pub fn try_build() -> Option<Arc<DlocalService>> {
    match DlocalService::new() {
        Ok(service) => {
            println!("✅ Local gateway: dLocal (LatAm MoR) enabled");
            Some(Arc::new(service))
        }
        Err(e) => {
            println!("ℹ️  dLocal not configured ({e}); LatAm uses the next rail / default");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(api_key: &str, body: &str, secret: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(api_key.as_bytes());
        mac.update(body.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    #[test]
    fn verifies_a_valid_signature() {
        let (api_key, secret) = ("MyMerchantApiKey", "MyMerchantSecretKey");
        let body = r#"{"payment_id":"DP-283"}"#;
        let header = format!("V2-HMAC-SHA256, Signature: {}", sign(api_key, body, secret));
        assert!(verify_dlocal_signature(&header, body, api_key, secret).is_ok());
    }

    #[test]
    fn rejects_a_tampered_body() {
        let (api_key, secret) = ("k", "s");
        let header = format!(
            "V2-HMAC-SHA256, Signature: {}",
            sign(api_key, "original", secret)
        );
        assert!(verify_dlocal_signature(&header, "tampered", api_key, secret).is_err());
    }

    #[test]
    fn rejects_malformed_header() {
        assert!(verify_dlocal_signature("garbage", "body", "k", "s").is_err());
    }

    #[test]
    fn paid_status_activates_tier() {
        match status_to_event("PAID", "u@example.com".into(), 2, "monthly".into()) {
            Some(BillingEvent::SubscriptionActivated(a)) => {
                assert_eq!(a.email.as_deref(), Some("u@example.com"));
                assert_eq!(a.tier_number, 2);
            }
            _ => panic!("expected SubscriptionActivated"),
        }
    }

    #[test]
    fn refund_status_revokes() {
        assert!(matches!(
            status_to_event("REFUNDED", "u@example.com".into(), 2, "monthly".into()),
            Some(BillingEvent::SubscriptionCanceled { .. })
        ));
    }

    #[test]
    fn pending_status_is_noop() {
        assert!(status_to_event("PENDING", "u@example.com".into(), 2, "monthly".into()).is_none());
    }

    #[test]
    fn handles_latam_card_only() {
        let svc = DlocalService {
            api_key: "k".into(),
            secret_key: "s".into(),
            bearer: "k:s".into(),
            api_base: DLOCAL_API_SANDBOX.into(),
            app_base_url: "https://example.com".into(),
            client: reqwest::Client::new(),
        };
        assert!(svc.handles(&GatewaySelector {
            region: PricingRegion::MexicoMxn,
            method: PaymentMethod::Card
        }));
        assert!(svc.handles(&GatewaySelector {
            region: PricingRegion::BrazilBrl,
            method: PaymentMethod::Card
        }));
        assert!(!svc.handles(&GatewaySelector {
            region: PricingRegion::EurozoneEur,
            method: PaymentMethod::Card
        }));
        assert!(!svc.handles(&GatewaySelector {
            region: PricingRegion::MexicoMxn,
            method: PaymentMethod::Crypto
        }));
    }

    #[test]
    fn resolve_amount_prefers_local_then_usd() {
        std::env::set_var("DLOCAL_PRICE_PRO_MONTHLY_BR", "97.70");
        let (amt, cur) = resolve_amount("pro", "monthly", "BR", "BRL", 7770);
        assert_eq!((amt, cur.as_str()), (97.70, "BRL"));
        std::env::remove_var("DLOCAL_PRICE_PRO_MONTHLY_BR");
        // Falls back to USD catalog price.
        let (amt, cur) = resolve_amount("pro", "monthly", "BR", "BRL", 7770);
        assert_eq!((amt, cur.as_str()), (77.70, "USD"));
    }
}
