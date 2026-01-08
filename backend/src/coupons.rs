use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, PgPool, Row};
use thiserror::Error;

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

        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| CouponError::Database("DATABASE_URL not set".into()))?;

        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&database_url)
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS coupons (
                code TEXT PRIMARY KEY,
                discount_percent INTEGER NOT NULL,
                active BOOLEAN DEFAULT TRUE,
                created_at TIMESTAMPTZ DEFAULT NOW(),
                updated_at TIMESTAMPTZ DEFAULT NOW()
            )
            "#,
        )
        .execute(&pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;

        println!("📦 CouponService initialized with PostgreSQL database");

        Ok(Self { pool })
    }

    pub async fn list_coupons(&self) -> Result<Vec<Coupon>, CouponError> {
        let rows = sqlx::query(
            "SELECT code, discount_percent, active, created_at, updated_at FROM coupons ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;

        let coupons = rows
            .iter()
            .map(|row| Coupon {
                code: row.get("code"),
                discount_percent: row.get("discount_percent"),
                active: row.get("active"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            })
            .collect();

        Ok(coupons)
    }

    pub async fn get_coupon(&self, code: &str) -> Result<Option<Coupon>, CouponError> {
        let row = sqlx::query(
            "SELECT code, discount_percent, active, created_at, updated_at FROM coupons WHERE code = $1",
        )
        .bind(code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;

        Ok(row.map(|r| Coupon {
            code: r.get("code"),
            discount_percent: r.get("discount_percent"),
            active: r.get("active"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        }))
    }

    pub async fn upsert_coupon(
        &self,
        code: &str,
        discount_percent: i32,
        active: bool,
    ) -> Result<Coupon, CouponError> {
        validate_discount(discount_percent)?;

        sqlx::query(
            r#"
            INSERT INTO coupons (code, discount_percent, active, created_at, updated_at)
            VALUES ($1, $2, $3, NOW(), NOW())
            ON CONFLICT (code) DO UPDATE SET
                discount_percent = EXCLUDED.discount_percent,
                active = EXCLUDED.active,
                updated_at = NOW()
            "#,
        )
        .bind(code)
        .bind(discount_percent)
        .bind(active)
        .execute(&self.pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;

        self.get_coupon(code)
            .await?
            .ok_or(CouponError::Database("coupon write failed".into()))
    }

    pub async fn update_coupon(
        &self,
        code: &str,
        discount_percent: Option<i32>,
        active: Option<bool>,
    ) -> Result<Coupon, CouponError> {
        let current = self
            .get_coupon(code)
            .await?
            .ok_or(CouponError::NotFound)?;

        let new_discount = discount_percent.unwrap_or(current.discount_percent);
        let new_active = active.unwrap_or(current.active);
        validate_discount(new_discount)?;

        sqlx::query(
            "UPDATE coupons SET discount_percent = $1, active = $2, updated_at = NOW() WHERE code = $3",
        )
        .bind(new_discount)
        .bind(new_active)
        .bind(code)
        .execute(&self.pool)
        .await
        .map_err(|e| CouponError::Database(e.to_string()))?;

        self.get_coupon(code)
            .await?
            .ok_or(CouponError::Database("coupon update failed".into()))
    }

    pub async fn delete_coupon(&self, code: &str) -> Result<(), CouponError> {
        sqlx::query("DELETE FROM coupons WHERE code = $1")
            .bind(code)
            .execute(&self.pool)
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        Ok(())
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
