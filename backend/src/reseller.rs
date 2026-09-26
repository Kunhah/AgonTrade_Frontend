use std::collections::HashMap;

use chrono::{DateTime, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sqlx::{types::Json as SqlxJson, PgPool, Row};
use uuid::Uuid;

use crate::shared::postgres;

const RESELLER_PRICING_CONFIG_ID: &str = "default";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerAccount {
    pub reseller_id: String,
    pub username: String,
    pub email: String,
    pub approved: bool,
    pub created_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
    #[serde(default)]
    pub rejection_reason: Option<String>,
}

impl ResellerAccount {
    pub fn status(&self) -> &'static str {
        if self.approved {
            "approved"
        } else if self.rejection_reason.is_some() {
            "rejected"
        } else {
            "pending"
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerCredits {
    pub reseller_id: String,
    pub available_licenses: i32,
    pub used_licenses: i32,
    pub tier_credits: Vec<ResellerTierCredits>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerTierCredits {
    pub tier: String,
    pub available_licenses: i32,
    pub used_licenses: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerLink {
    pub reseller_id: String,
    pub link_id: Uuid,
    pub token: String,
    pub url: String,
    pub price_cents: i64,
    pub tier: String,
    pub billing_period: String,
    pub max_uses: i32,
    pub uses: i32,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerSale {
    pub id: Uuid,
    pub reseller_id: String,
    pub link_id: Option<Uuid>,
    pub user_email: Option<String>,
    pub amount_cents: i64,
    pub currency: String,
    pub sale_type: String,
    pub payout_percent: i32,
    pub payout_cents: i64,
    pub subscription_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerStats {
    pub reseller_id: String,
    pub username: String,
    pub conversion_score: i32,
    pub total_sales_count: i64,
    pub initial_sales_count: i64,
    pub renewal_sales_count: i64,
    pub total_conversions: i64,
    pub total_sold_cents: i64,
    pub total_payout_cents: i64,
    pub total_licenses_purchased: i32,
    pub total_license_purchase_cents: i64,
    pub updated_at: DateTime<Utc>,
    pub last_sale_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerPurchase {
    pub id: Uuid,
    pub reseller_id: String,
    pub tier: String,
    pub quantity: i32,
    pub unit_price_cents: i64,
    pub discount_percent: i32,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub total_cents: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerPurchaseQuote {
    pub tier: String,
    pub quantity: i32,
    pub unit_price_cents: i64,
    pub discount_percent: i32,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub total_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerDiscountTier {
    pub min_quantity: i32,
    pub discount_percent: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerPricingConfig {
    pub tier_pricing: Vec<ResellerTierPricing>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerTierPricing {
    pub tier: String,
    pub base_license_price_cents: i64,
    pub discount_tiers: Vec<ResellerDiscountTier>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerPerformanceEntry {
    pub reseller_id: String,
    pub username: String,
    pub email: String,
    pub approved: bool,
    pub conversion_score: i32,
    pub total_sales_count: i64,
    pub total_conversions: i64,
    pub total_sold_cents: i64,
    pub total_payout_cents: i64,
    pub total_licenses_purchased: i32,
    pub total_license_purchase_cents: i64,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerWhitelistEntry {
    pub email: String,
    pub crypto_wallet: Option<String>,
    pub email_verified: bool,
    pub wallet_verified: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResellerRegisterRequest {
    pub reseller_id: String,
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResellerLinkRequest {
    pub price_cents: i64,
    pub tier: String,
    pub billing_period: String,
    pub max_uses: Option<i32>,
    pub expires_days: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResellerPurchaseRequest {
    pub quantity: i32,
    pub tier: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResellerPricingConfigUpdateRequest {
    pub tier_pricing: Vec<ResellerTierPricing>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResellerWhitelistUpsertRequest {
    pub email: String,
    pub crypto_wallet: Option<String>,
    pub email_verified: bool,
    pub wallet_verified: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResellerWhitelistDeleteRequest {
    pub email: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResellerLinkResponse {
    pub reseller_id: String,
    pub link_id: String,
    pub token: String,
    pub url: String,
    pub price_cents: i64,
    pub tier: String,
    pub billing_period: String,
    pub max_uses: i32,
    pub uses: i32,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResellerLinkClaims {
    pub sub: String,
    pub link_id: String,
    pub price_cents: i64,
    pub tier: String,
    pub billing_period: String,
    pub max_uses: i32,
    pub iss: String,
    pub iat: usize,
    pub exp: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct ResellerAnalyticsTotals {
    pub signups: i64,
    pub conversions: i64,
    pub active_subscriptions: i64,
    pub conversion_rate: f64,
    pub revenue_cents: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ResellerAnalyticsMonthlyPoint {
    pub month: String,
    pub signups: i64,
    pub conversions: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ResellerAnalyticsTierBreakdown {
    pub tier: i32,
    pub label: String,
    pub customers: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ResellerAnalytics {
    pub totals: ResellerAnalyticsTotals,
    pub monthly: Vec<ResellerAnalyticsMonthlyPoint>,
    pub tier_breakdown: Vec<ResellerAnalyticsTierBreakdown>,
}

#[derive(Clone)]
pub struct ResellerService {
    pool: PgPool,
}

impl ResellerService {
    pub async fn new_from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env()
            .map_err(|_| "POSTGRES_DATABASE_URL is required".to_string())?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| format!("Failed to connect to Postgres: {e}"))?;
        initialize_schema(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn register_reseller(
        &self,
        payload: ResellerRegisterRequest,
    ) -> Result<ResellerAccount, String> {
        let reseller_id = payload.reseller_id.trim().to_string();
        let username = payload.username.trim().to_string();
        let email = payload.email.trim().to_lowercase();
        let now = Utc::now();
        let whitelist_entry = self.get_whitelist_entry(&email).await;
        let approved = whitelist_entry
            .as_ref()
            .map(|entry| entry.email_verified || entry.wallet_verified)
            .unwrap_or(false);
        if self.get_reseller_by_id(&reseller_id).await.is_some()
            || self.get_reseller_by_email(&email).await.is_some()
        {
            return Err("Reseller already exists".to_string());
        }
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        let inserted = sqlx::query(
            r#"
            INSERT INTO reseller_accounts (reseller_id, email, username, approved, created_at, approved_at, notes)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (reseller_id) DO NOTHING
            "#,
        )
        .bind(&reseller_id)
        .bind(&email)
        .bind(&username)
        .bind(approved)
        .bind(now)
        .bind(if approved { Some(now) } else { None })
        .bind(
            whitelist_entry.as_ref().map(|entry| {
                format!(
                    "whitelisted email_verified={} wallet_verified={}",
                    entry.email_verified, entry.wallet_verified
                )
            }),
        )
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            let message = err.to_string();
            if message.contains("duplicate key") || message.contains("unique constraint") {
                "Reseller already exists".to_string()
            } else {
                message
            }
        })?
        .rows_affected();
        if inserted == 0 {
            tx.rollback().await.map_err(db_err)?;
            return Err("Reseller already exists".to_string());
        }

        sqlx::query(
            r#"
            INSERT INTO reseller_credits (reseller_id, available_licenses, used_licenses, tier_credits, updated_at)
            VALUES ($1, 0, 0, $2, $3)
            ON CONFLICT (reseller_id) DO NOTHING
            "#,
        )
        .bind(&reseller_id)
        .bind(SqlxJson(HashMap::<String, TierCreditBalance>::new()))
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        sqlx::query(
            r#"
            INSERT INTO reseller_stats (
                reseller_id, username, conversion_score, total_sales_count, initial_sales_count,
                renewal_sales_count, total_conversions, total_sold_cents, total_payout_cents,
                total_licenses_purchased, total_license_purchase_cents, updated_at, last_sale_at
            )
            VALUES ($1, $2, 0, 0, 0, 0, 0, 0, 0, 0, 0, $3, NULL)
            ON CONFLICT (reseller_id) DO NOTHING
            "#,
        )
        .bind(&reseller_id)
        .bind(&username)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(ResellerAccount {
            reseller_id,
            username,
            email,
            approved,
            created_at: now,
            approved_at: if approved { Some(now) } else { None },
            notes: whitelist_entry.map(|entry| {
                format!(
                    "whitelisted email_verified={} wallet_verified={}",
                    entry.email_verified, entry.wallet_verified
                )
            }),
            rejection_reason: None,
        })
    }

    pub async fn list_whitelist(&self) -> Vec<ResellerWhitelistEntry> {
        sqlx::query(
            r#"
            SELECT email, crypto_wallet, email_verified, wallet_verified, created_at, updated_at
            FROM reseller_whitelist
            ORDER BY updated_at DESC, email ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| {
            Some(ResellerWhitelistEntry {
                email: row.try_get("email").ok()?,
                crypto_wallet: row.try_get("crypto_wallet").ok(),
                email_verified: row.try_get("email_verified").unwrap_or(false),
                wallet_verified: row.try_get("wallet_verified").unwrap_or(false),
                created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
                updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
            })
        })
        .collect()
    }

    pub async fn get_whitelist_entry(&self, email: &str) -> Option<ResellerWhitelistEntry> {
        let normalized = email.trim().to_lowercase();
        sqlx::query(
            r#"
            SELECT email, crypto_wallet, email_verified, wallet_verified, created_at, updated_at
            FROM reseller_whitelist
            WHERE email = $1
            "#,
        )
        .bind(normalized)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .and_then(|row| {
            Some(ResellerWhitelistEntry {
                email: row.try_get("email").ok()?,
                crypto_wallet: row.try_get("crypto_wallet").ok(),
                email_verified: row.try_get("email_verified").unwrap_or(false),
                wallet_verified: row.try_get("wallet_verified").unwrap_or(false),
                created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
                updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
            })
        })
    }

    pub async fn upsert_whitelist(
        &self,
        request: ResellerWhitelistUpsertRequest,
    ) -> Result<ResellerWhitelistEntry, String> {
        let email = request.email.trim().to_lowercase();
        if !is_valid_email(&email) {
            return Err("Invalid email format".to_string());
        }
        let crypto_wallet = normalize_optional_wallet(request.crypto_wallet);
        let now = Utc::now();
        sqlx::query(
            r#"
            INSERT INTO reseller_whitelist (
                email, crypto_wallet, email_verified, wallet_verified, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (email)
            DO UPDATE SET
                crypto_wallet = EXCLUDED.crypto_wallet,
                email_verified = EXCLUDED.email_verified,
                wallet_verified = EXCLUDED.wallet_verified,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(&email)
        .bind(crypto_wallet.clone())
        .bind(request.email_verified)
        .bind(request.wallet_verified)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to upsert reseller whitelist entry: {e}"))?;
        let approved = request.email_verified || request.wallet_verified;
        sqlx::query(
            "UPDATE reseller_accounts SET approved = $1, approved_at = $2 WHERE email = $3",
        )
        .bind(approved)
        .bind(if approved { Some(now) } else { None })
        .bind(&email)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to sync reseller approval from whitelist: {e}"))?;
        Ok(ResellerWhitelistEntry {
            email,
            crypto_wallet,
            email_verified: request.email_verified,
            wallet_verified: request.wallet_verified,
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn delete_whitelist(&self, email: &str) -> Result<(), String> {
        let normalized = email.trim().to_lowercase();
        let deleted = sqlx::query("DELETE FROM reseller_whitelist WHERE email = $1")
            .bind(&normalized)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete reseller whitelist entry: {e}"))?;
        if deleted.rows_affected() == 0 {
            return Err("Reseller whitelist entry not found".to_string());
        }
        sqlx::query(
            "UPDATE reseller_accounts SET approved = FALSE, approved_at = NULL WHERE email = $1",
        )
        .bind(&normalized)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to sync reseller approval after whitelist delete: {e}"))?;
        Ok(())
    }

    pub async fn get_reseller_by_id(&self, reseller_id: &str) -> Option<ResellerAccount> {
        let row = sqlx::query(
            "SELECT reseller_id, username, email, approved, created_at, approved_at, notes, rejection_reason FROM reseller_accounts WHERE reseller_id = $1",
        )
        .bind(reseller_id)
        .fetch_optional(&self.pool)
        .await
        .ok()??;
        Some(account_from_row(&row))
    }

    pub async fn get_reseller_by_email(&self, email: &str) -> Option<ResellerAccount> {
        let row = sqlx::query(
            "SELECT reseller_id, username, email, approved, created_at, approved_at, notes, rejection_reason FROM reseller_accounts WHERE email = $1",
        )
        .bind(email.trim().to_lowercase())
        .fetch_optional(&self.pool)
        .await
        .ok()??;
        Some(account_from_row(&row))
    }

    pub async fn get_credits(&self, reseller_id: &str) -> Option<ResellerCredits> {
        let row = sqlx::query(
            "SELECT reseller_id, available_licenses, used_licenses, tier_credits, updated_at FROM reseller_credits WHERE reseller_id = $1",
        )
        .bind(reseller_id)
        .fetch_optional(&self.pool)
        .await
        .ok()??;
        let tier_credits_map = row
            .try_get::<Option<SqlxJson<HashMap<String, TierCreditBalance>>>, _>("tier_credits")
            .ok()
            .flatten()
            .map(|value| value.0)
            .unwrap_or_else(|| {
                fallback_tier_credits_map(
                    row.try_get("available_licenses").unwrap_or(0),
                    row.try_get("used_licenses").unwrap_or(0),
                )
            });
        let (available_licenses, used_licenses) = summarize_tier_credits(&tier_credits_map);
        Some(ResellerCredits {
            reseller_id: row.try_get("reseller_id").ok()?,
            available_licenses,
            used_licenses,
            tier_credits: tier_credit_rows_from_map(&tier_credits_map),
            updated_at: row.try_get("updated_at").ok()?,
        })
    }

    pub async fn set_approved(
        &self,
        reseller_id: &str,
        approved: bool,
        notes: Option<String>,
    ) -> Result<(), String> {
        // When the admin un-approves with a notes payload, treat the notes as the rejection reason
        // so the public dashboard can surface "rejected" + the reason. When approved, clear it.
        let rejection_reason: Option<String> = if approved { None } else { notes.clone() };
        let updated = sqlx::query(
            "UPDATE reseller_accounts SET approved = $1, approved_at = $2, notes = $3, rejection_reason = $4 WHERE reseller_id = $5",
        )
        .bind(approved)
        .bind(if approved { Some(Utc::now()) } else { None::<DateTime<Utc>> })
        .bind(notes)
        .bind(rejection_reason)
        .bind(reseller_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update reseller approval: {e}"))?;
        if updated.rows_affected() == 0 {
            return Err("Reseller not found".to_string());
        }
        Ok(())
    }

    pub async fn set_credits(
        &self,
        reseller_id: &str,
        available_licenses: i32,
    ) -> Result<(), String> {
        let credits = self
            .get_credits(reseller_id)
            .await
            .ok_or_else(|| "Reseller not found".to_string())?;
        let mut tier_credits = tier_credits_map_from_rows(&credits.tier_credits);
        let pro_balance = tier_credits.entry("pro".to_string()).or_default();
        pro_balance.available_licenses = available_licenses.max(0);
        let (total_available, total_used) = summarize_tier_credits(&tier_credits);
        let updated = sqlx::query(
            "UPDATE reseller_credits SET available_licenses = $1, used_licenses = $2, tier_credits = $3, updated_at = $4 WHERE reseller_id = $5",
        )
        .bind(total_available)
        .bind(total_used)
        .bind(SqlxJson(tier_credits))
        .bind(Utc::now())
        .bind(reseller_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update reseller credits: {e}"))?;
        if updated.rows_affected() == 0 {
            return Err("Reseller not found".to_string());
        }
        Ok(())
    }

    pub async fn get_pricing_config(&self) -> ResellerPricingConfig {
        let row = sqlx::query(
            "SELECT base_license_price_cents, discount_tiers, tier_pricing, updated_at FROM reseller_pricing_config WHERE config_id = $1",
        )
        .bind(RESELLER_PRICING_CONFIG_ID)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        if let Some(row) = row {
            let discount_tiers = row
                .try_get::<SqlxJson<Vec<ResellerDiscountTier>>, _>("discount_tiers")
                .map(|value| value.0)
                .unwrap_or_else(|_| default_discount_tiers());
            let tier_pricing = row
                .try_get::<Option<SqlxJson<Vec<ResellerTierPricing>>>, _>("tier_pricing")
                .ok()
                .flatten()
                .map(|value| value.0)
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| {
                    let legacy_base_price = row
                        .try_get("base_license_price_cents")
                        .unwrap_or_else(|_| default_base_license_price_cents());
                    legacy_tier_pricing_from_base(legacy_base_price, &discount_tiers)
                });
            return ResellerPricingConfig {
                tier_pricing,
                updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
            };
        }
        ResellerPricingConfig {
            tier_pricing: default_tier_pricing(),
            updated_at: Utc::now(),
        }
    }

    pub async fn update_pricing_config(
        &self,
        request: ResellerPricingConfigUpdateRequest,
    ) -> Result<ResellerPricingConfig, String> {
        validate_tier_pricing(&request.tier_pricing)?;
        let now = Utc::now();
        sqlx::query(
            r#"
            INSERT INTO reseller_pricing_config (config_id, base_license_price_cents, discount_tiers, tier_pricing, updated_at)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (config_id)
            DO UPDATE SET
                base_license_price_cents = EXCLUDED.base_license_price_cents,
                discount_tiers = EXCLUDED.discount_tiers,
                tier_pricing = EXCLUDED.tier_pricing,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(RESELLER_PRICING_CONFIG_ID)
        .bind(default_base_license_price_cents())
        .bind(SqlxJson(default_discount_tiers()))
        .bind(SqlxJson(request.tier_pricing.clone()))
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update reseller pricing config: {e}"))?;
        Ok(ResellerPricingConfig {
            tier_pricing: request.tier_pricing,
            updated_at: now,
        })
    }

    pub async fn quote_purchase(
        &self,
        quantity: i32,
        tier: &str,
    ) -> Result<ResellerPurchaseQuote, String> {
        if quantity <= 0 {
            return Err("Quantity must be greater than zero".to_string());
        }
        let tier = normalize_reseller_tier(tier)?;
        let config = self.get_pricing_config().await;
        let pricing = config
            .tier_pricing
            .iter()
            .find(|pricing| pricing.tier == tier)
            .ok_or_else(|| "Reseller pricing tier not found".to_string())?;
        let unit_price_cents = pricing.base_license_price_cents;
        if unit_price_cents <= 0 {
            return Err("This reseller tier is not available for bulk purchase".to_string());
        }
        let subtotal_cents = unit_price_cents.saturating_mul(quantity as i64);
        let discount_percent = discount_percent_for_quantity(quantity, &pricing.discount_tiers);
        let discount_cents = subtotal_cents.saturating_mul(discount_percent as i64) / 100;
        let total_cents = subtotal_cents.saturating_sub(discount_cents);
        Ok(ResellerPurchaseQuote {
            tier,
            quantity,
            unit_price_cents,
            discount_percent,
            subtotal_cents,
            discount_cents,
            total_cents,
        })
    }

    pub async fn purchase_licenses(
        &self,
        reseller_id: &str,
        quantity: i32,
        tier: &str,
    ) -> Result<ResellerPurchase, String> {
        let quote = self.quote_purchase(quantity, tier).await?;
        self.apply_paid_purchase(
            reseller_id,
            &quote.tier,
            quantity,
            quote.unit_price_cents,
            quote.discount_percent,
            quote.subtotal_cents,
            quote.discount_cents,
            quote.total_cents,
        )
        .await
    }

    pub async fn get_stats(&self, reseller_id: &str) -> Option<ResellerStats> {
        let row = sqlx::query(
            r#"
            SELECT reseller_id, username, conversion_score, total_sales_count, initial_sales_count,
                   renewal_sales_count, total_conversions, total_sold_cents, total_payout_cents,
                   total_licenses_purchased, total_license_purchase_cents, updated_at, last_sale_at
            FROM reseller_stats
            WHERE reseller_id = $1
            "#,
        )
        .bind(reseller_id)
        .fetch_optional(&self.pool)
        .await
        .ok()??;
        Some(stats_from_row(&row))
    }

    pub async fn list_reseller_performance(
        &self,
        sort_by: &str,
        sort_order: &str,
        limit: usize,
    ) -> Vec<ResellerPerformanceEntry> {
        let rows = sqlx::query(
            r#"
            SELECT
                s.reseller_id, s.username, a.email, a.approved, s.conversion_score,
                s.total_sales_count, s.total_conversions, s.total_sold_cents,
                s.total_payout_cents, s.total_licenses_purchased,
                s.total_license_purchase_cents, s.updated_at
            FROM reseller_stats s
            LEFT JOIN reseller_accounts a ON a.reseller_id = s.reseller_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        let mut out = rows
            .into_iter()
            .filter_map(|row| {
                Some(ResellerPerformanceEntry {
                    reseller_id: row.try_get("reseller_id").ok()?,
                    username: row.try_get("username").unwrap_or_default(),
                    email: row.try_get("email").unwrap_or_default(),
                    approved: row.try_get("approved").unwrap_or(false),
                    conversion_score: row.try_get("conversion_score").unwrap_or(0),
                    total_sales_count: row.try_get("total_sales_count").unwrap_or(0),
                    total_conversions: row.try_get("total_conversions").unwrap_or(0),
                    total_sold_cents: row.try_get("total_sold_cents").unwrap_or(0),
                    total_payout_cents: row.try_get("total_payout_cents").unwrap_or(0),
                    total_licenses_purchased: row.try_get("total_licenses_purchased").unwrap_or(0),
                    total_license_purchase_cents: row
                        .try_get("total_license_purchase_cents")
                        .unwrap_or(0),
                    updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
                })
            })
            .collect::<Vec<_>>();

        out.sort_by(|a, b| {
            let ord = match sort_by {
                "sold" => a.total_sold_cents.cmp(&b.total_sold_cents),
                "conversions" => a.total_conversions.cmp(&b.total_conversions),
                "sales" => a.total_sales_count.cmp(&b.total_sales_count),
                "payout" => a.total_payout_cents.cmp(&b.total_payout_cents),
                "licenses" => a.total_licenses_purchased.cmp(&b.total_licenses_purchased),
                _ => a.conversion_score.cmp(&b.conversion_score),
            };
            if sort_order.eq_ignore_ascii_case("asc") {
                ord
            } else {
                ord.reverse()
            }
            .then_with(|| b.total_sold_cents.cmp(&a.total_sold_cents))
            .then_with(|| b.total_conversions.cmp(&a.total_conversions))
        });
        if out.len() > limit {
            out.truncate(limit);
        }
        out
    }

    pub async fn create_pending_purchase_session(
        &self,
        session_id: &str,
        reseller_id: &str,
        quote: &ResellerPurchaseQuote,
    ) -> Result<(), String> {
        let now = Utc::now();
        sqlx::query(
            r#"
            INSERT INTO reseller_purchase_sessions (
                session_id, reseller_id, tier, quantity, unit_price_cents, discount_percent,
                subtotal_cents, discount_cents, total_cents, status, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'pending', $10, $11)
            ON CONFLICT (session_id)
            DO UPDATE SET
                reseller_id = EXCLUDED.reseller_id,
                tier = EXCLUDED.tier,
                quantity = EXCLUDED.quantity,
                unit_price_cents = EXCLUDED.unit_price_cents,
                discount_percent = EXCLUDED.discount_percent,
                subtotal_cents = EXCLUDED.subtotal_cents,
                discount_cents = EXCLUDED.discount_cents,
                total_cents = EXCLUDED.total_cents,
                status = 'pending',
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(session_id)
        .bind(reseller_id)
        .bind(&quote.tier)
        .bind(quote.quantity)
        .bind(quote.unit_price_cents)
        .bind(quote.discount_percent)
        .bind(quote.subtotal_cents)
        .bind(quote.discount_cents)
        .bind(quote.total_cents)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to create reseller purchase session: {e}"))?;
        Ok(())
    }

    pub async fn finalize_purchase_session(
        &self,
        session_id: &str,
        amount_paid_cents: i64,
    ) -> Result<Option<ResellerPurchase>, String> {
        let row = sqlx::query(
            r#"
            SELECT reseller_id, tier, quantity, unit_price_cents, discount_percent, subtotal_cents,
                   discount_cents, total_cents, status
            FROM reseller_purchase_sessions
            WHERE session_id = $1
            "#,
        )
        .bind(session_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?
        .ok_or_else(|| "Reseller purchase session not found".to_string())?;

        let status: String = row.try_get("status").map_err(db_err)?;
        if status == "completed" {
            return Ok(None);
        }
        let total_cents: i64 = row.try_get("total_cents").map_err(db_err)?;
        if amount_paid_cents > 0 && amount_paid_cents != total_cents {
            return Err("Reseller purchase amount mismatch".to_string());
        }

        // Atomically claim the session before granting credits. A processed marker
        // must never be persisted before the credit grant succeeds: otherwise a
        // transient failure turns a paid order into a permanently lost purchase.
        let claimed = sqlx::query(
            "UPDATE reseller_purchase_sessions SET status = 'processing', updated_at = $1 WHERE session_id = $2 AND (status = 'pending' OR (status = 'processing' AND updated_at < $1 - INTERVAL '5 minutes'))",
        )
        .bind(Utc::now())
        .bind(session_id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
        if claimed == 0 {
            return Ok(None);
        }

        let purchase_result = self
            .apply_paid_purchase(
                row.try_get::<String, _>("reseller_id")
                    .map_err(db_err)?
                    .as_str(),
                row.try_get::<String, _>("tier")
                    .unwrap_or_else(|_| "pro".to_string())
                    .as_str(),
                row.try_get("quantity").map_err(db_err)?,
                row.try_get("unit_price_cents").map_err(db_err)?,
                row.try_get("discount_percent").map_err(db_err)?,
                row.try_get("subtotal_cents").map_err(db_err)?,
                row.try_get("discount_cents").map_err(db_err)?,
                total_cents,
            )
            .await;

        let purchase = match purchase_result {
            Ok(purchase) => purchase,
            Err(error) => {
                // Leave the paid session retriable by a webhook replay or support
                // reconciliation; do not silently strand its credits.
                if let Err(reset_error) = sqlx::query(
                    "UPDATE reseller_purchase_sessions SET status = 'pending', updated_at = $1 WHERE session_id = $2 AND status = 'processing'",
                )
                .bind(Utc::now())
                .bind(session_id)
                .execute(&self.pool)
                .await
                {
                    tracing::error!("failed to reset reseller purchase session {session_id}: {reset_error}");
                }
                return Err(error);
            }
        };

        sqlx::query(
            "UPDATE reseller_purchase_sessions SET status = 'completed', updated_at = $1 WHERE session_id = $2",
        )
        .bind(Utc::now())
        .bind(session_id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(Some(purchase))
    }

    async fn apply_paid_purchase(
        &self,
        reseller_id: &str,
        tier: &str,
        quantity: i32,
        unit_price_cents: i64,
        discount_percent: i32,
        subtotal_cents: i64,
        discount_cents: i64,
        total_cents: i64,
    ) -> Result<ResellerPurchase, String> {
        let account = self
            .get_reseller_by_id(reseller_id)
            .await
            .ok_or_else(|| "Reseller not found".to_string())?;
        if !account.approved {
            return Err("Reseller not approved".to_string());
        }
        if quantity <= 0 {
            return Err("Quantity must be greater than zero".to_string());
        }

        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let credits_row = sqlx::query(
            "SELECT available_licenses, used_licenses, tier_credits FROM reseller_credits WHERE reseller_id = $1 FOR UPDATE",
        )
        .bind(reseller_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
        .ok_or_else(|| "Reseller credits missing".to_string())?;
        let mut tier_credits = credits_row
            .try_get::<Option<SqlxJson<HashMap<String, TierCreditBalance>>>, _>("tier_credits")
            .ok()
            .flatten()
            .map(|value| value.0)
            .unwrap_or_else(|| {
                fallback_tier_credits_map(
                    credits_row.try_get("available_licenses").unwrap_or(0),
                    credits_row.try_get("used_licenses").unwrap_or(0),
                )
            });
        let tier_balance = tier_credits.entry(tier.to_string()).or_default();
        tier_balance.available_licenses = tier_balance.available_licenses.saturating_add(quantity);
        let (available_licenses, used_licenses) = summarize_tier_credits(&tier_credits);
        let now = Utc::now();
        sqlx::query(
            "UPDATE reseller_credits SET available_licenses = $1, used_licenses = $2, tier_credits = $3, updated_at = $4 WHERE reseller_id = $5",
        )
        .bind(available_licenses)
        .bind(used_licenses)
        .bind(SqlxJson(tier_credits))
        .bind(now)
        .bind(reseller_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        let purchase_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO reseller_purchases (
                id, reseller_id, tier, quantity, unit_price_cents, discount_percent,
                subtotal_cents, discount_cents, total_cents, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
        )
        .bind(purchase_id)
        .bind(reseller_id)
        .bind(tier)
        .bind(quantity)
        .bind(unit_price_cents)
        .bind(discount_percent)
        .bind(subtotal_cents)
        .bind(discount_cents)
        .bind(total_cents)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        let current_stats = self.get_stats(reseller_id).await.unwrap_or(ResellerStats {
            reseller_id: reseller_id.to_string(),
            username: account.username.clone(),
            conversion_score: 0,
            total_sales_count: 0,
            initial_sales_count: 0,
            renewal_sales_count: 0,
            total_conversions: 0,
            total_sold_cents: 0,
            total_payout_cents: 0,
            total_licenses_purchased: 0,
            total_license_purchase_cents: 0,
            updated_at: now,
            last_sale_at: None,
        });

        sqlx::query(
            r#"
            UPDATE reseller_stats
            SET username = $1,
                total_licenses_purchased = $2,
                total_license_purchase_cents = $3,
                updated_at = $4
            WHERE reseller_id = $5
            "#,
        )
        .bind(account.username)
        .bind(
            current_stats
                .total_licenses_purchased
                .saturating_add(quantity),
        )
        .bind(
            current_stats
                .total_license_purchase_cents
                .saturating_add(total_cents),
        )
        .bind(now)
        .bind(reseller_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(ResellerPurchase {
            id: purchase_id,
            reseller_id: reseller_id.to_string(),
            tier: tier.to_string(),
            quantity,
            unit_price_cents,
            discount_percent,
            subtotal_cents,
            discount_cents,
            total_cents,
            created_at: now,
        })
    }

    pub async fn get_link(&self, reseller_id: &str) -> Option<ResellerLink> {
        let row = sqlx::query(
            r#"
            SELECT reseller_id, link_id, token, url, price_cents, tier, billing_period,
                   max_uses, uses, created_at, expires_at
            FROM reseller_links
            WHERE reseller_id = $1
            "#,
        )
        .bind(reseller_id)
        .fetch_optional(&self.pool)
        .await
        .ok()??;
        Some(link_from_row(&row))
    }

    pub async fn create_link(
        &self,
        reseller_id: &str,
        request: ResellerLinkRequest,
        base_url: &str,
    ) -> Result<ResellerLinkResponse, String> {
        let account = self
            .get_reseller_by_id(reseller_id)
            .await
            .ok_or_else(|| "Reseller not found".to_string())?;
        if !account.approved {
            return Err("Reseller not approved".to_string());
        }
        let credits = self
            .get_credits(reseller_id)
            .await
            .ok_or_else(|| "Reseller credits missing".to_string())?;
        let tier = normalize_reseller_tier(&request.tier)?;
        let available_tier_licenses = credits
            .tier_credits
            .iter()
            .find(|entry| entry.tier == tier)
            .map(|entry| entry.available_licenses)
            .unwrap_or(0);
        if available_tier_licenses <= 0 {
            return Err("No reseller licenses available".to_string());
        }
        let max_uses = request
            .max_uses
            .unwrap_or(available_tier_licenses)
            .clamp(1, available_tier_licenses);
        if request.price_cents <= 0 {
            return Err("Invalid reseller price".to_string());
        }

        let link_id = Uuid::new_v4();
        let now = Utc::now();
        let expires_at = request
            .expires_days
            .filter(|days| *days > 0)
            .map(|days| now + chrono::Duration::days(days));
        let token = sign_link_token(ResellerLinkClaims {
            sub: reseller_id.to_string(),
            link_id: link_id.to_string(),
            price_cents: request.price_cents,
            tier: tier.clone(),
            billing_period: request.billing_period.clone(),
            max_uses,
            iss: link_issuer(),
            iat: now.timestamp() as usize,
            exp: (expires_at.unwrap_or_else(|| now + chrono::Duration::days(365))).timestamp()
                as usize,
        })?;

        let lang_path = std::env::var("DEFAULT_LANG_PATH").unwrap_or_else(|_| "en-us".to_string());
        let url = format!(
            "{}/{}/?r={}",
            base_url.trim_end_matches('/'),
            lang_path.trim_matches('/'),
            token
        );

        sqlx::query(
            r#"
            INSERT INTO reseller_links (
                reseller_id, link_id, token, url, price_cents, tier,
                billing_period, max_uses, uses, created_at, expires_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 0, $9, $10)
            ON CONFLICT (reseller_id)
            DO UPDATE SET
                link_id = EXCLUDED.link_id,
                token = EXCLUDED.token,
                url = EXCLUDED.url,
                price_cents = EXCLUDED.price_cents,
                tier = EXCLUDED.tier,
                billing_period = EXCLUDED.billing_period,
                max_uses = EXCLUDED.max_uses,
                uses = 0,
                created_at = EXCLUDED.created_at,
                expires_at = EXCLUDED.expires_at
            "#,
        )
        .bind(reseller_id)
        .bind(link_id)
        .bind(&token)
        .bind(&url)
        .bind(request.price_cents)
        .bind(&tier)
        .bind(&request.billing_period)
        .bind(max_uses)
        .bind(now)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to create reseller link: {e}"))?;

        Ok(ResellerLinkResponse {
            reseller_id: reseller_id.to_string(),
            link_id: link_id.to_string(),
            token,
            url,
            price_cents: request.price_cents,
            tier,
            billing_period: request.billing_period,
            max_uses,
            uses: 0,
            expires_at,
        })
    }

    pub async fn validate_link_token(&self, token: &str) -> Result<ResellerLinkClaims, String> {
        let claims = decode_link_token(token)?;
        let account = self
            .get_reseller_by_id(&claims.sub)
            .await
            .ok_or_else(|| "Reseller not found".to_string())?;
        if !account.approved {
            return Err("Reseller not approved".to_string());
        }
        let link = self
            .get_link(&claims.sub)
            .await
            .ok_or_else(|| "Reseller link not found".to_string())?;
        if link.link_id.to_string() != claims.link_id {
            return Err("Reseller link mismatch".to_string());
        }
        if link.uses >= link.max_uses {
            return Err("Reseller link has no remaining uses".to_string());
        }
        if let Some(expires_at) = link.expires_at {
            if Utc::now() > expires_at {
                return Err("Reseller link expired".to_string());
            }
        }
        let credits = self
            .get_credits(&claims.sub)
            .await
            .ok_or_else(|| "Reseller credits missing".to_string())?;
        let available_tier_licenses = credits
            .tier_credits
            .iter()
            .find(|entry| entry.tier == link.tier)
            .map(|entry| entry.available_licenses)
            .unwrap_or(0);
        if available_tier_licenses <= 0 {
            return Err("No reseller licenses available".to_string());
        }
        Ok(claims)
    }

    pub async fn list_sales(&self, reseller_id: &str) -> Vec<ResellerSale> {
        let rows = sqlx::query(
            r#"
            SELECT id, reseller_id, link_id, user_email, amount_cents, currency, sale_type,
                   payout_percent, payout_cents, subscription_id, created_at
            FROM reseller_sales
            WHERE reseller_id = $1
            ORDER BY created_at DESC, id ASC
            "#,
        )
        .bind(reseller_id)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        rows.into_iter().map(|row| sale_from_row(&row)).collect()
    }

    pub async fn list_all_sales(&self, limit: usize) -> Vec<ResellerSale> {
        let rows = sqlx::query(
            r#"
            SELECT id, reseller_id, link_id, user_email, amount_cents, currency, sale_type,
                   payout_percent, payout_cents, subscription_id, created_at
            FROM reseller_sales
            ORDER BY created_at DESC, id ASC
            LIMIT $1
            "#,
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        rows.into_iter().map(|row| sale_from_row(&row)).collect()
    }

    pub async fn record_subscription_payment(
        &self,
        reseller_id: &str,
        link_id: Option<Uuid>,
        amount_cents: i64,
        user_email: Option<String>,
        subscription_id: Option<String>,
    ) -> Result<(), String> {
        let is_initial = if let Some(sub_id) = subscription_id.as_deref() {
            self.mark_subscription_if_new(sub_id, reseller_id).await?
        } else {
            true
        };
        if is_initial {
            self.consume_credit(reseller_id, link_id).await?;
            self.record_sale(
                reseller_id,
                link_id,
                amount_cents,
                user_email,
                subscription_id,
                "initial",
                100,
            )
            .await?;
        } else {
            let percent = renewal_percent();
            self.record_sale(
                reseller_id,
                link_id,
                amount_cents,
                user_email,
                subscription_id,
                "renewal",
                percent,
            )
            .await?;
        }
        Ok(())
    }

    pub async fn record_one_time_payment(
        &self,
        reseller_id: &str,
        link_id: Option<Uuid>,
        amount_cents: i64,
        user_email: Option<String>,
        reference_id: &str,
    ) -> Result<(), String> {
        let inserted = self
            .mark_subscription_if_new(reference_id, reseller_id)
            .await?;
        if !inserted {
            return Ok(());
        }
        self.consume_credit(reseller_id, link_id).await?;
        self.record_sale(
            reseller_id,
            link_id,
            amount_cents,
            user_email,
            Some(reference_id.to_string()),
            "initial",
            100,
        )
        .await
    }

    async fn record_sale(
        &self,
        reseller_id: &str,
        link_id: Option<Uuid>,
        amount_cents: i64,
        user_email: Option<String>,
        subscription_id: Option<String>,
        sale_type: &str,
        payout_percent: i32,
    ) -> Result<(), String> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let payout_cents = amount_cents.saturating_mul(payout_percent as i64) / 100;
        sqlx::query(
            r#"
            INSERT INTO reseller_sales (
                id, reseller_id, link_id, user_email, amount_cents, currency,
                sale_type, payout_percent, payout_cents, subscription_id, created_at
            )
            VALUES ($1, $2, $3, $4, $5, 'usd', $6, $7, $8, $9, $10)
            "#,
        )
        .bind(id)
        .bind(reseller_id)
        .bind(link_id)
        .bind(user_email.clone())
        .bind(amount_cents)
        .bind(sale_type)
        .bind(payout_percent)
        .bind(payout_cents)
        .bind(subscription_id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to record reseller sale: {e}"))?;
        self.update_stats_after_sale(reseller_id, amount_cents, payout_cents, sale_type, now)
            .await?;
        Ok(())
    }

    async fn consume_credit(&self, reseller_id: &str, link_id: Option<Uuid>) -> Result<(), String> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let credits_row = sqlx::query(
            "SELECT available_licenses, used_licenses, tier_credits FROM reseller_credits WHERE reseller_id = $1 FOR UPDATE",
        )
        .bind(reseller_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
        .ok_or_else(|| "Reseller credits missing".to_string())?;
        let mut tier_credits = credits_row
            .try_get::<Option<SqlxJson<HashMap<String, TierCreditBalance>>>, _>("tier_credits")
            .ok()
            .flatten()
            .map(|value| value.0)
            .unwrap_or_else(|| {
                fallback_tier_credits_map(
                    credits_row.try_get("available_licenses").unwrap_or(0),
                    credits_row.try_get("used_licenses").unwrap_or(0),
                )
            });
        let mut consumed_tier: Option<String> = None;

        if let Some(link_id) = link_id {
            let link_row = sqlx::query(
                "SELECT uses, max_uses, tier FROM reseller_links WHERE reseller_id = $1 FOR UPDATE",
            )
            .bind(reseller_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?
            .ok_or_else(|| "Reseller link not found".to_string())?;
            let uses: i32 = link_row.try_get("uses").map_err(db_err)?;
            let max_uses: i32 = link_row.try_get("max_uses").map_err(db_err)?;
            consumed_tier = Some(normalize_reseller_tier(
                &link_row.try_get::<String, _>("tier").map_err(db_err)?,
            )?);
            if uses >= max_uses {
                tx.rollback().await.map_err(db_err)?;
                return Err("Reseller link has no remaining uses".to_string());
            }
            let current_link_id: Uuid =
                sqlx::query_scalar("SELECT link_id FROM reseller_links WHERE reseller_id = $1")
                    .bind(reseller_id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(db_err)?;
            if current_link_id != link_id {
                tx.rollback().await.map_err(db_err)?;
                return Err("Reseller link mismatch".to_string());
            }
            sqlx::query("UPDATE reseller_links SET uses = $1 WHERE reseller_id = $2")
                .bind(uses + 1)
                .bind(reseller_id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        let tier = consumed_tier.unwrap_or_else(|| "pro".to_string());
        let tier_balance = tier_credits.entry(tier).or_default();
        if tier_balance.available_licenses <= 0 {
            tx.rollback().await.map_err(db_err)?;
            return Err("No reseller licenses available".to_string());
        }
        tier_balance.available_licenses -= 1;
        tier_balance.used_licenses += 1;
        let (available_licenses, used_licenses) = summarize_tier_credits(&tier_credits);

        sqlx::query(
            "UPDATE reseller_credits SET available_licenses = $1, used_licenses = $2, tier_credits = $3, updated_at = $4 WHERE reseller_id = $5",
        )
        .bind(available_licenses)
        .bind(used_licenses)
        .bind(SqlxJson(tier_credits))
        .bind(Utc::now())
        .bind(reseller_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    async fn mark_subscription_if_new(
        &self,
        subscription_id: &str,
        reseller_id: &str,
    ) -> Result<bool, String> {
        let rows = sqlx::query(
            "INSERT INTO reseller_subscriptions (subscription_id, reseller_id, created_at) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        )
        .bind(subscription_id)
        .bind(reseller_id)
        .bind(Utc::now())
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to record reseller subscription: {e}"))?
        .rows_affected();
        Ok(rows > 0)
    }

    async fn update_stats_after_sale(
        &self,
        reseller_id: &str,
        amount_cents: i64,
        payout_cents: i64,
        sale_type: &str,
        sale_time: DateTime<Utc>,
    ) -> Result<(), String> {
        let account = self
            .get_reseller_by_id(reseller_id)
            .await
            .ok_or_else(|| "Reseller not found".to_string())?;
        let current = self.get_stats(reseller_id).await.unwrap_or(ResellerStats {
            reseller_id: reseller_id.to_string(),
            username: account.username.clone(),
            conversion_score: 0,
            total_sales_count: 0,
            initial_sales_count: 0,
            renewal_sales_count: 0,
            total_conversions: 0,
            total_sold_cents: 0,
            total_payout_cents: 0,
            total_licenses_purchased: 0,
            total_license_purchase_cents: 0,
            updated_at: sale_time,
            last_sale_at: None,
        });

        let is_initial = sale_type == "initial";
        let new_total_sales = current.total_sales_count.saturating_add(1);
        let new_initial_sales =
            current
                .initial_sales_count
                .saturating_add(if is_initial { 1 } else { 0 });
        let new_renewal_sales =
            current
                .renewal_sales_count
                .saturating_add(if is_initial { 0 } else { 1 });
        let new_total_conversions =
            current
                .total_conversions
                .saturating_add(if is_initial { 1 } else { 0 });
        let new_total_sold = current.total_sold_cents.saturating_add(amount_cents);
        let new_total_payout = current.total_payout_cents.saturating_add(payout_cents);
        let new_score =
            calculate_conversion_score(new_total_conversions, new_renewal_sales, new_total_sold);

        sqlx::query(
            r#"
            UPDATE reseller_stats
            SET username = $1,
                conversion_score = $2,
                total_sales_count = $3,
                initial_sales_count = $4,
                renewal_sales_count = $5,
                total_conversions = $6,
                total_sold_cents = $7,
                total_payout_cents = $8,
                updated_at = $9,
                last_sale_at = $10
            WHERE reseller_id = $11
            "#,
        )
        .bind(account.username)
        .bind(new_score)
        .bind(new_total_sales)
        .bind(new_initial_sales)
        .bind(new_renewal_sales)
        .bind(new_total_conversions)
        .bind(new_total_sold)
        .bind(new_total_payout)
        .bind(sale_time)
        .bind(Some(sale_time))
        .bind(reseller_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update reseller stats: {e}"))?;
        Ok(())
    }

    /// Self-service performance analytics for a single reseller, graphable on the
    /// reseller earnings page. Sourced from this reseller's `reseller_sales` and
    /// `reseller_subscriptions`, joined to `users.tier` by buyer email.
    /// - signups = distinct buyers (sales with a user_email);
    /// - conversions / active_subscriptions = those buyers currently paying
    ///   (`tier > 0 AND is_active = TRUE`), matching admin analytics' definition;
    /// - revenue_cents = REAL summed `reseller_sales.amount_cents` (not an estimate);
    /// - tier_breakdown = current tier distribution of buyers who bought from this reseller.
    pub async fn get_analytics(&self, reseller_id: &str) -> ResellerAnalytics {
        // Real revenue from this reseller's recorded sales.
        let revenue_cents: i64 = sqlx::query_scalar::<_, Option<i64>>(
            "SELECT SUM(amount_cents) FROM reseller_sales WHERE reseller_id = $1",
        )
        .bind(reseller_id)
        .fetch_one(&self.pool)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);

        // Distinct buyers (signups) and how many are currently paying (conversions).
        let totals_row = sqlx::query(
            r#"
            WITH buyers AS (
                SELECT DISTINCT LOWER(user_email) AS email
                FROM reseller_sales
                WHERE reseller_id = $1 AND user_email IS NOT NULL AND user_email <> ''
            )
            SELECT
                COUNT(*)::BIGINT AS signups,
                COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT AS conversions
            FROM buyers b
            LEFT JOIN users u ON LOWER(u.email) = b.email
            "#,
        )
        .bind(reseller_id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let signups: i64 = totals_row
            .as_ref()
            .and_then(|r| r.try_get("signups").ok())
            .unwrap_or(0);
        let conversions: i64 = totals_row
            .as_ref()
            .and_then(|r| r.try_get("conversions").ok())
            .unwrap_or(0);
        let conversion_rate = if signups > 0 {
            conversions as f64 / signups as f64
        } else {
            0.0
        };

        let totals = ResellerAnalyticsTotals {
            signups,
            conversions,
            active_subscriptions: conversions,
            conversion_rate,
            revenue_cents,
        };

        // Current tier distribution of this reseller's (paying) buyers.
        let tier_rows = sqlx::query(
            r#"
            WITH buyers AS (
                SELECT DISTINCT LOWER(user_email) AS email
                FROM reseller_sales
                WHERE reseller_id = $1 AND user_email IS NOT NULL AND user_email <> ''
            )
            SELECT u.tier AS tier, COUNT(*)::BIGINT AS customers
            FROM buyers b
            JOIN users u ON LOWER(u.email) = b.email
            WHERE u.tier > 0 AND u.is_active = TRUE
            GROUP BY u.tier
            ORDER BY u.tier
            "#,
        )
        .bind(reseller_id)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let tier_breakdown = tier_rows
            .into_iter()
            .map(|row| {
                let tier: i32 = row.try_get("tier").unwrap_or(0);
                ResellerAnalyticsTierBreakdown {
                    tier,
                    label: reseller_tier_label(tier).to_string(),
                    customers: row.try_get("customers").unwrap_or(0),
                }
            })
            .collect();

        // Monthly series: signups bucketed by sale month; conversions = sales in that
        // month made to buyers who are currently paying (best-effort, no per-sale
        // subscription-status timestamp exists).
        let monthly_rows = sqlx::query(
            r#"
            SELECT
                to_char(s.created_at, 'YYYY-MM') AS m,
                COUNT(DISTINCT LOWER(s.user_email))::BIGINT AS signups,
                COUNT(DISTINCT LOWER(s.user_email))
                    FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT AS conversions
            FROM reseller_sales s
            LEFT JOIN users u ON LOWER(u.email) = LOWER(s.user_email)
            WHERE s.reseller_id = $1 AND s.user_email IS NOT NULL AND s.user_email <> ''
            GROUP BY m
            "#,
        )
        .bind(reseller_id)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut by_month: HashMap<String, (i64, i64)> = HashMap::new();
        for row in monthly_rows {
            let m: String = row.try_get("m").unwrap_or_default();
            let s: i64 = row.try_get("signups").unwrap_or(0);
            let c: i64 = row.try_get("conversions").unwrap_or(0);
            by_month.insert(m, (s, c));
        }
        let monthly = reseller_zero_filled_months(12)
            .into_iter()
            .map(|month| {
                let (signups, conversions) = by_month.get(&month).copied().unwrap_or((0, 0));
                ResellerAnalyticsMonthlyPoint {
                    month,
                    signups,
                    conversions,
                }
            })
            .collect();

        ResellerAnalytics {
            totals,
            monthly,
            tier_breakdown,
        }
    }
}

fn reseller_tier_label(tier: i32) -> &'static str {
    match tier {
        0 => "Free",
        1 => "Basic",
        2 => "Pro",
        3 => "Advanced",
        4 => "VIP",
        5 => "Fund",
        6 => "Enterprise",
        _ => "Unknown",
    }
}

/// Last `n` calendar months as `YYYY-MM`, ascending, ending with the current month.
fn reseller_zero_filled_months(n: usize) -> Vec<String> {
    let now = Utc::now();
    let mut year = now.format("%Y").to_string().parse::<i32>().unwrap_or(1970);
    let mut month = now.format("%m").to_string().parse::<i32>().unwrap_or(1);
    let mut out: Vec<String> = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(format!("{year:04}-{month:02}"));
        month -= 1;
        if month == 0 {
            month = 12;
            year -= 1;
        }
    }
    out.reverse();
    out
}

fn db_err<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

fn account_from_row(row: &sqlx::postgres::PgRow) -> ResellerAccount {
    ResellerAccount {
        reseller_id: row.try_get("reseller_id").unwrap_or_default(),
        username: row.try_get("username").unwrap_or_default(),
        email: row.try_get("email").unwrap_or_default(),
        approved: row.try_get("approved").unwrap_or(false),
        created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
        approved_at: row.try_get("approved_at").ok(),
        notes: row.try_get("notes").ok().flatten(),
        rejection_reason: row.try_get("rejection_reason").ok().flatten(),
    }
}

fn stats_from_row(row: &sqlx::postgres::PgRow) -> ResellerStats {
    ResellerStats {
        reseller_id: row.try_get("reseller_id").unwrap_or_default(),
        username: row.try_get("username").unwrap_or_default(),
        conversion_score: row.try_get("conversion_score").unwrap_or(0),
        total_sales_count: row.try_get("total_sales_count").unwrap_or(0),
        initial_sales_count: row.try_get("initial_sales_count").unwrap_or(0),
        renewal_sales_count: row.try_get("renewal_sales_count").unwrap_or(0),
        total_conversions: row.try_get("total_conversions").unwrap_or(0),
        total_sold_cents: row.try_get("total_sold_cents").unwrap_or(0),
        total_payout_cents: row.try_get("total_payout_cents").unwrap_or(0),
        total_licenses_purchased: row.try_get("total_licenses_purchased").unwrap_or(0),
        total_license_purchase_cents: row.try_get("total_license_purchase_cents").unwrap_or(0),
        updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
        last_sale_at: row.try_get("last_sale_at").ok(),
    }
}

fn link_from_row(row: &sqlx::postgres::PgRow) -> ResellerLink {
    ResellerLink {
        reseller_id: row.try_get("reseller_id").unwrap_or_default(),
        link_id: row.try_get("link_id").unwrap_or_else(|_| Uuid::nil()),
        token: row.try_get("token").unwrap_or_default(),
        url: row.try_get("url").unwrap_or_default(),
        price_cents: row.try_get("price_cents").unwrap_or(0),
        tier: row.try_get("tier").unwrap_or_default(),
        billing_period: row.try_get("billing_period").unwrap_or_default(),
        max_uses: row.try_get("max_uses").unwrap_or(0),
        uses: row.try_get("uses").unwrap_or(0),
        created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
        expires_at: row.try_get("expires_at").ok(),
    }
}

fn sale_from_row(row: &sqlx::postgres::PgRow) -> ResellerSale {
    ResellerSale {
        id: row.try_get("id").unwrap_or_else(|_| Uuid::nil()),
        reseller_id: row.try_get("reseller_id").unwrap_or_default(),
        link_id: row.try_get("link_id").ok(),
        user_email: row.try_get("user_email").ok(),
        amount_cents: row.try_get("amount_cents").unwrap_or(0),
        currency: row
            .try_get("currency")
            .unwrap_or_else(|_| "usd".to_string()),
        sale_type: row.try_get("sale_type").unwrap_or_default(),
        payout_percent: row.try_get("payout_percent").unwrap_or(0),
        payout_cents: row.try_get("payout_cents").unwrap_or(0),
        subscription_id: row.try_get("subscription_id").ok(),
        created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
    }
}

fn sign_link_token(claims: ResellerLinkClaims) -> Result<String, String> {
    let secret = read_reseller_secret()?;
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_ref()),
    )
    .map_err(|e| format!("Failed to sign reseller token: {e}"))
}

fn decode_link_token(token: &str) -> Result<ResellerLinkClaims, String> {
    let secret = read_reseller_secret()?;
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[link_issuer()]);
    let data = decode::<ResellerLinkClaims>(
        token,
        &DecodingKey::from_secret(secret.as_ref()),
        &validation,
    )
    .map_err(|_| "Invalid reseller token".to_string())?;
    Ok(data.claims)
}

fn read_reseller_secret() -> Result<String, String> {
    let value = std::env::var("RESELLER_LINK_SECRET")
        .map_err(|_| "RESELLER_LINK_SECRET must be set".to_string())?;
    if value.len() < 32 {
        return Err("RESELLER_LINK_SECRET must be at least 32 characters".to_string());
    }
    Ok(value)
}

fn link_issuer() -> String {
    std::env::var("RESELLER_LINK_ISSUER").unwrap_or_else(|_| "epochalquant".to_string())
}

fn renewal_percent() -> i32 {
    std::env::var("RESELLER_RENEWAL_PERCENT")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .filter(|v| *v > 0 && *v <= 100)
        .unwrap_or(70)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct TierCreditBalance {
    available_licenses: i32,
    used_licenses: i32,
}

fn reseller_license_tiers() -> &'static [&'static str] {
    &["basic", "pro", "advanced", "vip", "fund", "enterprise"]
}

fn default_base_license_price_cents() -> i64 {
    std::env::var("RESELLER_LICENSE_PRICE_CENTS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(3470)
}

fn default_discount_tiers() -> Vec<ResellerDiscountTier> {
    let tiers = std::env::var("RESELLER_BULK_DISCOUNT_TIERS")
        // Resellers pre-purchase inventory and carry the sales/support burden.
        // Their entry margin must exceed the direct affiliate's 60% commission.
        .unwrap_or_else(|_| "1:70,5:72,10:75,25:78,50:80".to_string());
    let mut parsed = Vec::new();
    for entry in tiers.split(',') {
        let mut parts = entry.trim().split(':');
        let threshold = parts.next().and_then(|v| v.trim().parse::<i32>().ok());
        let discount = parts.next().and_then(|v| v.trim().parse::<i32>().ok());
        if let (Some(threshold), Some(discount)) = (threshold, discount) {
            if threshold > 0 && (0..=100).contains(&discount) {
                parsed.push(ResellerDiscountTier {
                    min_quantity: threshold,
                    discount_percent: discount,
                });
            }
        }
    }
    if parsed.is_empty() {
        vec![
            ResellerDiscountTier {
                min_quantity: 1,
                discount_percent: 70,
            },
            ResellerDiscountTier {
                min_quantity: 5,
                discount_percent: 72,
            },
            ResellerDiscountTier {
                min_quantity: 10,
                discount_percent: 75,
            },
            ResellerDiscountTier {
                min_quantity: 25,
                discount_percent: 78,
            },
            ResellerDiscountTier {
                min_quantity: 50,
                discount_percent: 80,
            },
        ]
    } else {
        parsed.sort_by_key(|tier| tier.min_quantity);
        parsed
    }
}

fn validate_discount_tiers(tiers: &[ResellerDiscountTier]) -> Result<(), String> {
    if tiers.is_empty() {
        return Err("discount_tiers cannot be empty".to_string());
    }
    for tier in tiers {
        if tier.min_quantity <= 0 {
            return Err("discount tier min_quantity must be greater than zero".to_string());
        }
        if !(0..=100).contains(&tier.discount_percent) {
            return Err("discount tier discount_percent must be between 0 and 100".to_string());
        }
    }
    Ok(())
}

fn default_tier_pricing() -> Vec<ResellerTierPricing> {
    let default_discounts = default_discount_tiers();
    reseller_license_tiers()
        .iter()
        .map(|tier| ResellerTierPricing {
            tier: (*tier).to_string(),
            base_license_price_cents: default_base_price_for_tier(tier),
            discount_tiers: default_discounts.clone(),
        })
        .collect()
}

fn legacy_tier_pricing_from_base(
    legacy_base_license_price_cents: i64,
    discount_tiers: &[ResellerDiscountTier],
) -> Vec<ResellerTierPricing> {
    reseller_license_tiers()
        .iter()
        .map(|tier| ResellerTierPricing {
            tier: (*tier).to_string(),
            base_license_price_cents: if *tier == "pro" {
                legacy_base_license_price_cents
            } else {
                default_base_price_for_tier(tier)
            },
            discount_tiers: discount_tiers.to_vec(),
        })
        .collect()
}

fn default_base_price_for_tier(tier: &str) -> i64 {
    match tier {
        "basic" => 1470,
        "pro" => 3470,
        "advanced" => 6970,
        "vip" => 9970,
        "fund" => 16970,
        "enterprise" => 0,
        _ => default_base_license_price_cents(),
    }
}

fn validate_tier_pricing(tier_pricing: &[ResellerTierPricing]) -> Result<(), String> {
    if tier_pricing.is_empty() {
        return Err("tier_pricing cannot be empty".to_string());
    }
    for entry in tier_pricing {
        normalize_reseller_tier(&entry.tier)?;
        if entry.base_license_price_cents <= 0 {
            return Err(format!(
                "base_license_price_cents must be greater than zero for tier {}",
                entry.tier
            ));
        }
        validate_discount_tiers(&entry.discount_tiers)?;
    }
    Ok(())
}

fn normalize_reseller_tier(raw: &str) -> Result<String, String> {
    let tier = raw.trim().to_lowercase();
    if reseller_license_tiers()
        .iter()
        .any(|known| *known == tier.as_str())
    {
        Ok(tier)
    } else {
        Err(format!("Unsupported reseller tier '{}'", raw.trim()))
    }
}

fn fallback_tier_credits_map(
    available_licenses: i32,
    used_licenses: i32,
) -> HashMap<String, TierCreditBalance> {
    let mut map = HashMap::new();
    if available_licenses > 0 || used_licenses > 0 {
        map.insert(
            "pro".to_string(),
            TierCreditBalance {
                available_licenses,
                used_licenses,
            },
        );
    }
    map
}

fn tier_credit_rows_from_map(
    balances: &HashMap<String, TierCreditBalance>,
) -> Vec<ResellerTierCredits> {
    let mut rows = balances
        .iter()
        .map(|(tier, balance)| ResellerTierCredits {
            tier: tier.clone(),
            available_licenses: balance.available_licenses,
            used_licenses: balance.used_licenses,
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.tier.cmp(&b.tier));
    rows
}

fn tier_credits_map_from_rows(rows: &[ResellerTierCredits]) -> HashMap<String, TierCreditBalance> {
    rows.iter()
        .map(|row| {
            (
                row.tier.clone(),
                TierCreditBalance {
                    available_licenses: row.available_licenses,
                    used_licenses: row.used_licenses,
                },
            )
        })
        .collect()
}

fn summarize_tier_credits(balances: &HashMap<String, TierCreditBalance>) -> (i32, i32) {
    balances
        .values()
        .fold((0, 0), |(available, used), balance| {
            (
                available.saturating_add(balance.available_licenses),
                used.saturating_add(balance.used_licenses),
            )
        })
}

fn normalize_optional_wallet(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn is_valid_email(email: &str) -> bool {
    let email = email.trim();
    if email.len() > 254 {
        return false;
    }
    let mut parts = email.split('@');
    let local = match parts.next() {
        Some(part) if !part.is_empty() && part.len() <= 64 => part,
        _ => return false,
    };
    let domain = match parts.next() {
        Some(part) if !part.is_empty() => part,
        _ => return false,
    };
    if parts.next().is_some() {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    !email.chars().any(|c| c.is_whitespace())
}

fn discount_percent_for_quantity(quantity: i32, tiers: &[ResellerDiscountTier]) -> i32 {
    let mut best = 0;
    for tier in tiers {
        if quantity >= tier.min_quantity {
            best = best.max(tier.discount_percent);
        }
    }
    best
}

fn calculate_conversion_score(
    total_conversions: i64,
    renewal_sales_count: i64,
    total_sold_cents: i64,
) -> i32 {
    let conversions_component = total_conversions.saturating_mul(100);
    let renewals_component = renewal_sales_count.saturating_mul(30);
    let volume_component = total_sold_cents / 1_000;
    let raw = conversions_component
        .saturating_add(renewals_component)
        .saturating_add(volume_component);
    if raw > i32::MAX as i64 {
        i32::MAX
    } else if raw < i32::MIN as i64 {
        i32::MIN
    } else {
        raw as i32
    }
}

async fn initialize_schema(pool: &PgPool) -> Result<(), String> {
    let _ = postgres::try_enable_pg_stat_statements(pool).await;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_accounts (
            reseller_id TEXT PRIMARY KEY,
            email TEXT NOT NULL UNIQUE,
            username TEXT NOT NULL,
            approved BOOLEAN NOT NULL DEFAULT FALSE,
            created_at TIMESTAMPTZ NOT NULL,
            approved_at TIMESTAMPTZ,
            notes TEXT
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    // Backfill: rejection_reason column for the lifecycle (pending/approved/rejected).
    // Idempotent on existing deployments.
    sqlx::query("ALTER TABLE reseller_accounts ADD COLUMN IF NOT EXISTS rejection_reason TEXT")
        .execute(pool)
        .await
        .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_credits (
            reseller_id TEXT PRIMARY KEY REFERENCES reseller_accounts(reseller_id) ON DELETE CASCADE,
            available_licenses INTEGER NOT NULL DEFAULT 0,
            used_licenses INTEGER NOT NULL DEFAULT 0,
            tier_credits JSONB NOT NULL DEFAULT '{}'::jsonb,
            updated_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_stats (
            reseller_id TEXT PRIMARY KEY REFERENCES reseller_accounts(reseller_id) ON DELETE CASCADE,
            username TEXT NOT NULL,
            conversion_score INTEGER NOT NULL DEFAULT 0,
            total_sales_count BIGINT NOT NULL DEFAULT 0,
            initial_sales_count BIGINT NOT NULL DEFAULT 0,
            renewal_sales_count BIGINT NOT NULL DEFAULT 0,
            total_conversions BIGINT NOT NULL DEFAULT 0,
            total_sold_cents BIGINT NOT NULL DEFAULT 0,
            total_payout_cents BIGINT NOT NULL DEFAULT 0,
            total_licenses_purchased INTEGER NOT NULL DEFAULT 0,
            total_license_purchase_cents BIGINT NOT NULL DEFAULT 0,
            updated_at TIMESTAMPTZ NOT NULL,
            last_sale_at TIMESTAMPTZ
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_whitelist (
            email TEXT PRIMARY KEY,
            crypto_wallet TEXT,
            email_verified BOOLEAN NOT NULL DEFAULT FALSE,
            wallet_verified BOOLEAN NOT NULL DEFAULT FALSE,
            created_at TIMESTAMPTZ NOT NULL,
            updated_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_pricing_config (
            config_id TEXT PRIMARY KEY,
            base_license_price_cents BIGINT NOT NULL,
            discount_tiers JSONB NOT NULL,
            tier_pricing JSONB,
            updated_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_purchases (
            id UUID PRIMARY KEY,
            reseller_id TEXT NOT NULL REFERENCES reseller_accounts(reseller_id) ON DELETE CASCADE,
            tier TEXT NOT NULL DEFAULT 'pro',
            quantity INTEGER NOT NULL,
            unit_price_cents BIGINT NOT NULL,
            discount_percent INTEGER NOT NULL,
            subtotal_cents BIGINT NOT NULL,
            discount_cents BIGINT NOT NULL,
            total_cents BIGINT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_purchase_sessions (
            session_id TEXT PRIMARY KEY,
            reseller_id TEXT NOT NULL REFERENCES reseller_accounts(reseller_id) ON DELETE CASCADE,
            tier TEXT NOT NULL DEFAULT 'pro',
            quantity INTEGER NOT NULL,
            unit_price_cents BIGINT NOT NULL,
            discount_percent INTEGER NOT NULL,
            subtotal_cents BIGINT NOT NULL,
            discount_cents BIGINT NOT NULL,
            total_cents BIGINT NOT NULL,
            status TEXT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL,
            updated_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_processed_checkout_sessions (
            session_id TEXT PRIMARY KEY,
            processed_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_links (
            reseller_id TEXT PRIMARY KEY REFERENCES reseller_accounts(reseller_id) ON DELETE CASCADE,
            link_id UUID NOT NULL,
            token TEXT NOT NULL,
            url TEXT NOT NULL,
            price_cents BIGINT NOT NULL,
            tier TEXT NOT NULL,
            billing_period TEXT NOT NULL,
            max_uses INTEGER NOT NULL,
            uses INTEGER NOT NULL DEFAULT 0,
            created_at TIMESTAMPTZ NOT NULL,
            expires_at TIMESTAMPTZ
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_sales (
            id UUID PRIMARY KEY,
            reseller_id TEXT NOT NULL REFERENCES reseller_accounts(reseller_id) ON DELETE CASCADE,
            link_id UUID,
            user_email TEXT,
            amount_cents BIGINT NOT NULL,
            currency TEXT NOT NULL,
            sale_type TEXT NOT NULL,
            payout_percent INTEGER NOT NULL,
            payout_cents BIGINT NOT NULL,
            subscription_id TEXT,
            created_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS reseller_subscriptions (
            subscription_id TEXT PRIMARY KEY,
            reseller_id TEXT NOT NULL REFERENCES reseller_accounts(reseller_id) ON DELETE CASCADE,
            created_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        "ALTER TABLE reseller_credits ADD COLUMN IF NOT EXISTS tier_credits JSONB NOT NULL DEFAULT '{}'::jsonb",
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query("ALTER TABLE reseller_pricing_config ADD COLUMN IF NOT EXISTS tier_pricing JSONB")
        .execute(pool)
        .await
        .map_err(db_err)?;
    sqlx::query(
        "ALTER TABLE reseller_purchases ADD COLUMN IF NOT EXISTS tier TEXT NOT NULL DEFAULT 'pro'",
    )
    .execute(pool)
    .await
    .map_err(db_err)?;
    sqlx::query(
        "ALTER TABLE reseller_purchase_sessions ADD COLUMN IF NOT EXISTS tier TEXT NOT NULL DEFAULT 'pro'",
    )
    .execute(pool)
    .await
    .map_err(db_err)?;

    sqlx::query("CREATE INDEX IF NOT EXISTS reseller_sales_reseller_created_idx ON reseller_sales(reseller_id, created_at DESC)")
        .execute(pool)
        .await
        .map_err(db_err)?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS reseller_sales_created_idx ON reseller_sales(created_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(db_err)?;

    let default_config = ResellerPricingConfig {
        tier_pricing: default_tier_pricing(),
        updated_at: Utc::now(),
    };
    sqlx::query(
        r#"
        INSERT INTO reseller_pricing_config (config_id, base_license_price_cents, discount_tiers, tier_pricing, updated_at)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (config_id) DO NOTHING
        "#,
    )
    .bind(RESELLER_PRICING_CONFIG_ID)
    .bind(default_base_license_price_cents())
    .bind(SqlxJson(default_discount_tiers()))
    .bind(SqlxJson(default_config.tier_pricing.clone()))
    .bind(default_config.updated_at)
    .execute(pool)
    .await
    .map_err(db_err)?;
    Ok(())
}
