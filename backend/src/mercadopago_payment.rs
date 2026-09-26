//! MercadoPago (pan-LatAm gateway) — Spanish-speaking LatAm rail (Mexico,
//! Argentina, Colombia, Chile, Peru …).
//!
//! Implements the unified [`PaymentGateway`] trait. Uses **Checkout Pro**
//! (one-off hosted preferences, works across every MercadoPago country and
//! method) rather than card-only `preapproval`. Like other local rails, each
//! confirmed payment grants the tier with a *local expiry* (source
//! `"mercadopago"`), auto-lapsing through the shared expiry sweep.
//!
//! MercadoPago notifications carry only a resource id, so `parse_webhook` is
//! async: it verifies the `x-signature` HMAC, then fetches
//! `/v1/payments/{id}` for the authoritative status + `external_reference`
//! before emitting normalized [`BillingEvent`]s into the shared engine.
//!
//! The account/currency is fixed by the access token's country, so prices +
//! currency are env-driven (`MERCADOPAGO_PRICE_*`, `MERCADOPAGO_CURRENCY`).
//! Tax note: revenue lands on the local account — MercadoPago is NOT a
//! merchant-of-record, so local invoicing (e.g. CFDI in Mexico) is a follow-up.

use std::sync::Arc;

use futures::future::BoxFuture;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

use crate::billing_provider::{
    month_from_unix, BillingError, CheckoutContext, CheckoutOutcome, GatewaySelector,
    ParsedWebhookEvent, PaymentGateway, PaymentMethod, WebhookRequest,
};
use crate::local_gateway::{local_activation, local_revoke, parse_external_reference};
use crate::stripe_payment::{get_tier_price, PricingRegion};

type HmacSha256 = Hmac<Sha256>;

const MERCADOPAGO_API: &str = "https://api.mercadopago.com";

#[derive(Clone)]
pub struct MercadoPagoService {
    access_token: String,
    webhook_secret: String,
    currency_id: String,
    app_base_url: String,
    client: reqwest::Client,
}

