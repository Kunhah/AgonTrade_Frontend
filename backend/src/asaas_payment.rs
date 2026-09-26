//! Asaas (Brazilian payment gateway) — PIX / boleto / local cards.
//!
//! Implements the unified [`PaymentGateway`] trait. Like all local rails (and
//! unlike Stripe/Paddle) Asaas is a local acquirer on our own CNPJ, and PIX/
//! boleto are NOT auto-charged — each cycle the customer pays a fresh invoice.
//! Confirmed payments grant the tier with a *local expiry* (source `"asaas"`),
//! so non-payment auto-lapses through the shared expiry sweep
//! (`AuthService::expire_stale_crypto_tiers`).
//!
//! Checkout creates an Asaas subscription and returns its first invoice URL.
//! Webhooks are verified by the static `asaas-access-token` header (Asaas does
//! not HMAC) and translated into normalized [`BillingEvent`]s that flow through
//! the one shared `apply_billing_event` engine — no bespoke grant path.
//!
//! Reconciliation rides in the subscription `externalReference`
//! (`"email|tier|period"`), echoed by Asaas onto each payment.
//!
//! Tax note: revenue lands on our CNPJ — Asaas is NOT a merchant-of-record, so
//! nota fiscal issuance (Asaas NF-e API) is a required follow-up.

use std::sync::Arc;

use futures::future::BoxFuture;
use serde_json::Value;

use crate::billing_provider::{
    month_from_unix, BillingError, CheckoutContext, CheckoutOutcome, GatewaySelector,
    ParsedWebhookEvent, PaymentGateway, PaymentMethod, WebhookRequest,
};
use crate::local_gateway::{
    constant_time_eq, local_activation, local_revoke, parse_external_reference,
};
use crate::stripe_payment::{get_tier_price, PricingRegion};

const ASAAS_API_PRODUCTION: &str = "https://api.asaas.com/v3";
const ASAAS_API_SANDBOX: &str = "https://api-sandbox.asaas.com/v3";

#[derive(Clone)]
pub struct AsaasService {
    api_key: String,
    webhook_token: String,
    api_base: String,
    client: reqwest::Client,
}

