use axum::{extract::Path, Extension, Json};
use chrono::{DateTime, Utc};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::statement::{Consistency, Statement, SerialConsistency};
use scylla::value::{CqlTimestamp, CqlValue, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::TryInto;
use std::sync::Arc;
use thiserror::Error;

const METRICS_CONSISTENCY: Consistency = Consistency::Quorum;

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
    session: Arc<Session>,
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

        let contact_points = std::env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = std::env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "epochalquant_auth".to_string());

        validate_keyspace(&keyspace).map_err(BusinessMetricsError::Database)?;

        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| BusinessMetricsError::Database(e.to_string()))?,
        );

        println!("📦 BusinessMetricsService initialized with Cassandra database");

        Ok(Self { session })
    }

    pub async fn apply_delta(
        &self,
        event_id: &str,
        month: &str,
        delta: MetricsDelta,
    ) -> Result<bool, BusinessMetricsError> {
        validate_month(month)?;

        if !self.insert_event_if_absent(event_id).await? {
            return Ok(false);
        }

        let current = self
            .get_month(month)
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
            let entry = tier_purchases.entry(tier).or_insert(0);
            *entry += count;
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
            reactivated_subscriptions: current.reactivated_subscriptions + delta.reactivated_subscriptions,
            trials_started: current.trials_started + delta.trials_started,
            trials_converted: current.trials_converted + delta.trials_converted,
            tier_purchases,
            arpu: delta.arpu.or(current.arpu),
            ltv: delta.ltv.or(current.ltv),
            gross_margin: delta.gross_margin.or(current.gross_margin),
            notes: current.notes,
            updated_at: Some(Utc::now()),
        };

        self.upsert_resolved(resolved).await?;

        Ok(true)
    }

    pub async fn list_months(&self) -> Result<Vec<BusinessMetricsMonth>, BusinessMetricsError> {
        let mut query = Statement::new(
            "SELECT month, revenue_gross, revenue_net, refunds, chargebacks, mrr, arr, churn_rate, active_subscriptions, new_subscriptions, canceled_subscriptions, reactivated_subscriptions, trials_started, trials_converted, tier_purchases, arpu, ltv, gross_margin, notes, updated_at FROM business_metrics_monthly_by_month WHERE bucket = ?",
        );
        query.set_consistency(METRICS_CONSISTENCY);

        let result = self
            .session
            .query_unpaged(query, ("all",))
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<Row>()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

        let mut metrics = Vec::new();
        while let Some(row) = rows
            .next()
            .transpose()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?
        {
            metrics.push(row_to_metrics(row)?);
        }

        Ok(metrics)
    }

    pub async fn get_month(
        &self,
        month: &str,
    ) -> Result<Option<BusinessMetricsMonth>, BusinessMetricsError> {
        let mut query = Statement::new(
            "SELECT month, revenue_gross, revenue_net, refunds, chargebacks, mrr, arr, churn_rate, active_subscriptions, new_subscriptions, canceled_subscriptions, reactivated_subscriptions, trials_started, trials_converted, tier_purchases, arpu, ltv, gross_margin, notes, updated_at FROM business_metrics_monthly WHERE month = ?",
        );
        query.set_consistency(METRICS_CONSISTENCY);

        let result = self
            .session
            .query_unpaged(query, (month,))
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<Row>()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

        let row = rows
            .next()
            .transpose()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

        Ok(row.map(row_to_metrics).transpose()?)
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
            arpu: payload.arpu.or_else(|| existing.as_ref().and_then(|m| m.arpu)),
            ltv: payload.ltv.or_else(|| existing.as_ref().and_then(|m| m.ltv)),
            gross_margin: payload
                .gross_margin
                .or_else(|| existing.as_ref().and_then(|m| m.gross_margin)),
            notes: payload.notes.or_else(|| existing.as_ref().and_then(|m| m.notes.clone())),
            updated_at: Some(Utc::now()),
        };

        self.upsert_resolved(resolved.clone()).await?;

        Ok(resolved)
    }

    async fn upsert_resolved(
        &self,
        resolved: BusinessMetricsMonth,
    ) -> Result<(), BusinessMetricsError> {
        let now = resolved.updated_at.unwrap_or_else(Utc::now);

        let mut insert = Statement::new(
            "INSERT INTO business_metrics_monthly (month, revenue_gross, revenue_net, refunds, chargebacks, mrr, arr, churn_rate, active_subscriptions, new_subscriptions, canceled_subscriptions, reactivated_subscriptions, trials_started, trials_converted, tier_purchases, arpu, ltv, gross_margin, notes, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        insert.set_consistency(METRICS_CONSISTENCY);
        let insert_values = build_metrics_values(&resolved, None, now);
        self.session
            .query_unpaged(insert, insert_values)
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

        let mut index = Statement::new(
            "INSERT INTO business_metrics_monthly_by_month (bucket, month, revenue_gross, revenue_net, refunds, chargebacks, mrr, arr, churn_rate, active_subscriptions, new_subscriptions, canceled_subscriptions, reactivated_subscriptions, trials_started, trials_converted, tier_purchases, arpu, ltv, gross_margin, notes, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        index.set_consistency(METRICS_CONSISTENCY);
        let index_values = build_metrics_values(&resolved, Some("all"), now);
        self.session
            .query_unpaged(index, index_values)
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

        Ok(())
    }

    async fn insert_event_if_absent(&self, event_id: &str) -> Result<bool, BusinessMetricsError> {
        let mut insert = Statement::new(
            "INSERT INTO business_metrics_events (event_id, created_at) VALUES (?, ?) IF NOT EXISTS",
        );
        insert.set_consistency(METRICS_CONSISTENCY);
        insert.set_serial_consistency(Some(SerialConsistency::Serial));
        let result = self
            .session
            .query_unpaged(insert, (event_id, Utc::now()))
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(bool,)>()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;
        let applied = rows
            .next()
            .transpose()
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?
            .map(|(applied,)| applied)
            .unwrap_or(false);
        Ok(applied)
    }

    pub async fn delete_month(&self, month: &str) -> Result<(), BusinessMetricsError> {
        let mut delete = Statement::new(
            "DELETE FROM business_metrics_monthly WHERE month = ?",
        );
        delete.set_consistency(METRICS_CONSISTENCY);
        self.session
            .query_unpaged(delete, (month,))
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

        let mut delete_index = Statement::new(
            "DELETE FROM business_metrics_monthly_by_month WHERE bucket = ? AND month = ?",
        );
        delete_index.set_consistency(METRICS_CONSISTENCY);
        self.session
            .query_unpaged(delete_index, ("all", month))
            .await
            .map_err(|e| BusinessMetricsError::Database(e.to_string()))?;

        Ok(())
    }
}

pub async fn list_business_metrics(
    Extension(service): Extension<Arc<BusinessMetricsService>>,
) -> Result<Json<Vec<BusinessMetricsMonth>>, (axum::http::StatusCode, String)> {
    service
        .list_months()
        .await
        .map(Json)
        .map_err(map_err)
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
        BusinessMetricsError::Validation(message) => {
            (axum::http::StatusCode::BAD_REQUEST, message)
        }
        BusinessMetricsError::NotFound => (axum::http::StatusCode::NOT_FOUND, "Not found".into()),
        BusinessMetricsError::Database(message) => {
            (axum::http::StatusCode::INTERNAL_SERVER_ERROR, message)
        }
    }
}