impl MercadoPagoService {
    /// Build from `MERCADOPAGO_ACCESS_TOKEN` + `MERCADOPAGO_WEBHOOK_SECRET`.
    /// `MERCADOPAGO_CURRENCY` (default `BRL`) must match the access token's
    /// account country. Returns `Err` when secrets are absent so Spanish-LatAm
    /// regions simply fall back to the global rail.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let access_token = std::env::var("MERCADOPAGO_ACCESS_TOKEN")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));
        let webhook_secret = std::env::var("MERCADOPAGO_WEBHOOK_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));

        let (Some(access_token), Some(webhook_secret)) = (access_token, webhook_secret) else {
            return Err("MERCADOPAGO_ACCESS_TOKEN and MERCADOPAGO_WEBHOOK_SECRET required".into());
        };

        let currency_id = std::env::var("MERCADOPAGO_CURRENCY")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "BRL".to_string())
            .trim()
            .to_ascii_uppercase();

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
            access_token,
            webhook_secret,
            currency_id,
            app_base_url,
            client: reqwest::Client::new(),
        })
    }

    fn is_sandbox(&self) -> bool {
        self.access_token.starts_with("TEST-")
    }

    /// Create a Checkout Pro preference and return `(preference_id, init_point)`.
    async fn create_mercadopago_checkout(
        &self,
        email: &str,
        tier_key: &str,
        billing_period: &str,
    ) -> Result<(String, String), BillingError> {
        let unit_price = resolve_mercadopago_price(tier_key, billing_period).ok_or_else(|| {
            BillingError::bad_request(format!(
                "No MercadoPago price configured for {tier_key}/{billing_period}"
            ))
        })?;
        let (_usd_cents, tier_name, tier_number) = get_tier_price(tier_key, billing_period);
        if tier_number <= 0 {
            return Err(BillingError::bad_request(format!(
                "Invalid tier {tier_key}"
            )));
        }

        let external_reference = format!("{email}|{tier_number}|{billing_period}");
        let payload = serde_json::json!({
            "items": [{
                "title": format!("EpochalQuant — {tier_name} ({billing_period})"),
                "quantity": 1,
                "unit_price": unit_price,
                "currency_id": self.currency_id,
            }],
            "payer": { "email": email },
            "external_reference": external_reference,
            "back_urls": {
                "success": format!("{}/payment/success", self.app_base_url),
                "failure": format!("{}/payment/cancel", self.app_base_url),
                "pending": format!("{}/payment/cancel", self.app_base_url),
            },
            "auto_return": "approved",
            "notification_url": format!("{}/api/payment/webhook/mercadopago", self.app_base_url),
        });

        let resp = self
            .client
            .post(format!("{}/checkout/preferences", MERCADOPAGO_API))
            .bearer_auth(&self.access_token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                BillingError::upstream(format!("MercadoPago preference request failed: {e}"))
            })?;
        let status = resp.status();
        let body: Value = resp.json().await.map_err(|e| {
            BillingError::upstream(format!("MercadoPago preference parse failed: {e}"))
        })?;
        if !status.is_success() {
            return Err(BillingError::upstream(format!(
                "MercadoPago rejected the preference ({status}): {body}"
            )));
        }

        let id = body
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let url_field = if self.is_sandbox() {
            "sandbox_init_point"
        } else {
            "init_point"
        };
        let url = body
            .get(url_field)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                BillingError::upstream(format!("MercadoPago returned no {url_field}: {body}"))
            })?;
        Ok((id, url))
    }

    /// Fetch a payment's `(status, external_reference)` by id.
    async fn fetch_payment(&self, payment_id: &str) -> Result<(String, String), BillingError> {
        let resp = self
            .client
            .get(format!("{}/v1/payments/{}", MERCADOPAGO_API, payment_id))
            .bearer_auth(&self.access_token)
            .send()
            .await
            .map_err(|e| {
                BillingError::upstream(format!("MercadoPago payment fetch failed: {e}"))
            })?;
        let body: Value = resp.json().await.map_err(|e| {
            BillingError::upstream(format!("MercadoPago payment parse failed: {e}"))
        })?;
        let status = body
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let external_reference = body
            .get("external_reference")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        Ok((status, external_reference))
    }

    /// Verify the signature, fetch the payment, and emit normalized events.
    async fn parse_mercadopago_webhook(
        &self,
        req: &WebhookRequest,
    ) -> Result<Vec<ParsedWebhookEvent>, BillingError> {
        let payload: Value = serde_json::from_str(&req.body).unwrap_or(Value::Null);

        // Only act on payment notifications.
        let topic = req
            .query
            .get("type")
            .or_else(|| req.query.get("topic"))
            .map(String::as_str)
            .or_else(|| payload.get("type").and_then(Value::as_str))
            .unwrap_or_default();
        if !topic.is_empty() && topic != "payment" {
            return Ok(vec![]);
        }

        let payment_id = req
            .query
            .get("data.id")
            .or_else(|| req.query.get("id"))
            .cloned()
            .or_else(|| {
                payload
                    .pointer("/data/id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_default();
        if payment_id.is_empty() {
            return Ok(vec![]);
        }

        let request_id = req
            .headers
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        let signature = req
            .headers
            .get("x-signature")
            .and_then(|v| v.to_str().ok())
            .ok_or(BillingError::Unauthorized)?;
        if !verify_mercadopago_signature(signature, &payment_id, request_id, &self.webhook_secret) {
            return Err(BillingError::Unauthorized);
        }

        let (status, external_reference) = self.fetch_payment(&payment_id).await?;
        let Some((email, tier, billing_period)) = parse_external_reference(&external_reference)
        else {
            tracing::warn!(
                "MercadoPago {status}: unresolvable external_reference {external_reference:?}; manual review"
            );
            return Ok(vec![]);
        };

        let kind = match status.as_str() {
            "approved" => local_activation(email, tier, billing_period),
            "refunded" | "charged_back" | "cancelled" => local_revoke(email),
            other => {
                tracing::info!("MercadoPago payment status with no tier action: {other}");
                return Ok(vec![]);
            }
        };

        Ok(vec![ParsedWebhookEvent {
            id: format!("mercadopago:{status}:{payment_id}"),
            month: month_from_unix(chrono::Utc::now().timestamp()),
            kind,
        }])
    }
}

impl PaymentGateway for MercadoPagoService {
    fn name(&self) -> &'static str {
        "mercadopago"
    }

    /// Spanish-speaking LatAm card checkouts.
    fn handles(&self, sel: &GatewaySelector) -> bool {
        sel.method == PaymentMethod::Card
            && matches!(
                sel.region,
                PricingRegion::MexicoMxn
                    | PricingRegion::ColombiaCop
                    | PricingRegion::ChileClp
                    | PricingRegion::PeruPen
                    | PricingRegion::ArgentinaUsd
            )
    }

    fn create_checkout<'a>(
        &'a self,
        ctx: &'a CheckoutContext<'a>,
    ) -> BoxFuture<'a, Result<CheckoutOutcome, BillingError>> {
        Box::pin(async move {
            let (id, url) = self
                .create_mercadopago_checkout(
                    &ctx.identity.email,
                    &ctx.request.tier,
                    &ctx.request.billing_period,
                )
                .await?;
            Ok(CheckoutOutcome::Hosted { id, url })
        })
    }

    fn parse_webhook<'a>(
        &'a self,
        req: &'a WebhookRequest,
    ) -> BoxFuture<'a, Result<Vec<ParsedWebhookEvent>, BillingError>> {
        Box::pin(async move { self.parse_mercadopago_webhook(req).await })
    }
}