impl AsaasService {
    /// Build from `ASAAS_API_KEY` + `ASAAS_WEBHOOK_TOKEN`. `ASAAS_ENV`
    /// (`sandbox` default | `production`) selects the API host. Returns `Err`
    /// when secrets are absent so Brazil simply falls back to the global rail.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let api_key = std::env::var("ASAAS_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));
        let webhook_token = std::env::var("ASAAS_WEBHOOK_TOKEN")
            .ok()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("placeholder"));

        let (Some(api_key), Some(webhook_token)) = (api_key, webhook_token) else {
            return Err("ASAAS_API_KEY and ASAAS_WEBHOOK_TOKEN required".into());
        };

        let api_base = match std::env::var("ASAAS_ENV")
            .unwrap_or_else(|_| "sandbox".to_string())
            .trim()
            .to_lowercase()
            .as_str()
        {
            "production" | "live" => ASAAS_API_PRODUCTION.to_string(),
            _ => ASAAS_API_SANDBOX.to_string(),
        };

        Ok(Self {
            api_key,
            webhook_token,
            api_base,
            client: reqwest::Client::new(),
        })
    }

    /// Create an Asaas subscription and return `(subscription_id, invoice_url)`.
    async fn create_asaas_checkout(
        &self,
        email: &str,
        tier_key: &str,
        billing_period: &str,
    ) -> Result<(String, String), BillingError> {
        let value = resolve_asaas_price_brl(tier_key, billing_period).ok_or_else(|| {
            BillingError::bad_request(format!(
                "No Asaas BRL price configured for {tier_key}/{billing_period}"
            ))
        })?;
        let (_usd_cents, tier_name, tier_number) = get_tier_price(tier_key, billing_period);
        if tier_number <= 0 {
            return Err(BillingError::bad_request(format!(
                "Invalid tier {tier_key}"
            )));
        }

        let cycle = match billing_period {
            "annual" | "annual_installments" => "YEARLY",
            _ => "MONTHLY",
        };
        let next_due_date = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let external_reference = format!("{email}|{tier_number}|{billing_period}");

        let customer_id = self.find_or_create_customer(email).await?;

        let payload = serde_json::json!({
            "customer": customer_id,
            // UNDEFINED lets the payer choose PIX / boleto / card on the invoice.
            "billingType": "UNDEFINED",
            "value": value,
            "cycle": cycle,
            "nextDueDate": next_due_date,
            "description": format!("EpochalQuant — {tier_name} ({billing_period})"),
            "externalReference": external_reference,
        });

        let body = self.post_json("/subscriptions", &payload).await?;
        let subscription_id = body
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                BillingError::upstream(format!("Asaas subscription response missing id: {body}"))
            })?
            .to_string();

        let invoice_url = self.first_payment_invoice_url(&subscription_id).await?;
        Ok((subscription_id, invoice_url))
    }

    /// Reuse an existing Asaas customer by email, else create one. Asaas requires
    /// a name; we use the email when no display name is available.
    async fn find_or_create_customer(&self, email: &str) -> Result<String, BillingError> {
        let lookup = self
            .client
            .get(format!("{}/customers", self.api_base))
            .header("access_token", &self.api_key)
            .query(&[("email", email)])
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("Asaas customer lookup failed: {e}")))?;
        let lookup: Value = lookup
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("Asaas customer parse failed: {e}")))?;
        if let Some(id) = lookup.pointer("/data/0/id").and_then(Value::as_str) {
            return Ok(id.to_string());
        }

        let payload = serde_json::json!({ "name": email, "email": email });
        let body = self.post_json("/customers", &payload).await?;
        body.get("id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                BillingError::upstream(format!("Asaas customer create returned no id: {body}"))
            })
    }

    /// First generated payment's hosted invoice URL for a subscription.
    async fn first_payment_invoice_url(
        &self,
        subscription_id: &str,
    ) -> Result<String, BillingError> {
        let resp = self
            .client
            .get(format!(
                "{}/subscriptions/{}/payments",
                self.api_base, subscription_id
            ))
            .header("access_token", &self.api_key)
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("Asaas payments fetch failed: {e}")))?;
        let body: Value = resp
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("Asaas payments parse failed: {e}")))?;
        body.pointer("/data/0/invoiceUrl")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                BillingError::upstream("Asaas returned no invoice URL for the subscription")
            })
    }

    async fn post_json(&self, path: &str, payload: &Value) -> Result<Value, BillingError> {
        let resp = self
            .client
            .post(format!("{}{}", self.api_base, path))
            .header("access_token", &self.api_key)
            .json(payload)
            .send()
            .await
            .map_err(|e| BillingError::upstream(format!("Asaas {path} request failed: {e}")))?;
        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| BillingError::upstream(format!("Asaas {path} parse failed: {e}")))?;
        if !status.is_success() {
            return Err(BillingError::upstream(format!(
                "Asaas {path} rejected ({status}): {body}"
            )));
        }
        Ok(body)
    }

    /// Verify the `asaas-access-token` header and translate the payload into
    /// normalized events. Confirmed payments grant; refunds/chargebacks revoke.
    fn parse_asaas_webhook(
        &self,
        req: &WebhookRequest,
    ) -> Result<Vec<ParsedWebhookEvent>, BillingError> {
        let token = req
            .headers
            .get("asaas-access-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        if !constant_time_eq(token, &self.webhook_token) {
            return Err(BillingError::Unauthorized);
        }

        let payload: Value = serde_json::from_str(&req.body)
            .map_err(|e| BillingError::bad_request(format!("Invalid Asaas JSON: {e}")))?;
        let event = payload
            .get("event")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let payment = payload.get("payment").cloned().unwrap_or(Value::Null);
        let payment_id = payment
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if payment_id.is_empty() {
            return Ok(vec![]); // non-payment lifecycle event — ack, no-op.
        }

        let external_reference = payment
            .get("externalReference")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some((email, tier, billing_period)) = parse_external_reference(external_reference)
        else {
            tracing::warn!(
                "Asaas {event}: unresolvable externalReference {external_reference:?}; manual review"
            );
            return Ok(vec![]);
        };

        let kind = match event {
            "PAYMENT_RECEIVED" | "PAYMENT_CONFIRMED" => {
                local_activation(email, tier, billing_period)
            }
            "PAYMENT_REFUNDED" | "PAYMENT_CHARGEBACK_REQUESTED" | "PAYMENT_CHARGEBACK_DISPUTE" => {
                local_revoke(email)
            }
            other => {
                tracing::info!("Unhandled Asaas event: {other}");
                return Ok(vec![]);
            }
        };

        Ok(vec![ParsedWebhookEvent {
            id: format!("asaas:{event}:{payment_id}"),
            month: month_from_unix(chrono::Utc::now().timestamp()),
            kind,
        }])
    }
}

