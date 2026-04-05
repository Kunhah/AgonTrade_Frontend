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
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CouponUpsertRequest {
    pub code: String,
    pub discount_percent: i32,
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CouponUpdateRequest {
    pub discount_percent: Option<i32>,
    pub active: Option<bool>,
}

#[derive(Debug, Error)]
pub enum CouponError {
    #[error("database error: {0}")]
    Database(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found")]
    NotFound,
}

#[derive(Clone)]
pub struct CouponService {
    pool: PgPool,
}

impl CouponService {
    pub async fn new_from_env() -> Result<Self, CouponError> {
        dotenvy::dotenv().ok();
        let database_url = std::env::var("POSTGRES_DATABASE_URL")
            .or_else(|_| std::env::var("DATABASE_URL"))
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
            SELECT code, discount_percent, active, created_at, updated_at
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
            SELECT code, discount_percent, active, created_at, updated_at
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
    ) -> Result<Coupon, CouponError> {
        validate_discount(discount_percent)?;
        let normalized_code = code.trim().to_uppercase();
        if normalized_code.is_empty() {
            return Err(CouponError::Validation("code is required".into()));
        }

        sqlx::query(
            r#"
            INSERT INTO coupons (code, discount_percent, active, created_at, updated_at)
            VALUES ($1, $2, $3, NOW(), NOW())
            ON CONFLICT (code)
            DO UPDATE SET
                discount_percent = EXCLUDED.discount_percent,
                active = EXCLUDED.active,
                updated_at = NOW()
            "#,
        )
        .bind(&normalized_code)
        .bind(discount_percent)
        .bind(active)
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
    ) -> Result<Coupon, CouponError> {
        let current = self.get_coupon(code).await?.ok_or(CouponError::NotFound)?;
        let new_discount = discount_percent.unwrap_or(current.discount_percent);
        let new_active = active.unwrap_or(current.active);
        self.upsert_coupon(&current.code, new_discount, new_active).await
    }

    pub async fn delete_coupon(&self, code: &str) -> Result<(), CouponError> {
        let _deleted = sqlx::query("DELETE FROM coupons WHERE code = $1")
            .bind(code.trim().to_uppercase())
            .execute(&self.pool)
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;
        Ok(())
    }
}

fn coupon_from_row(row: sqlx::postgres::PgRow) -> Coupon {
    Coupon {
        code: row.try_get("code").unwrap_or_default(),
        discount_percent: row.try_get("discount_percent").unwrap_or_default(),
        active: row.try_get("active").unwrap_or(false),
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

    sqlx::query("CREATE INDEX IF NOT EXISTS coupons_created_idx ON coupons(created_at DESC)")
        .execute(pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;
    Ok(())
}
