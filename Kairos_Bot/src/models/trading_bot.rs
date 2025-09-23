use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use rust_decimal::Decimal;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct TradingBot {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub is_active: bool,
    pub is_minimal: bool,
    pub simulation_mode: bool,
    
    // Trading parameters
    pub sensitivity_buy: Decimal,
    pub sensitivity_sell: Decimal,
    pub threshold: Decimal,
    pub quantity: Decimal,
    
    // Stop loss parameters
    pub stop_loss_partial: Decimal,
    pub stop_loss_lower_half_average: Decimal,
    pub stop_loss_last: Decimal,
    pub stop_loss_trailing_start: Decimal,
    pub stop_loss_trailing_end: Decimal,
    
    // Take profit parameters
    pub take_profit_partial: Decimal,
    pub take_profit_lower_half_average: Decimal,
    pub take_profit_last: Decimal,
    pub take_profit_trailing_start: Decimal,
    pub take_profit_trailing_end: Decimal,
    
    // Technical indicators periods
    pub ema_short_period: i32,
    pub ema_long_period: i32,
    pub bollinger_period: i32,
    pub signal_period: i32,
    pub tenkan_period: i32,
    pub kijun_period: i32,
    pub senkou_span_b_period: i32,
    pub chikou_span_period: i32,
    
    // Strategy exponents
    pub ema_exponent: Decimal,
    pub bollinger_exponent: Decimal,
    pub macd_exponent: Decimal,
    pub rsi_exponent: Decimal,
    pub vwap_exponent: Decimal,
    pub ichimoku_exponent: Decimal,
    pub selling_exponent: Decimal,
    
    // API credentials (encrypted)
    pub api_key_encrypted: Option<String>,
    pub secret_key_encrypted: Option<String>,
    pub passphrase_encrypted: Option<String>, // For Coinbase
    
    // Timeframe for klines (1m, 5m, 15m, 1h, etc.)
    pub timeframe: String,
    
    // Futures trading parameters
    pub leverage: Option<i32>,
    pub margin_type: Option<String>, // ISOLATED or CROSSED
    pub position_side: Option<String>, // BOTH, LONG, SHORT
    
    // Performance metrics
    pub profit: Decimal,
    pub total_trades: i32,
    pub winning_trades: i32,
    
    // Instance management for horizontal scaling
    pub instance_id: Option<String>,
    pub heartbeat_at: Option<DateTime<Utc>>,
    pub lease_expires_at: Option<DateTime<Utc>>,
    pub last_signal_at: Option<DateTime<Utc>>,
    
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTradingBot {
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub is_minimal: Option<bool>,
    pub simulation_mode: Option<bool>,
    
    // Trading parameters
    pub sensitivity_buy: Option<Decimal>,
    pub sensitivity_sell: Option<Decimal>,
    pub threshold: Option<Decimal>,
    pub quantity: Decimal,
    
    // Stop loss parameters (complete set)
    pub stop_loss_partial: Option<Decimal>,
    pub stop_loss_lower_half_average: Option<Decimal>,
    pub stop_loss_last: Option<Decimal>,
    pub stop_loss_trailing_start: Option<Decimal>,
    pub stop_loss_trailing_end: Option<Decimal>,
    
    // Take profit parameters (complete set)
    pub take_profit_partial: Option<Decimal>,
    pub take_profit_lower_half_average: Option<Decimal>,
    pub take_profit_last: Option<Decimal>,
    pub take_profit_trailing_start: Option<Decimal>,
    pub take_profit_trailing_end: Option<Decimal>,
    
    // Technical indicators periods (complete set)
    pub ema_short_period: Option<i32>,
    pub ema_long_period: Option<i32>,
    pub bollinger_period: Option<i32>,
    pub signal_period: Option<i32>,
    pub tenkan_period: Option<i32>,
    pub kijun_period: Option<i32>,
    pub senkou_span_b_period: Option<i32>,
    pub chikou_span_period: Option<i32>,
    
    // Strategy exponents (complete set)
    pub ema_exponent: Option<Decimal>,
    pub bollinger_exponent: Option<Decimal>,
    pub macd_exponent: Option<Decimal>,
    pub rsi_exponent: Option<Decimal>,
    pub vwap_exponent: Option<Decimal>,
    pub ichimoku_exponent: Option<Decimal>,
    pub selling_exponent: Option<Decimal>,
    
    // API credentials
    pub api_key: Option<String>,
    pub secret_key: Option<String>,
    pub passphrase: Option<String>, // For Coinbase
    
    // Futures trading parameters
    pub leverage: Option<i32>,
    pub margin_type: Option<String>,
    pub position_side: Option<String>, // BOTH, LONG, SHORT
    pub timeframe: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTradingBot {
    pub name: Option<String>,
    pub is_active: Option<bool>,
    pub sensitivity_buy: Option<Decimal>,
    pub sensitivity_sell: Option<Decimal>,
    pub threshold: Option<Decimal>,
    pub quantity: Option<Decimal>,
    pub stop_loss_partial: Option<Decimal>,
    pub api_key: Option<String>,
    pub secret_key: Option<String>,
    pub passphrase: Option<String>,
    pub leverage: Option<i32>,
    pub margin_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TradingBotSummary {
    pub id: Uuid,
    pub name: String,
    pub symbol: String,
    pub is_active: bool,
    pub simulation_mode: bool,
    pub profit: Decimal,
    pub total_trades: i32,
    pub winning_trades: i32,
    pub win_rate: f64,
    pub created_at: DateTime<Utc>,
}

impl From<TradingBot> for TradingBotSummary {
    fn from(bot: TradingBot) -> Self {
        let win_rate = if bot.total_trades > 0 {
            (bot.winning_trades as f64 / bot.total_trades as f64) * 100.0
        } else {
            0.0
        };
        
        Self {
            id: bot.id,
            name: bot.name,
            symbol: bot.symbol,
            is_active: bot.is_active,
            simulation_mode: bot.simulation_mode,
            profit: bot.profit,
            total_trades: bot.total_trades,
            winning_trades: bot.winning_trades,
            win_rate,
            created_at: bot.created_at,
        }
    }
}