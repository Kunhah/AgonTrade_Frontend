use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    response::Json,
    Json as JsonBody,
};
use serde_json::{json, Value};
use uuid::Uuid;
use chrono::{Utc, Duration};

use scylla::value::Row;
use scylla::statement::Consistency;

use chrono::DateTime;
use chrono::NaiveDateTime;
use chrono::TimeZone;

use scylla::value::CqlDecimal;

use crate::models::{CreateDCAStrategy, UpdateDCAStrategy, DCAStrategyResponse};
use crate::security::auth::UserInfo;
use crate::api::AppState;
use crate::database::cassandra_helpers::{
    DCAStrategyRow, to_cassandra_decimal, from_cassandra_decimal,
};


/// -------------------------------------------------------------
/// CREATE DCA STRATEGY
/// -------------------------------------------------------------

// This struct is necessary because the tuple would be to large, if a tuple is to large it will be necessary to put it in a struct when calling execute_rows()
#[derive(scylla::SerializeRow)]
struct InsertParams<'a> {
    user_id: Uuid,
    strategy_id: Uuid,
    bot_id: Uuid,
    broker: String,
    symbol: &'a str,
    active: bool,
    interval_type: &'a str,
    interval_value: i32,
    next_execution: i64,
    amount_per_execution: CqlDecimal,
    total_budget: CqlDecimal,
    remaining_budget: CqlDecimal,
    executions: i32,
    successes: i32,
    failures: i32,
    zero1: CqlDecimal,
    zero2: CqlDecimal,
    created_at: i64,
    expires_at: Option<i64>,
}

pub async fn create_dca_strategy(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    JsonBody(request): JsonBody<CreateDCAStrategy>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {

    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;

    // Fetch bot to confirm ownership
    let bot_query = "SELECT broker FROM trading_bots WHERE user_id = ? AND bot_id = ?";
    let bot_rows = app_state.cassandra
        .execute_rows(bot_query, (user_id, request.bot_id), Consistency::One)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if bot_rows.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }

    let broker: String = bot_rows[0]
        .get_by_name("broker")
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;


    let strategy_id = Uuid::new_v4();
    let now = Utc::now();

    // Compute next execution
    let next_execution = match request.interval_type.as_str() {
        "minutes" => now + Duration::minutes(request.interval_value as i64),
        "hours" => now + Duration::hours(request.interval_value as i64),
        "days" => now + Duration::days(request.interval_value as i64),
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    // Convert decimals
    let amount_per_execution = to_cassandra_decimal(&request.amount_per_execution)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let total_budget = to_cassandra_decimal(&request.total_budget)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let zero_decimal = to_cassandra_decimal(&CqlDecimal::ZERO)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Insert strategy
    let insert_q = r#"
        INSERT INTO dca_strategies (
            user_id, strategy_id, bot_id, broker, symbol, is_active,
            interval_type, interval_value, next_execution_at,
            amount_per_execution, total_budget, remaining_budget,
            total_executions, successful_executions, failed_executions,
            total_invested, average_buy_price, created_at, expires_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    "#;

    let params = InsertParams {
        user_id,
        strategy_id,
        bot_id: request.bot_id,
        broker,
        symbol: request.symbol.as_str(),
        active: true,
        interval_type: request.interval_type.as_str(),
        interval_value: request.interval_value,
        next_execution: next_execution.timestamp_millis(),
        amount_per_execution: amount_per_execution.clone(),
        total_budget: total_budget.clone(),
        remaining_budget: total_budget,
        executions: 0,
        successes: 0,
        failures: 0,
        zero1: zero_decimal.clone(),
        zero2: zero_decimal,
        created_at: now.timestamp_millis(),
        expires_at: request.expires_at.map(|dt| dt.timestamp_millis()),
    };


    app_state.cassandra
        .execute_rows(
            insert_q,
            params,
            Consistency::One
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(DCAStrategyResponse {
        success: true,
        message: "DCA strategy created successfully".to_string(),
        strategy_id: Some(strategy_id),
        next_execution_at: Some(next_execution),
    }))
}


/// -------------------------------------------------------------
/// LIST STRATEGIES
/// -------------------------------------------------------------
pub async fn list_dca_strategies(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
) -> Result<Json<Vec<Value>>, StatusCode> {

    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;

    let query = "SELECT 
        strategy_id, bot_id, broker, symbol,
        interval_type, interval_value,
        amount_per_execution, total_budget, remaining_budget,
        total_executions, successful_executions, is_active,
        next_execution_at, created_at
    FROM dca_strategies WHERE user_id = ?";

    let rows = app_state.cassandra
        .execute_rows(query, (user_id,), Consistency::One)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut strategies = Vec::with_capacity(rows.len());

    for row in rows.into_typed::<DCAStrategyRow>() {
        let row = row.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        // Decimal conversions
        let amount_per_execution = from_cassandra_decimal(row.amount_per_execution)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let total_budget = from_cassandra_decimal(row.total_budget)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let remaining_budget = from_cassandra_decimal(row.remaining_budget)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        // Convert timestamps
        let next_execution_at = DateTime::<Utc>::from_timestamp_millis(row.next_execution_at);
        let created_at = DateTime::<Utc>::from_timestamp_millis(row.created_at);

        strategies.push(json!({
            "strategy_id": row.strategy_id,
            "bot_id": row.bot_id,
            "broker": row.broker,
            "symbol": row.symbol,
            "interval_type": row.interval_type,
            "interval_value": row.interval_value,

            "amount_per_execution": amount_per_execution,
            "total_budget": total_budget,
            "remaining_budget": remaining_budget,

            "total_executions": row.total_executions,
            "successful_executions": row.successful_executions,
            "is_active": row.is_active,

            "next_execution_at": next_execution_at,
            "created_at": created_at,
        }));
    }

    Ok(Json(strategies))
}



/// -------------------------------------------------------------
/// GET STRATEGY BY ID
/// -------------------------------------------------------------
pub async fn get_dca_strategy(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    Path(strategy_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {

    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;

    let query = "SELECT * FROM dca_strategies WHERE user_id = ? AND strategy_id = ?";

    let mut rows = app_state.cassandra
        .execute_rows(query, (user_id, strategy_id), Consistency::One)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let Some(row) = rows.pop() else {
        return Err(StatusCode::NOT_FOUND);
    };

    let strategy_row: DCAStrategyRow = row
        .into_typed()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let amount = from_cassandra_decimal(strategy_row.amount_per_execution)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let total_budget = from_cassandra_decimal(strategy_row.total_budget)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let remaining = from_cassandra_decimal(strategy_row.remaining_budget)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "strategy_id": strategy_row.strategy_id,
        "bot_id": strategy_row.bot_id,
        "broker": strategy_row.broker,
        "symbol": strategy_row.symbol,
        "interval_type": strategy_row.interval_type,
        "interval_value": strategy_row.interval_value,
        "amount_per_execution": amount,
        "total_budget": total_budget,
        "remaining_budget": remaining,
        "total_executions": strategy_row.total_executions,
        "successful_executions": strategy_row.successful_executions,
        "failed_executions": strategy_row.failed_executions,
        "is_active": strategy_row.is_active,
        "next_execution_at": strategy_row.next_execution_at,
        "created_at": strategy_row.created_at,
    })))
}


