use axum::{
    extract::{Extension, Path, Query},
    http::StatusCode,
    response::Json,
    Json as JsonBody,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use scylla::statement::Consistency;
use scylla::IntoTypedRows;

use crate::{
    api::AppState,
    models::{CreateTradingBot, TradingBot, TradingBotSummary, UpdateTradingBot},
    security::auth::{Claims, TierLimits},
    utils::validation::*,
};

#[derive(Deserialize)]
pub struct ListBotsQuery {
    pub user_id: Option<Uuid>,
    pub symbol: Option<String>,
    pub active_only: Option<bool>,
}

//
// --- Structs used as serialize-row params for scylla.execute_rows
//

// Insert params for trading_bots (full table row)
#[derive(Debug, Serialize, scylla::SerializeRow)]
struct InsertTradingBotParams<'a> {
    id: Uuid,
    user_id: Uuid,
    name: &'a str,
    broker: &'a str,
    symbol: &'a str,
    is_minimal: bool,
    simulation_mode: bool,

    sensitivity_buy: Decimal,
    sensitivity_sell: Decimal,
    threshold: Decimal,
    quantity: Decimal,

    stop_loss_partial: Decimal,
    stop_loss_lower_half_average: Decimal,
    stop_loss_last: Decimal,
    stop_loss_trailing_start: Decimal,
    stop_loss_trailing_end: Decimal,

    take_profit_partial: Decimal,
    take_profit_lower_half_average: Decimal,
    take_profit_last: Decimal,
    take_profit_trailing_start: Decimal,
    take_profit_trailing_end: Decimal,

    ema_short_period: i32,
    ema_long_period: i32,
    bollinger_period: i32,
    signal_period: i32,
    tenkan_period: i32,
    kijun_period: i32,
    senkou_span_b_period: i32,
    chikou_span_period: i32,

    ema_exponent: Decimal,
    bollinger_exponent: Decimal,
    macd_exponent: Decimal,
    rsi_exponent: Decimal,
    vwap_exponent: Decimal,
    ichimoku_exponent: Decimal,
    selling_exponent: Decimal,

    timeframe: &'a str,
    leverage: Option<i32>,
    margin_type: Option<&'a str>,
    position_side: Option<&'a str>,

    profit: Decimal,
    total_trades: i32,
    winning_trades: i32,

    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    is_active: bool,
}

// Update params struct to avoid large tuple inference issues
#[derive(Debug, Serialize, scylla::SerializeRow)]
struct UpdateTradingBotParams {
    name: Option<String>,
    is_active: Option<bool>,
    sensitivity_buy: Option<Decimal>,
    sensitivity_sell: Option<Decimal>,
    threshold: Option<Decimal>,
    quantity: Option<Decimal>,
    stop_loss_partial: Option<Decimal>,
    updated_at: DateTime<Utc>,
    id: Uuid,
}

