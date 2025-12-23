use axum::{
    extract::{Extension, State},
    http::StatusCode,
    response::Json,
    Json as JsonBody,
};
use serde_json::{json, Value};
use uuid::Uuid;
use chrono::Utc;
use scylla::IntoTypedRows;
use rust_decimal::Decimal;
use scylla::statement::Consistency;

use crate::models::{AddPortfolioSource, PortfolioResponse, SyncResponse};
use crate::security::auth::UserInfo;
use crate::api::AppState;
use crate::database::cassandra_helpers::{PortfolioHoldingRow, from_cassandra_decimal};

pub async fn get_portfolio_summary(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
) -> Result<Json<Value>, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    
    // SECURITY: Query only user's holdings - user_id is partition key
    let query = "SELECT * FROM portfolio_holdings WHERE user_id = ?";
    
    let result = app_state.cassandra.execute_rows(query, (user_id,), Consistency::One)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    
    let (total_value, total_pnl, count) = match result.rows {
        Some(rows) => {
            let holdings: Vec<PortfolioHoldingRow> = rows
                .into_typed::<PortfolioHoldingRow>()
                .filter_map(|r| r.ok())
                .collect();
            
            let total_value: Decimal = holdings.iter()
                .filter_map(|h| from_cassandra_decimal(h.total_value_usd.clone()).ok())
                .sum();
            
            let total_pnl: Decimal = holdings.iter()
                .filter_map(|h| from_cassandra_decimal(h.unrealized_pnl.clone()).ok())
                .sum();
            
            (total_value, total_pnl, holdings.len())
        }
        None => (Decimal::ZERO, Decimal::ZERO, 0),
    };
    
    Ok(Json(json!({
        "success": true,
        "user_id": user_id,
        "total_value_usd": total_value,
        "total_pnl": total_pnl,
        "holdings_count": count,
        "last_synced_at": Utc::now()
    })))
}

pub async fn sync_portfolio(
    State(_app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
) -> Result<Json<SyncResponse>, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    
    // TODO: Implement actual portfolio sync logic
    // This would:
    // 1. Fetch balances from connected CEX accounts via broker APIs
    // 2. Fetch DEX balances from blockchain using Alchemy/QuickNode
    // 3. Fetch DeFi positions from protocol APIs
    // 4. Update portfolio_holdings table with latest data
    // 5. Calculate PNL based on buy prices vs current prices
    
    Ok(Json(SyncResponse {
        success: true,
        message: format!("Portfolio sync initiated for user {}", user_id),
        synced_sources: 0,
        synced_holdings: 0,
        errors: vec![],
    }))
}

pub async fn add_portfolio_source(
    State(_app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
    JsonBody(request): JsonBody<AddPortfolioSource>,
) -> Result<Json<PortfolioResponse>, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    
    // TODO: Implement portfolio source addition
    // This would:
    // 1. Validate source type (cex_account, wallet_address, defi_protocol)
    // 2. Store source configuration
    // 3. Initiate initial sync for the source
    
    Ok(Json(PortfolioResponse {
        success: true,
        message: format!("Portfolio source '{}' added for user {}", request.source_type, user_id),
        portfolio: None,
    }))
}

pub async fn list_holdings(
    State(app_state): State<AppState>,
    Extension(user): Extension<UserInfo>,
) -> Result<Json<Vec<Value>>, StatusCode> {
    let user_id = Uuid::parse_str(&user.id).map_err(|_| StatusCode::BAD_REQUEST)?;
    
    // SECURITY: Query only user's holdings - user_id is partition key
    let query = "SELECT * FROM portfolio_holdings WHERE user_id = ?";
    
    let result = app_state.cassandra.execute_rows(query, (user_id,), Consistency::One)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    
    let holdings: Vec<Value> = match result.rows {
        Some(rows) => {
            rows.into_typed::<PortfolioHoldingRow>()
                .filter_map(|row_result| {
                    row_result.ok().map(|row| {
                        let quantity = from_cassandra_decimal(row.quantity).ok();
                        let avg_price = from_cassandra_decimal(row.average_buy_price).ok();
                        let current_price = from_cassandra_decimal(row.current_price).ok();
                        let value = from_cassandra_decimal(row.total_value_usd).ok();
                        let pnl = from_cassandra_decimal(row.unrealized_pnl).ok();
                        let pnl_pct = from_cassandra_decimal(row.unrealized_pnl_percentage).ok();
                        
                        json!({
                            "holding_id": row.holding_id,
                            "source_type": row.source_type,
                            "source_id": row.source_id,
                            "chain": row.chain,
                            "symbol": row.symbol,
                            "token_address": row.token_address,
                            "quantity": quantity,
                            "average_buy_price": avg_price,
                            "current_price": current_price,
                            "total_value_usd": value,
                            "unrealized_pnl": pnl,
                            "unrealized_pnl_percentage": pnl_pct,
                            "last_synced_at": row.last_synced_at,
                            "created_at": row.created_at,
                        })
                    })
                })
                .collect()
        }
        None => vec![],
    };
    
    Ok(Json(holdings))
}
