use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::shared::postgres;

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
    pub monthly_return_pct: Option<f64>,
    pub max_drawdown_pct: Option<f64>,
    pub win_rate_pct: Option<f64>,
    pub total_trades: Option<i64>,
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
    pub is_active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StrategyRating {
    pub id: Uuid,
    pub strategy_id: Uuid,
    pub user_id: Uuid,
    pub rating: i32,
    pub review: Option<String>,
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
    pub monthly_return_pct: Option<f64>,
    pub max_drawdown_pct: Option<f64>,
    pub win_rate_pct: Option<f64>,
    pub total_trades: Option<i64>,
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
    pub monthly_return_pct: Option<f64>,
    pub max_drawdown_pct: Option<f64>,
    pub win_rate_pct: Option<f64>,
    pub total_trades: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RateStrategyRequest {
    pub rating: i32,
    pub review: Option<String>,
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

#[derive(Clone)]
pub struct MarketplaceService {
    pool: PgPool,
}

impl MarketplaceService {
    pub async fn new_from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();
        let database_url = std::env::var("POSTGRES_DATABASE_URL")
            .or_else(|_| std::env::var("DATABASE_URL"))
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
        let price_cents = req.price_cents.unwrap_or(0);

        sqlx::query(
            r#"
            INSERT INTO marketplace_strategies
                (id, author_id, author_username, title, description, pair, exchange,
                 timeframe, strategy_type, risk_level, config_json, tags, is_public,
                 price_cents, currency, monthly_return_pct, max_drawdown_pct,
                 win_rate_pct, total_trades, created_at, updated_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,'USD',$15,$16,$17,$18,$19,$19)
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
        .bind(req.monthly_return_pct)
        .bind(req.max_drawdown_pct)
        .bind(req.win_rate_pct)
        .bind(req.total_trades)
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
            monthly_return_pct: req.monthly_return_pct,
            max_drawdown_pct: req.max_drawdown_pct,
            win_rate_pct: req.win_rate_pct,
            total_trades: req.total_trades,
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
        let price_cents = req.price_cents.unwrap_or(existing.price_cents);
        let monthly_return_pct = req.monthly_return_pct.or(existing.monthly_return_pct);
        let max_drawdown_pct = req.max_drawdown_pct.or(existing.max_drawdown_pct);
        let win_rate_pct = req.win_rate_pct.or(existing.win_rate_pct);
        let total_trades = req.total_trades.or(existing.total_trades);
        let now = Utc::now();

        sqlx::query(
            r#"
            UPDATE marketplace_strategies SET
                title=$1, description=$2, pair=$3, exchange=$4, timeframe=$5,
                strategy_type=$6, risk_level=$7, config_json=$8, tags=$9,
                is_public=$10, price_cents=$11, monthly_return_pct=$12,
                max_drawdown_pct=$13, win_rate_pct=$14, total_trades=$15, updated_at=$16
            WHERE id=$17 AND author_id=$18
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
        .bind(monthly_return_pct)
        .bind(max_drawdown_pct)
        .bind(win_rate_pct)
        .bind(total_trades)
        .bind(now)
        .bind(strategy_id)
        .bind(author_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update strategy: {e}"))?;

        self.get_strategy(strategy_id).await
    }

    pub async fn delete_strategy(
        &self,
        strategy_id: Uuid,
        author_id: Uuid,
    ) -> Result<(), String> {
        let result = sqlx::query(
            "DELETE FROM marketplace_strategies WHERE id=$1 AND author_id=$2",
        )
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

    pub async fn get_strategy(&self, id: Uuid) -> Result<Strategy, String> {
        let row = sqlx::query(
            "SELECT * FROM marketplace_strategies WHERE id=$1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| format!("Failed to get strategy: {e}"))?
        .ok_or_else(|| "Strategy not found".to_string())?;

        Ok(row_to_strategy(&row))
    }

    pub async fn list_strategies(
        &self,
        query: ListStrategiesQuery,
        current_user_id: Option<Uuid>,
    ) -> Result<StrategyListResponse, String> {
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

        let count_sql = format!("SELECT COUNT(*) as cnt FROM marketplace_strategies {where_clause}");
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

        let strategies = rows.iter().map(row_to_strategy).collect();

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

        let existing = sqlx::query(
            "SELECT id FROM marketplace_copies WHERE strategy_id=$1 AND user_id=$2",
        )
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
            INSERT INTO marketplace_copies (id, strategy_id, user_id, copied_at, config_snapshot, is_active)
            VALUES ($1, $2, $3, $4, $5, true)
            "#,
        )
        .bind(id)
        .bind(strategy_id)
        .bind(user_id)
        .bind(now)
        .bind(&strategy.config_json)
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

        let now = Utc::now();
        let existing = sqlx::query(
            "SELECT id FROM marketplace_ratings WHERE strategy_id=$1 AND user_id=$2",
        )
        .bind(strategy_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| format!("Failed to check existing rating: {e}"))?;

        let rating_id = if let Some(row) = existing {
            let rid: Uuid = row.get("id");
            sqlx::query(
                "UPDATE marketplace_ratings SET rating=$1, review=$2, updated_at=$3 WHERE id=$4",
            )
            .bind(req.rating)
            .bind(&req.review)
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
                INSERT INTO marketplace_ratings (id, strategy_id, user_id, rating, review, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, $6, $6)
                "#,
            )
            .bind(rid)
            .bind(strategy_id)
            .bind(user_id)
            .bind(req.rating)
            .bind(&req.review)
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
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect())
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
        monthly_return_pct: row.get("monthly_return_pct"),
        max_drawdown_pct: row.get("max_drawdown_pct"),
        win_rate_pct: row.get("win_rate_pct"),
        total_trades: row.get("total_trades"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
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
            monthly_return_pct DOUBLE PRECISION,
            max_drawdown_pct DOUBLE PRECISION,
            win_rate_pct DOUBLE PRECISION,
            total_trades BIGINT,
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
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            UNIQUE(strategy_id, user_id)
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketplace_ratings: {e}"))?;

    for stmt in [
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_author ON marketplace_strategies(author_id)",
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_public ON marketplace_strategies(is_public, total_copies DESC)",
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_exchange ON marketplace_strategies(exchange)",
        "CREATE INDEX IF NOT EXISTS idx_mp_strategies_pair ON marketplace_strategies(pair)",
        "CREATE INDEX IF NOT EXISTS idx_mp_copies_user ON marketplace_copies(user_id)",
        "CREATE INDEX IF NOT EXISTS idx_mp_copies_strategy ON marketplace_copies(strategy_id)",
        "CREATE INDEX IF NOT EXISTS idx_mp_ratings_strategy ON marketplace_ratings(strategy_id)",
    ] {
        let _ = sqlx::query(stmt).execute(pool).await;
    }

    Ok(())
}
