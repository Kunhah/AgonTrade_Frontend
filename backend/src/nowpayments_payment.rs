//! NOWPayments — managed payment rail, fiat-card OR crypto, settled in crypto.
//!
//! Implements the unified [`PaymentGateway`] trait as the FIAT-CARD rail: we
//! create an invoice and redirect the customer to its `invoice_url`, where they
//! pay **by card in fiat** (NOWPayments' Guardarian-powered on-ramp — customer
//! does a light KYC, we receive crypto). NOWPayments auto-settles to our chosen
//! coin per the dashboard settlement config. Crypto-paying customers are NOT
//! routed here — they stay on our own on-chain rail
//! ([`crate::stripe_payment::CryptoGatewayService`]); NOWPayments handles only
//! `PaymentMethod::Card`. Being crypto-native and explicitly serving
//! trading/SaaS, it can't deplatform us for our category the way a card MoR can.
//!
//! Enabling fiat is a DASHBOARD step, not an API one: Settings → Coins Settings
//! → enable the fiat currencies to accept, and set auto-settlement to the crypto
//! you want to receive. The hosted invoice then offers "pay by card"
//! automatically; the `/v1/invoice` payload below is unchanged for fiat.
//!
//! Like the local-acquirer rails it does NOT auto-charge: each billing period is
//! a fresh invoice. Confirmed payments grant the tier with a *local expiry*
//! (source `"nowpayments"`, see [`crate::auth::is_expiring_source`]), so a
//! non-renewal auto-lapses through the shared expiry sweep. Reconciliation rides
//! in the invoice `order_id` (`"email|tier|period"`), echoed onto every IPN.
//!
//! Webhooks (IPNs) are verified by the `x-nowpayments-sig` header: an
//! HMAC-SHA512 of the request body serialized with **recursively key-sorted**
//! JSON, keyed by the IPN secret — matching NOWPayments' `JSON.stringify(
//! sortObject(payload))` signing. Verified events flow through the one shared
//! `apply_billing_event` engine — no bespoke grant path.
//!
//! It is the PRIMARY fiat-card rail but NOT a catch-all: its on-ramp only covers
//! a finite set of fiat currencies, so [`handles`](NowPaymentsService::handles)
//! claims a card checkout only when the region's currency is in
//! `NOWPAYMENTS_FIAT_CURRENCIES` (default `USD,EUR,GBP,CAD,AUD`). It is
//! registered ahead of the local rails + the Stripe default (see `main.rs`), so
//! it wins for every currency it supports; regions it does NOT cover fall
//! through to a local rail (LatAm) or the Stripe default. Absent
//! `NOWPAYMENTS_API_KEY`/`NOWPAYMENTS_IPN_SECRET` it stays dormant entirely.

use std::collections::HashSet;
use std::sync::Arc;

use futures::future::BoxFuture;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha512;

use crate::billing_provider::{
    month_from_unix, BillingError, CheckoutContext, CheckoutOutcome, GatewaySelector,
    ParsedWebhookEvent, PaymentGateway, PaymentMethod, WebhookRequest,
};
use crate::local_gateway::{
    constant_time_eq, local_activation, local_revoke, parse_external_reference,
};
use crate::stripe_payment::{region_currency_code, regional_price_cents, PricingRegion};

/// Default fiat currencies NOWPayments' on-ramp covers, if
/// `NOWPAYMENTS_FIAT_CURRENCIES` is unset. Major non-LatAm currencies — LatAm
/// regions keep their local rails by default (their currencies aren't here).
const DEFAULT_FIAT_CURRENCIES: &str = "USD,EUR,GBP,CAD,AUD";

type HmacSha512 = Hmac<Sha512>;

const NOWPAYMENTS_API_PRODUCTION: &str = "https://api.nowpayments.io/v1";
const NOWPAYMENTS_API_SANDBOX: &str = "https://api-sandbox.nowpayments.io/v1";

#[derive(Clone)]
pub struct NowPaymentsService {
    api_key: String,
    ipn_secret: String,
    api_base: String,
    app_base_url: String,
    /// Upper-cased ISO codes of the fiat currencies the on-ramp covers; a card
    /// checkout is claimed only when its region's currency is in this set.
    supported_fiat: HashSet<String>,
    client: reqwest::Client,
}