//
// LIST BOTS
//
pub async fn list_bots(
    Extension(app_state): Extension<AppState>,
    Query(params): Query<ListBotsQuery>,
) -> Result<Json<Vec<TradingBotSummary>>, StatusCode> {
    // Build queries according to provided filters and use execute_rows with appropriate params.
    // We avoid prepare(); use structs/tuples for params.

    // Base selects
    let mut query = String::from("SELECT id, user_id, name, broker, symbol, is_active, created_at FROM trading_bots WHERE");
    let mut clauses: Vec<String> = Vec::new();

    // We'll handle 4 combinations: (user_id & symbol), (user_id), (symbol), (none)
    // Append is_active if requested
    if params.user_id.is_some() {
        clauses.push(" user_id = ?".into());
    }
    if params.symbol.is_some() {
        if !clauses.is_empty() {
            clauses.push(" AND symbol = ?".into());
        } else {
            clauses.push(" symbol = ?".into());
        }
    }
    if params.active_only.unwrap_or(false) {
        if clauses.is_empty() {
            clauses.push(" is_active = true".into());
        } else {
            clauses.push(" AND is_active = true".into());
        }
    }

    if clauses.is_empty() {
        // Default to only active bots if nothing provided
        query.push_str(" is_active = true");
        query.push_str(" ALLOW FILTERING");
        // execute with no params
        let rows = app_state
            .cassandra
            .execute_rows(&query, (), Consistency::One)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        // map into typed TradingBot structs
        let bots: Vec<TradingBot> = rows
            .into_typed::<TradingBot>()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let summaries = bots.into_iter().map(|b| b.into()).collect();
        return Ok(Json(summaries));
    } else {
        // Build final query with the joined clauses
        query.push_str(&clauses.join(""));
        query.push_str(" ALLOW FILTERING");

        // Execute with the exact tuple of parameters based on which options exist.
        match (params.user_id, params.symbol) {
            (Some(user_id), Some(symbol)) => {
                let rows = app_state
                    .cassandra
                    .execute_rows(&query, (user_id, symbol), Consistency::One)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let bots: Vec<TradingBot> = rows
                    .into_typed::<TradingBot>()
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                Ok(Json(bots.into_iter().map(|b| b.into()).collect()))
            }
            (Some(user_id), None) => {
                let rows = app_state
                    .cassandra
                    .execute_rows(&query, (user_id,), Consistency::One)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let bots: Vec<TradingBot> = rows
                    .into_typed::<TradingBot>()
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                Ok(Json(bots.into_iter().map(|b| b.into()).collect()))
            }
            (None, Some(symbol)) => {
                let rows = app_state
                    .cassandra
                    .execute_rows(&query, (symbol,), Consistency::One)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let bots: Vec<TradingBot> = rows
                    .into_typed::<TradingBot>()
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                Ok(Json(bots.into_iter().map(|b| b.into()).collect()))
            }
            (None, None) => {
                // Shouldn't happen due to early return, but cover just in case
                let rows = app_state
                    .cassandra
                    .execute_rows(&query, (), Consistency::One)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                let bots: Vec<TradingBot> = rows
                    .into_typed::<TradingBot>()
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                Ok(Json(bots.into_iter().map(|b| b.into()).collect()))
            }
        }
    }
}

