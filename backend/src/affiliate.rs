use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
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

pub struct AffiliateService {
    pool: PgPool,
}

impl AffiliateService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn record_attribution(
        &self,
        payload: AffiliateRegisterRequest,
    ) -> Result<AffiliateAttribution, String> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let source = payload.source.unwrap_or_else(|| "onchain_register".to_string());

        sqlx::query(
            r#"INSERT INTO affiliate_attributions (id, affiliate_address, username, email, source, noted_at, created_at)
               VALUES ($1, $2, $3, $4, $5, $6, $6)"#,
        )
        .bind(id)
        .bind(&payload.affiliate_address)
        .bind(&payload.username)
        .bind(&payload.email)
        .bind(&source)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to record attribution: {e}"))?;

        Ok(AffiliateAttribution {
            id,
            affiliate_address: payload.affiliate_address,
            username: payload.username,
            email: payload.email,
            source,
            noted_at: now,
        })
    }

    pub async fn find_affiliate_for_email(&self, email: &str) -> Option<AffiliateAttribution> {
        sqlx::query(
            r#"SELECT id, affiliate_address, username, email, source, noted_at
               FROM affiliate_attributions
               WHERE email = $1
               ORDER BY noted_at DESC
               LIMIT 1"#,
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .map(|row| AffiliateAttribution {
            id: row.get("id"),
            affiliate_address: row.get("affiliate_address"),
            username: row.get("username"),
            email: row.get("email"),
            source: row.get("source"),
            noted_at: row.get("noted_at"),
        })
    }

    pub async fn record_payout(
        &self,
        affiliate_address: &str,
        amount_cents: i64,
        reason: &str,
        user_email: Option<String>,
        subscription_id: Option<String>,
    ) -> Result<AffiliatePayout, String> {
        let id = Uuid::new_v4();
        let now = Utc::now();

        sqlx::query(
            r#"INSERT INTO affiliate_payouts (id, affiliate_address, user_email, amount_cents, currency, reason, subscription_id, created_at)
               VALUES ($1, $2, $3, $4, 'usd', $5, $6, $7)"#,
        )
        .bind(id)
        .bind(affiliate_address)
        .bind(&user_email)
        .bind(amount_cents)
        .bind(reason)
        .bind(&subscription_id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to record payout: {e}"))?;

        Ok(AffiliatePayout {
            id,
            affiliate_address: affiliate_address.to_string(),
            user_email,
            amount_cents,
            currency: "usd".to_string(),
            reason: reason.to_string(),
            created_at: now,
            subscription_id,
        })
    }

    pub async fn get_payouts_for_affiliate(&self, affiliate_address: &str) -> Vec<AffiliatePayout> {
        sqlx::query(
            r#"SELECT id, affiliate_address, user_email, amount_cents, currency, reason, subscription_id, created_at
               FROM affiliate_payouts
               WHERE affiliate_address = $1
               ORDER BY created_at DESC"#,
        )
        .bind(affiliate_address)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|row| AffiliatePayout {
            id: row.get("id"),
            affiliate_address: row.get("affiliate_address"),
            user_email: row.get("user_email"),
            amount_cents: row.get("amount_cents"),
            currency: row.get("currency"),
            reason: row.get("reason"),
            subscription_id: row.get("subscription_id"),
            created_at: row.get("created_at"),
        })
        .collect()
    }
}
