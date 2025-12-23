use axum::{
    extract::{Extension, Path, Query as AxumQuery},
    http::StatusCode,
    response::Json,
    Json as JsonBody,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;
use rust_decimal::Decimal;
use std::str::FromStr;
use rust_decimal::prelude::FromPrimitive;
use std::sync::Arc;

use scylla::statement::Consistency;
use scylla::frame::response::result::Row;

use crate::models::{CreateTradeOrder, TradeOrderResponse, TradingHistory};
use crate::utils::validation::*;
use crate::brokers::{
    factory::{BrokerFactory, BrokerConfig},
    traits::{Broker, OrderRequest, OrderSide, OrderType, BrokerType},
};
use crate::security::auth::UserInfo;
use crate::security::crypto::decrypt_api_key;
use crate::api::AppState;
use crate::database::cassandra_helpers::{to_cassandra_decimal, from_cassandra_decimal};

/// Typed representation of a trading_bots row (used by both buy & sell)
#[derive(Debug, scylla::FromRow)]
struct BotRow {
    id: Uuid,
    symbol: String,
    simulation_mode: bool,
    is_active: bool,
    broker: String,
    api_key_encrypted: Option<String>,
    secret_key_encrypted: Option<String>,
    passphrase_encrypted: Option<String>,
    user_id: Uuid,
}

/// Typed representation for metrics row (from bot_performance_metrics)
#[derive(Debug, scylla::FromRow)]
struct MetricsRow {
    max_profit: Option<String>, // stored as text or decimal string
    max_loss: Option<String>,
    total_profit_loss: Option<String>,
}

/// Typed representation for history row (if TradingHistory derives FromRow)
#[derive(Debug, scylla::FromRow)]
struct HistoryRow {
    id: Uuid,
    bot_id: Uuid,
    order_type: String,
    quantity: String,
    price: String,
    total_amount: String,
    profit_loss: String,
    timestamp: i64,
}

/// BUY ORDER
pub async fn buy_order(
    axum::extract::State(app_state): axum::extract::State<AppState>,
    Extension(user): Extension<UserInfo>,
    JsonBody(request): JsonBody<CreateTradeOrder>,
) -> Result<Json<TradeOrderResponse>, StatusCode> {
    // Validate inputs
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

    // Fetch bot from Cassandra
    let select_bot_q = r#"
        SELECT id, symbol, simulation_mode, is_active, broker,
               api_key_encrypted, secret_key_encrypted, passphrase_encrypted, user_id
        FROM trading_bots WHERE id = ?
    "#;

    let bot_rows = app_state.cassandra
        .execute_rows(select_bot_q, (request.bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let bot_row = if bot_rows.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    } else {
        // convert first row to BotRow
        bot_rows[0]
            .clone()
            .into_typed::<BotRow>()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };

    // Verify ownership
    if bot_row.user_id.to_string() != user.id {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Trading bot not found or access denied".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    if !bot_row.is_active {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Trading bot is not active".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    let symbol = bot_row.symbol.clone();
    let simulation_mode = bot_row.simulation_mode;
    let broker_str = bot_row.broker.clone();

    let api_key_encrypted = bot_row.api_key_encrypted.clone();
    let secret_key_encrypted = bot_row.secret_key_encrypted.clone();
    let passphrase_encrypted = bot_row.passphrase_encrypted.clone();

    let trade_id = Uuid::new_v4();
    let mut executed_price = Decimal::ZERO;
    let mut executed_quantity = Decimal::ZERO;

    // Execute trade (or simulation)
    if !simulation_mode {
        let master_key = std::env::var("MASTER_ENCRYPTION_KEY")
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let api_key = api_key_encrypted
            .and_then(|enc| decrypt_api_key(&enc, &master_key).ok())
            .ok_or(StatusCode::BAD_REQUEST)?;

        let secret_key = secret_key_encrypted
            .and_then(|enc| decrypt_api_key(&enc, &master_key).ok())
            .ok_or(StatusCode::BAD_REQUEST)?;

        let passphrase = passphrase_encrypted
            .and_then(|enc| decrypt_api_key(&enc, &master_key).ok());

        let broker_type = match broker_str.to_lowercase().as_str() {
            "binance_spot" => BrokerType::BinanceSpot,
            "binance_futures" => BrokerType::BinanceFutures,
            "coinbase" => BrokerType::Coinbase,
            "kraken" => BrokerType::Kraken,
            _ => {
                return Ok(Json(TradeOrderResponse {
                    success: false,
                    message: format!("Unsupported broker: {}", broker_str),
                    trade_id: None,
                    executed_price: None,
                    executed_quantity: None,
                }));
            }
        };

        let broker_config = BrokerConfig {
            broker_type,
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

        match BrokerFactory::create_broker(broker_config) {
            Ok(broker) => {
                let order_request = OrderRequest {
                    symbol: symbol.clone(),
                    side: OrderSide::Buy,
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
                            message: format!("Failed to execute buy order: {}", e),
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
        executed_price = get_current_market_price(&symbol)
            .await
            .unwrap_or(Decimal::new(50000, 0));
        executed_quantity = request.quantity;
    }

    let total_amount = executed_quantity * executed_price;

    // Insert trading history (use decimals converted via helper)
    let insert_trade_q = r#"
        INSERT INTO trading_history (id, bot_id, order_type, quantity, price, total_amount, profit_loss, timestamp)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?)
    "#;

    let qty_dec = to_cassandra_decimal(&executed_quantity).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let price_dec = to_cassandra_decimal(&executed_price).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let total_dec = to_cassandra_decimal(&total_amount).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let profit_dec = to_cassandra_decimal(&Decimal::ZERO).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let now_ms = Utc::now().timestamp_millis();

    app_state.cassandra
        .execute_rows(
            insert_trade_q,
            (
                trade_id,
                request.bot_id,
                "BUY",
                qty_dec,
                price_dec,
                total_dec,
                profit_dec,
                now_ms,
            ),
            Consistency::Quorum,
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Increment counters
    let inc_counters_q = r#"UPDATE bot_performance_counters SET total_trades = total_trades + 1 WHERE bot_id = ?"#;
    app_state.cassandra
        .execute_rows(inc_counters_q, (request.bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // (Optional) update metrics is omitted for buy as before

    Ok(Json(TradeOrderResponse {
        success: true,
        message: if simulation_mode {
            "Simulated buy order executed successfully".to_string()
        } else {
            "Buy order executed successfully".to_string()
        },
        trade_id: Some(trade_id),
        executed_price: Some(executed_price),
        executed_quantity: Some(executed_quantity),
    }))
}

/// SELL ORDER
pub async fn sell_order(
    axum::extract::State(app_state): axum::extract::State<AppState>,
    Extension(user): Extension<UserInfo>,
    JsonBody(request): JsonBody<CreateTradeOrder>,
) -> Result<Json<TradeOrderResponse>, StatusCode> {
    // Validate inputs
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

    // Fetch bot
    let select_bot_q = r#"
        SELECT id, symbol, simulation_mode, is_active, broker,
               api_key_encrypted, secret_key_encrypted, passphrase_encrypted, user_id
        FROM trading_bots WHERE id = ?
    "#;

    let bot_rows = app_state.cassandra
        .execute_rows(select_bot_q, (request.bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if bot_rows.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }

    let bot_row = bot_rows[0]
        .clone()
        .into_typed::<BotRow>()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if bot_row.user_id.to_string() != user.id {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Trading bot not found or access denied".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    if !bot_row.is_active {
        return Ok(Json(TradeOrderResponse {
            success: false,
            message: "Trading bot is not active".to_string(),
            trade_id: None,
            executed_price: None,
            executed_quantity: None,
        }));
    }

    let symbol = bot_row.symbol.clone();
    let simulation_mode = bot_row.simulation_mode;
    let broker_str = bot_row.broker.clone();

    let api_key_encrypted = bot_row.api_key_encrypted.clone();
    let secret_key_encrypted = bot_row.secret_key_encrypted.clone();
    let passphrase_encrypted = bot_row.passphrase_encrypted.clone();

    let trade_id = Uuid::new_v4();
    let mut executed_price = Decimal::ZERO;
    let mut executed_quantity = Decimal::ZERO;

    // Execute or simulate
    if !simulation_mode {
        let master_key = std::env::var("MASTER_ENCRYPTION_KEY").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let api_key = api_key_encrypted.and_then(|enc| decrypt_api_key(&enc, &master_key).ok()).ok_or(StatusCode::BAD_REQUEST)?;
        let secret_key = secret_key_encrypted.and_then(|enc| decrypt_api_key(&enc, &master_key).ok()).ok_or(StatusCode::BAD_REQUEST)?;
        let passphrase = passphrase_encrypted.and_then(|enc| decrypt_api_key(&enc, &master_key).ok());

        let broker_type = match broker_str.to_lowercase().as_str() {
            "binance_spot" => BrokerType::BinanceSpot,
            "binance_futures" => BrokerType::BinanceFutures,
            "coinbase" => BrokerType::Coinbase,
            "kraken" => BrokerType::Kraken,
            "kraken_futures" => BrokerType::KrakenFutures,
            "onchain" => BrokerType::OnChain,
            _ => return Ok(Json(TradeOrderResponse {
                success: false,
                message: format!("Unsupported broker: {}", broker_str),
                trade_id: None,
                executed_price: None,
                executed_quantity: None,
            })),
        };

        let broker_config = BrokerConfig { broker_type, api_key, secret_key, passphrase, is_testnet: false };
        if let Err(e) = BrokerFactory::validate_config(&broker_config) {
            return Ok(Json(TradeOrderResponse {
                success: false,
                message: format!("Invalid broker configuration: {}", e),
                trade_id: None,
                executed_price: None,
                executed_quantity: None,
            }));
        }

        match BrokerFactory::create_broker(broker_config) {
            Ok(broker) => {
                let order_request = OrderRequest {
                    symbol: symbol.clone(),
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
                    },
                    Err(e) => return Ok(Json(TradeOrderResponse {
                        success: false,
                        message: format!("Failed to execute sell order: {}", e),
                        trade_id: None,
                        executed_price: None,
                        executed_quantity: None,
                    })),
                }
            },
            Err(e) => return Ok(Json(TradeOrderResponse {
                success: false,
                message: format!("Failed to create broker: {}", e),
                trade_id: None,
                executed_price: None,
                executed_quantity: None,
            })),
        }
    } else {
        executed_price = get_current_market_price(&symbol).await.unwrap_or(Decimal::new(50000, 0));
        executed_quantity = request.quantity;
    }

    let total_amount = executed_price * executed_quantity;

    // Compute P&L using metrics table
    let select_avg_q = r#"SELECT total_profit_loss, total_trades FROM bot_performance_metrics WHERE bot_id = ?"#;
    let avg_rows = app_state.cassandra
        .execute_rows(select_avg_q, (request.bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let avg_buy_price = if !avg_rows.is_empty() {
        let mrow = avg_rows[0].clone().into_typed::<MetricsRow>().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let total_profit_loss = mrow.total_profit_loss.unwrap_or_else(|| "0".to_string());
        let total_trades = {
            // we'll try to read total_trades from a separate table; if missing default 1
            // fallback: assume 1
            1_i64
        };

        let total_profit = Decimal::from_str(&total_profit_loss).unwrap_or(Decimal::ZERO);
        if total_trades == 0 {
            executed_price
        } else {
            total_profit / Decimal::from_i64(total_trades).unwrap_or(Decimal::ONE)
        }
    } else {
        executed_price
    };

    let profit_loss = (executed_price - avg_buy_price) * executed_quantity;

    // Insert trading history
    let insert_trade_q = r#"
        INSERT INTO trading_history (id, bot_id, order_type, quantity, price, total_amount, profit_loss, timestamp)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?)
    "#;

    let qty_dec = to_cassandra_decimal(&executed_quantity).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let price_dec = to_cassandra_decimal(&executed_price).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let total_dec = to_cassandra_decimal(&total_amount).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let profit_dec = to_cassandra_decimal(&profit_loss).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let now_ms = Utc::now().timestamp_millis();

    app_state.cassandra
        .execute_rows(
            insert_trade_q,
            (
                trade_id,
                request.bot_id,
                "SELL",
                qty_dec,
                price_dec,
                total_dec,
                profit_dec,
                now_ms,
            ),
            Consistency::Quorum,
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Update counters
    let is_winning_trade = profit_loss > Decimal::ZERO;
    let update_counters_q = r#"UPDATE bot_performance_counters SET total_trades = total_trades + 1, winning_trades = winning_trades + ? WHERE bot_id = ?"#;
    app_state.cassandra
        .execute_rows(update_counters_q, (if is_winning_trade {1_i64} else {0_i64}, request.bot_id), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Update metrics (read-modify-write)
    let select_metrics_q = r#"SELECT max_profit, max_loss, total_profit_loss FROM bot_performance_metrics WHERE bot_id = ?"#;
    let metrics_rows = app_state.cassandra
        .execute_rows(select_metrics_q, (request.bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if !metrics_rows.is_empty() {
        let mrow = metrics_rows[0].clone().into_typed::<MetricsRow>().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let prev_max = Decimal::from_str(mrow.max_profit.as_deref().unwrap_or("0")).unwrap_or(Decimal::ZERO);
        let prev_min = Decimal::from_str(mrow.max_loss.as_deref().unwrap_or("0")).unwrap_or(Decimal::ZERO);
        let total_profit = Decimal::from_str(mrow.total_profit_loss.as_deref().unwrap_or("0")).unwrap_or(Decimal::ZERO);

        let max_profit_new = prev_max.max(profit_loss);
        let max_loss_new = prev_min.min(profit_loss);
        let total_profit_new = total_profit + profit_loss;

        let update_metrics_q = r#"UPDATE bot_performance_metrics SET total_profit_loss = ?, max_profit = ?, max_loss = ? WHERE bot_id = ?"#;
        app_state.cassandra
            .execute_rows(
                update_metrics_q,
                (
                    to_cassandra_decimal(&total_profit_new).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    to_cassandra_decimal(&max_profit_new).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    to_cassandra_decimal(&max_loss_new).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
                    request.bot_id,
                ),
                Consistency::Quorum,
            )
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    Ok(Json(TradeOrderResponse {
        success: true,
        message: if simulation_mode {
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
}

pub async fn get_trading_history(
    axum::extract::State(app_state): axum::extract::State<AppState>,
    Path(bot_id): Path<Uuid>,
    AxumQuery(params): AxumQuery<HistoryQuery>,
) -> Result<Json<Vec<TradingHistory>>, StatusCode> {
    let limit = params.limit.unwrap_or(100).min(1000);

    let select_q = r#"
        SELECT id, bot_id, order_type, quantity, price, total_amount, profit_loss, timestamp
        FROM trading_history WHERE bot_id = ? LIMIT ?
    "#;

    let rows = app_state.cassandra
        .execute_rows(select_q, (bot_id, limit), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut history = Vec::new();
    for row in rows {
        let th: TradingHistory = row.into_typed().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        history.push(th);
    }

    Ok(Json(history))
}

// Mock price
async fn get_current_market_price(symbol: &str) -> Result<Decimal, Box<dyn std::error::Error>> {
    let price = match symbol {
        "BTCUSDT" => 45000.0 + (rand::random::<f64>() - 0.5) * 1000.0,
        "ETHUSDT" => 3000.0 + (rand::random::<f64>() - 0.5) * 200.0,
        "SOLUSDT" => 100.0 + (rand::random::<f64>() - 0.5) * 10.0,
        "DOGEUSDT" => 0.08 + (rand::random::<f64>() - 0.5) * 0.01,
        _ => 1.0,
    };
    Ok(Decimal::from_str(&price.to_string()).unwrap_or(Decimal::ONE))
}

fn dec_to_f64(d: &rust_decimal::Decimal) -> f64 {
    d.to_f64().unwrap_or(0.0)
}
fn dec_to_string(d: &rust_decimal::Decimal) -> String {
    d.to_string()
}
