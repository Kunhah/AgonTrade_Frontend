//! PayPal Payouts — the FIAT payout rail for affiliate/reseller/creator earnings.
//!
//! This is the money-OUT counterpart to our checkout rails: it disburses a
//! partner's accrued USD balance to their PayPal account via PayPal's Payouts
//! API (<https://developer.paypal.com/docs/payouts/standard/>). Unlike the
//! `crypto` and `stripe_connect` methods (which are settled by an admin manually
//! pasting a `tx_ref`), a `paypal` payout is dispatched programmatically: an
//! admin action calls [`PayPalPayoutsService::send_payout`], which creates a
//! single-item payout batch and returns the `payout_batch_id`. The batch settles
//! asynchronously, so the request moves to `processing`; [`payout_status`] polls
//! the batch and the caller promotes it to `paid` once PayPal reports SUCCESS.
//!
//! Auth is OAuth2 client-credentials: `PAYPAL_CLIENT_ID` + `PAYPAL_SECRET` are
//! Basic-auth'd against `/v1/oauth2/token` to mint a short-lived bearer token,
//! which authorizes the Payouts call. `PAYPAL_ENV` (`sandbox` default | `live`)
//! selects the API host. Absent the client id/secret the service stays dormant
//! ([`from_env`] returns `None`) and the `paypal` method is simply unavailable —
//! affiliates fall back to crypto, exactly as before this rail existed.
//!
//! IMPORTANT (ops): PayPal Payouts draws from your PayPal *business balance* — it
//! does NOT auto-pull from a card/bank. Keep the account funded or batches fail
//! with INSUFFICIENT_FUNDS. Payouts also incur PayPal's per-payout fee.

use serde::Deserialize;
use serde_json::Value;

use base64::Engine as _;

const PAYPAL_API_SANDBOX: &str = "https://api-m.sandbox.paypal.com";
const PAYPAL_API_LIVE: &str = "https://api-m.paypal.com";

/// Result of dispatching a payout batch.
#[derive(Clone, Debug)]
pub struct PayoutDispatch {
    /// PayPal's `payout_batch_id` — store as the request's `tx_ref`.
    pub batch_id: String,
    /// Batch status as reported at creation (e.g. `PENDING`, `PROCESSING`).
    pub batch_status: String,
}

/// Settlement state of a previously-dispatched batch.
#[derive(Clone, Debug)]
pub struct PayoutState {
    pub batch_id: String,
    /// Batch-level status (`SUCCESS`, `PENDING`, `PROCESSING`, `DENIED`, …).
    pub batch_status: String,
    /// Item-level transaction status of the (single) payout item, if present
    /// (`SUCCESS`, `PENDING`, `UNCLAIMED`, `FAILED`, `RETURNED`, `DENIED`, …).
    pub item_status: Option<String>,
}

#[derive(Clone)]
pub struct PayPalPayoutsService {
    client_id: String,
    secret: String,
    api_base: String,
    client: reqwest::Client,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

impl PayPalPayoutsService {
    /// Build from `PAYPAL_CLIENT_ID` + `PAYPAL_SECRET`. `PAYPAL_ENV`
    /// (`sandbox` default | `live`/`production`) selects the host. Returns `None`
    /// when either secret is absent/placeholder so the rail stays dormant and the
    /// `paypal` payout method is unavailable.
    pub fn from_env() -> Option<Self> {
        let clean = |v: Option<String>| {
            v.filter(|s| !s.trim().is_empty() && !s.trim().starts_with("placeholder"))
                .map(|s| s.trim().to_string())
        };
        let client_id = clean(std::env::var("PAYPAL_CLIENT_ID").ok())?;
        let secret = clean(std::env::var("PAYPAL_SECRET").ok())?;

        let api_base = match std::env::var("PAYPAL_ENV")
            .unwrap_or_else(|_| "sandbox".to_string())
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "live" | "production" => PAYPAL_API_LIVE.to_string(),
            _ => PAYPAL_API_SANDBOX.to_string(),
        };

        Some(Self {
            client_id,
            secret,
            api_base,
            client: reqwest::Client::new(),
        })
    }