/// -------------------------------------------------------------
/// UPDATE STRATEGY
/// -------------------------------------------------------------
pub async fn update_dca_strategy(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    Path(strategy_id): Path<Uuid>,
    JsonBody(request): JsonBody<UpdateDCAStrategy>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {

    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;

    let check_query = "SELECT strategy_id FROM dca_strategies WHERE user_id = ? AND strategy_id = ?";
    let rows = app_state.cassandra
        .execute_rows(check_query, (user_id, strategy_id), Consistency::One)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if rows.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }

    if let Some(is_active) = request.is_active {
        let update_query = "UPDATE dca_strategies SET is_active = ?, updated_at = ? WHERE user_id = ? AND strategy_id = ?";
        let now = Utc::now().timestamp_millis();

        app_state.cassandra
            .execute_rows(update_query, (is_active, now, user_id, strategy_id), Consistency::One)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    Ok(Json(DCAStrategyResponse {
        success: true,
        message: "DCA strategy updated successfully".to_string(),
        strategy_id: Some(strategy_id),
        next_execution_at: Some(Utc::now()),
    }))
}


/// -------------------------------------------------------------
/// DELETE STRATEGY
/// -------------------------------------------------------------
pub async fn delete_dca_strategy(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    Path(strategy_id): Path<Uuid>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {

    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    let query = "DELETE FROM dca_strategies WHERE user_id = ? AND strategy_id = ?";

    app_state.cassandra
        .execute_rows(query, (user_id, strategy_id), Consistency::One)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(DCAStrategyResponse {
        success: true,
        message: "DCA strategy deleted successfully".to_string(),
        strategy_id: Some(strategy_id),
        next_execution_at: None,
    }))
}
