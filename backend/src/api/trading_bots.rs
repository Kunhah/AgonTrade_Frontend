use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradingBot {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub is_active: bool,
    pub simulation_mode: bool,
    pub profit: f64,
    pub total_trades: i32,
    pub winning_trades: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBotRequest {
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub simulation_mode: bool,
    pub quantity: f64,
    pub position_sizing_mode: Option<String>,
    pub balance_allocation_pct: Option<f64>,
    pub risk_per_trade_pct: Option<f64>,
    // Trading parameters
    pub sensitivity_buy: f64,
    pub sensitivity_sell: f64,
    pub threshold: f64,
    // Stop loss parameters
    pub stop_loss_partial: f64,
    pub stop_loss_lower_half_average: f64,
    pub stop_loss_last: f64,
    // Take profit parameters
    pub take_profit_partial: f64,
    pub take_profit_lower_half_average: f64,
    pub take_profit_last: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotPerformance {
    pub bot_id: Uuid,
    pub profit: f64,
    pub total_trades: i32,
    pub winning_trades: i32,
    pub win_rate: f64,
    pub max_drawdown: f64,
    pub sharpe_ratio: Option<f64>,
    pub last_trade_time: Option<String>,
}

pub struct TradingBotApi {
    base_url: String,
    client: reqwest::Client,
}

impl TradingBotApi {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.to_string(),
            client: reqwest::Client::new(),
        }
    }
    
    pub async fn get_user_bots(&self, user_id: Uuid) -> Result<Vec<TradingBot>, Box<dyn std::error::Error>> {
        let url = format!("{}/api/bots?user_id={}", self.base_url, user_id);
        let response = self.client
            .get(&url)
            .header("Authorization", "Bearer YOUR_JWT_TOKEN") // TODO: Get from auth context
            .send()
            .await?;
            
        let bots: Vec<TradingBot> = response.json().await?;
        Ok(bots)
    }
    
    pub async fn create_bot(&self, request: CreateBotRequest) -> Result<TradingBot, Box<dyn std::error::Error>> {
        let url = format!("{}/api/bots", self.base_url);
        let response = self.client
            .post(&url)
            .header("Authorization", "Bearer YOUR_JWT_TOKEN") // TODO: Get from auth context
            .json(&request)
            .send()
            .await?;
            
        let bot: TradingBot = response.json().await?;
        Ok(bot)
    }
    
    pub async fn start_bot(&self, bot_id: Uuid) -> Result<(), Box<dyn std::error::Error>> {
        let url = format!("{}/api/bots/{}/start", self.base_url, bot_id);
        let _response = self.client
            .post(&url)
            .header("Authorization", "Bearer YOUR_JWT_TOKEN") // TODO: Get from auth context
            .send()
            .await?;
            
        Ok(())
    }
    
    pub async fn stop_bot(&self, bot_id: Uuid) -> Result<(), Box<dyn std::error::Error>> {
        let url = format!("{}/api/bots/{}/stop", self.base_url, bot_id);
        let _response = self.client
            .post(&url)
            .header("Authorization", "Bearer YOUR_JWT_TOKEN") // TODO: Get from auth context
            .send()
            .await?;
            
        Ok(())
    }
    
    pub async fn get_bot_performance(&self, bot_id: Uuid) -> Result<BotPerformance, Box<dyn std::error::Error>> {
        let url = format!("{}/api/bots/{}/performance", self.base_url, bot_id);
        let response = self.client
            .get(&url)
            .header("Authorization", "Bearer YOUR_JWT_TOKEN") // TODO: Get from auth context
            .send()
            .await?;
            
        let performance: BotPerformance = response.json().await?;
        Ok(performance)
    }
    
    pub async fn delete_bot(&self, bot_id: Uuid) -> Result<(), Box<dyn std::error::Error>> {
        let url = format!("{}/api/bots/{}", self.base_url, bot_id);
        let _response = self.client
            .delete(&url)
            .header("Authorization", "Bearer YOUR_JWT_TOKEN") // TODO: Get from auth context
            .send()
            .await?;
            
        Ok(())
    }
}
