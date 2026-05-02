use std::{collections::HashMap, sync::Arc};

use axum::{extract::Path, Extension, Json};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{types::Json as SqlxJson, PgPool, Row};
use thiserror::Error;

use crate::shared::postgres;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessMetricsMonth {
    pub month: String,
    pub revenue_gross: f64,
    pub revenue_net: f64,
    pub refunds: f64,
    pub chargebacks: f64,
    pub mrr: f64,
    pub arr: f64,
    pub churn_rate: f64,
    pub active_subscriptions: i32,
    pub new_subscriptions: i32,
    pub canceled_subscriptions: i32,
    pub reactivated_subscriptions: i32,
    pub trials_started: i32,
    pub trials_converted: i32,
    pub tier_purchases: HashMap<String, i32>,
    pub arpu: Option<f64>,
    pub ltv: Option<f64>,
    pub gross_margin: Option<f64>,
    pub notes: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BusinessMetricsUpsertRequest {
    pub month: String,
    pub revenue_gross: Option<f64>,
    pub revenue_net: Option<f64>,
    pub refunds: Option<f64>,
    pub chargebacks: Option<f64>,
    pub mrr: Option<f64>,
    pub arr: Option<f64>,
    pub churn_rate: Option<f64>,
    pub active_subscriptions: Option<i32>,
    pub new_subscriptions: Option<i32>,
    pub canceled_subscriptions: Option<i32>,
    pub reactivated_subscriptions: Option<i32>,
    pub trials_started: Option<i32>,
    pub trials_converted: Option<i32>,
    pub tier_purchases: Option<HashMap<String, i32>>,
    pub arpu: Option<f64>,
    pub ltv: Option<f64>,
    pub gross_margin: Option<f64>,
    pub notes: Option<String>,
}

#[derive(Debug, Error)]
pub enum BusinessMetricsError {
    #[error("database error: {0}")]
    Database(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found")]
    NotFound,
}

#[derive(Debug, Clone)]
pub struct BusinessMetricsService {
    pool: PgPool,
}

#[derive(Debug, Clone, Default)]
pub struct MetricsDelta {
    pub revenue_gross: f64,
    pub revenue_net: f64,
    pub refunds: f64,
    pub chargebacks: f64,
    pub mrr: f64,
    pub arr: f64,
    pub churn_rate: f64,
    pub active_subscriptions: i32,
    pub new_subscriptions: i32,
    pub canceled_subscriptions: i32,
    pub reactivated_subscriptions: i32,
    pub trials_started: i32,
    pub trials_converted: i32,
    pub tier_purchases: HashMap<String, i32>,
    pub arpu: Option<f64>,
    pub ltv: Option<f64>,
    pub gross_margin: Option<f64>,
}

impl BusinessMetricsService {
    pub async fn new_from_env() -> Result<Self, BusinessMetricsError> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env().map_err(|_| {
            BusinessMetricsError::Database("POSTGRES_DATABASE_URL is required".into())
        })?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        initialize_schema(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn apply_delta(
        &self,
        event_id: &str,
        month: &str,
        delta: MetricsDelta,
    ) -> Result<bool, BusinessMetricsError> {
        validate_month(month)?;
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

        let inserted = sqlx::query(
            "INSERT INTO business_metrics_events (event_id, created_at) VALUES ($1, NOW()) ON CONFLICT DO NOTHING",
        )
        .bind(event_id.trim())
        .execute(&mut *tx)
        .await
        .map_err(|e| BusinessMetricsError::Database(e.to_string()))?
        .rows_affected();
        if inserted == 0 {
            tx.rollback()
                .await
                .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
            return Ok(false);
        }

        let current =
            self.get_month_tx(&mut tx, month)
                .await?
                .unwrap_or_else(|| BusinessMetricsMonth {
                    month: month.to_string(),
                    revenue_gross: 0.0,
                    revenue_net: 0.0,
                    refunds: 0.0,
                    chargebacks: 0.0,
                    mrr: 0.0,
                    arr: 0.0,
                    churn_rate: 0.0,
                    active_subscriptions: 0,
                    new_subscriptions: 0,
                    canceled_subscriptions: 0,
                    reactivated_subscriptions: 0,
                    trials_started: 0,
                    trials_converted: 0,
                    tier_purchases: HashMap::new(),
                    arpu: None,
                    ltv: None,
                    gross_margin: None,
                    notes: None,
                    updated_at: None,
                });

        let mut tier_purchases = current.tier_purchases.clone();
        for (tier, count) in delta.tier_purchases {
            *tier_purchases.entry(tier).or_insert(0) += count;
        }

        let resolved = BusinessMetricsMonth {
            month: current.month.clone(),
            revenue_gross: current.revenue_gross + delta.revenue_gross,
            revenue_net: current.revenue_net + delta.revenue_net,
            refunds: current.refunds + delta.refunds,
            chargebacks: current.chargebacks + delta.chargebacks,
            mrr: current.mrr + delta.mrr,
            arr: current.arr + delta.arr,
            churn_rate: current.churn_rate + delta.churn_rate,
            active_subscriptions: current.active_subscriptions + delta.active_subscriptions,
            new_subscriptions: current.new_subscriptions + delta.new_subscriptions,
            canceled_subscriptions: current.canceled_subscriptions + delta.canceled_subscriptions,
            reactivated_subscriptions: current.reactivated_subscriptions
                + delta.reactivated_subscriptions,
            trials_started: current.trials_started + delta.trials_started,
            trials_converted: current.trials_converted + delta.trials_converted,
            tier_purchases,
            arpu: delta.arpu.or(current.arpu),
            ltv: delta.ltv.or(current.ltv),
            gross_margin: delta.gross_margin.or(current.gross_margin),
            notes: current.notes,
            updated_at: Some(Utc::now()),
        };

        self.upsert_resolved_tx(&mut tx, &resolved).await?;
        tx.commit()
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        Ok(true)
    }

    /// Atomically claims a Stripe webhook event_id so it is only processed once.
    /// Returns true on first claim, false if the event was already processed.
    /// Release with `release_webhook_event` if downstream processing fails so Stripe retries can re-run.
    pub async fn try_claim_webhook_event(
        &self,
        event_id: &str,
    ) -> Result<bool, BusinessMetricsError> {
        let rows = sqlx::query(
            "INSERT INTO stripe_webhook_events (event_id, created_at) VALUES ($1, NOW()) ON CONFLICT DO NOTHING",
        )
        .bind(event_id.trim())
        .execute(&self.pool)
        .await
        .map_err(|e| BusinessMetricsError::Database(e.to_string()))?
        .rows_affected();
        Ok(rows > 0)
    }

    pub async fn release_webhook_event(&self, event_id: &str) -> Result<(), BusinessMetricsError> {
        sqlx::query("DELETE FROM stripe_webhook_events WHERE event_id = $1")
            .bind(event_id.trim())
            .execute(&self.pool)
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn list_months(&self) -> Result<Vec<BusinessMetricsMonth>, BusinessMetricsError> {
        let rows = sqlx::query(
            r#"
            SELECT month, revenue_gross, revenue_net, refunds, chargebacks, mrr, arr, churn_rate,
                   active_subscriptions, new_subscriptions, canceled_subscriptions,
                   reactivated_subscriptions, trials_started, trials_converted, tier_purchases,
                   arpu, ltv, gross_margin, notes, updated_at
            FROM business_metrics_monthly
            ORDER BY month DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        rows.into_iter().map(row_to_metrics).collect()
    }

    pub async fn get_month(
        &self,
        month: &str,
    ) -> Result<Option<BusinessMetricsMonth>, BusinessMetricsError> {
        let row = sqlx::query(
            r#"
            SELECT month, revenue_gross, revenue_net, refunds, chargebacks, mrr, arr, churn_rate,
                   active_subscriptions, new_subscriptions, canceled_subscriptions,
                   reactivated_subscriptions, trials_started, trials_converted, tier_purchases,
                   arpu, ltv, gross_margin, notes, updated_at
            FROM business_metrics_monthly
            WHERE month = $1
            "#,
        )
        .bind(month)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        row.map(row_to_metrics).transpose()
    }

    pub async fn upsert_month(
        &self,
        payload: BusinessMetricsUpsertRequest,
    ) -> Result<BusinessMetricsMonth, BusinessMetricsError> {
        validate_month(&payload.month)?;
        if let Some(churn) = payload.churn_rate {
            if !(0.0..=100.0).contains(&churn) {
                return Err(BusinessMetricsError::Validation(
                    "churn_rate must be between 0 and 100".into(),
                ));
            }
        }

        let existing = self.get_month(&payload.month).await?;
        let resolved = BusinessMetricsMonth {
            month: payload.month.clone(),
            revenue_gross: payload
                .revenue_gross
                .or_else(|| existing.as_ref().map(|m| m.revenue_gross))
                .unwrap_or(0.0),
            revenue_net: payload
                .revenue_net
                .or_else(|| existing.as_ref().map(|m| m.revenue_net))
                .unwrap_or(0.0),
            refunds: payload
                .refunds
                .or_else(|| existing.as_ref().map(|m| m.refunds))
                .unwrap_or(0.0),
            chargebacks: payload
                .chargebacks
                .or_else(|| existing.as_ref().map(|m| m.chargebacks))
                .unwrap_or(0.0),
            mrr: payload
                .mrr
                .or_else(|| existing.as_ref().map(|m| m.mrr))
                .unwrap_or(0.0),
            arr: payload
                .arr
                .or_else(|| existing.as_ref().map(|m| m.arr))
                .unwrap_or(0.0),
            churn_rate: payload
                .churn_rate
                .or_else(|| existing.as_ref().map(|m| m.churn_rate))
                .unwrap_or(0.0),
            active_subscriptions: payload
                .active_subscriptions
                .or_else(|| existing.as_ref().map(|m| m.active_subscriptions))
                .unwrap_or(0),
            new_subscriptions: payload
                .new_subscriptions
                .or_else(|| existing.as_ref().map(|m| m.new_subscriptions))
                .unwrap_or(0),
            canceled_subscriptions: payload
                .canceled_subscriptions
                .or_else(|| existing.as_ref().map(|m| m.canceled_subscriptions))
                .unwrap_or(0),
            reactivated_subscriptions: payload
                .reactivated_subscriptions
                .or_else(|| existing.as_ref().map(|m| m.reactivated_subscriptions))
                .unwrap_or(0),
            trials_started: payload
                .trials_started
                .or_else(|| existing.as_ref().map(|m| m.trials_started))
                .unwrap_or(0),
            trials_converted: payload
                .trials_converted
                .or_else(|| existing.as_ref().map(|m| m.trials_converted))
                .unwrap_or(0),
            tier_purchases: payload
                .tier_purchases
                .or_else(|| existing.as_ref().map(|m| m.tier_purchases.clone()))
                .unwrap_or_default(),
            arpu: payload
                .arpu
                .or_else(|| existing.as_ref().and_then(|m| m.arpu)),
            ltv: payload
                .ltv
                .or_else(|| existing.as_ref().and_then(|m| m.ltv)),
            gross_margin: payload
                .gross_margin
                .or_else(|| existing.as_ref().and_then(|m| m.gross_margin)),
            notes: payload
                .notes
                .or_else(|| existing.as_ref().and_then(|m| m.notes.clone())),
            updated_at: Some(Utc::now()),
        };

        self.upsert_resolved(&resolved).await?;
        Ok(resolved)
    }

    pub async fn delete_month(&self, month: &str) -> Result<(), BusinessMetricsError> {
        let _deleted = sqlx::query("DELETE FROM business_metrics_monthly WHERE month = $1")
            .bind(month)
            .execute(&self.pool)
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        Ok(())
    }

    async fn upsert_resolved(
        &self,
        resolved: &BusinessMetricsMonth,
    ) -> Result<(), BusinessMetricsError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        self.upsert_resolved_tx(&mut tx, resolved).await?;
        tx.commit()
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        Ok(())
    }

    async fn get_month_tx(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        month: &str,
    ) -> Result<Option<BusinessMetricsMonth>, BusinessMetricsError> {
        let row = sqlx::query(
            r#"
            SELECT month, revenue_gross, revenue_net, refunds, chargebacks, mrr, arr, churn_rate,
                   active_subscriptions, new_subscriptions, canceled_subscriptions,
                   reactivated_subscriptions, trials_started, trials_converted, tier_purchases,
                   arpu, ltv, gross_margin, notes, updated_at
            FROM business_metrics_monthly
            WHERE month = $1
            FOR UPDATE
            "#,
        )
        .bind(month)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        row.map(row_to_metrics).transpose()
    }

    async fn upsert_resolved_tx(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        resolved: &BusinessMetricsMonth,
    ) -> Result<(), BusinessMetricsError> {
        let tier_purchases = SqlxJson(resolved.tier_purchases.clone());
        sqlx::query(
            r#"
            INSERT INTO business_metrics_monthly (
                month, revenue_gross, revenue_net, refunds, chargebacks, mrr, arr, churn_rate,
                active_subscriptions, new_subscriptions, canceled_subscriptions,
                reactivated_subscriptions, trials_started, trials_converted, tier_purchases,
                arpu, ltv, gross_margin, notes, updated_at
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8,
                $9, $10, $11, $12, $13, $14, $15,
                $16, $17, $18, $19, $20
            )
            ON CONFLICT (month)
            DO UPDATE SET
                revenue_gross = EXCLUDED.revenue_gross,
                revenue_net = EXCLUDED.revenue_net,
                refunds = EXCLUDED.refunds,
                chargebacks = EXCLUDED.chargebacks,
                mrr = EXCLUDED.mrr,
                arr = EXCLUDED.arr,
                churn_rate = EXCLUDED.churn_rate,
                active_subscriptions = EXCLUDED.active_subscriptions,
                new_subscriptions = EXCLUDED.new_subscriptions,
                canceled_subscriptions = EXCLUDED.canceled_subscriptions,
                reactivated_subscriptions = EXCLUDED.reactivated_subscriptions,
                trials_started = EXCLUDED.trials_started,
                trials_converted = EXCLUDED.trials_converted,
                tier_purchases = EXCLUDED.tier_purchases,
                arpu = EXCLUDED.arpu,
                ltv = EXCLUDED.ltv,
                gross_margin = EXCLUDED.gross_margin,
                notes = EXCLUDED.notes,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(&resolved.month)
        .bind(resolved.revenue_gross)
        .bind(resolved.revenue_net)
        .bind(resolved.refunds)
        .bind(resolved.chargebacks)
        .bind(resolved.mrr)
        .bind(resolved.arr)
        .bind(resolved.churn_rate)
        .bind(resolved.active_subscriptions)
        .bind(resolved.new_subscriptions)
        .bind(resolved.canceled_subscriptions)
        .bind(resolved.reactivated_subscriptions)
        .bind(resolved.trials_started)
        .bind(resolved.trials_converted)
        .bind(tier_purchases)
        .bind(resolved.arpu)
        .bind(resolved.ltv)
        .bind(resolved.gross_margin)
        .bind(resolved.notes.clone())
        .bind(resolved.updated_at.unwrap_or_else(Utc::now))
        .execute(&mut **tx)
        .await
        .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        Ok(())
    }
}

pub async fn list_business_metrics(
    Extension(service): Extension<Arc<BusinessMetricsService>>,
) -> Result<Json<Vec<BusinessMetricsMonth>>, (axum::http::StatusCode, String)> {
    service.list_months().await.map(Json).map_err(map_err)
}

pub async fn get_business_metric(
    Path(month): Path<String>,
    Extension(service): Extension<Arc<BusinessMetricsService>>,
) -> Result<Json<BusinessMetricsMonth>, (axum::http::StatusCode, String)> {
    match service.get_month(&month).await.map_err(map_err)? {
        Some(metric) => Ok(Json(metric)),
        None => Err((axum::http::StatusCode::NOT_FOUND, "Not found".into())),
    }
}

pub async fn upsert_business_metric(
    Extension(service): Extension<Arc<BusinessMetricsService>>,
    Json(payload): Json<BusinessMetricsUpsertRequest>,
) -> Result<Json<BusinessMetricsMonth>, (axum::http::StatusCode, String)> {
    service
        .upsert_month(payload)
        .await
        .map(Json)
        .map_err(map_err)
}

pub async fn delete_business_metric(
    Path(month): Path<String>,
    Extension(service): Extension<Arc<BusinessMetricsService>>,
) -> Result<axum::http::StatusCode, (axum::http::StatusCode, String)> {
    service
        .delete_month(&month)
        .await
        .map(|_| axum::http::StatusCode::NO_CONTENT)
        .map_err(map_err)
}

fn map_err(err: BusinessMetricsError) -> (axum::http::StatusCode, String) {
    match err {
        BusinessMetricsError::Validation(message) => (axum::http::StatusCode::BAD_REQUEST, message),
        BusinessMetricsError::NotFound => (axum::http::StatusCode::NOT_FOUND, "Not found".into()),
        BusinessMetricsError::Database(message) => {
            (axum::http::StatusCode::INTERNAL_SERVER_ERROR, message)
        }
    }
}

fn validate_month(month: &str) -> Result<(), BusinessMetricsError> {
    let trimmed = month.trim();
    if trimmed.len() != 7 || trimmed.as_bytes().get(4) != Some(&b'-') {
        return Err(BusinessMetricsError::Validation(
            "month must be in YYYY-MM format".into(),
        ));
    }
    let year = &trimmed[0..4];
    let month_part = &trimmed[5..7];
    if !year.chars().all(|c| c.is_ascii_digit()) || !month_part.chars().all(|c| c.is_ascii_digit())
    {
        return Err(BusinessMetricsError::Validation(
            "month must be in YYYY-MM format".into(),
        ));
    }
    let month_value: i32 = month_part
        .parse()
        .map_err(|_| BusinessMetricsError::Validation("invalid month".into()))?;
    if !(1..=12).contains(&month_value) {
        return Err(BusinessMetricsError::Validation("invalid month".into()));
    }
    Ok(())
}

fn row_to_metrics(
    row: sqlx::postgres::PgRow,
) -> Result<BusinessMetricsMonth, BusinessMetricsError> {
    let tier_purchases = row
        .try_get::<Option<SqlxJson<HashMap<String, i32>>>, _>("tier_purchases")
        .map_err(|e| BusinessMetricsError::Database(e.to_string()))?
        .map(|json| json.0)
        .unwrap_or_default();

    Ok(BusinessMetricsMonth {
        month: row
            .try_get("month")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        revenue_gross: row
            .try_get("revenue_gross")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        revenue_net: row
            .try_get("revenue_net")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        refunds: row
            .try_get("refunds")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        chargebacks: row
            .try_get("chargebacks")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        mrr: row
            .try_get("mrr")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        arr: row
            .try_get("arr")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        churn_rate: row
            .try_get("churn_rate")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        active_subscriptions: row
            .try_get("active_subscriptions")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        new_subscriptions: row
            .try_get("new_subscriptions")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        canceled_subscriptions: row
            .try_get("canceled_subscriptions")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        reactivated_subscriptions: row
            .try_get("reactivated_subscriptions")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        trials_started: row
            .try_get("trials_started")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        trials_converted: row
            .try_get("trials_converted")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        tier_purchases,
        arpu: row
            .try_get("arpu")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        ltv: row
            .try_get("ltv")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        gross_margin: row
            .try_get("gross_margin")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        notes: row
            .try_get("notes")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
    })
}

async fn initialize_schema(pool: &PgPool) -> Result<(), BusinessMetricsError> {
    let _ = postgres::try_enable_pg_stat_statements(pool).await;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS business_metrics_monthly (
            month TEXT PRIMARY KEY,
            revenue_gross DOUBLE PRECISION NOT NULL DEFAULT 0,
            revenue_net DOUBLE PRECISION NOT NULL DEFAULT 0,
            refunds DOUBLE PRECISION NOT NULL DEFAULT 0,
            chargebacks DOUBLE PRECISION NOT NULL DEFAULT 0,
            mrr DOUBLE PRECISION NOT NULL DEFAULT 0,
            arr DOUBLE PRECISION NOT NULL DEFAULT 0,
            churn_rate DOUBLE PRECISION NOT NULL DEFAULT 0,
            active_subscriptions INTEGER NOT NULL DEFAULT 0,
            new_subscriptions INTEGER NOT NULL DEFAULT 0,
            canceled_subscriptions INTEGER NOT NULL DEFAULT 0,
            reactivated_subscriptions INTEGER NOT NULL DEFAULT 0,
            trials_started INTEGER NOT NULL DEFAULT 0,
            trials_converted INTEGER NOT NULL DEFAULT 0,
            tier_purchases JSONB NOT NULL DEFAULT '{}'::jsonb,
            arpu DOUBLE PRECISION,
            ltv DOUBLE PRECISION,
            gross_margin DOUBLE PRECISION,
            notes TEXT,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS business_metrics_events (
            event_id TEXT PRIMARY KEY,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS stripe_webhook_events (
            event_id TEXT PRIMARY KEY,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
    Ok(())
}