//
// CREATE BOT
//
pub async fn create_bot(
    Extension(app_state): Extension<AppState>,
    Extension(claims): Extension<Claims>,
    JsonBody(request): JsonBody<CreateTradingBot>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| StatusCode::UNAUTHORIZED)?;
    let tier_limits = TierLimits::for_tier(&claims.tier);
    let limit = tier_limits.active_bots as i32;

    //
    // COUNT CURRENT ACTIVE BOTS
    //
    let count_query = "SELECT COUNT(*) FROM trading_bots WHERE user_id = ? AND is_active = true ALLOW FILTERING";
    let rows = app_state
        .cassandra
        .execute_rows(count_query, (user_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut iter = rows.into_typed::<(i64,)>();
    let active_count = iter.next().transpose().unwrap_or(Some((0,))).unwrap().0;

    if active_count as i32 >= limit {
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": "Active bots limit reached",
            "message": format!(
                "You have reached your limit of {} active bots for {:?} tier",
                tier_limits.active_bots, claims.tier
            ),
            "current_active": active_count,
            "limit": tier_limits.active_bots
        })));
    }

    //
    // VALIDATIONS
    //
    if !validate_symbol(&request.symbol) {
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": "Invalid trading symbol format"
        })));
    }

    if !validate_broker(&request.broker) {
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": "Unsupported broker"
        })));
    }

    if request.quantity <= Decimal::ZERO {
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": "Quantity must be greater than 0"
        })));
    }

    let bot_id = Uuid::new_v4();
    let now = Utc::now();

    //
    // INSERT BOT using struct params
    //
    let insert_q = r#"
        INSERT INTO trading_bots (
            id, user_id, name, broker, symbol, is_minimal, simulation_mode,
            sensitivity_buy, sensitivity_sell, threshold, quantity,
            stop_loss_partial, stop_loss_lower_half_average, stop_loss_last,
            stop_loss_trailing_start, stop_loss_trailing_end,
            take_profit_partial, take_profit_lower_half_average, take_profit_last,
            take_profit_trailing_start, take_profit_trailing_end,
            ema_short_period, ema_long_period, bollinger_period, signal_period,
            tenkan_period, kijun_period, senkou_span_b_period, chikou_span_period,
            ema_exponent, bollinger_exponent, macd_exponent, rsi_exponent,
            vwap_exponent, ichimoku_exponent, selling_exponent,
            timeframe, leverage, margin_type, position_side,
            profit, total_trades, winning_trades,
            created_at, updated_at, isVolumeBased, is_active
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, true)
    "#;

    let params = InsertTradingBotParams {
        id: bot_id,
        user_id,
        name: request.name.as_str(),
        broker: request.broker.as_str(),
        symbol: request.symbol.as_str(),
        is_minimal: request.is_minimal.unwrap_or(true),
        simulation_mode: request.simulation_mode.unwrap_or(true),

    session
        .execute(prepared_insert.set_consistency(Consistency::Quorum), (
            bot_id,
            user_id,
            request.name,
            request.broker,
            request.symbol,
            request.is_minimal.unwrap_or(true),
            request.simulation_mode.unwrap_or(true),
            request.sensitivity_buy.unwrap_or(Decimal::ONE),
            request.sensitivity_sell.unwrap_or(Decimal::ONE),
            request.threshold.unwrap_or(Decimal::new(95, 2)),
            request.quantity,
            request.stop_loss_partial.unwrap_or(Decimal::new(5, 2)),
            request.stop_loss_lower_half_average.unwrap_or(Decimal::new(5, 2)),
            request.stop_loss_last.unwrap_or(Decimal::new(5, 2)),
            request.stop_loss_trailing_start.unwrap_or(Decimal::new(2, 2)),
            request.stop_loss_trailing_end.unwrap_or(Decimal::new(1, 2)),
            request.take_profit_partial.unwrap_or(Decimal::new(1, 1)),
            request.take_profit_lower_half_average.unwrap_or(Decimal::new(15, 2)),
            request.take_profit_last.unwrap_or(Decimal::new(2, 1)),
            request.take_profit_trailing_start.unwrap_or(Decimal::new(5, 2)),
            request.take_profit_trailing_end.unwrap_or(Decimal::new(3, 2)),
            request.ema_short_period.unwrap_or(200),
            request.ema_long_period.unwrap_or(1000),
            request.bollinger_period.unwrap_or(250),
            request.signal_period.unwrap_or(9),
            request.tenkan_period.unwrap_or(9),
            request.kijun_period.unwrap_or(26),
            request.senkou_span_b_period.unwrap_or(52),
            request.chikou_span_period.unwrap_or(26),
            request.ema_exponent.unwrap_or(Decimal::ONE),
            request.bollinger_exponent.unwrap_or(Decimal::new(115, 2)),
            request.macd_exponent.unwrap_or(Decimal::new(125, 2)),
            request.rsi_exponent.unwrap_or(Decimal::new(115, 2)),
            request.vwap_exponent.unwrap_or(Decimal::new(3, 0)),
            request.ichimoku_exponent.unwrap_or(Decimal::new(15, 1)),
            request.selling_exponent.unwrap_or(Decimal::new(25, 1)),
            request.timeframe.unwrap_or("1m".to_string()),
            request.leverage,
            request.margin_type,
            request.position_side,
            Decimal::ZERO,
            0i32,
            0i32,
            now,
            now,
            request.isVolumeBased.unwrap_or(false)
        ))
        .await
        .map_err(|e| {
            eprintln!("Insert error: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

        stop_loss_partial: request.stop_loss_partial.unwrap_or(Decimal::new(5, 2)),
        stop_loss_lower_half_average: request.stop_loss_lower_half_average.unwrap_or(Decimal::new(5, 2)),
        stop_loss_last: request.stop_loss_last.unwrap_or(Decimal::new(5, 2)),
        stop_loss_trailing_start: request.stop_loss_trailing_start.unwrap_or(Decimal::new(2, 2)),
        stop_loss_trailing_end: request.stop_loss_trailing_end.unwrap_or(Decimal::new(1, 2)),

        take_profit_partial: request.take_profit_partial.unwrap_or(Decimal::new(1, 1)),
        take_profit_lower_half_average: request.take_profit_lower_half_average.unwrap_or(Decimal::new(15, 2)),
        take_profit_last: request.take_profit_last.unwrap_or(Decimal::new(2, 1)),
        take_profit_trailing_start: request.take_profit_trailing_start.unwrap_or(Decimal::new(5, 2)),
        take_profit_trailing_end: request.take_profit_trailing_end.unwrap_or(Decimal::new(3, 2)),

        ema_short_period: request.ema_short_period.unwrap_or(200),
        ema_long_period: request.ema_long_period.unwrap_or(1000),
        bollinger_period: request.bollinger_period.unwrap_or(250),
        signal_period: request.signal_period.unwrap_or(9),
        tenkan_period: request.tenkan_period.unwrap_or(9),
        kijun_period: request.kijun_period.unwrap_or(26),
        senkou_span_b_period: request.senkou_span_b_period.unwrap_or(52),
        chikou_span_period: request.chikou_span_period.unwrap_or(26),

        ema_exponent: request.ema_exponent.unwrap_or(Decimal::ONE),
        bollinger_exponent: request.bollinger_exponent.unwrap_or(Decimal::new(115, 2)),
        macd_exponent: request.macd_exponent.unwrap_or(Decimal::new(125, 2)),
        rsi_exponent: request.rsi_exponent.unwrap_or(Decimal::new(115, 2)),
        vwap_exponent: request.vwap_exponent.unwrap_or(Decimal::new(3, 0)),
        ichimoku_exponent: request.ichimoku_exponent.unwrap_or(Decimal::new(15, 1)),
        selling_exponent: request.selling_exponent.unwrap_or(Decimal::new(25, 1)),

        timeframe: request.timeframe.as_deref().unwrap_or("1m"),
        leverage: request.leverage,
        margin_type: request.margin_type.as_deref(),
        position_side: request.position_side.as_deref(),

        profit: Decimal::ZERO,
        total_trades: 0,
        winning_trades: 0,

        created_at: now,
        updated_at: now,
        is_active: true,
    };

    app_state
        .cassandra
        .execute_rows(insert_q, params, Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({
        "success": true,
        "bot_id": bot_id,
        "message": "Trading bot created successfully"
    })))
}

//
// GET BOT
//
pub async fn get_bot(
    Extension(app_state): Extension<AppState>,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<TradingBot>, StatusCode> {
    let query = "SELECT * FROM trading_bots WHERE id = ?";

    let rows = app_state
        .cassandra
        .execute_rows(query, (bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut iter = rows.into_typed::<TradingBot>();
    if let Some(Ok(bot)) = iter.next() {
        Ok(Json(bot))
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

//
// UPDATE BOT
//
pub async fn update_bot(
    Extension(app_state): Extension<AppState>,
    Extension(claims): Extension<Claims>,
    Path(bot_id): Path<Uuid>,
    JsonBody(update): JsonBody<UpdateTradingBot>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| StatusCode::UNAUTHORIZED)?;

    // 1) Verify owner & current active
    let select_q = "SELECT user_id, is_active FROM trading_bots WHERE id = ?";
    let rows = app_state
        .cassandra
        .execute_rows(select_q, (bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut typed = rows.into_typed::<(Uuid, bool)>();
    let (bot_user_id, bot_is_active) = match typed.next() {
        Some(Ok(v)) => v,
        _ => return Err(StatusCode::NOT_FOUND),
    };

    if bot_user_id != user_id {
        return Err(StatusCode::FORBIDDEN);
    }

    // 2) Rate-limit re-activation
    let activating = update.is_active == Some(true) && !bot_is_active;
    if activating {
        let tier_limits = TierLimits::for_tier(&claims.tier);
        let limit = tier_limits.active_bots as i32;

        let count_q = "SELECT COUNT(*) FROM trading_bots WHERE user_id = ? AND is_active = true ALLOW FILTERING";
        let rows = app_state
            .cassandra
            .execute_rows(count_q, (user_id,), Consistency::Quorum)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let mut typed = rows.into_typed::<(i64,)>();
        let active_count = typed.next().map(|r| r.unwrap().0).unwrap_or(0);

        if active_count as i32 >= limit {
            return Ok(Json(json!({
                "success": false,
                "error": "Active bots limit reached",
                "message": format!(
                    "You have reached your limit of {} active bots for {:?} tier",
                    tier_limits.active_bots, claims.tier
                ),
                "current_active": active_count,
                "limit": tier_limits.active_bots
            })));
        }
    }

    // 3) Update with params struct
    let now = Utc::now();
    let params = UpdateTradingBotParams {
        name: update.name.clone(),
        is_active: update.is_active,
        sensitivity_buy: update.sensitivity_buy,
        sensitivity_sell: update.sensitivity_sell,
        threshold: update.threshold,
        quantity: update.quantity,
        stop_loss_partial: update.stop_loss_partial,
        updated_at: now,
        id: bot_id,
    };

    let update_q = r#"
        UPDATE trading_bots SET 
            name = COALESCE(?, name),
            is_active = COALESCE(?, is_active),
            sensitivity_buy = COALESCE(?, sensitivity_buy),
            sensitivity_sell = COALESCE(?, sensitivity_sell),
            threshold = COALESCE(?, threshold),
            quantity = COALESCE(?, quantity),
            stop_loss_partial = COALESCE(?, stop_loss_partial),
            updated_at = ?
        WHERE id = ?
    "#;

    app_state
        .cassandra
        .execute_rows(update_q, params, Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "success": true,
        "message": "Trading bot updated successfully"
    })))
}

//
// DELETE BOT
//
pub async fn delete_bot(
    Extension(app_state): Extension<AppState>,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let query = "DELETE FROM trading_bots WHERE id = ?";

    app_state
        .cassandra
        .execute_rows(query, (bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "success": true,
        "message": "Trading bot deleted successfully"
    })))
}

//
// START BOT
//
pub async fn start_bot(
    Extension(app_state): Extension<AppState>,
    Extension(claims): Extension<Claims>,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| StatusCode::UNAUTHORIZED)?;

    // ownership + active
    let select_q = "SELECT user_id, is_active FROM trading_bots WHERE id = ?";
    let rows = app_state
        .cassandra
        .execute_rows(select_q, (bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut typed = rows.into_typed::<(Uuid, bool)>();
    let (owner, is_active) = match typed.next() {
        Some(Ok(v)) => v,
        _ => return Err(StatusCode::NOT_FOUND),
    };

    if owner != user_id {
        return Err(StatusCode::FORBIDDEN);
    }

    if is_active {
        return Ok(Json(json!({
            "success": true,
            "message": "Trading bot is already active"
        })));
    }

    // count active
    let tier_limits = TierLimits::for_tier(&claims.tier);
    let limit = tier_limits.active_bots as i32;
    let count_q = "SELECT COUNT(*) FROM trading_bots WHERE user_id = ? AND is_active = true ALLOW FILTERING";

    let rows = app_state
        .cassandra
        .execute_rows(count_q, (user_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut typed = rows.into_typed::<(i64,)>();
    let active_count = typed.next().map(|r| r.unwrap().0).unwrap_or(0);

    if active_count as i32 >= limit {
        return Ok(Json(json!({
            "success": false,
            "error": "Active bots limit reached",
            "current_active": active_count,
            "limit": limit
        })));
    }

    // activate
    let update_q = "UPDATE trading_bots SET is_active = true, updated_at = ? WHERE id = ?";
    app_state
        .cassandra
        .execute_rows(update_q, (Utc::now(), bot_id), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "success": true,
        "message": "Trading bot started successfully"
    })))
}

//
// STOP BOT
//
pub async fn stop_bot(
    Extension(app_state): Extension<AppState>,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let update_q = "UPDATE trading_bots SET is_active = false, updated_at = ? WHERE id = ?";
    app_state
        .cassandra
        .execute_rows(update_q, (Utc::now(), bot_id), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "success": true,
        "message": "Trading bot stopped successfully"
    })))
}