impl NowPaymentsService {
    /// Build from `NOWPAYMENTS_API_KEY` + `NOWPAYMENTS_IPN_SECRET`.
    /// `NOWPAYMENTS_ENV` (`production` | `sandbox` default) selects the API host.
    /// `NOWPAYMENTS_FIAT_CURRENCIES` (comma-separated ISO codes, default
    /// [`DEFAULT_FIAT_CURRENCIES`]) sets which regions it claims. Returns `Err`
    /// when secrets are absent so the rail stays dormant and card checkouts fall
    /// through to a local rail / the Stripe default.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let api_key = std::env::var("NOWPAYMENTS_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));
        let ipn_secret = std::env::var("NOWPAYMENTS_IPN_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));

        let (Some(api_key), Some(ipn_secret)) = (api_key, ipn_secret) else {
            return Err("NOWPAYMENTS_API_KEY and NOWPAYMENTS_IPN_SECRET required".into());
        };

        let api_base = match std::env::var("NOWPAYMENTS_ENV")
            .unwrap_or_else(|_| "sandbox".to_string())
            .trim()
            .to_lowercase()
            .as_str()
        {
            "production" | "live" => NOWPAYMENTS_API_PRODUCTION.to_string(),
            _ => NOWPAYMENTS_API_SANDBOX.to_string(),
        };

        let app_base_url = std::env::var("APP_BASE_URL")
            .or_else(|_| std::env::var("REPLIT_DEV_DOMAIN"))
            .map(|domain| {
                if domain.starts_with("http") {
                    domain
                } else {
                    format!("https://{domain}")
                }
            })
            .unwrap_or_else(|_| "http://localhost:5000".to_string());

        let supported_fiat = std::env::var("NOWPAYMENTS_FIAT_CURRENCIES")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_FIAT_CURRENCIES.to_string())
            .split(',')
            .map(|c| c.trim().to_ascii_uppercase())
            .filter(|c| !c.is_empty())
            .collect();

        Ok(Self {
            api_key,
            ipn_secret,
            api_base,
            app_base_url,
            supported_fiat,
            client: reqwest::Client::new(),
        })
    }

    /// Create a NOWPayments invoice and return `(invoice_id, invoice_url)`. Price
    /// is the customer's LOCAL price: the regional amount denominated in the
    /// region's currency (`region_currency_code`), matching how Stripe and the
    /// local rails charge. `handles` already restricts us to currencies in the
    /// supported set, so the chosen `price_currency` is always one NOWPayments
    /// accepts. The `order_id` carries `"email|tier|period"` for IPN reconciliation.
    async fn create_nowpayments_invoice(
        &self,
        email: &str,
        tier_key: &str,
        billing_period: &str,
        region: PricingRegion,
    ) -> Result<(String, String), BillingError> {
        let (local_cents, tier_name, tier_number) =
            regional_price_cents(region, tier_key, billing_period);
        if tier_number <= 0 || local_cents <= 0 {
            return Err(BillingError::bad_request(format!(
                "No NOWPayments price for tier {tier_key}/{billing_period}"
            )));
        }
        let price_amount = local_cents as f64 / 100.0;
        let price_currency = region_currency_code(region).to_ascii_lowercase();
        let order_id = format!("{email}|{tier_number}|{billing_period}");

        let payload = serde_json::json!({
            "price_amount": price_amount,
            "price_currency": price_currency,
            "order_id": order_id,
            "order_description": format!("EpochalQuant — {tier_name} ({billing_period})"),
            "ipn_callback_url": format!("{}/api/payment/webhook/nowpayments", self.app_base_url),
            "success_url": format!("{}/payment/success", self.app_base_url),
            "cancel_url": format!("{}/payment/cancel", self.app_base_url),
        });

        let resp = self
            .client
            .post(format!("{}/invoice", self.api_base))
            .header("x-api-key", &self.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                BillingError::upstream(format!("NOWPayments invoice request failed: {e}"))
            })?;
        let status = resp.status();
        let body: Value = resp.json().await.map_err(|e| {
            BillingError::upstream(format!("NOWPayments invoice parse failed: {e}"))
        })?;
        if !status.is_success() {
            return Err(BillingError::upstream(format!(
                "NOWPayments invoice rejected ({status}): {body}"
            )));
        }

        // The invoice id NOWPayments returns is numeric; normalize to a string.
        let invoice_id = body
            .get("id")
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .filter(|s| !s.is_empty() && s != "null")
            .ok_or_else(|| {
                BillingError::upstream(format!("NOWPayments invoice response missing id: {body}"))
            })?;
        let invoice_url = body
            .get("invoice_url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                BillingError::upstream(format!(
                    "NOWPayments invoice response missing invoice_url: {body}"
                ))
            })?;

        Ok((invoice_id, invoice_url))
    }

    /// Verify the `x-nowpayments-sig` HMAC-SHA512 over the sorted-JSON body, then
    /// translate the IPN into a normalized event. `finished` grants; `refunded`
    /// revokes; every other status is a no-op ack (NOWPayments retries until it
    /// reaches a terminal state).
    fn parse_nowpayments_webhook(
        &self,
        req: &WebhookRequest,
    ) -> Result<Vec<ParsedWebhookEvent>, BillingError> {
        let signature = req
            .headers
            .get("x-nowpayments-sig")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();

        let payload: Value = serde_json::from_str(&req.body)
            .map_err(|e| BillingError::bad_request(format!("Invalid NOWPayments JSON: {e}")))?;

        // NOWPayments signs JSON.stringify(sortObject(payload)) with HMAC-SHA512.
        let signed = serde_json::to_string(&sort_value(&payload))
            .map_err(|e| BillingError::internal(format!("re-serialize IPN failed: {e}")))?;
        let mut mac = HmacSha512::new_from_slice(self.ipn_secret.as_bytes())
            .map_err(|e| BillingError::internal(format!("HMAC key error: {e}")))?;
        mac.update(signed.as_bytes());
        let computed = hex::encode(mac.finalize().into_bytes());
        if !constant_time_eq(&computed, signature) {
            return Err(BillingError::Unauthorized);
        }

        let payment_status = payload
            .get("payment_status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        // payment_id is numeric in the IPN; stringify for the idempotency key.
        let payment_id = payload
            .get("payment_id")
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .filter(|s| !s.is_empty() && s != "null")
            .unwrap_or_default();
        if payment_id.is_empty() {
            return Ok(vec![]);
        }

        let order_id = payload
            .get("order_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some((email, tier, billing_period)) = parse_external_reference(order_id) else {
            tracing::warn!(
                "NOWPayments {payment_status}: unresolvable order_id {order_id:?}; manual review"
            );
            return Ok(vec![]);
        };

        let kind = match payment_status {
            // Terminal success — fully paid and settled.
            "finished" => local_activation(email, tier, billing_period),
            "refunded" => local_revoke(email),
            // In-flight or non-granting states: ack without action.
            other => {
                tracing::info!("NOWPayments status '{other}' for payment {payment_id}; no-op");
                return Ok(vec![]);
            }
        };

        Ok(vec![ParsedWebhookEvent {
            id: format!("nowpayments:{payment_status}:{payment_id}"),
            month: month_from_unix(chrono::Utc::now().timestamp()),
            kind,
        }])
    }
}

