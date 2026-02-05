use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;

// Data structures matching the backend
#[derive(Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginResponse {
    pub success: bool,
    pub user_id: Uuid,
    pub username: String,
    pub tier: i32,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub token_type: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TradingBot {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub is_active: bool,
    pub is_minimal: bool,
    pub simulation_mode: bool,
    pub profit: Decimal,
    pub total_trades: i32,
    pub winning_trades: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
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

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateTradingBot {
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub is_minimal: Option<bool>,
    pub simulation_mode: Option<bool>,
    pub sensitivity_buy: Option<Decimal>,
    pub sensitivity_sell: Option<Decimal>,
    pub threshold: Option<Decimal>,
    pub quantity: Decimal,
    pub stop_loss_partial: Option<Decimal>,
    pub stop_loss_lower_half_average: Option<Decimal>,
    pub stop_loss_last: Option<Decimal>,
    pub stop_loss_trailing_start: Option<Decimal>,
    pub stop_loss_trailing_end: Option<Decimal>,
    pub take_profit_partial: Option<Decimal>,
    pub take_profit_lower_half_average: Option<Decimal>,
    pub take_profit_last: Option<Decimal>,
    pub take_profit_trailing_start: Option<Decimal>,
    pub take_profit_trailing_end: Option<Decimal>,
    pub ema_short_period: Option<i32>,
    pub ema_long_period: Option<i32>,
    pub bollinger_period: Option<i32>,
    pub signal_period: Option<i32>,
    pub tenkan_period: Option<i32>,
    pub kijun_period: Option<i32>,
    pub senkou_span_b_period: Option<i32>,
    pub chikou_span_period: Option<i32>,
    pub ema_exponent: Option<Decimal>,
    pub bollinger_exponent: Option<Decimal>,
    pub macd_exponent: Option<Decimal>,
    pub rsi_exponent: Option<Decimal>,
    pub vwap_exponent: Option<Decimal>,
    pub ichimoku_exponent: Option<Decimal>,
    pub selling_exponent: Option<Decimal>,
    pub api_key: Option<String>,
    pub secret_key: Option<String>,
    pub passphrase: Option<String>,
    pub leverage: Option<i32>,
    pub margin_type: Option<String>,
    pub position_side: Option<String>,
    pub timeframe: Option<String>,
    pub indicator_config: Option<IndicatorConfig>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MarketData {
    pub symbol: String,
    pub price: Decimal,
    pub volume: Decimal,
    pub timestamp: DateTime<Utc>,
    pub change_24h: Option<Decimal>,
    pub change_percent_24h: Option<Decimal>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TechnicalIndicators {
    pub bot_id: Uuid,
    pub symbol: String,
    pub timestamp: DateTime<Utc>,
    pub price: Decimal,
    pub volume: Decimal,
    pub rsi: Option<Decimal>,
    pub vwap: Option<Decimal>,
    pub macd: Option<Decimal>,
    pub signal: Option<Decimal>,
    pub short_ema: Option<Decimal>,
    pub long_ema: Option<Decimal>,
    pub upper_band: Option<Decimal>,
    pub lower_band: Option<Decimal>,
    pub buy_signals: Decimal,
    pub sell_signals: Decimal,
    pub recommendation: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct IndicatorDescriptor {
    pub name: String,
    pub category: String,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct IndicatorConfig {
    pub sma_weight: Option<Decimal>,
    pub ema_weight: Option<Decimal>,
    pub wma_weight: Option<Decimal>,
    pub hma_weight: Option<Decimal>,
    pub vwma_weight: Option<Decimal>,
    pub macd_weight: Option<Decimal>,
    pub adx_weight: Option<Decimal>,
    pub parabolic_sar_weight: Option<Decimal>,
    pub ichimoku_weight: Option<Decimal>,
    pub supertrend_weight: Option<Decimal>,
    pub rsi_weight: Option<Decimal>,
    pub stoch_rsi_weight: Option<Decimal>,
    pub mfi_weight: Option<Decimal>,
    pub cci_weight: Option<Decimal>,
    pub momentum_weight: Option<Decimal>,
    pub roc_weight: Option<Decimal>,
    pub bollinger_weight: Option<Decimal>,
    pub atr_weight: Option<Decimal>,
    pub keltner_weight: Option<Decimal>,
    pub donchian_weight: Option<Decimal>,
    pub obv_weight: Option<Decimal>,
    pub vwap_weight: Option<Decimal>,
    pub volume_osc_weight: Option<Decimal>,
    pub cmf_weight: Option<Decimal>,
    pub support_resistance_weight: Option<Decimal>,
    pub pivot_points_weight: Option<Decimal>,
    pub fibonacci_weight: Option<Decimal>,
    pub candles_weight: Option<Decimal>,
    pub bollinger_stddev: Option<f64>,
    pub macd_fast: Option<usize>,
    pub macd_slow: Option<usize>,
    pub macd_signal: Option<usize>,
    pub rsi_period: Option<usize>,
    pub rsi_overbought: Option<Decimal>,
    pub rsi_oversold: Option<Decimal>,
    pub stoch_rsi_period: Option<usize>,
    pub stoch_overbought: Option<Decimal>,
    pub stoch_oversold: Option<Decimal>,
    pub mfi_period: Option<usize>,
    pub mfi_overbought: Option<Decimal>,
    pub mfi_oversold: Option<Decimal>,
    pub cci_period: Option<usize>,
    pub cci_overbought: Option<Decimal>,
    pub cci_oversold: Option<Decimal>,
    pub momentum_period: Option<usize>,
    pub roc_period: Option<usize>,
    pub adx_period: Option<usize>,
    pub adx_trend_threshold: Option<Decimal>,
    pub supertrend_period: Option<usize>,
    pub supertrend_multiplier: Option<Decimal>,
    pub atr_period: Option<usize>,
    pub keltner_multiplier: Option<Decimal>,
    pub donchian_period: Option<usize>,
    pub volume_osc_short: Option<usize>,
    pub volume_osc_long: Option<usize>,
    pub cmf_period: Option<usize>,
    pub support_resistance_lookback: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateLimitOrder {
    pub bot_id: Uuid,
    pub symbol: String,
    pub trigger_type: String,
    pub trigger_price: Option<Decimal>,
    pub trigger_percentage: Option<Decimal>,
    pub trigger_market_cap: Option<Decimal>,
    pub side: String,
    pub quantity: Decimal,
    pub max_slippage: Decimal,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateLimitOrder {
    pub is_active: Option<bool>,
    pub trigger_price: Option<Decimal>,
    pub trigger_percentage: Option<Decimal>,
    pub trigger_market_cap: Option<Decimal>,
    pub quantity: Option<Decimal>,
    pub max_slippage: Option<Decimal>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LimitOrderResponse {
    pub success: bool,
    pub message: String,
    pub order_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LimitOrder {
    pub user_id: Uuid,
    pub order_id: Uuid,
    pub bot_id: Uuid,
    pub broker: String,
    pub symbol: String,
    pub order_type: String,
    pub is_active: bool,
    pub trigger_type: String,
    pub trigger_price: Option<Decimal>,
    pub trigger_percentage: Option<Decimal>,
    pub trigger_market_cap: Option<Decimal>,
    pub side: String,
    pub quantity: Decimal,
    pub max_slippage: Decimal,
    pub status: String,
    pub executed_price: Option<Decimal>,
    pub executed_quantity: Option<Decimal>,
    pub created_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DCAStrategy {
    pub strategy_id: Uuid,
    pub bot_id: Uuid,
    pub broker: String,
    pub symbol: String,
    pub is_active: bool,
    pub interval_type: String,
    pub interval_value: i32,
    pub next_execution_at: Option<DateTime<Utc>>,
    pub amount_per_execution: Decimal,
    pub total_budget: Decimal,
    pub remaining_budget: Decimal,
    pub total_executions: i32,
    pub successful_executions: i32,
    pub failed_executions: i32,
    pub total_invested: Decimal,
    pub average_buy_price: Decimal,
    pub created_at: Option<DateTime<Utc>>,
    pub last_execution_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateDCAStrategy {
    pub bot_id: Uuid,
    pub symbol: String,
    pub interval_type: String,
    pub interval_value: i32,
    pub amount_per_execution: Decimal,
    pub total_budget: Decimal,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateDCAStrategy {
    pub is_active: Option<bool>,
    pub interval_type: Option<String>,
    pub interval_value: Option<i32>,
    pub amount_per_execution: Option<Decimal>,
    pub total_budget: Option<Decimal>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DCAStrategyResponse {
    pub success: bool,
    pub message: String,
    pub strategy_id: Option<Uuid>,
    pub next_execution_at: Option<DateTime<Utc>>,
}

pub struct ApiClient {
    client: Client,
    base_url: String,
}

impl ApiClient {
    pub fn new(base_url: String) -> Self {
        Self {
            client: Client::new(),
            base_url,
        }
    }

    async fn get_public(&self, path: &str) -> Result<reqwest::Response, String> {
        self.client
            .get(format!("{}{}", self.base_url, path))
            .send()
            .await
            .map_err(|e| e.to_string())
    }

    async fn get_auth(&self, token: &str, path: &str) -> Result<reqwest::Response, String> {
        self.client
            .get(format!("{}{}", self.base_url, path))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())
    }

    async fn delete_auth(&self, token: &str, path: &str) -> Result<reqwest::Response, String> {
        self.client
            .delete(format!("{}{}", self.base_url, path))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())
    }

    async fn post_auth_json<T: Serialize + ?Sized>(&self, token: &str, path: &str, body: &T) -> Result<reqwest::Response, String> {
        self.client
            .post(format!("{}{}", self.base_url, path))
            .header("Authorization", format!("Bearer {}", token))
            .json(body)
            .send()
            .await
            .map_err(|e| e.to_string())
    }

    async fn put_auth_json<T: Serialize + ?Sized>(&self, token: &str, path: &str, body: &T) -> Result<reqwest::Response, String> {
        self.client
            .put(format!("{}{}", self.base_url, path))
            .header("Authorization", format!("Bearer {}", token))
            .json(body)
            .send()
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn post_public_json<T: Serialize + ?Sized>(&self, path: &str, body: &T) -> Result<reqwest::Response, String> {
        self.client
            .post(format!("{}{}", self.base_url, path))
            .json(body)
            .send()
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn post_public_json_value<T: Serialize + ?Sized>(&self, path: &str, body: &T) -> Result<Value, String> {
        let response = self.post_public_json(path, body).await?;
        if response.status().is_success() {
            response.json::<Value>().await.map_err(|e| e.to_string())
        } else {
            let _error_text = response.text().await.map_err(|e| e.to_string())?;
            Err("Request failed".to_string())
        }
    }

    // Authentication
    pub async fn login(&self, username: &str, password: &str) -> Result<LoginResponse, String> {
        let login_request = LoginRequest {
            username: username.to_string(),
            password: password.to_string(),
        };

        let response = self
            .client
            .post(&format!("{}/api/auth/login", self.base_url))
            .json(&login_request)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<LoginResponse>().await.map_err(|e| e.to_string())
        } else {
            Err("Authentication failed".to_string())
        }
    }

    // Trading Bots
    pub async fn get_bots(&self, token: &str) -> Result<Vec<TradingBotSummary>, String> {
        let response = self
            .client
            .get(&format!("{}/api/bots", self.base_url))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            let bots: Vec<TradingBot> = response.json().await.map_err(|e| e.to_string())?;
            Ok(bots.into_iter().map(|bot| TradingBotSummary {
                id: bot.id,
                name: bot.name,
                symbol: bot.symbol,
                is_active: bot.is_active,
                simulation_mode: bot.simulation_mode,
                profit: bot.profit,
                total_trades: bot.total_trades,
                winning_trades: bot.winning_trades,
                win_rate: if bot.total_trades > 0 {
                    (bot.winning_trades as f64 / bot.total_trades as f64) * 100.0
                } else {
                    0.0
                },
                created_at: bot.created_at,
            }).collect())
        } else {
            let _error_text = response.text().await.map_err(|e| e.to_string())?;
            Err("Request failed".to_string())
        }
    }

    pub async fn get_bot(&self, token: &str, bot_id: Uuid) -> Result<TradingBot, String> {
        let response = self
            .client
            .get(&format!("{}/api/bots/{}", self.base_url, bot_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<TradingBot>().await.map_err(|e| e.to_string())
        } else {
            let _error_text = response.text().await.map_err(|e| e.to_string())?;
            Err("Request failed".to_string())
        }
    }

    pub async fn list_indicators(&self) -> Result<Vec<IndicatorDescriptor>, String> {
        let response = self
            .get_public("/api/bots/indicators")
            .await?;

        if response.status().is_success() {
            response.json::<Vec<IndicatorDescriptor>>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn create_bot(&self, token: &str, bot_data: CreateTradingBot) -> Result<TradingBot, String> {
        let response = self
            .client
            .post(&format!("{}/api/bots", self.base_url))
            .header("Authorization", format!("Bearer {}", token))
            .json(&bot_data)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<TradingBot>().await.map_err(|e| e.to_string())
        } else {
            let _error_text = response.text().await.map_err(|e| e.to_string())?;
            Err("Request failed".to_string())
        }
    }

    pub async fn start_bot(&self, token: &str, bot_id: Uuid) -> Result<Value, String> {
        let response = self
            .client
            .post(&format!("{}/api/bots/{}/start", self.base_url, bot_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<Value>().await.map_err(|e| e.to_string())
        } else {
            let _error_text = response.text().await.map_err(|e| e.to_string())?;
            Err("Request failed".to_string())
        }
    }

    pub async fn stop_bot(&self, token: &str, bot_id: Uuid) -> Result<Value, String> {
        let response = self
            .client
            .post(&format!("{}/api/bots/{}/stop", self.base_url, bot_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<Value>().await.map_err(|e| e.to_string())
        } else {
            let _error_text = response.text().await.map_err(|e| e.to_string())?;
            Err("Request failed".to_string())
        }
    }

    pub async fn get_bot_performance(&self, token: &str, bot_id: Uuid) -> Result<Value, String> {
        let response = self
            .client
            .get(&format!("{}/api/bots/{}/performance", self.base_url, bot_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<Value>().await.map_err(|e| e.to_string())
        } else {
            let _error_text = response.text().await.map_err(|e| e.to_string())?;
            Err("Request failed".to_string())
        }
    }

    // Trading data
    pub async fn get_trading_history(&self, token: &str, bot_id: Uuid) -> Result<Value, String> {
        let response = self
            .client
            .get(&format!("{}/api/trading/history/{}", self.base_url, bot_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<Value>().await.map_err(|e| e.to_string())
        } else {
            let _error_text = response.text().await.map_err(|e| e.to_string())?;
            Err("Request failed".to_string())
        }
    }

    // Market data
    pub async fn get_market_data(&self, token: &str, symbol: &str) -> Result<MarketData, String> {
        let response = self
            .client
            .get(&format!("{}/api/brokers/market-data", self.base_url))
            .header("Authorization", format!("Bearer {}", token))
            .query(&[("symbol", symbol)])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<MarketData>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    // Generic public endpoints returning Value
    pub async fn get_public_json(&self, path: &str) -> Result<Value, String> {
        let resp = self.get_public(path).await?;
        resp.json::<Value>().await.map_err(|e| e.to_string())
    }

    // Generic authed endpoints returning Value
    pub async fn get_json(&self, token: &str, path: &str) -> Result<Value, String> {
        let resp = self.get_auth(token, path).await?;
        resp.json::<Value>().await.map_err(|e| e.to_string())
    }

    pub async fn post_json(&self, token: &str, path: &str, payload: &Value) -> Result<Value, String> {
        let resp = self.post_auth_json(token, path, payload).await?;
        resp.json::<Value>().await.map_err(|e| e.to_string())
    }

    pub async fn put_json(&self, token: &str, path: &str, payload: &Value) -> Result<Value, String> {
        let resp = self.put_auth_json(token, path, payload).await?;
        resp.json::<Value>().await.map_err(|e| e.to_string())
    }

    pub async fn delete_json(&self, token: &str, path: &str) -> Result<Value, String> {
        let resp = self.delete_auth(token, path).await?;
        resp.json::<Value>().await.map_err(|e| e.to_string())
    }

    pub async fn get_raw(&self, token: &str, path: &str) -> Result<reqwest::Response, String> {
        self.get_auth(token, path).await
    }

    // Limit orders
    pub async fn create_limit_order(&self, token: &str, payload: CreateLimitOrder) -> Result<LimitOrderResponse, String> {
        let response = self.client
            .post(&format!("{}/api/limit-orders", self.base_url))
            .header("Authorization", format!("Bearer {}", token))
            .json(&payload)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<LimitOrderResponse>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn list_limit_orders(&self, token: &str) -> Result<Vec<LimitOrder>, String> {
        let response = self.client
            .get(&format!("{}/api/limit-orders", self.base_url))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<Vec<LimitOrder>>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn get_limit_order(&self, token: &str, order_id: Uuid) -> Result<LimitOrder, String> {
        let response = self.client
            .get(&format!("{}/api/limit-orders/{}", self.base_url, order_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<LimitOrder>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn update_limit_order(&self, token: &str, order_id: Uuid, payload: UpdateLimitOrder) -> Result<LimitOrderResponse, String> {
        let response = self.client
            .put(&format!("{}/api/limit-orders/{}", self.base_url, order_id))
            .header("Authorization", format!("Bearer {}", token))
            .json(&payload)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<LimitOrderResponse>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn delete_limit_order(&self, token: &str, order_id: Uuid) -> Result<LimitOrderResponse, String> {
        let response = self.client
            .delete(&format!("{}/api/limit-orders/{}", self.base_url, order_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<LimitOrderResponse>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    // DCA strategies
    pub async fn create_dca_strategy(&self, token: &str, payload: CreateDCAStrategy) -> Result<DCAStrategyResponse, String> {
        let response = self.client
            .post(&format!("{}/api/dca", self.base_url))
            .header("Authorization", format!("Bearer {}", token))
            .json(&payload)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<DCAStrategyResponse>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn list_dca_strategies(&self, token: &str) -> Result<Vec<DCAStrategy>, String> {
        let response = self.client
            .get(&format!("{}/api/dca", self.base_url))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<Vec<DCAStrategy>>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn get_dca_strategy(&self, token: &str, strategy_id: Uuid) -> Result<DCAStrategy, String> {
        let response = self.client
            .get(&format!("{}/api/dca/{}", self.base_url, strategy_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<DCAStrategy>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn update_dca_strategy(&self, token: &str, strategy_id: Uuid, payload: UpdateDCAStrategy) -> Result<DCAStrategyResponse, String> {
        let response = self.client
            .put(&format!("{}/api/dca/{}", self.base_url, strategy_id))
            .header("Authorization", format!("Bearer {}", token))
            .json(&payload)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<DCAStrategyResponse>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }

    pub async fn delete_dca_strategy(&self, token: &str, strategy_id: Uuid) -> Result<DCAStrategyResponse, String> {
        let response = self.client
            .delete(&format!("{}/api/dca/{}", self.base_url, strategy_id))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.status().is_success() {
            response.json::<DCAStrategyResponse>().await.map_err(|e| e.to_string())
        } else {
            Err("Request failed".to_string())
        }
    }
}
