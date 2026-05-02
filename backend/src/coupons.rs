use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use thiserror::Error;

use crate::shared::postgres;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Coupon {
    pub code: String,
    pub discount_percent: i32,
    pub active: bool,
    #[serde(default)]
    pub valid_until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub max_redemptions: Option<i32>,
    #[serde(default)]
    pub times_redeemed: i32,
    #[serde(default)]
    pub allowed_tiers: Vec<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CouponUpsertRequest {
    pub code: String,
    pub discount_percent: i32,
    pub active: Option<bool>,
    #[serde(default)]
    pub valid_until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub max_redemptions: Option<i32>,
    #[serde(default)]
    pub allowed_tiers: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CouponUpdateRequest {
    pub discount_percent: Option<i32>,
    pub active: Option<bool>,
    /// Three-state: missing → keep, `Some(Some(_))` → set, `Some(None)` → clear.
    #[serde(default, deserialize_with = "deserialize_optional_field")]
    pub valid_until: Option<Option<DateTime<Utc>>>,
    #[serde(default, deserialize_with = "deserialize_optional_field")]
    pub max_redemptions: Option<Option<i32>>,
    #[serde(default)]
    pub allowed_tiers: Option<Vec<String>>,
}

fn deserialize_optional_field<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Error)]
pub enum CouponError {
    #[error("database error: {0}")]
    Database(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found")]
    NotFound,
    #[error("coupon expired")]
    Expired,
    #[error("redemption limit reached")]
    RedemptionLimitReached,
    #[error("coupon not valid for tier")]
    TierNotAllowed,
}

#[derive(Clone)]
pub struct CouponService {
    pool: PgPool,
}

impl CouponService {
    pub async fn new_from_env() -> Result<Self, CouponError> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env()
            .map_err(|_| CouponError::Database("POSTGRES_DATABASE_URL is required".into()))?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;
        initialize_schema(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn list_coupons(&self) -> Result<Vec<Coupon>, CouponError> {
        let rows = sqlx::query(
            r#"
            SELECT code, discount_percent, active, valid_until, max_redemptions,
                   times_redeemed, allowed_tiers, created_at, updated_at
            FROM coupons
            ORDER BY created_at DESC, code ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(coupon_from_row).collect())
    }

    pub async fn get_coupon(&self, code: &str) -> Result<Option<Coupon>, CouponError> {
        let normalized_code = code.trim().to_uppercase();
        let row = sqlx::query(
            r#"
            SELECT code, discount_percent, active, valid_until, max_redemptions,
                   times_redeemed, allowed_tiers, created_at, updated_at
            FROM coupons
            WHERE code = $1
            "#,
        )
        .bind(normalized_code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;
        Ok(row.map(coupon_from_row))
    }

    pub async fn upsert_coupon(
        &self,
        code: &str,
        discount_percent: i32,
        active: bool,
        valid_until: Option<DateTime<Utc>>,
        max_redemptions: Option<i32>,
        allowed_tiers: Vec<String>,
    ) -> Result<Coupon, CouponError> {
        validate_discount(discount_percent)?;
        validate_max_redemptions(max_redemptions)?;
        let normalized_code = code.trim().to_uppercase();
        if normalized_code.is_empty() {
            return Err(CouponError::Validation("code is required".into()));
        }
        let normalized_tiers = normalize_tiers(allowed_tiers);

        sqlx::query(
            r#"
            INSERT INTO coupons (
                code, discount_percent, active, valid_until, max_redemptions,
                allowed_tiers, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())
            ON CONFLICT (code)
            DO UPDATE SET
                discount_percent = EXCLUDED.discount_percent,
                active = EXCLUDED.active,
                valid_until = EXCLUDED.valid_until,
                max_redemptions = EXCLUDED.max_redemptions,
                allowed_tiers = EXCLUDED.allowed_tiers,
                updated_at = NOW()
            "#,
        )
        .bind(&normalized_code)
        .bind(discount_percent)
        .bind(active)
        .bind(valid_until)
        .bind(max_redemptions)
        .bind(&normalized_tiers)
        .execute(&self.pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;

        self.get_coupon(&normalized_code)
            .await?
            .ok_or_else(|| CouponError::Database("coupon write failed".into()))
    }

    pub async fn update_coupon(
        &self,
        code: &str,
        discount_percent: Option<i32>,
        active: Option<bool>,
        valid_until: Option<Option<DateTime<Utc>>>,
        max_redemptions: Option<Option<i32>>,
        allowed_tiers: Option<Vec<String>>,
    ) -> Result<Coupon, CouponError> {
        let current = self.get_coupon(code).await?.ok_or(CouponError::NotFound)?;
        let new_discount = discount_percent.unwrap_or(current.discount_percent);
        let new_active = active.unwrap_or(current.active);
        let new_valid_until = match valid_until {
            Some(value) => value,
            None => current.valid_until,
        };
        let new_max_redemptions = match max_redemptions {
            Some(value) => value,
            None => current.max_redemptions,
        };
        let new_allowed_tiers = allowed_tiers.unwrap_or(current.allowed_tiers);
        self.upsert_coupon(
            &current.code,
            new_discount,
            new_active,
            new_valid_until,
            new_max_redemptions,
            new_allowed_tiers,
        )
        .await
    }

    pub async fn delete_coupon(&self, code: &str) -> Result<(), CouponError> {
        let _deleted = sqlx::query("DELETE FROM coupons WHERE code = $1")
            .bind(code.trim().to_uppercase())
            .execute(&self.pool)
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;
        Ok(())
    }

    /// Atomically increments `times_redeemed` and returns the new value.
    /// Returns `RedemptionLimitReached` if a cap is set and would be exceeded.
    /// Used by non-Stripe payment paths only — Stripe enforces its own counter.
    pub async fn record_redemption(&self, code: &str) -> Result<i32, CouponError> {
        let normalized_code = code.trim().to_uppercase();
        let row = sqlx::query(
            r#"
            UPDATE coupons
            SET times_redeemed = times_redeemed + 1,
                updated_at = NOW()
            WHERE code = $1
              AND (max_redemptions IS NULL OR times_redeemed < max_redemptions)
            RETURNING times_redeemed
            "#,
        )
        .bind(&normalized_code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;

        match row {
            Some(row) => Ok(row.try_get::<i32, _>("times_redeemed").unwrap_or_default()),
            None => {
                // Distinguish "missing" from "cap reached".
                match self.get_coupon(&normalized_code).await? {
                    None => Err(CouponError::NotFound),
                    Some(_) => Err(CouponError::RedemptionLimitReached),
                }
            }
        }
    }
}

/// Verifies a coupon is currently usable for a given tier. Independent of the
/// Stripe-side enforcement so non-Stripe payment paths can reject before
/// charging the user.
pub fn validate_coupon_usage(coupon: &Coupon, tier: &str) -> Result<(), CouponError> {
    if !coupon.active {
        return Err(CouponError::Validation("coupon is inactive".into()));
    }
    if let Some(valid_until) = coupon.valid_until {
        if valid_until <= Utc::now() {
            return Err(CouponError::Expired);
        }
    }
    if let Some(max) = coupon.max_redemptions {
        if coupon.times_redeemed >= max {
            return Err(CouponError::RedemptionLimitReached);
        }
    }
    if !coupon.allowed_tiers.is_empty() {
        let tier_norm = tier.trim().to_lowercase();
        if !coupon
            .allowed_tiers
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&tier_norm))
        {
            return Err(CouponError::TierNotAllowed);
        }
    }
    Ok(())
}

fn coupon_from_row(row: sqlx::postgres::PgRow) -> Coupon {
    Coupon {
        code: row.try_get("code").unwrap_or_default(),
        discount_percent: row.try_get("discount_percent").unwrap_or_default(),
        active: row.try_get("active").unwrap_or(false),
        valid_until: row.try_get("valid_until").unwrap_or(None),
        max_redemptions: row.try_get("max_redemptions").unwrap_or(None),
        times_redeemed: row.try_get("times_redeemed").unwrap_or(0),
        allowed_tiers: row
            .try_get::<Option<Vec<String>>, _>("allowed_tiers")
            .ok()
            .flatten()
            .unwrap_or_default(),
        created_at: row.try_get("created_at").unwrap_or(None),
        updated_at: row.try_get("updated_at").unwrap_or(None),
    }
}

fn validate_discount(discount_percent: i32) -> Result<(), CouponError> {
    if !(1..=100).contains(&discount_percent) {
        return Err(CouponError::Validation(
            "discount_percent must be between 1 and 100".into(),
        ));
    }
    Ok(())
}

fn validate_max_redemptions(max_redemptions: Option<i32>) -> Result<(), CouponError> {
    if let Some(value) = max_redemptions {
        if value < 1 {
            return Err(CouponError::Validation(
                "max_redemptions must be at least 1".into(),
            ));
        }
    }
    Ok(())
}

fn normalize_tiers(tiers: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = tiers
        .into_iter()
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    out.sort();
    out.dedup();
    out
}

async fn initialize_schema(pool: &PgPool) -> Result<(), CouponError> {
    let _ = postgres::try_enable_pg_stat_statements(pool).await;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS coupons (
            code TEXT PRIMARY KEY,
            discount_percent INTEGER NOT NULL,
            active BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| CouponError::Database(e.to_string()))?;

    // Forward-compatible additions for older deployments. NULL defaults preserve
    // existing rows ("no expiry", "unlimited redemptions", "all tiers").
    for stmt in [
        "ALTER TABLE coupons ADD COLUMN IF NOT EXISTS valid_until TIMESTAMPTZ",
        "ALTER TABLE coupons ADD COLUMN IF NOT EXISTS max_redemptions INTEGER",
        "ALTER TABLE coupons ADD COLUMN IF NOT EXISTS times_redeemed INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE coupons ADD COLUMN IF NOT EXISTS allowed_tiers TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[]",
    ] {
        sqlx::query(stmt)
            .execute(pool)
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;
    }

    sqlx::query("CREATE INDEX IF NOT EXISTS coupons_created_idx ON coupons(created_at DESC)")
        .execute(pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;
    Ok(())
}