/// Resolve the price for a tier/period from
/// `MERCADOPAGO_PRICE_<TIER>_<MONTHLY|YEARLY>` (in the account currency).
fn resolve_mercadopago_price(tier: &str, billing_period: &str) -> Option<f64> {
    let period = match billing_period {
        "annual" | "annual_installments" => "YEARLY",
        _ => "MONTHLY",
    };
    let key = format!(
        "MERCADOPAGO_PRICE_{}_{}",
        tier.trim().to_ascii_uppercase(),
        period
    );
    let parsed = std::env::var(&key).ok()?.trim().parse::<f64>().ok()?;
    if parsed > 0.0 {
        Some(parsed)
    } else {
        None
    }
}

/// Verify a MercadoPago `x-signature` header of the form `ts=<unix>,v1=<hex>`.
/// The signed manifest is `id:<data.id>;request-id:<x-request-id>;ts:<ts>;`,
/// HMAC-SHA256 with the webhook secret. The `data.id` is lowercased per MP docs.
fn verify_mercadopago_signature(
    signature_header: &str,
    data_id: &str,
    request_id: &str,
    secret: &str,
) -> bool {
    let mut ts: Option<&str> = None;
    let mut v1: Option<&str> = None;
    for part in signature_header.split(',') {
        let mut kv = part.splitn(2, '=');
        match (kv.next().map(str::trim), kv.next().map(str::trim)) {
            (Some("ts"), Some(v)) => ts = Some(v),
            (Some("v1"), Some(v)) => v1 = Some(v),
            _ => {}
        }
    }
    let (Some(ts), Some(v1)) = (ts, v1) else {
        return false;
    };
    let Ok(expected) = hex::decode(v1) else {
        return false;
    };

    let manifest = format!(
        "id:{};request-id:{};ts:{};",
        data_id.to_ascii_lowercase(),
        request_id,
        ts
    );
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(manifest.as_bytes());
    mac.verify_slice(&expected).is_ok()
}

/// Constructor helper for the registry.
pub fn try_build() -> Option<Arc<MercadoPagoService>> {
    match MercadoPagoService::new() {
        Ok(service) => {
            println!("✅ Local gateway: MercadoPago (LatAm) enabled");
            Some(Arc::new(service))
        }
        Err(e) => {
            println!("ℹ️  MercadoPago not configured ({e}); LatAm uses the global provider");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(manifest: &str, secret: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(manifest.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    #[test]
    fn verifies_a_valid_signature() {
        let secret = "mp_webhook_secret";
        let manifest = "id:123456;request-id:req-9;ts:1718000000;";
        let v1 = sign(manifest, secret);
        let header = format!("ts=1718000000,v1={v1}");
        assert!(verify_mercadopago_signature(
            &header, "123456", "req-9", secret
        ));
    }

    #[test]
    fn rejects_a_tampered_payment_id() {
        let secret = "mp_webhook_secret";
        let manifest = "id:123456;request-id:req-9;ts:1718000000;";
        let v1 = sign(manifest, secret);
        let header = format!("ts=1718000000,v1={v1}");
        assert!(!verify_mercadopago_signature(
            &header, "999999", "req-9", secret
        ));
    }

    #[test]
    fn lowercases_alphanumeric_data_id() {
        let secret = "mp_webhook_secret";
        let manifest = "id:abc-def;request-id:req-1;ts:1718000000;";
        let v1 = sign(manifest, secret);
        let header = format!("ts=1718000000,v1={v1}");
        assert!(verify_mercadopago_signature(
            &header, "ABC-DEF", "req-1", secret
        ));
    }

    #[test]
    fn rejects_malformed_header() {
        assert!(!verify_mercadopago_signature("garbage", "1", "r", "secret"));
    }

    #[test]
    fn resolves_price_from_env() {
        std::env::set_var("MERCADOPAGO_PRICE_ADVANCED_MONTHLY", "499.00");
        assert_eq!(
            resolve_mercadopago_price("advanced", "monthly"),
            Some(499.00)
        );
        assert_eq!(resolve_mercadopago_price("advanced", "annual"), None);
        std::env::remove_var("MERCADOPAGO_PRICE_ADVANCED_MONTHLY");
    }
}
