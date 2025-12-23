use scylla::macros::FromRow;
use uuid::Uuid;
use rust_decimal::Decimal;
use anyhow::{Context, Result};
use scylla::value::CqlDecimal;

/// Convert rust_decimal::Decimal to Cassandra Decimal
pub fn to_cassandra_decimal(value: &Decimal) -> Result<CqlDecimal> {
    // Get the decimal representation (unscaled value and scale)
    let scale = value.scale() as i32;
    let mantissa = value.mantissa();
    
    Ok(CqlDecimal::new(mantissa, scale))
}

/// Convert Cassandra Decimal to rust_decimal::Decimal
pub fn from_cassandra_decimal(value: CqlDecimal) -> Result<Decimal> {
    // For now, convert via string representation
    // This is a simplified implementation - production code might need more robust conversion
    // Use public getters instead of direct field access
    let bytes = value.as_signed_bytes_be();  // or similar method
    let scale = value.scale();  // public getter method
    
    let int_val = num_bigint::BigInt::from_signed_bytes_be(&bytes);
    let string_val = format!("{}e-{}", int_val, scale);
    
    Decimal::from_scientific(&string_val)
        .context("Failed to convert Cassandra decimal to Decimal")
}

#[derive(Debug, Clone, FromRow)]
pub struct LimitOrderRow {
    pub user_id: Uuid,
    pub order_id: Uuid,
    pub bot_id: Uuid,
    pub broker: String,
    pub symbol: String,
    pub order_type: String,
    pub is_active: bool,
    pub trigger_type: String,
    pub trigger_price: Option<CqlDecimal>,
    pub trigger_percentage: Option<CqlDecimal>,
    pub trigger_market_cap: Option<CqlDecimal>,
    pub side: String,
    pub quantity: CqlDecimal,
    pub max_slippage: CqlDecimal,
    pub status: String,
    pub executed_at: Option<i64>,
    pub execution_price: Option<CqlDecimal>,
    pub execution_quantity: Option<CqlDecimal>,
    pub error_message: Option<String>,
    pub created_at: i64,
    pub updated_at: Option<i64>,
    pub expires_at: Option<i64>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DCAStrategyRow {
    pub user_id: Uuid,
    pub strategy_id: Uuid,
    pub bot_id: Uuid,
    pub broker: String,
    pub symbol: String,
    pub is_active: bool,
    pub interval_type: String,
    pub interval_value: i32,
    pub next_execution_at: i64,
    pub amount_per_execution: CqlDecimal,
    pub total_budget: CqlDecimal,
    pub remaining_budget: CqlDecimal,
    pub total_executions: i32,
    pub successful_executions: i32,
    pub failed_executions: i32,
    pub total_invested: CqlDecimal,
    pub average_buy_price: CqlDecimal,
    pub last_execution_at: Option<i64>,
    pub last_error: Option<String>,
    pub created_at: i64,
    pub updated_at: Option<i64>,
    pub expires_at: Option<i64>,
}

#[derive(Debug, Clone, FromRow)]
pub struct PortfolioHoldingRow {
    pub user_id: Uuid,
    pub holding_id: Uuid,
    pub source_type: String,
    pub source_id: String,
    pub chain: String,
    pub symbol: String,
    pub token_address: Option<String>,
    pub quantity: CqlDecimal,
    pub average_buy_price: CqlDecimal,
    pub current_price: CqlDecimal,
    pub total_value_usd: CqlDecimal,
    pub unrealized_pnl: CqlDecimal,
    pub unrealized_pnl_percentage: CqlDecimal,
    pub last_synced_at: i64,
    pub created_at: i64,
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, FromRow)]
pub struct CopyTradingConfigRow {
    pub user_id: Uuid,
    pub config_id: Uuid,
    pub bot_id: Uuid,
    pub broker: String,
    pub wallet_address: String,
    pub chain: String,
    pub is_active: bool,
    pub copy_percentage: CqlDecimal,
    pub max_amount_per_trade: CqlDecimal,
    pub min_amount_per_trade: CqlDecimal,
    pub include_tokens: Option<String>,
    pub exclude_tokens: Option<String>,
    pub slippage_tolerance: CqlDecimal,
    pub total_trades_copied: i32,
    pub successful_copies: i32,
    pub failed_copies: i32,
    pub total_profit_loss: CqlDecimal,
    pub last_copied_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, FromRow)]
pub struct SniperConfigRow {
    pub user_id: Uuid,
    pub sniper_id: Uuid,
    pub bot_id: Uuid,
    pub broker: String,
    pub chain: String,
    pub dex: String,
    pub is_active: bool,
    pub buy_amount: CqlDecimal,
    pub max_buy_tax: CqlDecimal,
    pub max_sell_tax: CqlDecimal,
    pub min_liquidity: CqlDecimal,
    pub max_slippage: CqlDecimal,
    pub gas_price_multiplier: CqlDecimal,
    pub auto_sell: bool,
    pub take_profit_percentage: Option<CqlDecimal>,
    pub stop_loss_percentage: Option<CqlDecimal>,
    pub total_snipes: i32,
    pub successful_snipes: i32,
    pub failed_snipes: i32,
    pub total_profit_loss: CqlDecimal,
    pub last_snipe_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: Option<i64>,
}
