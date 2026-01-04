use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AffiliateAttribution {
    pub id: Uuid,
    pub affiliate_address: String,
    pub username: String,
    pub email: String,
    pub source: String,
    pub noted_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AffiliatePayout {
    pub id: Uuid,
    pub affiliate_address: String,
    pub user_email: Option<String>,
    pub amount_cents: i64,
    pub currency: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
    pub subscription_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AffiliateRegisterRequest {
    pub affiliate_address: String,
    pub username: String,
    pub email: String,
    pub source: Option<String>,
}

#[derive(Default)]
pub struct AffiliateService {
    attributions: Mutex<Vec<AffiliateAttribution>>,
    payouts: Mutex<Vec<AffiliatePayout>>,
}

impl AffiliateService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_attribution(
        &self,
        payload: AffiliateRegisterRequest,
    ) -> AffiliateAttribution {
        let record = AffiliateAttribution {
            id: Uuid::new_v4(),
            affiliate_address: payload.affiliate_address,
            username: payload.username,
            email: payload.email,
            source: payload
                .source
                .unwrap_or_else(|| "onchain_register".to_string()),
            noted_at: Utc::now(),
        };
        let mut lock = self.attributions.lock().expect("affiliate mutex poisoned");
        lock.push(record.clone());
        record
    }

    pub fn find_affiliate_for_email(&self, email: &str) -> Option<AffiliateAttribution> {
        let lock = self.attributions.lock().expect("affiliate mutex poisoned");
        lock.iter().rev().find(|r| r.email == email).cloned()
    }

    pub fn record_payout(
        &self,
        affiliate_address: &str,
        amount_cents: i64,
        reason: &str,
        user_email: Option<String>,
        subscription_id: Option<String>,
    ) -> AffiliatePayout {
        let payout = AffiliatePayout {
            id: Uuid::new_v4(),
            affiliate_address: affiliate_address.to_string(),
            user_email,
            amount_cents,
            currency: "usd".to_string(),
            reason: reason.to_string(),
            created_at: Utc::now(),
            subscription_id,
        };
        let mut lock = self.payouts.lock().expect("affiliate mutex poisoned");
        lock.push(payout.clone());
        payout
    }
}
