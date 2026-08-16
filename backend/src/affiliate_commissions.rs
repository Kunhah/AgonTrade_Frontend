use crate::affiliate::AffiliateService;

const DEFAULT_TIER_PERCENTS: [i64; 3] = [60, 10, 5];
const DEFAULT_MAX_DEPTH: usize = 3;

pub struct AffiliateCommissionConfig {
    tier_percents: Vec<i64>,
    max_depth: usize,
}

impl AffiliateCommissionConfig {
    pub fn from_env() -> Self {
        let tier_percents = std::env::var("AFFILIATE_TIER_PERCENTS")
            .ok()
            .and_then(|value| {
                let parsed: Vec<i64> = value
                    .split(',')
                    .map(|part| part.trim())
                    .filter(|part| !part.is_empty())
                    .filter_map(|part| part.parse::<i64>().ok())
                    .collect();
                if parsed.is_empty() {
                    None
                } else {
                    Some(parsed)
                }
            })
            .unwrap_or_else(|| DEFAULT_TIER_PERCENTS.to_vec());

        let max_depth = std::env::var("AFFILIATE_MAX_DEPTH")
            .ok()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(DEFAULT_MAX_DEPTH);

        Self {
            tier_percents,
            max_depth,
        }
    }
}

/// Split a payment across the affiliate chain and record each tier's payout.
///
/// `amount_cents` MUST be the net amount the customer actually paid — i.e.
/// post-discount/coupon and pre-tax — never the list price. Callers derive it
/// from the provider invoice (`amount_paid - tax`), so any coupon the customer
/// redeemed already reduces the affiliate's cut proportionally. The commission
/// is `amount_cents * tier_percent / 100`, so a discounted charge yields a
/// correspondingly smaller payout.
pub async fn record_affiliate_commissions(
    affiliate_service: &AffiliateService,
    primary_affiliate: Option<String>,
    amount_cents: i64,
    reason: &str,
    customer_email: Option<String>,
    subscription_id: Option<String>,
) -> Result<(), String> {
    if amount_cents <= 0 {
        return Ok(());
    }

    let Some(primary) = primary_affiliate else {
        return Ok(());
    };

    let config = AffiliateCommissionConfig::from_env();
    let chain = affiliate_service
        .resolve_affiliate_chain(&primary, config.max_depth)
        .await;

    for (idx, affiliate_address) in chain.iter().enumerate() {
        let percent = config.tier_percents.get(idx).copied().unwrap_or(0);
        if percent <= 0 {
            continue;
        }

        let payout_amount = amount_cents.saturating_mul(percent) / 100;
        if payout_amount <= 0 {
            continue;
        }

        let tier_reason = format!("{reason}_tier_{}", idx + 1);
        affiliate_service
            .record_payout(
                affiliate_address,
                payout_amount,
                &tier_reason,
                customer_email.clone(),
                subscription_id.clone(),
            )
            .await?;
    }

    Ok(())
}
