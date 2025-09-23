use sqlx::PgPool;
use uuid::Uuid;
use anyhow::Result;
use chrono::{DateTime, Utc, Duration};
use std::collections::HashMap;

use crate::models::TradingBot;
use crate::utils::InstanceManager;

#[derive(Clone)]

pub struct BotDistributor {
    pool: PgPool,
    instance_manager: InstanceManager,
}

impl BotDistributor {
    pub fn new(pool: PgPool, instance_manager: InstanceManager) -> Self {
        Self {
            pool,
            instance_manager,
        }
    }

    /// Claim available bots for this instance using database-level locking
    pub async fn claim_available_bots(&self) -> Result<Vec<TradingBot>> {
        let instance_id = self.instance_manager.get_instance_id();
        let lease_duration = Duration::minutes(5); // 5-minute lease
        let now = Utc::now();
        let lease_expires = now + lease_duration;

        // Atomic operation: claim orphaned bots or extend lease on our existing bots
        let bots = sqlx::query_as::<_, TradingBot>(
            r#"
            UPDATE trading_bots 
            SET 
                instance_id = $1,
                heartbeat_at = $2,
                lease_expires_at = $3,
                updated_at = $2
            WHERE id IN (
                SELECT id FROM trading_bots 
                WHERE is_active = true 
                AND (
                    instance_id IS NULL 
                    OR instance_id = $1
                    OR lease_expires_at < $2
                    OR lease_expires_at IS NULL
                )
                ORDER BY 
                    CASE WHEN instance_id = $1 THEN 0 ELSE 1 END, -- Prioritize our own bots
                    created_at ASC
                FOR UPDATE SKIP LOCKED -- Prevents deadlocks between instances
                LIMIT 50 -- Limit bots per instance to prevent monopolization
            )
            RETURNING *
            "#
        )
        .bind(instance_id)
        .bind(now)
        .bind(lease_expires)
        .fetch_all(&self.pool)
        .await?;

        println!("🤖 Claimed {} bots for instance {}", bots.len(), instance_id);

        for bot in &bots {
            println!("   • {} ({}) - {}/{}", bot.name, bot.id, bot.broker, bot.symbol);
        }

        Ok(bots)
    }

    /// Extend lease on bots currently assigned to this instance
    pub async fn heartbeat_assigned_bots(&self) -> Result<usize> {
        let instance_id = self.instance_manager.get_instance_id();
        let lease_duration = Duration::minutes(5);
        let now = Utc::now();
        let lease_expires = now + lease_duration;

        let result = sqlx::query!(
            r#"
            UPDATE trading_bots 
            SET 
                heartbeat_at = $1,
                lease_expires_at = $2,
                updated_at = $1
            WHERE instance_id = $3 AND is_active = true
            "#,
            now,
            lease_expires,
            instance_id
        )
        .execute(&self.pool)
        .await?;

        let updated_count = result.rows_affected() as usize;
        
        if updated_count > 0 {
            println!("💓 Heartbeat sent for {} bots on instance {}", updated_count, instance_id);
        }

        Ok(updated_count)
    }

    /// Release bots assigned to this instance (for graceful shutdown)
    pub async fn release_assigned_bots(&self) -> Result<usize> {
        let instance_id = self.instance_manager.get_instance_id();

        let result = sqlx::query!(
            r#"
            UPDATE trading_bots 
            SET 
                instance_id = NULL,
                heartbeat_at = NULL,
                lease_expires_at = NULL,
                updated_at = NOW()
            WHERE instance_id = $1
            "#,
            instance_id
        )
        .execute(&self.pool)
        .await?;

        let released_count = result.rows_affected() as usize;
        
        if released_count > 0 {
            println!("🔓 Released {} bots from instance {}", released_count, instance_id);
        }

        Ok(released_count)
    }

