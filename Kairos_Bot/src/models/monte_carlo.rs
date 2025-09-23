use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use rust_decimal::Decimal;
use std::collections::HashMap;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct MonteCarloSimulation {
    pub id: Uuid,
    pub bot_id: Uuid,
    pub simulation_name: String,
    pub iterations: i32,
    pub initial_balance: Decimal,
    pub final_balance_avg: Decimal,
    pub final_balance_std: Decimal,
    pub max_drawdown: Decimal,
    pub win_rate: Decimal,
    pub sharpe_ratio: Option<Decimal>,
    pub parameters: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMonteCarloSimulation {
    pub bot_id: Uuid,
    pub simulation_name: String,
    pub iterations: i32,
    pub initial_balance: Decimal,
    pub lookback_days: i32,
    pub parameters: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct MonteCarloResult {
    pub simulation_id: Uuid,
    pub iterations: i32,
    pub initial_balance: Decimal,
    pub final_balance_avg: Decimal,
    pub final_balance_median: Decimal,
    pub final_balance_std: Decimal,
    pub final_balance_min: Decimal,
    pub final_balance_max: Decimal,
    pub max_drawdown: Decimal,
    pub win_rate: Decimal,
    pub profit_factor: Decimal,
    pub sharpe_ratio: Option<Decimal>,
    pub value_at_risk_95: Decimal,
    pub value_at_risk_99: Decimal,
    pub probability_of_profit: Decimal,
    pub probability_of_loss: Decimal,
    pub expected_return: Decimal,
    pub volatility: Decimal,
    pub distribution_percentiles: HashMap<String, Decimal>,
    pub equity_curve_samples: Vec<Vec<Decimal>>,
}

#[derive(Debug, Clone)]
pub struct SimulationRun {
    pub final_balance: Decimal,
    pub max_drawdown: Decimal,
    pub total_trades: i32,
    pub winning_trades: i32,
    pub equity_curve: Vec<Decimal>,
    pub trades: Vec<SimulatedTrade>,
}

#[derive(Debug, Clone)]
pub struct SimulatedTrade {
    pub timestamp: DateTime<Utc>,
    pub side: String, // BUY, SELL
    pub price: Decimal,
    pub quantity: Decimal,
    pub profit_loss: Decimal,
    pub balance_after: Decimal,
}

#[derive(Debug, Serialize)]
pub struct SimulationProgress {
    pub simulation_id: Uuid,
    pub current_iteration: i32,
    pub total_iterations: i32,
    pub progress_percent: f64,
    pub estimated_time_remaining: Option<i64>, // seconds
    pub preliminary_results: Option<MonteCarloResult>,
}