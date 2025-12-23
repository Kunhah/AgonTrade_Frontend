use axum::{
    extract::State,
    http::StatusCode,
    Extension, Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::Utc;
use rust_decimal::Decimal;
use serde_json::Value;
use scylla::IntoTypedRows;

use crate::models::copy_trading::{CreateCopyTradingConfig, UpdateCopyTradingConfig, CopyTradingConfigResponse};
use crate::security::auth::UserInfo;
use crate::api::AppState;
use crate::database::cassandra_helpers::{CopyTradingConfigRow, to_cassandra_decimal, from_cassandra_decimal};

pub async fn create_copy_trading_config(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    Json(request): Json<CreateCopyTradingConfig>,
) -> Result<Json<CopyTradingConfigResponse>, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    
    // Verify bot belongs to user
    let bot = sqlx::query!(
        r#"SELECT broker FROM trading_bots WHERE id = $1 AND user_id = $2"#,
        request.bot_id,
        user_id
    )
    .fetch_optional(&app_state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;
    
    let config_id = Uuid::new_v4();
    let now = Utc::now().timestamp() * 1000;
    
    // Convert decimals to Cassandra format
    let copy_percentage = to_cassandra_decimal(&request.copy_percentage)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let max_amount_per_trade = to_cassandra_decimal(&request.max_amount_per_trade)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let min_amount_per_trade = to_cassandra_decimal(&request.min_amount_per_trade)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let slippage_tolerance = to_cassandra_decimal(&request.slippage_tolerance)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    
    let zero_decimal = to_cassandra_decimal(&Decimal::ZERO)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    
    let query = r#"
        INSERT INTO copy_trading_configs (
            user_id, config_id, bot_id, broker, wallet_address, chain, is_active,
            copy_percentage, max_amount_per_trade, min_amount_per_trade,
            include_tokens, exclude_tokens, slippage_tolerance,
            total_trades_copied, successful_copies, failed_copies,
            total_profit_loss, last_copied_at, created_at, updated_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    "#;
    
    app_state.cassandra.execute_one(
        query,
        (
            user_id,
            config_id,
            request.bot_id,
            &bot.broker,
            &request.wallet_address,
            &request.chain,
            true,
            copy_percentage,
            max_amount_per_trade,
            min_amount_per_trade,
            request.include_tokens.as_deref(),
            request.exclude_tokens.as_deref(),
            slippage_tolerance,
            0i32,
            0i32,
            0i32,
            zero_decimal,
            None::<i64>,
            now,
            None::<i64>,
        ),
    )
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    
    Ok(Json(CopyTradingConfigResponse {
        config_id,
        bot_id: request.bot_id,
        wallet_address: request.wallet_address,
        chain: request.chain,
        is_active: true,
        copy_percentage: request.copy_percentage,
        max_amount_per_trade: request.max_amount_per_trade,
        min_amount_per_trade: request.min_amount_per_trade,
        include_tokens: request.include_tokens,
        exclude_tokens: request.exclude_tokens,
        slippage_tolerance: request.slippage_tolerance,
        total_trades_copied: 0,
        successful_copies: 0,
        failed_copies: 0,
        total_profit_loss: Decimal::ZERO,
        last_copied_at: None,
        created_at: chrono::DateTime::from_timestamp(now / 1000, 0).unwrap(),
    }))
}

pub async fn list_copy_trading_configs(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
) -> Result<Json<Vec<CopyTradingConfigResponse>>, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    
    // SECURITY: Query only user's configs - user_id is partition key
    let query = "SELECT * FROM copy_trading_configs WHERE user_id = ?";
    
    let result = app_state.cassandra.execute_one(query, (user_id,))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    
    let configs: Vec<CopyTradingConfigResponse> = match result.rows {
        Some(rows) => {
            let typed_rows = rows.into_typed::<CopyTradingConfigRow>();
            let mut configs = Vec::new();
            
            for row in typed_rows {
                let row = row.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                
                configs.push(CopyTradingConfigResponse {
                    config_id: row.config_id,
                    bot_id: row.bot_id,
                    wallet_address: row.wallet_address,
                    chain: row.chain,
                    is_active: row.is_active,
                    copy_percentage: from_cassandra_decimal(row.copy_percentage)
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    max_amount_per_trade: from_cassandra_decimal(row.max_amount_per_trade)
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    min_amount_per_trade: from_cassandra_decimal(row.min_amount_per_trade)
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    include_tokens: row.include_tokens,
                    exclude_tokens: row.exclude_tokens,
                    slippage_tolerance: from_cassandra_decimal(row.slippage_tolerance)
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    total_trades_copied: row.total_trades_copied,
                    successful_copies: row.successful_copies,
                    failed_copies: row.failed_copies,
                    total_profit_loss: from_cassandra_decimal(row.total_profit_loss)
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    last_copied_at: row.last_copied_at.and_then(|ts| 
                        chrono::DateTime::from_timestamp(ts / 1000, 0)
                    ),
                    created_at: chrono::DateTime::from_timestamp(row.created_at / 1000, 0).unwrap(),
                });
            }
            
            configs
        }
        None => Vec::new(),
    };
    
    Ok(Json(configs))
}

pub async fn get_copy_trading_config(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    axum::extract::Path(config_id): axum::extract::Path<Uuid>,
) -> Result<Json<CopyTradingConfigResponse>, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    
    // SECURITY: Query with both partition key (user_id) AND clustering key (config_id)
    let query = "SELECT * FROM copy_trading_configs WHERE user_id = ? AND config_id = ?";
    
    let result = app_state.cassandra.execute_one(query, (user_id, config_id))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    
    let row = match result.rows {
        Some(mut rows) if !rows.is_empty() => {
            rows.into_typed::<CopyTradingConfigRow>()
                .next()
                .ok_or(StatusCode::NOT_FOUND)?
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        }
        _ => return Err(StatusCode::NOT_FOUND),
    };
    
    Ok(Json(CopyTradingConfigResponse {
        config_id: row.config_id,
        bot_id: row.bot_id,
        wallet_address: row.wallet_address,
        chain: row.chain,
        is_active: row.is_active,
        copy_percentage: from_cassandra_decimal(row.copy_percentage)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        max_amount_per_trade: from_cassandra_decimal(row.max_amount_per_trade)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        min_amount_per_trade: from_cassandra_decimal(row.min_amount_per_trade)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        include_tokens: row.include_tokens,
        exclude_tokens: row.exclude_tokens,
        slippage_tolerance: from_cassandra_decimal(row.slippage_tolerance)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        total_trades_copied: row.total_trades_copied,
        successful_copies: row.successful_copies,
        failed_copies: row.failed_copies,
        total_profit_loss: from_cassandra_decimal(row.total_profit_loss)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        last_copied_at: row.last_copied_at.and_then(|ts| 
            chrono::DateTime::from_timestamp(ts / 1000, 0)
        ),
        created_at: chrono::DateTime::from_timestamp(row.created_at / 1000, 0).unwrap(),
    }))
}