impl PaymentGateway for AsaasService {
    fn name(&self) -> &'static str {
        "asaas"
    }

    /// Brazil card checkouts (PIX/boleto/local cards all ride the card method).
    fn handles(&self, sel: &GatewaySelector) -> bool {
        sel.method == PaymentMethod::Card && matches!(sel.region, PricingRegion::BrazilBrl)
    }

    fn create_checkout<'a>(
        &'a self,
        ctx: &'a CheckoutContext<'a>,
    ) -> BoxFuture<'a, Result<CheckoutOutcome, BillingError>> {
        Box::pin(async move {
            let (id, url) = self
                .create_asaas_checkout(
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
        let result = self.parse_asaas_webhook(req);
        Box::pin(async move { result })
    }
}

/// Resolve the BRL price for a tier/period from
/// `ASAAS_PRICE_<TIER>_<MONTHLY|YEARLY>` (e.g. `ASAAS_PRICE_PRO_MONTHLY=79.90`).
fn resolve_asaas_price_brl(tier: &str, billing_period: &str) -> Option<f64> {
    let period = match billing_period {
        "annual" | "annual_installments" => "YEARLY",
        _ => "MONTHLY",
    };
    let key = format!(
        "ASAAS_PRICE_{}_{}",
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

/// Keep the `Arc<AsaasService>` constructor ergonomic for the registry.
pub fn try_build() -> Option<Arc<AsaasService>> {
    match AsaasService::new() {
        Ok(service) => {
            println!("✅ Local gateway: Asaas (Brazil) enabled");
            Some(Arc::new(service))
        }
        Err(e) => {
            println!("ℹ️  Asaas not configured ({e}); Brazil uses the global provider");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_price_from_env() {
        std::env::set_var("ASAAS_PRICE_PRO_MONTHLY", "79.90");
        assert_eq!(resolve_asaas_price_brl("pro", "monthly"), Some(79.90));
        assert_eq!(resolve_asaas_price_brl("pro", "annual"), None);
        std::env::remove_var("ASAAS_PRICE_PRO_MONTHLY");
    }

    #[test]
    fn handles_only_brazil_card() {
        let svc = AsaasService {
            api_key: "k".into(),
            webhook_token: "t".into(),
            api_base: ASAAS_API_SANDBOX.into(),
            client: reqwest::Client::new(),
        };
        assert!(svc.handles(&GatewaySelector {
            region: PricingRegion::BrazilBrl,
            method: PaymentMethod::Card
        }));
        assert!(!svc.handles(&GatewaySelector {
            region: PricingRegion::MexicoMxn,
            method: PaymentMethod::Card
        }));
        assert!(!svc.handles(&GatewaySelector {
            region: PricingRegion::BrazilBrl,
            method: PaymentMethod::Crypto
        }));
    }
}
