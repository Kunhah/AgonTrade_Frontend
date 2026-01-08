use std::{env, sync::Arc};

use chrono::{DateTime, Utc};
use scylla::{Consistency, IntoTypedRows, Query, Session, SessionBuilder};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const COUPON_CONSISTENCY: Consistency = Consistency::All;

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
    session: Arc<Session>,
}

impl CouponService {
    pub async fn new_from_env() -> Result<Self, CouponError> {
        let contact_points = env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "kairos_auth".to_string());
            
        validate_keyspace(&keyspace).map_err(CouponError::Validation)?;

        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| CouponError::Database(e.to_string()))?,
        );

        Ok(Self { session })
    }

    pub async fn list_coupons(&self) -> Result<Vec<Coupon>, CouponError> {
        let mut query = Query::new(
            "SELECT code, discount_percent, active, created_at, updated_at FROM coupons",
        );
        query.set_consistency(COUPON_CONSISTENCY);

        let result = self
            .session
            .query(query, ())
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        let rows = result.rows.unwrap_or_default();
        let mut coupons = Vec::with_capacity(rows.len());

        for row in rows.into_typed::<(String, i32, bool, Option<DateTime<Utc>>, Option<DateTime<Utc>>)>()
            .map_err(|e| CouponError::Database(e.to_string()))?
        {
            let (code, discount_percent, active, created_at, updated_at) = row;
            coupons.push(Coupon {
                code,
                discount_percent,
                active,
                created_at,
                updated_at,
            });
        }

        Ok(coupons)
    }

    pub async fn get_coupon(&self, code: &str) -> Result<Option<Coupon>, CouponError> {
        let mut query = Query::new(
            "SELECT code, discount_percent, active, created_at, updated_at FROM coupons WHERE code = ?",
        );
        query.set_consistency(COUPON_CONSISTENCY);

        let result = self
            .session
            .query(query, (code,))
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        let mut rows = result.rows.unwrap_or_default().into_typed::<(
            String,
            i32,
            bool,
            Option<DateTime<Utc>>,
            Option<DateTime<Utc>>,
        )>();

        if let Some(row) = rows
            .next()
            .transpose()
            .map_err(|e| CouponError::Database(e.to_string()))?
        {
            let (code, discount_percent, active, created_at, updated_at) = row;
            return Ok(Some(Coupon {
                code,
                discount_percent,
                active,
                created_at,
                updated_at,
            }));
        }

        Ok(None)
    }

    pub async fn upsert_coupon(
        &self,
        code: &str,
        discount_percent: i32,
        active: bool,
    ) -> Result<Coupon, CouponError> {
        validate_discount(discount_percent)?;

        let mut query = Query::new(
            "INSERT INTO coupons (code, discount_percent, active, created_at, updated_at) VALUES (?, ?, ?, toTimestamp(now()), toTimestamp(now()))",
        );
        query.set_consistency(COUPON_CONSISTENCY);

        self.session
            .query(query, (code, discount_percent, active))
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

        let mut query = Query::new(
            "UPDATE coupons SET discount_percent = ?, active = ?, updated_at = toTimestamp(now()) WHERE code = ?",
        );
        query.set_consistency(COUPON_CONSISTENCY);

        self.session
            .query(query, (new_discount, new_active, code))
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        self.get_coupon(code)
            .await?
            .ok_or(CouponError::Database("coupon update failed".into()))
    }

    pub async fn delete_coupon(&self, code: &str) -> Result<(), CouponError> {
        let mut query = Query::new("DELETE FROM coupons WHERE code = ?");
        query.set_consistency(COUPON_CONSISTENCY);

        self.session
            .query(query, (code,))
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

async fn build_session(
    contact_points: &str,
    keyspace: &str,
) -> Result<Session, scylla::transport::errors::NewSessionError> {
    let mut builder = SessionBuilder::new();
    for point in contact_points
        .split(',')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
    {
        builder = builder.known_node(point);
    }

    let session = builder.build().await?;

    let _ = session
        .query_unpaged(
            format!(
                "CREATE KEYSPACE IF NOT EXISTS {} WITH REPLICATION = {{ 'class' : 'SimpleStrategy', 'replication_factor' : 1 }}",
                keyspace
            ),
            &[],
        )
        .await;

    session.use_keyspace(keyspace, true).await.ok();

    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS coupons (code text PRIMARY KEY, discount_percent int, active boolean, created_at timestamp, updated_at timestamp)",
            &[],
        )
        .await;

    Ok(session)
}

fn validate_keyspace(keyspace: &str) -> Result<(), String> {
    let mut chars = keyspace.chars();
    let first = chars.next().ok_or_else(|| "Keyspace name is empty".to_string())?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err("Invalid keyspace name: must start with a letter or underscore".to_string());
    }
    for ch in chars {
        if !(ch.is_ascii_alphanumeric() || ch == '_') {
            return Err(
                "Invalid keyspace name: only letters, numbers, and underscores allowed".to_string(),
            );
        }
    }
    Ok(())
}