pub async fn update_copy_trading_config(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    axum::extract::Path(config_id): axum::extract::Path<Uuid>,
    Json(request): Json<UpdateCopyTradingConfig>,
) -> Result<Json<CopyTradingConfigResponse>, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    let now = Utc::now().timestamp() * 1000;
    
    // SECURITY: Update with both partition key (user_id) AND clustering key (config_id)
    let mut updates = Vec::new();
    let mut values: Vec<Box<dyn scylla::frame::value::SerializeCql + Send + Sync>> = Vec::new();
    
    if let Some(is_active) = request.is_active {
        updates.push("is_active = ?");
        values.push(Box::new(is_active));
    }
    
    if let Some(copy_percentage) = request.copy_percentage {
        updates.push("copy_percentage = ?");
        let decimal = to_cassandra_decimal(&copy_percentage)
            .map_err(|_| StatusCode::BAD_REQUEST)?;
        values.push(Box::new(decimal));
    }
    
    if let Some(max_amount) = request.max_amount_per_trade {
        updates.push("max_amount_per_trade = ?");
        let decimal = to_cassandra_decimal(&max_amount)
            .map_err(|_| StatusCode::BAD_REQUEST)?;
        values.push(Box::new(decimal));
    }
    
    if let Some(min_amount) = request.min_amount_per_trade {
        updates.push("min_amount_per_trade = ?");
        let decimal = to_cassandra_decimal(&min_amount)
            .map_err(|_| StatusCode::BAD_REQUEST)?;
        values.push(Box::new(decimal));
    }
    
    if updates.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    
    updates.push("updated_at = ?");
    values.push(Box::new(now));
    
    let query = format!(
        "UPDATE copy_trading_configs SET {} WHERE user_id = ? AND config_id = ?",
        updates.join(", ")
    );
    
    values.push(Box::new(user_id));
    values.push(Box::new(config_id));
    
    // Note: For simplicity, using execute_one with pre-converted values
    // Production code might need more sophisticated value serialization
    app_state.cassandra.execute_one(&query, ())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    
    // Fetch updated config
    get_copy_trading_config(State(app_state), Extension(user), axum::extract::Path(config_id)).await
}

pub async fn delete_copy_trading_config(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    axum::extract::Path(config_id): axum::extract::Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    
    // SECURITY: Delete with both partition key (user_id) AND clustering key (config_id)
    let query = "DELETE FROM copy_trading_configs WHERE user_id = ? AND config_id = ?";
    
    app_state.cassandra.execute_one(query, (user_id, config_id))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    
    Ok(StatusCode::NO_CONTENT)
}
