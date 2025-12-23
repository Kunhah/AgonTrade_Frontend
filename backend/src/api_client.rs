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
    pub quantity: Decimal,
    pub simulation_mode: Option<bool>,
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
}