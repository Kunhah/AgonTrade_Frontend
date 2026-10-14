use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::shared::postgres;

/// Hard ceiling on what a creator can list a strategy for ($5,000).
const MAX_PRICE_CENTS: i64 = 5_000_00;
/// Platform take-rate on paid strategy sales, in basis points (20%).
/// The remaining 80% is credited to the creator's `creator_earnings` ledger.
const PLATFORM_FEE_BPS: i64 = 2_000;

/// Clamp a requested listing price into `[0, MAX_PRICE_CENTS]`. `None` → free.
fn sanitize_price_cents(value: Option<i64>) -> i64 {
    value.unwrap_or(0).clamp(0, MAX_PRICE_CENTS)
}

/// Split a gross sale into (platform_fee_cents, creator_net_cents).
fn split_sale(price_cents: i64) -> (i64, i64) {
    let fee = (price_cents.max(0) * PLATFORM_FEE_BPS) / 10_000;
    let net = (price_cents - fee).max(0);
    (fee, net)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Strategy {
    pub id: Uuid,
    pub author_id: Uuid,
    pub author_username: String,
    pub title: String,
    pub description: String,
    pub pair: String,
    pub exchange: String,
    pub timeframe: String,
    pub strategy_type: String,
    pub risk_level: String,
    pub config_json: String,
    pub tags: Vec<String>,
    pub is_public: bool,
    pub price_cents: i64,
    pub currency: String,
    pub avg_rating: f64,
    pub total_ratings: i64,
    pub total_copies: i64,
    pub performance_source: String,
    pub performance_data_origin: String,
    pub performance_verified_at: Option<DateTime<Utc>>,
    pub monthly_return_pct: Option<f64>,
    pub max_drawdown_pct: Option<f64>,
    pub win_rate_pct: Option<f64>,
    pub total_trades: Option<i64>,
    pub license_kind: String,
    pub allow_modifications: bool,
    pub allow_redistribution: bool,
    pub allow_commercial_use: bool,
    pub moderation_status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StrategyCopy {
    pub id: Uuid,
    pub strategy_id: Uuid,
    pub user_id: Uuid,
    pub copied_at: DateTime<Utc>,
    pub config_snapshot: String,
    pub license_kind_snapshot: String,
    pub allow_modifications: bool,
    pub allow_redistribution: bool,
    pub allow_commercial_use: bool,
    pub is_active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StrategyRating {
    pub id: Uuid,
    pub strategy_id: Uuid,
    pub user_id: Uuid,
    pub rating: i32,
    pub review: Option<String>,
    pub usage_type: String,
    pub duration_days: Option<i32>,
    pub verified: bool,
    pub moderation_status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CreateStrategyRequest {
    pub title: String,
    pub description: String,
    pub pair: String,
    pub exchange: String,
    pub timeframe: String,
    pub strategy_type: String,
    pub risk_level: String,
    pub config_json: String,
    pub tags: Option<Vec<String>>,
    pub is_public: Option<bool>,
    pub price_cents: Option<i64>,
    pub performance_source: Option<String>,
    pub performance_data_origin: Option<String>,
    pub monthly_return_pct: Option<f64>,
    pub max_drawdown_pct: Option<f64>,
    pub win_rate_pct: Option<f64>,
    pub total_trades: Option<i64>,
    pub license_kind: Option<String>,
    pub allow_modifications: Option<bool>,
    pub allow_redistribution: Option<bool>,
    pub allow_commercial_use: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct UpdateStrategyRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub pair: Option<String>,
    pub exchange: Option<String>,
    pub timeframe: Option<String>,
    pub strategy_type: Option<String>,
    pub risk_level: Option<String>,
    pub config_json: Option<String>,
    pub tags: Option<Vec<String>>,
    pub is_public: Option<bool>,
    pub price_cents: Option<i64>,
    pub performance_source: Option<String>,
    pub performance_data_origin: Option<String>,
    pub monthly_return_pct: Option<f64>,
    pub max_drawdown_pct: Option<f64>,
    pub win_rate_pct: Option<f64>,
    pub total_trades: Option<i64>,
    pub license_kind: Option<String>,
    pub allow_modifications: Option<bool>,
    pub allow_redistribution: Option<bool>,
    pub allow_commercial_use: Option<bool>,
    pub moderation_status: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RateStrategyRequest {
    pub rating: i32,
    pub review: Option<String>,
    pub usage_type: Option<String>,
    pub duration_days: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ListStrategiesQuery {
    pub search: Option<String>,
    pub exchange: Option<String>,
    pub pair: Option<String>,
    pub strategy_type: Option<String>,
    pub risk_level: Option<String>,
    pub sort_by: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
    pub mine: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
pub struct StrategyListResponse {
    pub strategies: Vec<Strategy>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct MarketplacePurchase {
    pub id: Uuid,
    pub strategy_id: Uuid,
    pub buyer_id: Uuid,
    pub creator_id: Uuid,
    pub price_cents: i64,
    pub platform_fee_cents: i64,
    pub creator_net_cents: i64,
    pub currency: String,
    pub status: String,
    pub provider: Option<String>,
    pub provider_ref: Option<String>,
    pub created_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
}

/// Engine-computed verification record for a strategy config, written by the Bot
/// (Phase 0). The marketplace only reads it; it never trusts client-supplied
/// numbers. Lives in the shared `epochalquant` DB.
#[derive(Clone, Debug, Serialize)]
pub struct VerificationRecord {
    pub author_id: Uuid,
    pub config_hash: String,
    pub verdict: String,
    pub report_json: serde_json::Value,
    pub verified_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct MarketplaceService {
    pool: PgPool,
}

impl MarketplaceService {
    pub async fn new_from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env()
            .map_err(|_| "POSTGRES_DATABASE_URL is required".to_string())?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| format!("Failed to connect to Postgres: {e}"))?;
        initialize_schema(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn create_strategy(
        &self,
        author_id: Uuid,
        author_username: &str,
        req: CreateStrategyRequest,
    ) -> Result<Strategy, String> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let tags = req.tags.unwrap_or_default();
        let is_public = req.is_public.unwrap_or(true);
        let price_cents = sanitize_price_cents(req.price_cents);
        let performance_source = normalize_performance_source(req.performance_source.as_deref());
        let performance_data_origin =
            normalize_performance_data_origin(req.performance_data_origin.as_deref());
        let (monthly_return_pct, max_drawdown_pct, win_rate_pct, total_trades) =
            sanitize_performance_metrics(
                &performance_source,
                req.monthly_return_pct,
                req.max_drawdown_pct,
                req.win_rate_pct,
                req.total_trades,
            );
        let license_kind = normalize_license_kind(req.license_kind.as_deref());
        let allow_modifications = req.allow_modifications.unwrap_or(false);
        let allow_redistribution = req.allow_redistribution.unwrap_or(false);
        let allow_commercial_use = req.allow_commercial_use.unwrap_or(false);
        let moderation_status = "active".to_string();

        // Phase 0 gate: a priced listing must carry a passing engine verification.
        if price_cents > 0 {
            self.assert_sellable(author_id, &req.config_json).await?;
        }

        sqlx::query(
            r#"
            INSERT INTO marketplace_strategies
                (id, author_id, author_username, title, description, pair, exchange,
                 timeframe, strategy_type, risk_level, config_json, tags, is_public,
                 price_cents, currency, performance_source, performance_data_origin,
                 performance_verified_at, monthly_return_pct, max_drawdown_pct,
                 win_rate_pct, total_trades, license_kind, allow_modifications,
                 allow_redistribution, allow_commercial_use, moderation_status,
                 created_at, updated_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,'USD',$15,$16,NULL,$17,$18,$19,$20,$21,$22,$23,$24,$25,$25)
            "#,
        )
        .bind(id)
        .bind(author_id)
        .bind(author_username)
        .bind(&req.title)
        .bind(&req.description)
        .bind(&req.pair)
        .bind(&req.exchange)
        .bind(&req.timeframe)
        .bind(&req.strategy_type)
        .bind(&req.risk_level)
        .bind(&req.config_json)
        .bind(&tags)
        .bind(is_public)
        .bind(price_cents)
        .bind(&performance_source)
        .bind(&performance_data_origin)
        .bind(monthly_return_pct)
        .bind(max_drawdown_pct)
        .bind(win_rate_pct)
        .bind(total_trades)
        .bind(&license_kind)
        .bind(allow_modifications)
        .bind(allow_redistribution)
        .bind(allow_commercial_use)
        .bind(&moderation_status)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to create strategy: {e}"))?;

        Ok(Strategy {
            id,
            author_id,
            author_username: author_username.to_string(),
            title: req.title,
            description: req.description,
            pair: req.pair,
            exchange: req.exchange,
            timeframe: req.timeframe,
            strategy_type: req.strategy_type,
            risk_level: req.risk_level,
            config_json: req.config_json,
            tags,
            is_public,
            price_cents,
            currency: "USD".to_string(),
            avg_rating: 0.0,
            total_ratings: 0,
            total_copies: 0,
            performance_source,
            performance_data_origin,
            performance_verified_at: None,
            monthly_return_pct,
            max_drawdown_pct,
            win_rate_pct,
            total_trades,
            license_kind,
            allow_modifications,
            allow_redistribution,
            allow_commercial_use,
            moderation_status,
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn update_strategy(
        &self,
        strategy_id: Uuid,
        author_id: Uuid,
        req: UpdateStrategyRequest,
    ) -> Result<Strategy, String> {
        let existing = self.get_strategy(strategy_id).await?;
        if existing.author_id != author_id {
            return Err("Not authorized to edit this strategy".to_string());
        }

        // Phase 0 gate: pricing a listing (now or via this edit) requires a
        // passing engine verification for the effective config.
        let effective_price = sanitize_price_cents(req.price_cents.or(Some(existing.price_cents)));
        if effective_price > 0 {
            let cfg = req
                .config_json
                .clone()
                .unwrap_or_else(|| existing.config_json.clone());
            self.assert_sellable(author_id, &cfg).await?;
        }

        let title = req.title.unwrap_or(existing.title);
        let description = req.description.unwrap_or(existing.description);
        let pair = req.pair.unwrap_or(existing.pair);
        let exchange = req.exchange.unwrap_or(existing.exchange);
        let timeframe = req.timeframe.unwrap_or(existing.timeframe);
        let strategy_type = req.strategy_type.unwrap_or(existing.strategy_type);
        let risk_level = req.risk_level.unwrap_or(existing.risk_level);
        let config_json = req.config_json.unwrap_or(existing.config_json);
        let tags = req.tags.unwrap_or(existing.tags);
        // Moderation is the platform's call, not the author's: a listing taken
        // down (e.g. after a copyright notice) stays down whatever the edit says.
        let moderation_status = existing.moderation_status.clone();
        let is_public = moderation_status != "removed" && req.is_public.unwrap_or(existing.is_public);
        let price_cents = sanitize_price_cents(req.price_cents.or(Some(existing.price_cents)));
        let performance_source = normalize_performance_source(
            req.performance_source
                .as_deref()
                .or(Some(existing.performance_source.as_str())),
        );
        let performance_data_origin = normalize_performance_data_origin(
            req.performance_data_origin
                .as_deref()
                .or(Some(existing.performance_data_origin.as_str())),
        );
        let (monthly_return_pct, max_drawdown_pct, win_rate_pct, total_trades) =
            sanitize_performance_metrics(
                &performance_source,
                req.monthly_return_pct.or(existing.monthly_return_pct),
                req.max_drawdown_pct.or(existing.max_drawdown_pct),
                req.win_rate_pct.or(existing.win_rate_pct),
                req.total_trades.or(existing.total_trades),
            );
        let license_kind = normalize_license_kind(
            req.license_kind
                .as_deref()
                .or(Some(existing.license_kind.as_str())),
        );
        let allow_modifications = req
            .allow_modifications
            .unwrap_or(existing.allow_modifications);
        let allow_redistribution = req
            .allow_redistribution
            .unwrap_or(existing.allow_redistribution);
        let allow_commercial_use = req
            .allow_commercial_use
            .unwrap_or(existing.allow_commercial_use);
        let now = Utc::now();

        sqlx::query(
            r#"
            UPDATE marketplace_strategies SET
                title=$1, description=$2, pair=$3, exchange=$4, timeframe=$5,
                strategy_type=$6, risk_level=$7, config_json=$8, tags=$9,
                is_public=$10, price_cents=$11, performance_source=$12,
                performance_data_origin=$13, monthly_return_pct=$14,
                max_drawdown_pct=$15, win_rate_pct=$16, total_trades=$17,
                license_kind=$18, allow_modifications=$19, allow_redistribution=$20,
                allow_commercial_use=$21, moderation_status=$22, updated_at=$23
            WHERE id=$24 AND author_id=$25
            "#,
        )
        .bind(&title)
        .bind(&description)
        .bind(&pair)
        .bind(&exchange)
        .bind(&timeframe)
        .bind(&strategy_type)
        .bind(&risk_level)
        .bind(&config_json)
        .bind(&tags)
        .bind(is_public)
        .bind(price_cents)
        .bind(&performance_source)
        .bind(&performance_data_origin)
        .bind(monthly_return_pct)
        .bind(max_drawdown_pct)
        .bind(win_rate_pct)
        .bind(total_trades)
        .bind(&license_kind)
        .bind(allow_modifications)
        .bind(allow_redistribution)
        .bind(allow_commercial_use)
        .bind(&moderation_status)
        .bind(now)
        .bind(strategy_id)
        .bind(author_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update strategy: {e}"))?;

        self.get_strategy(strategy_id).await
    }

    pub async fn admin_update_strategy(
        &self,
        strategy_id: Uuid,
        req: UpdateStrategyRequest,
    ) -> Result<Strategy, String> {
        let existing = self.get_strategy(strategy_id).await?;

        let title = req.title.unwrap_or(existing.title);
        let description = req.description.unwrap_or(existing.description);
        let pair = req.pair.unwrap_or(existing.pair);
        let exchange = req.exchange.unwrap_or(existing.exchange);
        let timeframe = req.timeframe.unwrap_or(existing.timeframe);
        let strategy_type = req.strategy_type.unwrap_or(existing.strategy_type);
        let risk_level = req.risk_level.unwrap_or(existing.risk_level);
        let config_json = req.config_json.unwrap_or(existing.config_json);
        let tags = req.tags.unwrap_or(existing.tags);
        let is_public = req.is_public.unwrap_or(existing.is_public);
        let price_cents = sanitize_price_cents(req.price_cents.or(Some(existing.price_cents)));
        let performance_source = normalize_performance_source(
            req.performance_source
                .as_deref()
                .or(Some(existing.performance_source.as_str())),
        );
        let performance_data_origin = normalize_performance_data_origin(
            req.performance_data_origin
                .as_deref()
                .or(Some(existing.performance_data_origin.as_str())),
        );
        let (monthly_return_pct, max_drawdown_pct, win_rate_pct, total_trades) =
            sanitize_performance_metrics(
                &performance_source,
                req.monthly_return_pct.or(existing.monthly_return_pct),
                req.max_drawdown_pct.or(existing.max_drawdown_pct),
                req.win_rate_pct.or(existing.win_rate_pct),
                req.total_trades.or(existing.total_trades),
            );
        let license_kind = normalize_license_kind(
            req.license_kind
                .as_deref()
                .or(Some(existing.license_kind.as_str())),
        );
        let allow_modifications = req
            .allow_modifications
            .unwrap_or(existing.allow_modifications);
        let allow_redistribution = req
            .allow_redistribution
            .unwrap_or(existing.allow_redistribution);
        let allow_commercial_use = req
            .allow_commercial_use
            .unwrap_or(existing.allow_commercial_use);
        let moderation_status = normalize_moderation_status(
            req.moderation_status
                .as_deref()
                .or(Some(existing.moderation_status.as_str())),
        );
        let now = Utc::now();

        sqlx::query(
            r#"
            UPDATE marketplace_strategies SET
                title=$1, description=$2, pair=$3, exchange=$4, timeframe=$5,
                strategy_type=$6, risk_level=$7, config_json=$8, tags=$9,
                is_public=$10, price_cents=$11, performance_source=$12,
                performance_data_origin=$13, monthly_return_pct=$14,
                max_drawdown_pct=$15, win_rate_pct=$16, total_trades=$17,
                license_kind=$18, allow_modifications=$19, allow_redistribution=$20,
                allow_commercial_use=$21, moderation_status=$22, updated_at=$23
            WHERE id=$24
            "#,
        )
        .bind(&title)
        .bind(&description)
        .bind(&pair)
        .bind(&exchange)
        .bind(&timeframe)
        .bind(&strategy_type)
        .bind(&risk_level)
        .bind(&config_json)
        .bind(&tags)
        .bind(is_public)
        .bind(price_cents)
        .bind(&performance_source)
        .bind(&performance_data_origin)
        .bind(monthly_return_pct)
        .bind(max_drawdown_pct)
        .bind(win_rate_pct)
        .bind(total_trades)
        .bind(&license_kind)
        .bind(allow_modifications)
        .bind(allow_redistribution)
        .bind(allow_commercial_use)
        .bind(&moderation_status)
        .bind(now)
        .bind(strategy_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to admin update strategy: {e}"))?;

        self.get_strategy(strategy_id).await
    }

    pub async fn admin_delete_strategy(&self, strategy_id: Uuid) -> Result<(), String> {
        let result = sqlx::query("DELETE FROM marketplace_strategies WHERE id=$1")
            .bind(strategy_id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete strategy: {e}"))?;
        if result.rows_affected() == 0 {
            return Err("Strategy not found".to_string());
        }
        Ok(())
    }

    pub async fn delete_strategy(&self, strategy_id: Uuid, author_id: Uuid) -> Result<(), String> {
        let result = sqlx::query("DELETE FROM marketplace_strategies WHERE id=$1 AND author_id=$2")
            .bind(strategy_id)
            .bind(author_id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete strategy: {e}"))?;

        if result.rows_affected() == 0 {
            return Err("Strategy not found or not authorized".to_string());
        }
        Ok(())
    }

    /// Reverse a marketplace strategy sale on refund/chargeback. Idempotent:
    /// only a purchase still in `paid` status is reversed (its status flips to
    /// `refunded` in the same transaction, so a replayed webhook is a no-op).
    /// The purchase is resolved by `purchase_id` (Stripe charge metadata) or, as
    /// a fallback, by `provider_ref` (the Paddle transaction id stored at
    /// completion). On reversal it (a) marks the purchase `refunded`, (b) posts a
    /// negative `creator_earnings` offset so payout `lifetime_cents` drops by the
    /// creator's net, and (c) deactivates the buyer's copy (revoking access —
    /// `viewer_has_config_access` requires `is_active`). Returns `Ok(true)` when a
    /// paid purchase was reversed, `Ok(false)` when none matched (e.g. an actual
    /// subscription refund, which the caller then handles normally).
    pub async fn refund_strategy_purchase(
        &self,
        purchase_id: Option<Uuid>,
        provider_ref: Option<&str>,
    ) -> Result<bool, String> {
        if purchase_id.is_none() && provider_ref.is_none() {
            return Ok(false);
        }

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| format!("refund: begin tx failed: {e}"))?;

        // Lock the purchase row so a concurrent webhook retry can't double-reverse.
        let row = if let Some(pid) = purchase_id {
            sqlx::query(
                "SELECT id, buyer_id, creator_id, strategy_id, creator_net_cents, status \
                 FROM marketplace_purchases WHERE id=$1 FOR UPDATE",
            )
            .bind(pid)
            .fetch_optional(&mut *tx)
            .await
        } else {
            sqlx::query(
                "SELECT id, buyer_id, creator_id, strategy_id, creator_net_cents, status \
                 FROM marketplace_purchases WHERE provider_ref=$1 FOR UPDATE",
            )
            .bind(provider_ref.unwrap_or_default())
            .fetch_optional(&mut *tx)
            .await
        }
        .map_err(|e| format!("refund: purchase lookup failed: {e}"))?;

        let Some(row) = row else {
            return Ok(false); // not a marketplace purchase (likely a subscription)
        };
        let status: String = row.get("status");
        if status != "paid" {
            return Ok(false); // already refunded or never completed — no-op
        }
        let id: Uuid = row.get("id");
        let buyer_id: Uuid = row.get("buyer_id");
        let creator_id: Uuid = row.get("creator_id");
        let strategy_id: Uuid = row.get("strategy_id");
        let creator_net_cents: i64 = row.get("creator_net_cents");

        sqlx::query("UPDATE marketplace_purchases SET status='refunded' WHERE id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("refund: mark refunded failed: {e}"))?;

        // Negative offset so SUM(amount_cents) (the creator payout lifetime) drops
        // by the credited net. Keeps an auditable ledger rather than deleting.
        if creator_net_cents != 0 {
            sqlx::query(
                "INSERT INTO creator_earnings \
                    (id, creator_id, strategy_id, purchase_id, amount_cents, created_at) \
                 VALUES ($1,$2,$3,$4,$5,NOW())",
            )
            .bind(Uuid::new_v4())
            .bind(creator_id)
            .bind(strategy_id)
            .bind(id)
            .bind(-creator_net_cents)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("refund: creator-earnings offset failed: {e}"))?;
        }

        // Revoke the buyer's copy (access is gated on is_active downstream).
        sqlx::query(
            "UPDATE marketplace_copies SET is_active=false WHERE strategy_id=$1 AND user_id=$2",
        )
        .bind(strategy_id)
        .bind(buyer_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("refund: deactivate copy failed: {e}"))?;

        tx.commit()
            .await
            .map_err(|e| format!("refund: commit failed: {e}"))?;
        Ok(true)
    }

    pub async fn get_strategy(&self, id: Uuid) -> Result<Strategy, String> {
        let row = sqlx::query("SELECT * FROM marketplace_strategies WHERE id=$1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| format!("Failed to get strategy: {e}"))?
            .ok_or_else(|| "Strategy not found".to_string())?;

        Ok(row_to_strategy(&row))
    }

    /// True if the viewer is entitled to the executable `config_json` of a
    /// strategy: the author always is, and any user who has copied or
    /// purchased it (both insert a `marketplace_copies` row) is too.
    async fn viewer_has_config_access(
        &self,
        strategy: &Strategy,
        viewer_user_id: Option<Uuid>,
    ) -> bool {
        match viewer_user_id {
            Some(uid) if uid == strategy.author_id => true,
            Some(uid) => sqlx::query(
                "SELECT 1 FROM marketplace_copies WHERE strategy_id=$1 AND user_id=$2 AND is_active = true",
            )
            .bind(strategy.id)
            .bind(uid)
            .fetch_optional(&self.pool)
            .await
            .map(|row| row.is_some())
            .unwrap_or(false),
            None => false,
        }
    }

    pub async fn get_strategy_for_viewer(
        &self,
        id: Uuid,
        viewer_user_id: Option<Uuid>,
    ) -> Result<Strategy, String> {
        let mut strategy = self.get_strategy(id).await?;
        // Visibility: a non-public strategy is only visible to its author.
        if !strategy.is_public && viewer_user_id != Some(strategy.author_id) {
            return Err("Strategy not found".to_string());
        }
        // Paywall: the executable config is the product. Only the author or a
        // buyer/copier may see it — everyone else gets the public listing
        // (title, performance, price, …) with config_json blanked.
        if !self
            .viewer_has_config_access(&strategy, viewer_user_id)
            .await
        {
            strategy.config_json = String::new();
        }
        Ok(strategy)
    }

    pub async fn list_strategies(
        &self,
        query: ListStrategiesQuery,
        current_user_id: Option<Uuid>,
    ) -> Result<StrategyListResponse, String> {
        if query.mine.unwrap_or(false) && current_user_id.is_none() {
            return Err("Authentication required to view your strategies".to_string());
        }
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
        let offset = (page - 1) * per_page;

        let mut conditions = Vec::new();
        let mut param_idx = 1u32;

        if query.mine.unwrap_or(false) {
            if let Some(uid) = current_user_id {
                conditions.push(format!("author_id = ${param_idx}"));
                param_idx += 1;
                let _ = uid;
            }
        } else {
            conditions.push("is_public = true".to_string());
            conditions.push("moderation_status = 'active'".to_string());
        }

        if let Some(ref search) = query.search {
            if !search.trim().is_empty() {
                conditions.push(format!(
                    "(title ILIKE ${param_idx} OR description ILIKE ${param_idx} OR author_username ILIKE ${param_idx})"
                ));
                param_idx += 1;
                let _ = search;
            }
        }
        if let Some(ref exchange) = query.exchange {
            if !exchange.trim().is_empty() {
                conditions.push(format!("exchange = ${param_idx}"));
                param_idx += 1;
                let _ = exchange;
            }
        }
        if let Some(ref pair) = query.pair {
            if !pair.trim().is_empty() {
                conditions.push(format!("pair = ${param_idx}"));
                param_idx += 1;
                let _ = pair;
            }
        }
        if let Some(ref st) = query.strategy_type {
            if !st.trim().is_empty() {
                conditions.push(format!("strategy_type = ${param_idx}"));
                param_idx += 1;
                let _ = st;
            }
        }
        if let Some(ref rl) = query.risk_level {
            if !rl.trim().is_empty() {
                conditions.push(format!("risk_level = ${param_idx}"));
                param_idx += 1;
                let _ = rl;
            }
        }

        let where_clause = if conditions.is_empty() {
            "WHERE is_public = true".to_string()
        } else {
            format!("WHERE {}", conditions.join(" AND "))
        };

        let sort = match query.sort_by.as_deref() {
            Some("popular") => "total_copies DESC",
            Some("rating") => "avg_rating DESC",
            Some("newest") => "created_at DESC",
            Some("return") => "monthly_return_pct DESC NULLS LAST",
            Some("price_low") => "price_cents ASC",
            Some("price_high") => "price_cents DESC",
            _ => "total_copies DESC, avg_rating DESC",
        };

        let count_sql =
            format!("SELECT COUNT(*) as cnt FROM marketplace_strategies {where_clause}");
        let list_sql = format!(
            "SELECT * FROM marketplace_strategies {where_clause} ORDER BY {sort} LIMIT {per_page} OFFSET {offset}"
        );

        let mut count_query = sqlx::query(&count_sql);
        let mut list_query = sqlx::query(&list_sql);

        if query.mine.unwrap_or(false) {
            if let Some(uid) = current_user_id {
                count_query = count_query.bind(uid);
                list_query = list_query.bind(uid);
            }
        }
        if let Some(ref search) = query.search {
            if !search.trim().is_empty() {
                let pattern = format!("%{}%", search.trim());
                count_query = count_query.bind(pattern.clone());
                list_query = list_query.bind(pattern);
            }
        }
        if let Some(ref exchange) = query.exchange {
            if !exchange.trim().is_empty() {
                count_query = count_query.bind(exchange.trim());
                list_query = list_query.bind(exchange.trim());
            }
        }
        if let Some(ref pair) = query.pair {
            if !pair.trim().is_empty() {
                count_query = count_query.bind(pair.trim());
                list_query = list_query.bind(pair.trim());
            }
        }
        if let Some(ref st) = query.strategy_type {
            if !st.trim().is_empty() {
                count_query = count_query.bind(st.trim());
                list_query = list_query.bind(st.trim());
            }
        }
        if let Some(ref rl) = query.risk_level {
            if !rl.trim().is_empty() {
                count_query = count_query.bind(rl.trim());
                list_query = list_query.bind(rl.trim());
            }
        }

        let total: i64 = count_query
            .fetch_one(&self.pool)
            .await
            .map_err(|e| format!("Count query failed: {e}"))?
            .get("cnt");

        let rows = list_query
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("List query failed: {e}"))?;

        // Browse/list views never need the executable config, and exposing it
        // here would bypass the paywall. Blank config_json on every listing the
        // viewer doesn't author; buyers get the real config on the detail
        // endpoint (get_strategy_for_viewer) and in their library.
        let strategies = rows
            .iter()
            .map(row_to_strategy)
            .map(|mut s| {
                if current_user_id != Some(s.author_id) {
                    s.config_json = String::new();
                }
                s
            })
            .collect();

        Ok(StrategyListResponse {
            strategies,
            total,
            page,
            per_page,
        })
    }

    pub async fn copy_strategy(
        &self,
        strategy_id: Uuid,
        user_id: Uuid,
    ) -> Result<StrategyCopy, String> {
        let strategy = self.get_strategy(strategy_id).await?;
        if !strategy.is_public && strategy.author_id != user_id {
            return Err("Strategy is not available".to_string());
        }
        // Paid strategies must go through purchase → payment → complete_purchase.
        // The author can always copy their own listing for free.
        if strategy.price_cents > 0 && strategy.author_id != user_id {
            return Err(
                "This is a paid strategy — purchase it to add it to your library".to_string(),
            );
        }

        let existing =
            sqlx::query("SELECT id FROM marketplace_copies WHERE strategy_id=$1 AND user_id=$2")
                .bind(strategy_id)
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| format!("Failed to check existing copy: {e}"))?;

        if existing.is_some() {
            return Err("You have already copied this strategy".to_string());
        }

        let id = Uuid::new_v4();
        let now = Utc::now();

        sqlx::query(
            r#"
            INSERT INTO marketplace_copies
                (id, strategy_id, user_id, copied_at, config_snapshot, license_kind_snapshot,
                 allow_modifications, allow_redistribution, allow_commercial_use, is_active)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, true)
            "#,
        )
        .bind(id)
        .bind(strategy_id)
        .bind(user_id)
        .bind(now)
        .bind(&strategy.config_json)
        .bind(&strategy.license_kind)
        .bind(strategy.allow_modifications)
        .bind(strategy.allow_redistribution)
        .bind(strategy.allow_commercial_use)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to copy strategy: {e}"))?;

        sqlx::query(
            "UPDATE marketplace_strategies SET total_copies = total_copies + 1 WHERE id=$1",
        )
        .bind(strategy_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update copy count: {e}"))?;

        Ok(StrategyCopy {
            id,
            strategy_id,
            user_id,
            copied_at: now,
            config_snapshot: strategy.config_json,
            license_kind_snapshot: strategy.license_kind,
            allow_modifications: strategy.allow_modifications,
            allow_redistribution: strategy.allow_redistribution,
            allow_commercial_use: strategy.allow_commercial_use,
            is_active: true,
        })
    }

    pub async fn rate_strategy(
        &self,
        strategy_id: Uuid,
        user_id: Uuid,
        req: RateStrategyRequest,
    ) -> Result<StrategyRating, String> {
        if !(1..=5).contains(&req.rating) {
            return Err("Rating must be between 1 and 5".to_string());
        }

        let _ = self.get_strategy(strategy_id).await?;
        let has_copy =
            sqlx::query("SELECT id FROM marketplace_copies WHERE strategy_id=$1 AND user_id=$2")
                .bind(strategy_id)
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| format!("Failed to verify copied strategy: {e}"))?
                .is_some();
        if !has_copy {
            return Err(
                "Save the strategy to your marketplace library before leaving a review".to_string(),
            );
        }
        let usage_type = normalize_usage_type(req.usage_type.as_deref());
        let duration_days = req.duration_days.filter(|days| *days >= 0);

        let now = Utc::now();
        let existing =
            sqlx::query("SELECT id FROM marketplace_ratings WHERE strategy_id=$1 AND user_id=$2")
                .bind(strategy_id)
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| format!("Failed to check existing rating: {e}"))?;

        let rating_id = if let Some(row) = existing {
            let rid: Uuid = row.get("id");
            sqlx::query(
                "UPDATE marketplace_ratings SET rating=$1, review=$2, usage_type=$3, duration_days=$4, verified=true, moderation_status='active', updated_at=$5 WHERE id=$6",
            )
            .bind(req.rating)
            .bind(&req.review)
            .bind(&usage_type)
            .bind(duration_days)
            .bind(now)
            .bind(rid)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to update rating: {e}"))?;
            rid
        } else {
            let rid = Uuid::new_v4();
            sqlx::query(
                r#"
                INSERT INTO marketplace_ratings
                    (id, strategy_id, user_id, rating, review, usage_type, duration_days, verified, moderation_status, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, true, 'active', $8, $8)
                "#,
            )
            .bind(rid)
            .bind(strategy_id)
            .bind(user_id)
            .bind(req.rating)
            .bind(&req.review)
            .bind(&usage_type)
            .bind(duration_days)
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to insert rating: {e}"))?;
            rid
        };

        let stats = sqlx::query(
            "SELECT COUNT(*) as cnt, COALESCE(AVG(rating::float), 0) as avg FROM marketplace_ratings WHERE strategy_id=$1",
        )
        .bind(strategy_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| format!("Failed to compute rating stats: {e}"))?;

        let total_ratings: i64 = stats.get("cnt");
        let avg_rating: f64 = stats.get("avg");

        sqlx::query(
            "UPDATE marketplace_strategies SET avg_rating=$1, total_ratings=$2 WHERE id=$3",
        )
        .bind(avg_rating)
        .bind(total_ratings)
        .bind(strategy_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update strategy rating: {e}"))?;

        Ok(StrategyRating {
            id: rating_id,
            strategy_id,
            user_id,
            rating: req.rating,
            review: req.review,
            usage_type,
            duration_days,
            verified: true,
            moderation_status: "active".to_string(),
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn get_my_copies(&self, user_id: Uuid) -> Result<Vec<StrategyCopy>, String> {
        let rows = sqlx::query(
            "SELECT * FROM marketplace_copies WHERE user_id=$1 ORDER BY copied_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to get copies: {e}"))?;

        Ok(rows
            .iter()
            .map(|r| StrategyCopy {
                id: r.get("id"),
                strategy_id: r.get("strategy_id"),
                user_id: r.get("user_id"),
                copied_at: r.get("copied_at"),
                config_snapshot: r.get("config_snapshot"),
                license_kind_snapshot: r.get("license_kind_snapshot"),
                allow_modifications: r.get("allow_modifications"),
                allow_redistribution: r.get("allow_redistribution"),
                allow_commercial_use: r.get("allow_commercial_use"),
                is_active: r.get("is_active"),
            })
            .collect())
    }

    pub async fn get_strategy_ratings(
        &self,
        strategy_id: Uuid,
    ) -> Result<Vec<StrategyRating>, String> {
        let rows = sqlx::query(
            "SELECT * FROM marketplace_ratings WHERE strategy_id=$1 ORDER BY created_at DESC LIMIT 50",
        )
        .bind(strategy_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to get ratings: {e}"))?;

        Ok(rows
            .iter()
            .map(|r| StrategyRating {
                id: r.get("id"),
                strategy_id: r.get("strategy_id"),
                user_id: r.get("user_id"),
                rating: r.get("rating"),
                review: r.get("review"),
                usage_type: r.get("usage_type"),
                duration_days: r.get("duration_days"),
                verified: r.get("verified"),
                moderation_status: r.get("moderation_status"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect())
    }

    pub async fn admin_list_strategies(&self, limit: i64) -> Result<Vec<Strategy>, String> {
        let rows =
            sqlx::query("SELECT * FROM marketplace_strategies ORDER BY created_at DESC LIMIT $1")
                .bind(limit.clamp(1, 500))
                .fetch_all(&self.pool)
                .await
                .map_err(|e| format!("Failed to list admin marketplace strategies: {e}"))?;
        Ok(rows.iter().map(row_to_strategy).collect())
    }

    // ---- Phase 0/1: verification gate + paid purchases ---------------------

    /// Stable hash of a config for a given author, used to match the engine's
    /// verification records (written by the Bot in Phase 0). Uses FNV-1a over
    /// `"{author_id}\n{trimmed_config}"` so the Bot and Frontend — separate
    /// crates — compute byte-identical values regardless of toolchain.
    /// The Bot MUST use the exact same algorithm.
    pub fn config_hash(author_id: Uuid, config_json: &str) -> String {
        let input = format!("{}\n{}", author_id, config_json.trim());
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325; // FNV offset basis
        for b in input.as_bytes() {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3); // FNV prime
        }
        format!("{hash:016x}")
    }

    /// Latest engine verification for a strategy's (author, config), if any.
    pub async fn get_verification(
        &self,
        author_id: Uuid,
        config_hash: &str,
    ) -> Result<Option<VerificationRecord>, String> {
        let row = sqlx::query(
            "SELECT author_id, config_hash, verdict, report_json, verified_at \
             FROM strategy_verification WHERE author_id=$1 AND config_hash=$2 \
             ORDER BY verified_at DESC LIMIT 1",
        )
        .bind(author_id)
        .bind(config_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| format!("Failed to read verification: {e}"))?;
        Ok(row.map(|r| VerificationRecord {
            author_id: r.get("author_id"),
            config_hash: r.get("config_hash"),
            verdict: r.get("verdict"),
            report_json: r.get("report_json"),
            verified_at: r.get("verified_at"),
        }))
    }

    /// A paid listing must carry a passing engine verification ("live" or
    /// "validated"). Self-reported numbers are never sellable.
    pub async fn assert_sellable(&self, author_id: Uuid, config_json: &str) -> Result<(), String> {
        let hash = Self::config_hash(author_id, config_json);
        match self.get_verification(author_id, &hash).await? {
            Some(v) if matches!(v.verdict.as_str(), "live" | "validated") => Ok(()),
            Some(_) => Err(
                "This strategy did not pass validation, so it cannot be sold. \
                 Only strategies verified live or by walk-forward validation may be priced."
                    .to_string(),
            ),
            None => Err(
                "Run validation on this strategy before listing it for sale. \
                 Paid listings require an engine-verified track record."
                    .to_string(),
            ),
        }
    }

    /// Begin a paid purchase: validate, compute the platform/creator split, and
    /// record a pending purchase. Free strategies must use `copy_strategy`.
    pub async fn begin_purchase(
        &self,
        strategy_id: Uuid,
        buyer_id: Uuid,
    ) -> Result<MarketplacePurchase, String> {
        let strategy = self.get_strategy(strategy_id).await?;
        if strategy.price_cents <= 0 {
            return Err("This strategy is free — use copy instead of purchase".to_string());
        }
        if !strategy.is_public {
            return Err("Strategy is not available".to_string());
        }
        if strategy.author_id == buyer_id {
            return Err("You cannot purchase your own strategy".to_string());
        }
        let owned =
            sqlx::query("SELECT id FROM marketplace_copies WHERE strategy_id=$1 AND user_id=$2")
                .bind(strategy_id)
                .bind(buyer_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| format!("Failed to check existing copy: {e}"))?;
        if owned.is_some() {
            return Err("You already own this strategy".to_string());
        }

        let (platform_fee_cents, creator_net_cents) = split_sale(strategy.price_cents);
        let id = Uuid::new_v4();
        let now = Utc::now();
        sqlx::query(
            r#"
            INSERT INTO marketplace_purchases
                (id, strategy_id, buyer_id, creator_id, price_cents, platform_fee_cents,
                 creator_net_cents, currency, status, created_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'pending',$9)
            "#,
        )
        .bind(id)
        .bind(strategy_id)
        .bind(buyer_id)
        .bind(strategy.author_id)
        .bind(strategy.price_cents)
        .bind(platform_fee_cents)
        .bind(creator_net_cents)
        .bind(&strategy.currency)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to record purchase: {e}"))?;

        Ok(MarketplacePurchase {
            id,
            strategy_id,
            buyer_id,
            creator_id: strategy.author_id,
            price_cents: strategy.price_cents,
            platform_fee_cents,
            creator_net_cents,
            currency: strategy.currency,
            status: "pending".to_string(),
            provider: None,
            provider_ref: None,
            created_at: now,
            paid_at: None,
        })
    }

    /// Complete a purchase after payment is confirmed (called by the billing
    /// webhook / internal confirm). Idempotent: re-confirming a paid purchase is
    /// a no-op. On first confirmation it grants the copy and credits the creator.
    pub async fn complete_purchase(
        &self,
        purchase_id: Uuid,
        provider: &str,
        provider_ref: &str,
    ) -> Result<MarketplacePurchase, String> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| format!("Failed to begin tx: {e}"))?;

        let row = sqlx::query(
            "SELECT strategy_id, buyer_id, creator_id, price_cents, platform_fee_cents, \
             creator_net_cents, currency, status, created_at \
             FROM marketplace_purchases WHERE id=$1 FOR UPDATE",
        )
        .bind(purchase_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| format!("Failed to load purchase: {e}"))?
        .ok_or_else(|| "Purchase not found".to_string())?;

        let status: String = row.get("status");
        let strategy_id: Uuid = row.get("strategy_id");
        let buyer_id: Uuid = row.get("buyer_id");
        let creator_id: Uuid = row.get("creator_id");
        let price_cents: i64 = row.get("price_cents");
        let platform_fee_cents: i64 = row.get("platform_fee_cents");
        let creator_net_cents: i64 = row.get("creator_net_cents");
        let currency: String = row.get("currency");
        let created_at: DateTime<Utc> = row.get("created_at");
        let now = Utc::now();

        if status == "paid" {
            tx.rollback().await.ok();
            return Ok(MarketplacePurchase {
                id: purchase_id,
                strategy_id,
                buyer_id,
                creator_id,
                price_cents,
                platform_fee_cents,
                creator_net_cents,
                currency,
                status,
                provider: Some(provider.to_string()),
                provider_ref: Some(provider_ref.to_string()),
                created_at,
                paid_at: None,
            });
        }

        sqlx::query(
            "UPDATE marketplace_purchases SET status='paid', provider=$1, provider_ref=$2, \
             paid_at=$3 WHERE id=$4",
        )
        .bind(provider)
        .bind(provider_ref)
        .bind(now)
        .bind(purchase_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed to mark purchase paid: {e}"))?;

        let strategy = self.get_strategy(strategy_id).await?;
        sqlx::query(
            r#"
            INSERT INTO marketplace_copies
                (id, strategy_id, user_id, copied_at, config_snapshot, license_kind_snapshot,
                 allow_modifications, allow_redistribution, allow_commercial_use, is_active)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,true)
            ON CONFLICT (strategy_id, user_id) DO UPDATE SET is_active = true
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(strategy_id)
        .bind(buyer_id)
        .bind(now)
        .bind(&strategy.config_json)
        .bind(&strategy.license_kind)
        .bind(strategy.allow_modifications)
        .bind(strategy.allow_redistribution)
        .bind(strategy.allow_commercial_use)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed to grant copy: {e}"))?;

        sqlx::query(
            "UPDATE marketplace_strategies SET total_copies = total_copies + 1 WHERE id=$1",
        )
        .bind(strategy_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed to bump copy count: {e}"))?;

        sqlx::query(
            r#"
            INSERT INTO creator_earnings
                (id, creator_id, strategy_id, purchase_id, amount_cents, created_at)
            VALUES ($1,$2,$3,$4,$5,$6)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(creator_id)
        .bind(strategy_id)
        .bind(purchase_id)
        .bind(creator_net_cents)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed to credit creator earnings: {e}"))?;

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit purchase: {e}"))?;

        Ok(MarketplacePurchase {
            id: purchase_id,
            strategy_id,
            buyer_id,
            creator_id,
            price_cents,
            platform_fee_cents,
            creator_net_cents,
            currency,
            status: "paid".to_string(),
            provider: Some(provider.to_string()),
            provider_ref: Some(provider_ref.to_string()),
            created_at,
            paid_at: Some(now),
        })
    }
}

fn row_to_strategy(row: &sqlx::postgres::PgRow) -> Strategy {
    Strategy {
        id: row.get("id"),
        author_id: row.get("author_id"),
        author_username: row.get("author_username"),
        title: row.get("title"),
        description: row.get("description"),
        pair: row.get("pair"),
        exchange: row.get("exchange"),
        timeframe: row.get("timeframe"),
        strategy_type: row.get("strategy_type"),
        risk_level: row.get("risk_level"),
        config_json: row.get("config_json"),
        tags: row.get("tags"),
        is_public: row.get("is_public"),
        price_cents: row.get("price_cents"),
        currency: row.get("currency"),
        avg_rating: row.get("avg_rating"),
        total_ratings: row.get("total_ratings"),
        total_copies: row.get("total_copies"),
        performance_source: row.get("performance_source"),
        performance_data_origin: row.get("performance_data_origin"),
        performance_verified_at: row.get("performance_verified_at"),
        monthly_return_pct: row.get("monthly_return_pct"),
        max_drawdown_pct: row.get("max_drawdown_pct"),
        win_rate_pct: row.get("win_rate_pct"),
        total_trades: row.get("total_trades"),
        license_kind: row.get("license_kind"),
        allow_modifications: row.get("allow_modifications"),
        allow_redistribution: row.get("allow_redistribution"),
        allow_commercial_use: row.get("allow_commercial_use"),
        moderation_status: row.get("moderation_status"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

fn normalize_performance_source(value: Option<&str>) -> String {
    match value
        .unwrap_or("self_reported")
        .trim()
        .to_lowercase()
        .as_str()
    {
        "verified_live" => "verified_live",
        "verified_paper" => "verified_paper",
        "backtest" => "backtest",
        _ => "self_reported",
    }
    .to_string()
}

fn normalize_performance_data_origin(value: Option<&str>) -> String {
    match value
        .unwrap_or("user_upload")
        .trim()
        .to_lowercase()
        .as_str()
    {
        "internal_execution_engine" => "internal_execution_engine",
        "broker_api" => "broker_api",
        _ => "user_upload",
    }
    .to_string()
}

fn normalize_license_kind(value: Option<&str>) -> String {
    match value
        .unwrap_or("personal_use")
        .trim()
        .to_lowercase()
        .as_str()
    {
        "no_redistribution" => "no_redistribution",
        "modifiable" => "modifiable",
        "commercial_use_allowed" => "commercial_use_allowed",
        _ => "personal_use",
    }
    .to_string()
}

fn normalize_moderation_status(value: Option<&str>) -> String {
    match value.unwrap_or("active").trim().to_lowercase().as_str() {
        "pending_review" => "pending_review",
        "removed" => "removed",
        _ => "active",
    }
    .to_string()
}

fn normalize_usage_type(value: Option<&str>) -> String {
    match value.unwrap_or("paper").trim().to_lowercase().as_str() {
        "live" => "live",
        _ => "paper",
    }
    .to_string()
}

fn sanitize_performance_metrics(
    performance_source: &str,
    monthly_return_pct: Option<f64>,
    max_drawdown_pct: Option<f64>,
    win_rate_pct: Option<f64>,
    total_trades: Option<i64>,
) -> (Option<f64>, Option<f64>, Option<f64>, Option<i64>) {
    let allow_metrics = matches!(
        performance_source,
        "verified_live" | "verified_paper" | "backtest" | "self_reported"
    );
    if !allow_metrics {
        return (None, None, None, None);
    }
    (
        monthly_return_pct,
        max_drawdown_pct,
        win_rate_pct,
        total_trades,
    )
}

async fn initialize_schema(pool: &PgPool) -> Result<(), String> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketplace_strategies (
            id UUID PRIMARY KEY,
            author_id UUID NOT NULL,
            author_username TEXT NOT NULL,
            title TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            pair TEXT NOT NULL DEFAULT 'BTC/USDT',
            exchange TEXT NOT NULL DEFAULT 'binance',
            timeframe TEXT NOT NULL DEFAULT '1h',
            strategy_type TEXT NOT NULL DEFAULT 'grid',
            risk_level TEXT NOT NULL DEFAULT 'medium',
            config_json TEXT NOT NULL DEFAULT '{}',
            tags TEXT[] NOT NULL DEFAULT '{}',
            is_public BOOLEAN NOT NULL DEFAULT true,
            price_cents BIGINT NOT NULL DEFAULT 0,
            currency TEXT NOT NULL DEFAULT 'USD',
            avg_rating DOUBLE PRECISION NOT NULL DEFAULT 0,
            total_ratings BIGINT NOT NULL DEFAULT 0,
            total_copies BIGINT NOT NULL DEFAULT 0,
            performance_source TEXT NOT NULL DEFAULT 'self_reported',
            performance_data_origin TEXT NOT NULL DEFAULT 'user_upload',
            performance_verified_at TIMESTAMPTZ,
            monthly_return_pct DOUBLE PRECISION,
            max_drawdown_pct DOUBLE PRECISION,
            win_rate_pct DOUBLE PRECISION,
            total_trades BIGINT,
            license_kind TEXT NOT NULL DEFAULT 'personal_use',
            allow_modifications BOOLEAN NOT NULL DEFAULT false,
            allow_redistribution BOOLEAN NOT NULL DEFAULT false,
            allow_commercial_use BOOLEAN NOT NULL DEFAULT false,
            moderation_status TEXT NOT NULL DEFAULT 'active',
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketplace_strategies: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketplace_copies (
            id UUID PRIMARY KEY,
            strategy_id UUID NOT NULL REFERENCES marketplace_strategies(id) ON DELETE CASCADE,
            user_id UUID NOT NULL,
            copied_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            config_snapshot TEXT NOT NULL DEFAULT '{}',
            license_kind_snapshot TEXT NOT NULL DEFAULT 'personal_use',
            allow_modifications BOOLEAN NOT NULL DEFAULT false,
            allow_redistribution BOOLEAN NOT NULL DEFAULT false,
            allow_commercial_use BOOLEAN NOT NULL DEFAULT false,
            is_active BOOLEAN NOT NULL DEFAULT true,
            UNIQUE(strategy_id, user_id)
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketplace_copies: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketplace_ratings (
            id UUID PRIMARY KEY,
            strategy_id UUID NOT NULL REFERENCES marketplace_strategies(id) ON DELETE CASCADE,
            user_id UUID NOT NULL,
            rating INTEGER NOT NULL CHECK (rating >= 1 AND rating <= 5),
            review TEXT,
            usage_type TEXT NOT NULL DEFAULT 'paper',
            duration_days INTEGER,
            verified BOOLEAN NOT NULL DEFAULT false,
            moderation_status TEXT NOT NULL DEFAULT 'active',
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            UNIQUE(strategy_id, user_id)
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketplace_ratings: {e}"))?;

    // Phase 1: paid purchases (pending → paid) and the creator earnings ledger.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketplace_purchases (
            id UUID PRIMARY KEY,
            strategy_id UUID NOT NULL REFERENCES marketplace_strategies(id) ON DELETE CASCADE,
            buyer_id UUID NOT NULL,
            creator_id UUID NOT NULL,
            price_cents BIGINT NOT NULL CHECK (price_cents > 0),
            platform_fee_cents BIGINT NOT NULL DEFAULT 0,
            creator_net_cents BIGINT NOT NULL DEFAULT 0,
            currency TEXT NOT NULL DEFAULT 'USD',
            status TEXT NOT NULL DEFAULT 'pending'
                CHECK (status IN ('pending','paid','refunded')),
            provider TEXT,
            provider_ref TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            paid_at TIMESTAMPTZ
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketplace_purchases: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS creator_earnings (
            id UUID PRIMARY KEY,
            creator_id UUID NOT NULL,
            strategy_id UUID,
            purchase_id UUID,
            amount_cents BIGINT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create creator_earnings: {e}"))?;

    // Phase 0: engine verification records (written by the Bot, read here). The
    // shared `epochalquant` DB lets the marketplace gate on them directly.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS strategy_verification (
            id UUID PRIMARY KEY,
            author_id UUID NOT NULL,
            config_hash TEXT NOT NULL,
            verdict TEXT NOT NULL CHECK (verdict IN ('live','validated','weak','failed')),
            report_json JSONB NOT NULL DEFAULT '{}',
            verified_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create strategy_verification: {e}"))?;

    for stmt in [
        "ALTER TABLE marketplace_strategies ADD COLUMN IF NOT EXISTS performance_source TEXT NOT NULL DEFAULT 'self_reported'",
        "ALTER TABLE marketplace_strategies ADD COLUMN IF NOT EXISTS performance_data_origin TEXT NOT NULL DEFAULT 'user_upload'",
        "ALTER TABLE marketplace_strategies ADD COLUMN IF NOT EXISTS performance_verified_at TIMESTAMPTZ",
        "ALTER TABLE marketplace_strategies ADD COLUMN IF NOT EXISTS license_kind TEXT NOT NULL DEFAULT 'personal_use'",
        "ALTER TABLE marketplace_strategies ADD COLUMN IF NOT EXISTS allow_modifications BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE marketplace_strategies ADD COLUMN IF NOT EXISTS allow_redistribution BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE marketplace_strategies ADD COLUMN IF NOT EXISTS allow_commercial_use BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE marketplace_strategies ADD COLUMN IF NOT EXISTS moderation_status TEXT NOT NULL DEFAULT 'active'",
        "ALTER TABLE marketplace_copies ADD COLUMN IF NOT EXISTS license_kind_snapshot TEXT NOT NULL DEFAULT 'personal_use'",
        "ALTER TABLE marketplace_copies ADD COLUMN IF NOT EXISTS allow_modifications BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE marketplace_copies ADD COLUMN IF NOT EXISTS allow_redistribution BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE marketplace_copies ADD COLUMN IF NOT EXISTS allow_commercial_use BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE marketplace_ratings ADD COLUMN IF NOT EXISTS usage_type TEXT NOT NULL DEFAULT 'paper'",
        "ALTER TABLE marketplace_ratings ADD COLUMN IF NOT EXISTS duration_days INTEGER",
        "ALTER TABLE marketplace_ratings ADD COLUMN IF NOT EXISTS verified BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE marketplace_ratings ADD COLUMN IF NOT EXISTS moderation_status TEXT NOT NULL DEFAULT 'active'",
    ] {
        let _ = sqlx::query(stmt).execute(pool).await;
    }

    for stmt in [
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_author ON marketplace_strategies(author_id)",
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_public ON marketplace_strategies(is_public, total_copies DESC)",
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_exchange ON marketplace_strategies(exchange)",
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_pair ON marketplace_strategies(pair)",
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_moderation ON marketplace_strategies(moderation_status, created_at DESC)",
        "CREATE INDEX IF NOT EXISTS idx_mp_copies_user ON marketplace_copies(user_id)",
        "CREATE INDEX IF NOT EXISTS idx_mp_copies_strategy ON marketplace_copies(strategy_id)",
        "CREATE INDEX IF NOT EXISTS idx_mp_ratings_strategy ON marketplace_ratings(strategy_id)",
        "CREATE INDEX IF NOT EXISTS idx_mp_purchases_buyer ON marketplace_purchases(buyer_id)",
        "CREATE INDEX IF NOT EXISTS idx_mp_purchases_strategy ON marketplace_purchases(strategy_id)",
        "CREATE INDEX IF NOT EXISTS idx_creator_earnings_creator ON creator_earnings(creator_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_strategy_verification_key ON strategy_verification(author_id, config_hash)",
    ] {
        let _ = sqlx::query(stmt).execute(pool).await;
    }

    Ok(())
}
