//! Shared helpers for local-acquirer gateways (Asaas, MercadoPago) that follow
//! the same manual-renewal pattern: reconciliation via an `"email|tier|period"`
//! external reference, and tier grants/revokes expressed as normalized
//! [`BillingEvent`]s fed through the one shared `apply_billing_event` engine.

use crate::billing_provider::{ActivationData, BillingEvent};

/// Parse an `"email|tier|period"` external reference into its parts. The
/// reference is stamped on the gateway's checkout and echoed on every payment,
/// so the webhook can resolve the local account without a provider lookup.
pub fn parse_external_reference(value: &str) -> Option<(String, i32, String)> {
    let mut parts = value.splitn(3, '|');
    let email = parts.next().filter(|s| !s.is_empty())?;
    let tier = parts.next()?.trim().parse::<i32>().ok()?;
    let period = parts.next().unwrap_or("monthly");
    Some((email.to_string(), tier, period.to_string()))
}

/// Length-checked constant-time string comparison for webhook tokens.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Build a `SubscriptionActivated` event for a confirmed local-rail payment.
///
/// Amounts are deliberately zeroed: local rails charge in local currency (BRL,
/// MXN, …) while business-metrics MRR/ARR are USD, so feeding the real amount
/// would corrupt analytics. The subscriber COUNT (currency-agnostic) still
/// increments; revenue stays uncorrupted at 0 until FX-normalized tracking
/// exists. The grant itself (tier + expiry) is unaffected — that's driven by
/// `tier_number` + the source passed to `apply_billing_event`.
pub fn local_activation(email: String, tier: i32, billing_period: String) -> BillingEvent {
    BillingEvent::SubscriptionActivated(ActivationData {
        email: Some(email),
        tier_number: tier,
        tier_name: "EpochalQuant Plan".to_string(),
        tier_label: "Local".to_string(),
        billing_period,
        amount_total_cents: None,
        coupon_code: None,
        coupon_percent: None,
        monthly_amount: 0.0,
        reseller_id: None,
        reseller_link_id: None,
        subscription_ref: None,
    })
}

/// Build a revoke (`SubscriptionCanceled`) event for a refunded/charged-back
/// local-rail payment. Monthly amount is `None` for the same currency reason.
pub fn local_revoke(email: String) -> BillingEvent {
    BillingEvent::SubscriptionCanceled {
        email: Some(email),
        monthly_amount: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_external_reference() {
        let (email, tier, period) =
            parse_external_reference("u@example.com|2|annual").expect("parse");
        assert_eq!(email, "u@example.com");
        assert_eq!(tier, 2);
        assert_eq!(period, "annual");
    }

    #[test]
    fn external_reference_defaults_period() {
        let (_, tier, period) = parse_external_reference("u@example.com|3").expect("parse");
        assert_eq!(tier, 3);
        assert_eq!(period, "monthly");
    }

    #[test]
    fn rejects_blank_external_reference() {
        assert!(parse_external_reference("").is_none());
        assert!(parse_external_reference("|2|monthly").is_none());
        assert!(parse_external_reference("u@example.com|notanumber").is_none());
    }

    #[test]
    fn constant_time_eq_matches() {
        assert!(constant_time_eq("secret-token", "secret-token"));
        assert!(!constant_time_eq("secret-token", "secret-tokem"));
        assert!(!constant_time_eq("short", "longer-token"));
    }
}
