use chrono::{DateTime, Utc};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::statement::{Consistency, Statement};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use thiserror::Error;

const COUPON_CONSISTENCY: Consistency = Consistency::Quorum;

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
        dotenvy::dotenv().ok();

        let contact_points = std::env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = std::env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "epochalquant_auth".to_string());

        validate_keyspace(&keyspace).map_err(CouponError::Database)?;

        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| CouponError::Database(e.to_string()))?,
        );

        println!("📦 CouponService initialized with Cassandra database");

        Ok(Self { session })
    }

    pub async fn list_coupons(&self) -> Result<Vec<Coupon>, CouponError> {
        let mut query = Statement::new(
            "SELECT code, discount_percent, active, created_at, updated_at FROM coupons_by_created WHERE bucket = ?",
        );
        query.set_consistency(COUPON_CONSISTENCY);

        let result = self
            .session
            .query_unpaged(query, ("all",))
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| CouponError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(
                String,
                i32,
                bool,
                Option<DateTime<Utc>>,
                Option<DateTime<Utc>>,
            )>()
            .map_err(|e| CouponError::Database(e.to_string()))?;

        let mut coupons = Vec::new();
        while let Some(row) = rows
            .next()
            .transpose()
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
        let mut query = Statement::new(
            "SELECT code, discount_percent, active, created_at, updated_at FROM coupons WHERE code = ?",
        );
        query.set_consistency(COUPON_CONSISTENCY);

        let result = self
            .session
            .query_unpaged(query, (code,))
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| CouponError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(
                String,
                i32,
                bool,
                Option<DateTime<Utc>>,
                Option<DateTime<Utc>>,
            )>()
            .map_err(|e| CouponError::Database(e.to_string()))?;
        let row = rows
            .next()
            .transpose()
            .map_err(|e| CouponError::Database(e.to_string()))?;

        Ok(row.map(|(code, discount_percent, active, created_at, updated_at)| Coupon {
            code,
            discount_percent,
            active,
            created_at,
            updated_at,
        }))
    }

    pub async fn upsert_coupon(
        &self,
        code: &str,
        discount_percent: i32,
        active: bool,
    ) -> Result<Coupon, CouponError> {
        validate_discount(discount_percent)?;

        let existing = self.get_coupon(code).await?;
        let now = Utc::now();
        let created_at = existing
            .as_ref()
            .and_then(|coupon| coupon.created_at)
            .unwrap_or(now);

        let mut insert = Statement::new(
            "INSERT INTO coupons (code, discount_percent, active, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
        );
        insert.set_consistency(COUPON_CONSISTENCY);
        self.session
            .query_unpaged(
                insert,
                (code, discount_percent, active, created_at, now),
            )
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        let mut insert_index = Statement::new(
            "INSERT INTO coupons_by_created (bucket, created_at, code, discount_percent, active, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
        );
        insert_index.set_consistency(COUPON_CONSISTENCY);
        self.session
            .query_unpaged(
                insert_index,
                ("all", created_at, code, discount_percent, active, now),
            )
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
        let now = Utc::now();
        let created_at = current.created_at.unwrap_or(now);

        let mut update = Statement::new(
            "INSERT INTO coupons (code, discount_percent, active, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
        );
        update.set_consistency(COUPON_CONSISTENCY);
        self.session
            .query_unpaged(
                update,
                (code, new_discount, new_active, created_at, now),
            )
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        let mut update_index = Statement::new(
            "INSERT INTO coupons_by_created (bucket, created_at, code, discount_percent, active, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
        );
        update_index.set_consistency(COUPON_CONSISTENCY);
        self.session
            .query_unpaged(
                update_index,
                ("all", created_at, code, new_discount, new_active, now),
            )
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        self.get_coupon(code)
            .await?
            .ok_or(CouponError::Database("coupon update failed".into()))
    }

    pub async fn delete_coupon(&self, code: &str) -> Result<(), CouponError> {
        let existing = self.get_coupon(code).await?;

        let mut delete = Statement::new("DELETE FROM coupons WHERE code = ?");
        delete.set_consistency(COUPON_CONSISTENCY);
        self.session
            .query_unpaged(delete, (code,))
            .await
            .map_err(|e| CouponError::Database(e.to_string()))?;

        if let Some(coupon) = existing {
            if let Some(created_at) = coupon.created_at {
                let mut delete_index = Statement::new(
                    "DELETE FROM coupons_by_created WHERE bucket = ? AND created_at = ? AND code = ?",
                );
                delete_index.set_consistency(COUPON_CONSISTENCY);
                self.session
                    .query_unpaged(delete_index, ("all", created_at, code))
                    .await
                    .ok();
            }
        }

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
) -> Result<Session, NewSessionError> {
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
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS coupons_by_created (bucket text, created_at timestamp, code text, discount_percent int, active boolean, updated_at timestamp, PRIMARY KEY (bucket, created_at, code)) WITH CLUSTERING ORDER BY (created_at DESC, code ASC)",
            &[],
        )
        .await;

    Ok(session)
}

fn validate_keyspace(keyspace: &str) -> Result<(), String> {
    let mut chars = keyspace.chars();
    let first = chars
        .next()
        .ok_or_else(|| "Keyspace name is empty".to_string())?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(
            "Invalid keyspace name: must start with a letter or underscore".to_string(),
        );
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
