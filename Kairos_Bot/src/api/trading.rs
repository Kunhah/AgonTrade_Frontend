use axum::{
    extract::{Extension, Path, Query},
    http::StatusCode,
    response::Json,
    Json as JsonBody,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use std::sync::Arc;

use crate::models::{CreateTradeOrder, TradeOrderResponse, TradingHistory};
use crate::utils::validation::*;
use crate::brokers::{
    factory::{BrokerFactory, BrokerConfig},
    traits::{Broker, OrderRequest, OrderSide, OrderType, BrokerType},
};
use crate::security::auth::{Claims, UserInfo};
use crate::security::crypto::{decrypt_api_key};

pub async fn buy_order(
    Extension(pool): Extension<PgPool>,
    JsonBody(request): JsonBody<CreateTradeOrder>,
) -> Result<Json<TradeOrderResponse>, StatusCode> {
    // Get user from request extensions (set by JWT middleware)
    let user = request.extensions().get::<UserInfo>()
        .ok_or(StatusCode::UNAUTHORIZED)?;
    // Validate input
    if !validate_order_type(&request.order_type) {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Invalid order type. Must be BUY or SELL".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    if !validate_order_side(&request.order_side) {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Invalid order side. Must be MARKET or LIMIT".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    // Check if bot exists, is active, and belongs to the user
    let bot = sqlx::query!(
        r#"SELECT id, symbol, simulation_mode, is_active, broker_type as "broker_type: BrokerType", 
           api_key_encrypted, secret_key_encrypted, passphrase_encrypted, user_id FROM trading_bots WHERE id = $1"#,
        request.bot_id
    )
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    // Verify bot belongs to the user
    if bot.user_id.to_string() != user.id {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Trading bot not found or access denied".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    if !bot.is_active {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Trading bot is not active".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    let trade_id = Uuid::new_v4();
    let mut executed_price = Decimal::ZERO;
    let mut executed_quantity = Decimal::ZERO;

    // Execute real trade if not in simulation mode
    if !bot.simulation_mode {
        // Decrypt API credentials
        let master_key = std::env::var("MASTER_ENCRYPTION_KEY")
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        
        let api_key = bot.api_key_encrypted
            .as_ref()
            .and_then(|enc| decrypt_api_key(enc, &master_key).ok())
            .ok_or(StatusCode::BAD_REQUEST)?;
            
        let secret_key = bot.secret_key_encrypted
            .as_ref()
            .and_then(|enc| decrypt_api_key(enc, &master_key).ok())
            .ok_or(StatusCode::BAD_REQUEST)?;
        
        let passphrase = bot.passphrase_encrypted
            .as_ref()
            .and_then(|enc| decrypt_api_key(enc, &master_key).ok());

        // Create broker configuration
        let broker_config = BrokerConfig {
            broker_type: bot.broker_type,
            api_key,
            secret_key,
            passphrase,
            is_testnet: false, // Could be configurable per bot
        };

        // Validate configuration
        if let Err(e) = BrokerFactory::validate_config(&broker_config) {
            return Ok(Json(TradeOrderResponse {
                success: false,
                message: format!("Invalid broker configuration: {}", e),
                trade_id: None,
                executed_price: None,
                executed_quantity: None,
            }));
        }

        // Create broker instance and execute trade
        match BrokerFactory::create_broker(broker_config) {
            Ok(broker) => {
                let order_request = OrderRequest {
                    symbol: bot.symbol.clone(),
                    side: OrderSide::Buy,
                    order_type: OrderType::Market, // Could be configurable
                    quantity: request.quantity,
                    price: None, // Market order
                    stop_price: None,
                    time_in_force: None,
                    leverage: None,
                };

                match broker.place_order(order_request).await {
                    Ok(order_response) => {
                        executed_price = order_response.price;
                        executed_quantity = order_response.filled_quantity;
                    },
                    Err(e) => {
                        return Ok(Json(TradeOrderResponse {
                            success: false,
                            message: format!("Failed to execute buy order: {}", e),
                            trade_id: None,
                            executed_price: None,
                            executed_quantity: None,
                        }));
                    }
                }
            },
            Err(e) => {
                return Ok(Json(TradeOrderResponse {
                    success: false,
                    message: format!("Failed to create broker: {}", e),
                    trade_id: None,
                    executed_price: None,
                    executed_quantity: None,
                }));
            }
        }
    } else {
        // Simulation mode - use mock prices
        executed_price = get_current_market_price(&bot.symbol).await
            .unwrap_or(Decimal::from_f64(50000.0).unwrap());
        executed_quantity = request.quantity;
    }

    let total_amount = executed_quantity * executed_price;

    // Record the trade
    sqlx::query!(
        r#"
        INSERT INTO trading_history (id, bot_id, order_type, quantity, price, total_amount, timestamp)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
        trade_id,
        request.bot_id,
        "BUY",
        executed_quantity,
        executed_price,
        total_amount,
        chrono::Utc::now()
    )
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Update bot statistics
    sqlx::query!(
        "UPDATE trading_bots SET total_trades = total_trades + 1, updated_at = $1 WHERE id = $2",
        chrono::Utc::now(),
        request.bot_id
    )
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(TradeOrderResponse {
        success: true,
        message: if bot.simulation_mode {
            "Simulated buy order executed successfully".to_string()
        } else {
            "Buy order executed successfully".to_string()
        },
        trade_id: Some(trade_id),
        executed_price: Some(current_price),
        executed_quantity: Some(request.quantity),
    }))
}

pub async fn sell_order(
    Extension(pool): Extension<PgPool>,
    JsonBody(request): JsonBody<CreateTradeOrder>,
) -> Result<Json<TradeOrderResponse>, StatusCode> {
    // Get user from request extensions (set by JWT middleware)
    let user = request.extensions().get::<UserInfo>()
        .ok_or(StatusCode::UNAUTHORIZED)?;

    // Validate input
    if !validate_order_type(&request.order_type) {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Invalid order type. Must be BUY or SELL".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    if !validate_order_side(&request.order_side) {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Invalid order side. Must be MARKET or LIMIT".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    // Check if bot exists, is active, and belongs to the user
    let bot = sqlx::query!(
        r#"SELECT id, symbol, simulation_mode, is_active, broker_type as "broker_type: BrokerType",
           api_key_encrypted, secret_key_encrypted, passphrase_encrypted, user_id
        FROM trading_bots WHERE id = $1"#,
        request.bot_id
    )
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    // Verify bot ownership
    if bot.user_id.to_string() != user.id {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Trading bot not found or access denied".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    if !bot.is_active {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Trading bot is not active".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    let trade_id = Uuid::new_v4();
    let mut executed_price = Decimal::ZERO;
    let mut executed_quantity = Decimal::ZERO;

    // Execute real trade if not in simulation mode
    if !bot.simulation_mode {
        // Decrypt API credentials
        let master_key = std::env::var("MASTER_ENCRYPTION_KEY")
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let api_key = bot.api_key_encrypted
            .as_ref()
            .and_then(|enc| decrypt_api_key(enc, &master_key).ok())
            .ok_or(StatusCode::BAD_REQUEST)?;

        let secret_key = bot.secret_key_encrypted
            .as_ref()
            .and_then(|enc| decrypt_api_key(enc, &master_key).ok())
            .ok_or(StatusCode::BAD_REQUEST)?;

        let passphrase = bot.passphrase_encrypted
            .as_ref()
            .and_then(|enc| decrypt_api_key(enc, &master_key).ok());

        // Create broker config
        let broker_config = BrokerConfig {
            broker_type: bot.broker_type,
            api_key,
            secret_key,
            passphrase,
            is_testnet: false,
        };

        if let Err(e) = BrokerFactory::validate_config(&broker_config) {
            return Ok(Json(TradeOrderResponse {
                success: false,
                message: format!("Invalid broker configuration: {}", e),
                trade_id: None,
                executed_price: None,
                executed_quantity: None,
            }));
        }

        // Place sell order
        match BrokerFactory::create_broker(broker_config) {
            Ok(broker) => {
                let order_request = OrderRequest {
                    symbol: bot.symbol.clone(),
                    side: OrderSide::Sell,
                    order_type: OrderType::Market,
                    quantity: request.quantity,
                    price: None,
                    stop_price: None,
                    time_in_force: None,
                    leverage: None,
                };

                match broker.place_order(order_request).await {
                    Ok(order_response) => {
                        executed_price = order_response.price;
                        executed_quantity = order_response.filled_quantity;
                    }
                    Err(e) => {
                        return Ok(Json(TradeOrderResponse {
                            success: false,
                            message: format!("Failed to execute sell order: {}", e),
                            trade_id: None,
                            executed_price: None,
                            executed_quantity: None,
                        }));
                    }
                }
            }
            Err(e) => {
                return Ok(Json(TradeOrderResponse {
                    success: false,
                    message: format!("Failed to create broker: {}", e),
                    trade_id: None,
                    executed_price: None,
                    executed_quantity: None,
                }));
            }
        }
    } else {
        // Simulation mode
        executed_price = get_current_market_price(&bot.symbol).await
            .unwrap_or(Decimal::from_f64(50000.0).unwrap());
        executed_quantity = request.quantity;
    }

    let total_amount = executed_quantity * executed_price;

    // Weighted average buy price
    let avg_buy_price = sqlx::query!(
        r#"
        SELECT SUM(price * quantity) / NULLIF(SUM(quantity), 0) as avg_price
        FROM trading_history
        WHERE bot_id = $1 AND order_type = 'BUY'
        "#,
        request.bot_id
    )
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .and_then(|row| row.avg_price)
    .unwrap_or(executed_price);

    let profit_loss = (executed_price - avg_buy_price) * executed_quantity;

    // Record trade
    sqlx::query!(
        r#"
        INSERT INTO trading_history (id, bot_id, order_type, quantity, price, total_amount, profit_loss, timestamp)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
        trade_id,
        request.bot_id,
        "SELL",
        executed_quantity,
        executed_price,
        total_amount,
        profit_loss,
        chrono::Utc::now()
    )
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Update bot statistics
    let is_winning_trade = profit_loss > Decimal::ZERO;
    sqlx::query!(
        r#"
        UPDATE trading_bots SET 
            total_trades = total_trades + 1,
            winning_trades = winning_trades + $1,
            profit = profit + $2,
            updated_at = $3
        WHERE id = $4
        "#,
        if is_winning_trade { 1 } else { 0 },
        profit_loss,
        chrono::Utc::now(),
        request.bot_id
    )
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(TradeOrderResponse {
        success: true,
        message: if bot.simulation_mode {
            format!("Simulated sell order executed. P&L: {:.4}", profit_loss)
        } else {
            format!("Sell order executed successfully. P&L: {:.4}", profit_loss)
        },
        trade_id: Some(trade_id),
        executed_price: Some(executed_price),
        executed_quantity: Some(executed_quantity),
    }))
}

#[derive(Deserialize)]
pub struct HistoryQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn get_trading_history(
    Extension(pool): Extension<PgPool>,
    Path(bot_id): Path<Uuid>,
    Query(params): Query<HistoryQuery>,
) -> Result<Json<Vec<TradingHistory>>, StatusCode> {
    let limit = params.limit.unwrap_or(100).min(1000);
    let offset = params.offset.unwrap_or(0);

    let history = sqlx::query_as::<_, TradingHistory>(
        r#"
        SELECT * FROM trading_history 
        WHERE bot_id = $1 
        ORDER BY timestamp DESC 
        LIMIT $2 OFFSET $3
        "#
    )
    .bind(bot_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(history))
}

// Mock function to get current market price
async fn get_current_market_price(symbol: &str) -> Result<Decimal, Box<dyn std::error::Error>> {
    // In production, this would connect to real market data APIs
    // For now, return simulated prices
    let price = match symbol {
        "BTCUSDT" => 45000.0 + (rand::random::<f64>() - 0.5) * 1000.0,
        "ETHUSDT" => 3000.0 + (rand::random::<f64>() - 0.5) * 200.0,
        "SOLUSDT" => 100.0 + (rand::random::<f64>() - 0.5) * 10.0,
        "DOGEUSDT" => 0.08 + (rand::random::<f64>() - 0.5) * 0.01,
        _ => 1.0,
    };

    Ok(Decimal::from_f64(price).unwrap_or(Decimal::ONE))
}