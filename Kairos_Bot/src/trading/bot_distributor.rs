use sqlx::PgPool;
use anyhow::Result;
use crate::models::TradingBot;
use crate::utils::InstanceManager;

#[derive(Clone)]
pub struct BotDistributor {
    pool: PgPool,
    instance_manager: InstanceManager,
}

impl BotDistributor {
    pub fn new(pool: PgPool, instance_manager: InstanceManager) -> Self {
        Self { pool, instance_manager }
    }

    pub async fn reclaim_orphaned_bots(&self) -> Result<()> {
        Ok(())
    }

    pub async fn claim_available_bots(&self) -> Result<Vec<TradingBot>> {
        Ok(Vec::new())
    }

    pub async fn heartbeat_assigned_bots(&self) -> Result<()> {
        Ok(())
    }
}