    /// Get currently assigned bots for this instance
    pub async fn get_assigned_bots(&self) -> Result<Vec<TradingBot>> {
        let instance_id = self.instance_manager.get_instance_id();

        let bots = sqlx::query_as::<_, TradingBot>(
            r#"
            SELECT * FROM trading_bots 
            WHERE instance_id = $1 AND is_active = true
            ORDER BY created_at ASC
            "#
        )
        .bind(instance_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(bots)
    }

    /// Update last signal timestamp for a bot
    pub async fn update_bot_signal_timestamp(&self, bot_id: Uuid) -> Result<()> {
        sqlx::query!(
            r#"
            UPDATE trading_bots 
            SET last_signal_at = NOW()
            WHERE id = $1 AND instance_id = $2
            "#,
            bot_id,
            self.instance_manager.get_instance_id()
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Get distribution statistics across all instances
    pub async fn get_distribution_stats(&self) -> Result<BotDistributionStats> {
        let stats = sqlx::query!(
            r#"
            SELECT 
                COUNT(*) as total_bots,
                COUNT(CASE WHEN instance_id IS NOT NULL THEN 1 END) as assigned_bots,
                COUNT(DISTINCT instance_id) as active_instances
            FROM trading_bots 
            WHERE is_active = true
            "#
        )
        .fetch_one(&self.pool)
        .await?;

        let instance_distribution = sqlx::query!(
            r#"
            SELECT 
                instance_id,
                COUNT(*) as bot_count,
                MAX(heartbeat_at) as last_heartbeat
            FROM trading_bots 
            WHERE is_active = true AND instance_id IS NOT NULL
            GROUP BY instance_id
            ORDER BY bot_count DESC
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        let instances = instance_distribution.into_iter().map(|row| {
            InstanceInfo {
                instance_id: row.instance_id.unwrap_or_default(),
                bot_count: row.bot_count.unwrap_or(0) as usize,
                last_heartbeat: row.last_heartbeat,
            }
        }).collect();

        Ok(BotDistributionStats {
            total_bots: stats.total_bots.unwrap_or(0) as usize,
            assigned_bots: stats.assigned_bots.unwrap_or(0) as usize,
            active_instances: stats.active_instances.unwrap_or(0) as usize,
            instances,
        })
    }

    /// Check for and reclaim orphaned bots (bots from dead instances)
    pub async fn reclaim_orphaned_bots(&self) -> Result<usize> {
        let orphan_threshold = Utc::now() - Duration::minutes(10); // Consider bots orphaned after 10 min

        let result = sqlx::query!(
            r#"
            UPDATE trading_bots 
            SET 
                instance_id = NULL,
                heartbeat_at = NULL,
                lease_expires_at = NULL
            WHERE 
                is_active = true 
                AND instance_id IS NOT NULL 
                AND (
                    lease_expires_at < $1 
                    OR (heartbeat_at IS NOT NULL AND heartbeat_at < $1)
                )
            "#,
            orphan_threshold
        )
        .execute(&self.pool)
        .await?;

        let reclaimed_count = result.rows_affected() as usize;

        if reclaimed_count > 0 {
            println!("🔄 Reclaimed {} orphaned bots", reclaimed_count);
        }

        Ok(reclaimed_count)
    }
}

#[derive(Debug, Clone)]
pub struct BotDistributionStats {
    pub total_bots: usize,
    pub assigned_bots: usize,
    pub active_instances: usize,
    pub instances: Vec<InstanceInfo>,
}

#[derive(Debug, Clone)]
pub struct InstanceInfo {
    pub instance_id: String,
    pub bot_count: usize,
    pub last_heartbeat: Option<DateTime<Utc>>,
}

impl BotDistributionStats {
    pub fn unassigned_bots(&self) -> usize {
        self.total_bots - self.assigned_bots
    }

    pub fn average_bots_per_instance(&self) -> f64 {
        if self.active_instances == 0 {
            0.0
        } else {
            self.assigned_bots as f64 / self.active_instances as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_instance_manager() {
        let manager = InstanceManager::new().unwrap();
        assert!(!manager.get_instance_id().is_empty());
        println!("Generated instance ID: {}", manager.get_instance_id());
    }
}