    /// Mint a short-lived OAuth2 bearer token via client-credentials.
    async fn access_token(&self) -> Result<String, String> {
        let basic = base64::engine::general_purpose::STANDARD
            .encode(format!("{}:{}", self.client_id, self.secret));
        let resp = self
            .client
            .post(format!("{}/v1/oauth2/token", self.api_base))
            .header("Authorization", format!("Basic {basic}"))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body("grant_type=client_credentials")
            .send()
            .await
            .map_err(|e| format!("PayPal token request failed: {e}"))?;
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| format!("PayPal token read failed: {e}"))?;
        if !status.is_success() {
            return Err(format!("PayPal token error ({status}): {body}"));
        }
        let parsed: TokenResponse = serde_json::from_str(&body)
            .map_err(|e| format!("PayPal token parse failed: {e}"))?;
        Ok(parsed.access_token)
    }

    /// Dispatch a single-recipient payout. `amount_cents` is the USD amount in
    /// cents; `sender_item_id`/`sender_batch_id` should be the payout request id
    /// (idempotency — replaying the same batch id is rejected by PayPal). Returns
    /// the `payout_batch_id` to persist as the request's `tx_ref`.
    pub async fn send_payout(
        &self,
        recipient_email: &str,
        amount_cents: i64,
        currency: &str,
        sender_batch_id: &str,
        note: &str,
    ) -> Result<PayoutDispatch, String> {
        if amount_cents <= 0 {
            return Err("Payout amount must be positive".to_string());
        }
        let token = self.access_token().await?;
        let value = format!("{}.{:02}", amount_cents / 100, amount_cents % 100);
        let currency = currency.to_ascii_uppercase();
        let payload = serde_json::json!({
            "sender_batch_header": {
                "sender_batch_id": sender_batch_id,
                "email_subject": "You have a payout from EpochalQuant",
                "email_message": "Your EpochalQuant partner earnings have been sent.",
            },
            "items": [{
                "recipient_type": "EMAIL",
                "amount": { "value": value, "currency": currency },
                "receiver": recipient_email,
                "note": note,
                "sender_item_id": sender_batch_id,
            }],
        });

        let resp = self
            .client
            .post(format!("{}/v1/payments/payouts", self.api_base))
            .bearer_auth(&token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("PayPal payout request failed: {e}"))?;
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| format!("PayPal payout read failed: {e}"))?;
        if !status.is_success() {
            return Err(format!("PayPal payout error ({status}): {body}"));
        }
        let json: Value = serde_json::from_str(&body)
            .map_err(|e| format!("PayPal payout parse failed: {e}"))?;
        let header = &json["batch_header"];
        let batch_id = header["payout_batch_id"]
            .as_str()
            .ok_or_else(|| format!("PayPal response missing payout_batch_id: {body}"))?
            .to_string();
        let batch_status = header["batch_status"]
            .as_str()
            .unwrap_or("PENDING")
            .to_string();
        Ok(PayoutDispatch {
            batch_id,
            batch_status,
        })
    }

    /// Poll a previously-dispatched batch for its settlement status.
    pub async fn payout_status(&self, batch_id: &str) -> Result<PayoutState, String> {
        let token = self.access_token().await?;
        let resp = self
            .client
            .get(format!("{}/v1/payments/payouts/{batch_id}", self.api_base))
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("PayPal status request failed: {e}"))?;
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| format!("PayPal status read failed: {e}"))?;
        if !status.is_success() {
            return Err(format!("PayPal status error ({status}): {body}"));
        }
        let json: Value = serde_json::from_str(&body)
            .map_err(|e| format!("PayPal status parse failed: {e}"))?;
        let batch_status = json["batch_header"]["batch_status"]
            .as_str()
            .unwrap_or("UNKNOWN")
            .to_string();
        let item_status = json["items"]
            .as_array()
            .and_then(|items| items.first())
            .and_then(|item| item["transaction_status"].as_str())
            .map(|s| s.to_string());
        Ok(PayoutState {
            batch_id: batch_id.to_string(),
            batch_status,
            item_status,
        })
    }
}