fn validate_month(month: &str) -> Result<(), BusinessMetricsError> {
    let trimmed = month.trim();
    if trimmed.len() != 7 {
        return Err(BusinessMetricsError::Validation(
            "month must be in YYYY-MM format".into(),
        ));
    }
    let bytes = trimmed.as_bytes();
    if bytes[4] != b'-' {
        return Err(BusinessMetricsError::Validation(
            "month must be in YYYY-MM format".into(),
        ));
    }
    let year = &trimmed[0..4];
    let month_part = &trimmed[5..7];
    if !year.chars().all(|c| c.is_ascii_digit())
        || !month_part.chars().all(|c| c.is_ascii_digit())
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

fn row_to_metrics(row: Row) -> Result<BusinessMetricsMonth, BusinessMetricsError> {
    let get_col = |idx: usize| {
        row.columns
            .get(idx)
            .ok_or_else(|| BusinessMetricsError::Database(format!("Missing column index {idx}")))
    };

    let month = read_text(get_col(0)?, 0)?;
    let revenue_gross = read_f64(get_col(1)?, 1)?;
    let revenue_net = read_f64(get_col(2)?, 2)?;
    let refunds = read_f64(get_col(3)?, 3)?;
    let chargebacks = read_f64(get_col(4)?, 4)?;
    let mrr = read_f64(get_col(5)?, 5)?;
    let arr = read_f64(get_col(6)?, 6)?;
    let churn_rate = read_f64(get_col(7)?, 7)?;
    let active_subscriptions = read_i32(get_col(8)?, 8)?;
    let new_subscriptions = read_i32(get_col(9)?, 9)?;
    let canceled_subscriptions = read_i32(get_col(10)?, 10)?;
    let reactivated_subscriptions = read_i32(get_col(11)?, 11)?;
    let trials_started = read_i32(get_col(12)?, 12)?;
    let trials_converted = read_i32(get_col(13)?, 13)?;
    let tier_purchases = read_map_string_i32(get_col(14)?, 14)?;
    let arpu = read_optional_f64(get_col(15)?, 15)?;
    let ltv = read_optional_f64(get_col(16)?, 16)?;
    let gross_margin = read_optional_f64(get_col(17)?, 17)?;
    let notes = read_optional_text(get_col(18)?, 18)?;
    let updated_at = read_optional_datetime(get_col(19)?, 19)?;

    Ok(BusinessMetricsMonth {
        month,
        revenue_gross,
        revenue_net,
        refunds,
        chargebacks,
        mrr,
        arr,
        churn_rate,
        active_subscriptions,
        new_subscriptions,
        canceled_subscriptions,
        reactivated_subscriptions,
        trials_started,
        trials_converted,
        tier_purchases,
        arpu,
        ltv,
        gross_margin,
        notes,
        updated_at,
    })
}

fn build_metrics_values(
    resolved: &BusinessMetricsMonth,
    bucket: Option<&str>,
    updated_at: DateTime<Utc>,
) -> Vec<Option<CqlValue>> {
    let mut values = Vec::with_capacity(21);
    if let Some(bucket) = bucket {
        values.push(Some(CqlValue::Text(bucket.to_string())));
    }
    values.push(Some(CqlValue::Text(resolved.month.clone())));
    values.push(Some(CqlValue::Double(resolved.revenue_gross)));
    values.push(Some(CqlValue::Double(resolved.revenue_net)));
    values.push(Some(CqlValue::Double(resolved.refunds)));
    values.push(Some(CqlValue::Double(resolved.chargebacks)));
    values.push(Some(CqlValue::Double(resolved.mrr)));
    values.push(Some(CqlValue::Double(resolved.arr)));
    values.push(Some(CqlValue::Double(resolved.churn_rate)));
    values.push(Some(CqlValue::Int(resolved.active_subscriptions)));
    values.push(Some(CqlValue::Int(resolved.new_subscriptions)));
    values.push(Some(CqlValue::Int(resolved.canceled_subscriptions)));
    values.push(Some(CqlValue::Int(resolved.reactivated_subscriptions)));
    values.push(Some(CqlValue::Int(resolved.trials_started)));
    values.push(Some(CqlValue::Int(resolved.trials_converted)));
    values.push(Some(CqlValue::Map(
        resolved
            .tier_purchases
            .iter()
            .map(|(key, value)| {
                (
                    CqlValue::Text(key.clone()),
                    CqlValue::Int(*value),
                )
            })
            .collect(),
    )));
    values.push(resolved.arpu.map(CqlValue::Double));
    values.push(resolved.ltv.map(CqlValue::Double));
    values.push(resolved.gross_margin.map(CqlValue::Double));
    values.push(resolved.notes.clone().map(CqlValue::Text));
    values.push(Some(CqlValue::Timestamp(CqlTimestamp::from(updated_at))));
    values
}

fn read_text(value: &Option<CqlValue>, idx: usize) -> Result<String, BusinessMetricsError> {
    match value {
        Some(CqlValue::Text(text)) => Ok(text.clone()),
        Some(CqlValue::Ascii(text)) => Ok(text.clone()),
        Some(other) => Err(BusinessMetricsError::Database(format!(
            "Unexpected type for column {idx}: {other:?}"
        ))),
        None => Err(BusinessMetricsError::Database(format!(
            "Missing required value for column {idx}"
        ))),
    }
}

fn read_optional_text(
    value: &Option<CqlValue>,
    idx: usize,
) -> Result<Option<String>, BusinessMetricsError> {
    match value {
        Some(CqlValue::Text(text)) => Ok(Some(text.clone())),
        Some(CqlValue::Ascii(text)) => Ok(Some(text.clone())),
        Some(other) => Err(BusinessMetricsError::Database(format!(
            "Unexpected type for column {idx}: {other:?}"
        ))),
        None => Ok(None),
    }
}

fn read_f64(value: &Option<CqlValue>, idx: usize) -> Result<f64, BusinessMetricsError> {
    match value {
        Some(CqlValue::Double(value)) => Ok(*value),
        Some(CqlValue::Float(value)) => Ok(f64::from(*value)),
        Some(other) => Err(BusinessMetricsError::Database(format!(
            "Unexpected type for column {idx}: {other:?}"
        ))),
        None => Err(BusinessMetricsError::Database(format!(
            "Missing required value for column {idx}"
        ))),
    }
}

fn read_optional_f64(
    value: &Option<CqlValue>,
    idx: usize,
) -> Result<Option<f64>, BusinessMetricsError> {
    match value {
        Some(CqlValue::Double(value)) => Ok(Some(*value)),
        Some(CqlValue::Float(value)) => Ok(Some(f64::from(*value))),
        Some(other) => Err(BusinessMetricsError::Database(format!(
            "Unexpected type for column {idx}: {other:?}"
        ))),
        None => Ok(None),
    }
}

fn read_i32(value: &Option<CqlValue>, idx: usize) -> Result<i32, BusinessMetricsError> {
    match value {
        Some(CqlValue::Int(value)) => Ok(*value),
        Some(CqlValue::BigInt(value)) => Ok(*value as i32),
        Some(other) => Err(BusinessMetricsError::Database(format!(
            "Unexpected type for column {idx}: {other:?}"
        ))),
        None => Err(BusinessMetricsError::Database(format!(
            "Missing required value for column {idx}"
        ))),
    }
}

fn read_map_string_i32(
    value: &Option<CqlValue>,
    idx: usize,
) -> Result<HashMap<String, i32>, BusinessMetricsError> {
    match value {
        Some(CqlValue::Map(entries)) => {
            let mut map = HashMap::new();
            for (key, value) in entries {
                let key = match key {
                    CqlValue::Text(text) | CqlValue::Ascii(text) => text.clone(),
                    other => {
                        return Err(BusinessMetricsError::Database(format!(
                            "Unexpected key type for column {idx}: {other:?}"
                        )))
                    }
                };
                let value = match value {
                    CqlValue::Int(value) => *value,
                    CqlValue::BigInt(value) => *value as i32,
                    other => {
                        return Err(BusinessMetricsError::Database(format!(
                            "Unexpected value type for column {idx}: {other:?}"
                        )))
                    }
                };
                map.insert(key, value);
            }
            Ok(map)
        }
        Some(other) => Err(BusinessMetricsError::Database(format!(
            "Unexpected type for column {idx}: {other:?}"
        ))),
        None => Ok(HashMap::new()),
    }
}

fn read_optional_datetime(
    value: &Option<CqlValue>,
    idx: usize,
) -> Result<Option<DateTime<Utc>>, BusinessMetricsError> {
    match value {
        Some(CqlValue::Timestamp(ts)) => (*ts)
            .try_into()
            .map(Some)
            .map_err(|e| BusinessMetricsError::Database(format!("Invalid timestamp {idx}: {e:?}"))),
        Some(other) => Err(BusinessMetricsError::Database(format!(
            "Unexpected type for column {idx}: {other:?}"
        ))),
        None => Ok(None),
    }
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
            "CREATE TABLE IF NOT EXISTS business_metrics_monthly (month text PRIMARY KEY, revenue_gross double, revenue_net double, refunds double, chargebacks double, mrr double, arr double, churn_rate double, active_subscriptions int, new_subscriptions int, canceled_subscriptions int, reactivated_subscriptions int, trials_started int, trials_converted int, tier_purchases map<text, int>, arpu double, ltv double, gross_margin double, notes text, updated_at timestamp)",
            &[],
        )
        .await;

    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS business_metrics_monthly_by_month (bucket text, month text, revenue_gross double, revenue_net double, refunds double, chargebacks double, mrr double, arr double, churn_rate double, active_subscriptions int, new_subscriptions int, canceled_subscriptions int, reactivated_subscriptions int, trials_started int, trials_converted int, tier_purchases map<text, int>, arpu double, ltv double, gross_margin double, notes text, updated_at timestamp, PRIMARY KEY (bucket, month)) WITH CLUSTERING ORDER BY (month DESC)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS business_metrics_events (event_id text PRIMARY KEY, created_at timestamp)",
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