impl PaymentGateway for NowPaymentsService {
    fn name(&self) -> &'static str {
        "nowpayments"
    }

    /// Fiat-card checkouts whose region currency the on-ramp covers. Crypto stays
    /// on our own on-chain gateway; unsupported currencies fall through to a local
    /// rail or the Stripe default.
    fn handles(&self, sel: &GatewaySelector) -> bool {
        sel.method == PaymentMethod::Card
            && self
                .supported_fiat
                .contains(region_currency_code(sel.region))
    }

    fn create_checkout<'a>(
        &'a self,
        ctx: &'a CheckoutContext<'a>,
    ) -> BoxFuture<'a, Result<CheckoutOutcome, BillingError>> {
        Box::pin(async move {
            let (id, url) = self
                .create_nowpayments_invoice(
                    &ctx.identity.email,
                    &ctx.request.tier,
                    &ctx.request.billing_period,
                    ctx.region,
                )
                .await?;
            Ok(CheckoutOutcome::Hosted { id, url })
        })
    }

    fn parse_webhook<'a>(
        &'a self,
        req: &'a WebhookRequest,
    ) -> BoxFuture<'a, Result<Vec<ParsedWebhookEvent>, BillingError>> {
        let result = self.parse_nowpayments_webhook(req);
        Box::pin(async move { result })
    }
}

/// Recursively rebuild a JSON value with object keys in sorted order, matching
/// NOWPayments' `JSON.stringify(sortObject(...))` signing input. Arrays keep
/// their order (their object elements are still sorted); scalars pass through.
fn sort_value(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = serde_json::Map::new();
            for k in keys {
                out.insert(k.clone(), sort_value(&map[k]));
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(sort_value).collect()),
        other => other.clone(),
    }
}