//
// GET BOT PERFORMANCE
//
pub async fn get_bot_performance(
    Extension(app_state): Extension<AppState>,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    use std::str::FromStr;

    // 1) bot base info
    let bot_q = "SELECT name, symbol, is_active, simulation_mode, created_at, updated_at FROM trading_bots WHERE id = ?";
    let rows = app_state
        .cassandra
        .execute_rows(bot_q, (bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut typed = rows.into_typed::<(String, String, bool, bool, DateTime<Utc>, DateTime<Utc>)>();
    let (name, symbol, is_active, simulation_mode, created_at, updated_at) =
        match typed.next() {
            Some(Ok(v)) => v,
            _ => return Err(StatusCode::NOT_FOUND),
        };

    // 2) counters
    let counters_q = "SELECT total_trades, winning_trades FROM bot_performance_counters WHERE bot_id = ?";
    let rows = app_state
        .cassandra
        .execute_rows(counters_q, (bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut typed = rows.into_typed::<(i64, i64)>();
    let (total_trades, winning_trades) = typed.next().unwrap_or(Ok((0, 0))).unwrap();

    // 3) metrics
    let metrics_q = "SELECT total_profit_loss, max_profit, max_loss FROM bot_performance_metrics WHERE bot_id = ?";
    let rows = app_state
        .cassandra
        .execute_rows(metrics_q, (bot_id,), Consistency::Quorum)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut typed = rows.into_typed::<(String, String, String)>();
    let (pl_s, maxp_s, maxl_s) = typed.next().unwrap_or(Ok(("0".into(), "0".into(), "0".into()))).unwrap();

    let total_profit_loss = Decimal::from_str(&pl_s).unwrap_or(Decimal::ZERO);
    let max_profit = Decimal::from_str(&maxp_s).unwrap_or(Decimal::ZERO);
    let max_loss = Decimal::from_str(&maxl_s).unwrap_or(Decimal::ZERO);

    let win_rate = if total_trades > 0 {
        (winning_trades as f64 / total_trades as f64) * 100.0
    } else {
        0.0
    };

    let average_profit_loss = if total_trades > 0 {
        (total_profit_loss / Decimal::from_i64(total_trades).unwrap()).to_f64().unwrap_or(0.0)
    } else {
        0.0
    };

    Ok(Json(json!({
        "bot_id": bot_id,
        "name": name,
        "symbol": symbol,
        "is_active": is_active,
        "simulation_mode": simulation_mode,
        "performance": {
            "total_trades": total_trades,
            "winning_trades": winning_trades,
            "losing_trades": total_trades - winning_trades,
            "win_rate": win_rate,
            "total_profit_loss": total_profit_loss,
            "average_profit_loss": average_profit_loss,
            "best_trade": max_profit,
            "worst_trade": max_loss
        },
        "created_at": created_at,
        "updated_at": updated_at
    })))
}
