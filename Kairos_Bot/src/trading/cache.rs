use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;
use sqlx::PgPool;
use anyhow::Result;

use crate::models::TradingBot;

pub struct BotCache {
    pub cache: Arc<RwLock<HashMap<Uuid, TradingBot>>>,
    pub pool: PgPool,
}

impl BotCache {
    pub fn new(pool: PgPool) -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
            pool,
        }
    }

    pub async fn load_active_bots(&self) -> Result<()> {
        let bots = sqlx::query_as::<_, TradingBot>(
            "SELECT * FROM trading_bots WHERE is_active = true"
        )
        .fetch_all(&self.pool)
        .await?;

        let mut cache = self.cache.write().await;
        cache.clear();
        
        for bot in bots {
            cache.insert(bot.id, bot);
        }

        println!("Loaded {} active trading bots into cache", cache.len());
        Ok(())
    }

    pub async fn get_bot(&self, bot_id: Uuid) -> Option<TradingBot> {
        let cache = self.cache.read().await;
        cache.get(&bot_id).cloned()
    }

    pub async fn get_all_active_bots(&self) -> Vec<TradingBot> {
        let cache = self.cache.read().await;
        cache.values().cloned().collect()
    }

    pub async fn update_bot(&self, bot: TradingBot) -> Result<()> {
        // Update in database first
        sqlx::query!(
            r#"
            UPDATE trading_bots 
            SET name = $2, is_active = $3, sensitivity_buy = $4, sensitivity_sell = $5,
                threshold = $6, quantity = $7, profit = $8, total_trades = $9,
                winning_trades = $10, updated_at = NOW()
            WHERE id = $1
            "#,
            bot.id,
            bot.name,
            bot.is_active,
            bot.sensitivity_buy,
            bot.sensitivity_sell,
            bot.threshold,
            bot.quantity,
            bot.profit,
            bot.total_trades,
            bot.winning_trades
        )
        .execute(&self.pool)
        .await?;

        // Update in cache
        let mut cache = self.cache.write().await;
        if bot.is_active {
            cache.insert(bot.id, bot);
        } else {
            cache.remove(&bot.id);
        }

        Ok(())
    }

    pub async fn add_bot(&self, bot: TradingBot) -> Result<()> {
        if bot.is_active {
            let mut cache = self.cache.write().await;
            cache.insert(bot.id, bot);
        }
        Ok(())
    }

    pub async fn remove_bot(&self, bot_id: Uuid) -> Result<()> {
        let mut cache = self.cache.write().await;
        cache.remove(&bot_id);
        Ok(())
    }

    pub async fn refresh_bot(&self, bot_id: Uuid) -> Result<()> {
        let bot = sqlx::query_as::<_, TradingBot>(
            "SELECT * FROM trading_bots WHERE id = $1 AND is_active = true"
        )
        .fetch_optional(&self.pool)
        .await?;

        let mut cache = self.cache.write().await;
        match bot {
            Some(bot) => {
                cache.insert(bot_id, bot);
            }
            None => {
                cache.remove(&bot_id);
            }
        }

        Ok(())
    }
}

// Prepared statements for better performance
pub struct PreparedStatements {
    pub pool: PgPool,
}

impl PreparedStatements {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn update_bot_metrics(&self, bot_id: Uuid, profit: rust_decimal::Decimal, total_trades: i32, winning_trades: i32) -> Result<()> {
        sqlx::query!(
            "UPDATE trading_bots SET profit = $2, total_trades = $3, winning_trades = $4, updated_at = NOW() WHERE id = $1",
            bot_id, profit, total_trades, winning_trades
        )
        .execute(&self.pool)
        .await?;
        
        Ok(())
    }

    pub async fn insert_trade_record(&self, 
        bot_id: Uuid, 
        symbol: &str, 
        side: &str, 
        quantity: rust_decimal::Decimal, 
        price: rust_decimal::Decimal, 
        profit: rust_decimal::Decimal
    ) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO trades (id, bot_id, symbol, side, quantity, price, profit, executed_at)
            VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, NOW())
            "#,
            bot_id, symbol, side, quantity, price, profit
        )
        .execute(&self.pool)
        .await?;
        
        Ok(())
    }

    pub async fn get_bot_performance(&self, bot_id: Uuid, days: i32) -> Result<Vec<(chrono::DateTime<chrono::Utc>, rust_decimal::Decimal)>> {
        let records = sqlx::query!(
            r#"
            SELECT DATE_TRUNC('day', executed_at) as day, SUM(profit) as daily_profit
            FROM trades 
            WHERE bot_id = $1 AND executed_at >= NOW() - INTERVAL '%d days'
            GROUP BY DATE_TRUNC('day', executed_at)
            ORDER BY day
            "#,
            bot_id, days
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(records.into_iter()
            .map(|r| (r.day.unwrap(), r.daily_profit.unwrap_or_default()))
            .collect())
    }
}