/// Build the gateway when configured, for registration as a non-default rail.
pub fn try_build() -> Option<Arc<NowPaymentsService>> {
    match NowPaymentsService::new() {
        Ok(service) => {
            println!("✅ Fiat-card gateway: NOWPayments (fiat → crypto settlement) enabled");
            Some(Arc::new(service))
        }
        Err(e) => {
            println!("ℹ️  NOWPayments not configured ({e}); fiat uses local rails / Stripe");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;
    use std::collections::HashMap;

    fn service() -> NowPaymentsService {
        NowPaymentsService {
            api_key: "key".into(),
            ipn_secret: "ipnsecret".into(),
            api_base: NOWPAYMENTS_API_SANDBOX.into(),
            app_base_url: "https://app.example.com".into(),
            supported_fiat: ["USD", "EUR"].iter().map(|s| s.to_string()).collect(),
            client: reqwest::Client::new(),
        }
    }

    /// Sign a body exactly as NOWPayments does: HMAC-SHA512 over the
    /// sorted-JSON serialization, keyed by the IPN secret.
    fn sign(secret: &str, body: &str) -> String {
        let value: Value = serde_json::from_str(body).unwrap();
        let signed = serde_json::to_string(&sort_value(&value)).unwrap();
        let mut mac = HmacSha512::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(signed.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    fn webhook(body: &str, sig: &str) -> WebhookRequest {
        let mut headers = HeaderMap::new();
        headers.insert("x-nowpayments-sig", sig.parse().unwrap());
        WebhookRequest {
            headers,
            query: HashMap::new(),
            body: body.to_string(),
        }
    }

    #[test]
    fn handles_supported_fiat_card_only() {
        use crate::stripe_payment::PricingRegion;
        let svc = service(); // supports USD, EUR
                             // Supported currency, card method → claimed.
        assert!(svc.handles(&GatewaySelector {
            region: PricingRegion::GlobalUsd,
            method: PaymentMethod::Card
        }));
        assert!(svc.handles(&GatewaySelector {
            region: PricingRegion::EurozoneEur,
            method: PaymentMethod::Card
        }));
        // Crypto stays on our own on-chain rail.
        assert!(!svc.handles(&GatewaySelector {
            region: PricingRegion::GlobalUsd,
            method: PaymentMethod::Crypto
        }));
        // Unsupported currency (BRL) → falls through to a local rail / Stripe.
        assert!(!svc.handles(&GatewaySelector {
            region: PricingRegion::BrazilBrl,
            method: PaymentMethod::Card
        }));
        // Argentina maps to ARS (not USD) → not claimed despite USD pricing.
        assert!(!svc.handles(&GatewaySelector {
            region: PricingRegion::ArgentinaUsd,
            method: PaymentMethod::Card
        }));
    }

    #[test]
    fn sort_value_orders_keys_recursively() {
        let v: Value = serde_json::from_str(r#"{"b":1,"a":{"d":4,"c":3}}"#).unwrap();
        assert_eq!(
            serde_json::to_string(&sort_value(&v)).unwrap(),
            r#"{"a":{"c":3,"d":4},"b":1}"#
        );
    }

    #[test]
    fn finished_payment_grants_tier() {
        let svc = service();
        let body = r#"{"payment_id":12345,"payment_status":"finished","order_id":"u@example.com|2|monthly","price_amount":34.7}"#;
        let sig = sign(&svc.ipn_secret, body);
        let events = svc.parse_nowpayments_webhook(&webhook(body, &sig)).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id, "nowpayments:finished:12345");
    }

    #[test]
    fn pending_status_is_noop() {
        let svc = service();
        let body = r#"{"payment_id":12345,"payment_status":"confirming","order_id":"u@example.com|2|monthly"}"#;
        let sig = sign(&svc.ipn_secret, body);
        let events = svc.parse_nowpayments_webhook(&webhook(body, &sig)).unwrap();
        assert!(events.is_empty());
    }

    #[test]
    fn bad_signature_is_rejected() {
        let svc = service();
        let body = r#"{"payment_id":12345,"payment_status":"finished","order_id":"u@example.com|2|monthly"}"#;
        let err = svc.parse_nowpayments_webhook(&webhook(body, "deadbeef"));
        assert!(matches!(err, Err(BillingError::Unauthorized)));
    }

    #[test]
    fn refunded_payment_revokes() {
        let svc = service();
        let body =
            r#"{"payment_id":777,"payment_status":"refunded","order_id":"u@example.com|3|annual"}"#;
        let sig = sign(&svc.ipn_secret, body);
        let events = svc.parse_nowpayments_webhook(&webhook(body, &sig)).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id, "nowpayments:refunded:777");
    }
}
