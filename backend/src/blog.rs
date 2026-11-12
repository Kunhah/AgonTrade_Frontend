use std::sync::Arc;

use ammonia::Builder;
use axum::{
    extract::{Json, Path},
    http::StatusCode,
    Extension,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use thiserror::Error;
use url::Url;

use crate::shared::postgres;

#[derive(Debug, Error)]
pub enum BlogError {
    #[error("database error: {0}")]
    Database(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found")]
    NotFound,
}

#[derive(Clone)]
pub struct BlogService {
    pool: PgPool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlogPost {
    pub slug: String,
    pub title: String,
    pub excerpt: String,
    pub content: String,
    pub image_url: Option<String>,
    pub tags: Vec<String>,
    pub published: bool,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BlogPostCreateRequest {
    pub slug: String,
    pub title: String,
    pub excerpt: String,
    pub content: String,
    pub image_url: Option<String>,
    pub tags: Vec<String>,
    pub published: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BlogPostUpdateRequest {
    pub title: Option<String>,
    pub excerpt: Option<String>,
    pub content: Option<String>,
    pub image_url: Option<String>,
    pub tags: Option<Vec<String>>,
    pub published: Option<bool>,
}

pub async fn list_public_posts(
    Extension(blog_service): Extension<Arc<BlogService>>,
) -> Result<Json<Vec<BlogPost>>, StatusCode> {
    let posts = blog_service
        .list_published()
        .await
        .map_err(map_blog_error)?;
    Ok(Json(posts))
}

pub async fn list_admin_posts(
    Extension(blog_service): Extension<Arc<BlogService>>,
) -> Result<Json<Vec<BlogPost>>, StatusCode> {
    let posts = blog_service.list_all().await.map_err(map_blog_error)?;
    Ok(Json(posts))
}

pub async fn create_admin_post(
    Extension(blog_service): Extension<Arc<BlogService>>,
    Json(payload): Json<BlogPostCreateRequest>,
) -> Result<Json<BlogPost>, StatusCode> {
    let post = blog_service
        .create_post(payload)
        .await
        .map_err(map_blog_error)?;
    Ok(Json(post))
}

pub async fn update_admin_post(
    Extension(blog_service): Extension<Arc<BlogService>>,
    Path(slug): Path<String>,
    Json(payload): Json<BlogPostUpdateRequest>,
) -> Result<Json<BlogPost>, StatusCode> {
    let post = blog_service
        .update_post(&slug, payload)
        .await
        .map_err(map_blog_error)?;
    Ok(Json(post))
}

pub async fn delete_admin_post(
    Extension(blog_service): Extension<Arc<BlogService>>,
    Path(slug): Path<String>,
) -> Result<StatusCode, StatusCode> {
    blog_service
        .delete_post(&slug)
        .await
        .map_err(map_blog_error)?;
    Ok(StatusCode::NO_CONTENT)
}

fn map_blog_error(err: BlogError) -> StatusCode {
    match err {
        BlogError::Validation(_) => StatusCode::BAD_REQUEST,
        BlogError::NotFound => StatusCode::NOT_FOUND,
        BlogError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

impl BlogService {
    pub async fn new_from_env() -> Result<Self, BlogError> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env()
            .map_err(|_| BlogError::Database("POSTGRES_DATABASE_URL is required".into()))?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;
        initialize_schema(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn list_published(&self) -> Result<Vec<BlogPost>, BlogError> {
        let rows = sqlx::query(
            r#"
            SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at
            FROM blog_posts
            WHERE published = TRUE
            ORDER BY created_at DESC, slug ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(blog_post_from_row).collect())
    }

    pub async fn list_all(&self) -> Result<Vec<BlogPost>, BlogError> {
        let rows = sqlx::query(
            r#"
            SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at
            FROM blog_posts
            ORDER BY created_at DESC, slug ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(blog_post_from_row).collect())
    }

    pub async fn create_post(&self, payload: BlogPostCreateRequest) -> Result<BlogPost, BlogError> {
        validate_post_fields(&payload.slug, &payload.title, &payload.excerpt)?;
        let slug = payload.slug.trim().to_string();
        let title = payload.title.trim().to_string();
        let excerpt = payload.excerpt.trim().to_string();
        let content = sanitize_html(&payload.content);
        let image_url = sanitize_image_url(payload.image_url)?;
        let tags = payload
            .tags
            .into_iter()
            .map(|tag| tag.trim().to_string())
            .filter(|tag| !tag.is_empty())
            .collect::<Vec<_>>();

        sqlx::query(
            r#"
            INSERT INTO blog_posts (slug, title, excerpt, content, image_url, tags, published, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, NOW(), NOW())
            ON CONFLICT (slug)
            DO UPDATE SET
                title = EXCLUDED.title,
                excerpt = EXCLUDED.excerpt,
                content = EXCLUDED.content,
                image_url = EXCLUDED.image_url,
                tags = EXCLUDED.tags,
                published = EXCLUDED.published,
                updated_at = NOW()
            "#,
        )
        .bind(&slug)
        .bind(title)
        .bind(excerpt)
        .bind(content)
        .bind(image_url)
        .bind(tags)
        .bind(payload.published)
        .execute(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

        self.get_post(&slug)
            .await?
            .ok_or_else(|| BlogError::Database("blog post write failed".into()))
    }

    pub async fn update_post(
        &self,
        slug: &str,
        payload: BlogPostUpdateRequest,
    ) -> Result<BlogPost, BlogError> {
        let current = self.get_post(slug).await?.ok_or(BlogError::NotFound)?;
        let title = payload.title.unwrap_or(current.title);
        let excerpt = payload.excerpt.unwrap_or(current.excerpt);
        let content = sanitize_html(&payload.content.unwrap_or(current.content));
        let image_url = if payload.image_url.is_some() {
            sanitize_image_url(payload.image_url)?
        } else {
            current.image_url
        };
        let tags = payload.tags.unwrap_or(current.tags);
        let published = payload.published.unwrap_or(current.published);

        validate_post_fields(slug, &title, &excerpt)?;

        let updated = sqlx::query(
            r#"
            UPDATE blog_posts
            SET title = $1,
                excerpt = $2,
                content = $3,
                image_url = $4,
                tags = $5,
                published = $6,
                updated_at = NOW()
            WHERE slug = $7
            "#,
        )
        .bind(title.trim())
        .bind(excerpt.trim())
        .bind(content)
        .bind(image_url)
        .bind(tags)
        .bind(published)
        .bind(slug)
        .execute(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

        if updated.rows_affected() == 0 {
            return Err(BlogError::NotFound);
        }

        self.get_post(slug)
            .await?
            .ok_or_else(|| BlogError::Database("blog post update failed".into()))
    }

    pub async fn delete_post(&self, slug: &str) -> Result<(), BlogError> {
        let _deleted = sqlx::query("DELETE FROM blog_posts WHERE slug = $1")
            .bind(slug)
            .execute(&self.pool)
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn get_post(&self, slug: &str) -> Result<Option<BlogPost>, BlogError> {
        let row = sqlx::query(
            r#"
            SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at
            FROM blog_posts
            WHERE slug = $1
            "#,
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;
        Ok(row.map(|row| blog_post_from_row(row)))
    }
}

fn blog_post_from_row(row: sqlx::postgres::PgRow) -> BlogPost {
    BlogPost {
        slug: row.try_get("slug").unwrap_or_default(),
        title: row.try_get("title").unwrap_or_default(),
        excerpt: row.try_get("excerpt").unwrap_or_default(),
        content: row.try_get("content").unwrap_or_default(),
        image_url: row.try_get("image_url").unwrap_or(None),
        tags: row.try_get("tags").unwrap_or_default(),
        published: row.try_get("published").unwrap_or(false),
        created_at: row.try_get("created_at").unwrap_or(None),
        updated_at: row.try_get("updated_at").unwrap_or(None),
    }
}

fn validate_post_fields(slug: &str, title: &str, excerpt: &str) -> Result<(), BlogError> {
    if slug.trim().is_empty() || title.trim().is_empty() || excerpt.trim().is_empty() {
        return Err(BlogError::Validation(
            "slug, title, and excerpt are required".into(),
        ));
    }
    Ok(())
}

fn normalize_optional(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

fn sanitize_html(value: &str) -> String {
    Builder::default().clean(value).to_string()
}

fn sanitize_image_url(value: Option<String>) -> Result<Option<String>, BlogError> {
    let value = normalize_optional(value);
    if let Some(raw) = value {
        let parsed =
            Url::parse(&raw).map_err(|_| BlogError::Validation("Invalid image URL".into()))?;
        let scheme = parsed.scheme().to_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(BlogError::Validation("Invalid image URL scheme".into()));
        }
        return Ok(Some(parsed.to_string()));
    }
    Ok(None)
}

async fn initialize_schema(pool: &PgPool) -> Result<(), BlogError> {
    let _ = postgres::try_enable_pg_stat_statements(pool).await;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS blog_posts (
            slug TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            excerpt TEXT NOT NULL,
            content TEXT NOT NULL,
            image_url TEXT,
            tags TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
            published BOOLEAN NOT NULL DEFAULT FALSE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| BlogError::Database(e.to_string()))?;

    sqlx::query("CREATE INDEX IF NOT EXISTS blog_posts_published_created_idx ON blog_posts(published, created_at DESC)")
        .execute(pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

    seed_default_posts(pool).await?;
    Ok(())
}

#[derive(Clone, Copy)]
struct SeedBlogPost {
    slug: &'static str,
    title: &'static str,
    excerpt: &'static str,
    content: &'static str,
    tags: &'static [&'static str],
}

const DEFAULT_BLOG_POSTS: &[SeedBlogPost] = &[
    SeedBlogPost { slug: "3-5-million-crypto-backtests", title: "We Tested 3.5 Million Crypto Strategies. Here Is What Actually Survived", excerpt: "Our GPU search found impressive backtests—and a locked holdout showed why most of them were noise.", content: include_str!("../../../marketing/blog-posts/3-5-million-crypto-backtests.html"), tags: &["Quantitative Trading", "Backtesting"] },
    SeedBlogPost { slug: "locked-holdout-backtesting", title: "The Biggest Backtesting Mistake: Looking at Your Holdout Twice", excerpt: "Why a test period becomes unreliable the moment it influences strategy selection.", content: include_str!("../../../marketing/blog-posts/locked-holdout-backtesting.html"), tags: &["Backtesting", "Overfitting"] },
    SeedBlogPost { slug: "deflated-sharpe-ratio", title: "Deflated Sharpe Ratio: Why a Great Backtest Score Can Mean Nothing", excerpt: "A practical explanation of multiple testing and the statistic that discounts lucky winners.", content: include_str!("../../../marketing/blog-posts/deflated-sharpe-ratio.html"), tags: &["Quantitative Trading", "Statistics"] },
    SeedBlogPost { slug: "why-crypto-indicators-fail", title: "Why Most Crypto Trading Indicators Do Not Survive Honest Testing", excerpt: "What our locked-holdout research found about RSI, MACD, Bollinger Bands, and price-derived signals.", content: include_str!("../../../marketing/blog-posts/why-crypto-indicators-fail.html"), tags: &["Trading Strategies", "Research"] },
    SeedBlogPost { slug: "overfitting-algorithmic-trading", title: "7 Signs Your Trading Strategy Is Overfit (and How to Test for Each)", excerpt: "The seven warning signs that a backtest learned its sample instead of the market, and the test that exposes each one.", content: include_str!("../../../marketing/blog-posts/overfitting-algorithmic-trading.html"), tags: &["Algorithmic Trading", "Overfitting"] },
    SeedBlogPost { slug: "funding-rates-explained", title: "Crypto Funding Rates Explained: How They Work and How to Read Them", excerpt: "What funding rates are, how to normalise and compare them across exchanges, what extremes can tell you, and what funding arbitrage really costs.", content: include_str!("../../../marketing/blog-posts/funding-rates-explained.html"), tags: &["Perpetual Futures", "Market Structure"] },
    SeedBlogPost { slug: "order-flow-imbalance-explained", title: "Order Flow Imbalance Explained: Reading Aggressive Crypto Trading", excerpt: "What OFI measures, why it differs from a price indicator, and why a feature is not automatically a trade.", content: include_str!("../../../marketing/blog-posts/order-flow-imbalance-explained.html"), tags: &["Market Structure", "Order Flow"] },
    SeedBlogPost { slug: "risk-management-beats-prediction", title: "Why Risk Management Beats Prediction in Crypto Trading", excerpt: "Our strongest result was a defensive overlay that reduced drawdowns across an 18-coin study.", content: include_str!("../../../marketing/blog-posts/risk-management-beats-prediction.html"), tags: &["Risk Management", "Drawdown"] },
    SeedBlogPost { slug: "drawdown-more-important-than-win-rate", title: "Why Drawdown Matters More Than Win Rate", excerpt: "A strategy can win often and still be uninvestable. Here is what to measure instead.", content: include_str!("../../../marketing/blog-posts/drawdown-more-important-than-win-rate.html"), tags: &["Risk Management", "Trading Psychology"] },
    SeedBlogPost { slug: "crypto-market-regimes", title: "Why Crypto Market Regimes Matter More Than Entry Signals", excerpt: "Research across bull, bear, and range conditions shows where strategies are defensive—and where they fail.", content: include_str!("../../../marketing/blog-posts/crypto-market-regimes.html"), tags: &["Market Regimes", "Research"] },
    SeedBlogPost { slug: "grid-bots-bear-market-tool", title: "Grid Bots Are a Range and Bear-Market Tool, Not a Bull-Market Engine", excerpt: "What a cross-regime test says about grid trading’s upside trade-off and drawdown behavior.", content: include_str!("../../../marketing/blog-posts/grid-bots-bear-market-tool.html"), tags: &["Grid Trading", "Market Regimes"] },
    SeedBlogPost { slug: "trend-following-crash-insurance", title: "Trend Following Is Crash Insurance, Not a Free Source of Alpha", excerpt: "The real trade-off behind Donchian breakouts: smaller bear losses in exchange for bull lag and range whipsaws.", content: include_str!("../../../marketing/blog-posts/trend-following-crash-insurance.html"), tags: &["Trend Following", "Risk Management"] },
    SeedBlogPost { slug: "market-making-loses-before-fees", title: "Why Market Making Can Lose Before You Pay a Fee", excerpt: "Our bar-driven market-making research found adverse selection exceeded spread capture in every tested regime.", content: include_str!("../../../marketing/blog-posts/market-making-loses-before-fees.html"), tags: &["Market Making", "Market Structure"] },
    SeedBlogPost { slug: "crypto-options-volatility-risk-premium", title: "Crypto Volatility Risk Premium: Why Selling Options Is Not Free Income", excerpt: "What implied versus realized volatility can tell you—and the tail risk it cannot remove.", content: include_str!("../../../marketing/blog-posts/crypto-options-volatility-risk-premium.html"), tags: &["Options", "Risk Management"] },
    SeedBlogPost { slug: "iron-condors-crypto-tail-risk", title: "Iron Condors in Crypto: The Tail Risk Behind the Win Rate", excerpt: "Why a limited, calm-market options sample cannot validate a crash-sensitive strategy.", content: include_str!("../../../marketing/blog-posts/iron-condors-crypto-tail-risk.html"), tags: &["Options", "Risk Management"] },
    SeedBlogPost { slug: "long-straddle-crypto-research", title: "Long Straddles in Crypto: Why Buying Volatility Is Not Automatically Defensive", excerpt: "Our retest of a long-volatility idea and the questions an options backtest must answer.", content: include_str!("../../../marketing/blog-posts/long-straddle-crypto-research.html"), tags: &["Options", "Research"] },
    SeedBlogPost { slug: "why-buy-and-hold-is-hard-to-beat", title: "Why Buy and Hold Is So Hard to Beat in a Crypto Bull Market", excerpt: "A useful benchmark for judging active strategies after turnover, fees, and missed upside.", content: include_str!("../../../marketing/blog-posts/why-buy-and-hold-is-hard-to-beat.html"), tags: &["Investing", "Market Regimes"] },
    SeedBlogPost { slug: "walk-forward-optimization-explained", title: "How to Run a Walk-Forward Test on a Trading Strategy (Step by Step)", excerpt: "Seven steps to a walk-forward test that trains only on the past, reports every fold, and keeps a final holdout.", content: include_str!("../../../marketing/blog-posts/walk-forward-optimization-explained.html"), tags: &["Backtesting", "Quantitative Trading"] },
    SeedBlogPost { slug: "monte-carlo-backtesting", title: "Monte Carlo Backtesting: What It Can and Cannot Validate (Step by Step)", excerpt: "How to use trade reshuffling, bootstrap resampling and execution noise to size drawdown risk, and why none of them replaces unseen data.", content: include_str!("../../../marketing/blog-posts/monte-carlo-backtesting.html"), tags: &["Backtesting", "Statistics"] },
    SeedBlogPost { slug: "multiple-testing-trading-strategies", title: "Multiple Testing in Trading: Why More Backtests Can Mean Less Truth", excerpt: "How strategy searches create false discoveries and how to make the process more honest.", content: include_str!("../../../marketing/blog-posts/multiple-testing-trading-strategies.html"), tags: &["Backtesting", "Statistics"] },
    SeedBlogPost { slug: "trading-fees-slippage-backtests", title: "Fees and Slippage: The Costs That Break Crypto Backtests", excerpt: "Why a predictive signal must still clear execution costs before it becomes tradeable.", content: include_str!("../../../marketing/blog-posts/trading-fees-slippage-backtests.html"), tags: &["Backtesting", "Trading Costs"] },
    SeedBlogPost { slug: "why-publish-negative-results", title: "Why We Publish Negative Trading Research Results", excerpt: "The case for documenting failed hypotheses and making a clear no part of the product.", content: include_str!("../../../marketing/blog-posts/why-publish-negative-results.html"), tags: &["Research", "Transparency"] },
    SeedBlogPost { slug: "why-ai-trading-bots-fail", title: "Why Most AI Trading Bots Fail the Same Test", excerpt: "AI can improve tooling, but it does not exempt a strategy from validation, costs, or overfitting.", content: include_str!("../../../marketing/blog-posts/why-ai-trading-bots-fail.html"), tags: &["AI Trading", "Research"] },
    SeedBlogPost { slug: "cross-sectional-momentum-crypto", title: "Cross-Sectional Momentum in Crypto: The Edge That Was Not", excerpt: "How a promising factor result disappeared after a more realistic implementation.", content: include_str!("../../../marketing/blog-posts/cross-sectional-momentum-crypto.html"), tags: &["Quantitative Trading", "Research"] },
    SeedBlogPost { slug: "volatility-targeting-explained", title: "Volatility Targeting Explained: A Tool for Sizing Risk", excerpt: "What volatility targeting does, what it cannot do, and why it belongs in risk infrastructure.", content: include_str!("../../../marketing/blog-posts/volatility-targeting-explained.html"), tags: &["Risk Management", "Volatility"] },
    SeedBlogPost { slug: "position-sizing-crypto-trading", title: "Position Sizing in Crypto Trading: The Risk Decision Behind Every Signal", excerpt: "Why exposure, caps, and loss tolerance can matter more than entry logic.", content: include_str!("../../../marketing/blog-posts/position-sizing-crypto-trading.html"), tags: &["Risk Management", "Position Sizing"] },
    SeedBlogPost { slug: "perpetual-futures-risk-guide", title: "Perpetual Futures Risk Guide: Funding, Leverage, and Liquidation", excerpt: "The mechanics a perpetual-futures strategy must model before its results are credible.", content: include_str!("../../../marketing/blog-posts/perpetual-futures-risk-guide.html"), tags: &["Perpetual Futures", "Risk Management"] },
    SeedBlogPost { slug: "equal-weight-strategy-portfolio", title: "Why Equal Weight Is a Hard Benchmark for Strategy Portfolios", excerpt: "What our adaptive-allocation research found about complexity versus a simple static mix.", content: include_str!("../../../marketing/blog-posts/equal-weight-strategy-portfolio.html"), tags: &["Portfolio Management", "Research"] },
    SeedBlogPost { slug: "retuning-trading-bots", title: "Should You Constantly Retune a Trading Bot?", excerpt: "Our walk-forward test found adaptation behaved more like crash avoidance than free alpha.", content: include_str!("../../../marketing/blog-posts/retuning-trading-bots.html"), tags: &["Algorithmic Trading", "Risk Management"] },
    SeedBlogPost { slug: "backtest-checklist", title: "A Practical Crypto Trading Backtest Checklist", excerpt: "The methodology checks that make it harder to mistake historical noise for a strategy.", content: include_str!("../../../marketing/blog-posts/backtest-checklist.html"), tags: &["Backtesting", "Education"] },
    SeedBlogPost { slug: "moving-average-risk-overlay", title: "Moving Averages as a Crypto Risk Overlay, Not a Prediction Machine", excerpt: "The honest risk trade-off behind a slow-trend and volatility-targeting overlay.", content: include_str!("../../../marketing/blog-posts/moving-average-risk-overlay.html"), tags: &["Risk Management", "Trend Following"] },
    SeedBlogPost { slug: "bear-market-crypto-risk-management", title: "Crypto Bear-Market Risk Management: Less Bad Is Still Valuable", excerpt: "How to interpret defensive research without confusing relative outperformance with profit.", content: include_str!("../../../marketing/blog-posts/bear-market-crypto-risk-management.html"), tags: &["Risk Management", "Market Regimes"] },
    SeedBlogPost { slug: "what-is-quantitative-crypto-trading", title: "What Is Quantitative Crypto Trading?", excerpt: "A plain-language guide to rules, data, validation, and what makes a trading process testable.", content: include_str!("../../../marketing/blog-posts/what-is-quantitative-crypto-trading.html"), tags: &["Quantitative Trading", "Education"] },
    SeedBlogPost { slug: "crypto-market-microstructure", title: "Crypto Market Microstructure Explained", excerpt: "Why order flow, spreads, liquidity, and adverse selection matter more than a candle chart suggests.", content: include_str!("../../../marketing/blog-posts/crypto-market-microstructure.html"), tags: &["Market Structure", "Education"] },
    SeedBlogPost { slug: "crypto-liquidation-cascades", title: "Crypto Liquidation Cascades: Why Leverage Changes Market Risk", excerpt: "How forced closures can accelerate a move and what a robust strategy should assume.", content: include_str!("../../../marketing/blog-posts/crypto-liquidation-cascades.html"), tags: &["Risk Management", "Perpetual Futures"] },
    SeedBlogPost { slug: "crypto-futures-basis-explained", title: "Crypto Futures Basis Explained", excerpt: "What the gap between futures and spot can mean—and why it is not automatically free yield.", content: include_str!("../../../marketing/blog-posts/crypto-futures-basis-explained.html"), tags: &["Perpetual Futures", "Market Structure"] },
    SeedBlogPost { slug: "open-interest-crypto-explained", title: "Open Interest in Crypto Explained", excerpt: "How to use outstanding derivatives exposure as context without mistaking it for a prediction.", content: include_str!("../../../marketing/blog-posts/open-interest-crypto-explained.html"), tags: &["Market Structure", "Education"] },
    SeedBlogPost { slug: "mean-reversion-crypto", title: "Mean Reversion in Crypto Trading: Pattern or Tradeable Edge?", excerpt: "Why an intuitive reversal pattern still needs a mechanism, cost model, and unseen-data test.", content: include_str!("../../../marketing/blog-posts/mean-reversion-crypto.html"), tags: &["Trading Strategies", "Research"] },
    SeedBlogPost { slug: "trend-following-vs-mean-reversion", title: "Trend Following vs Mean Reversion in Crypto", excerpt: "How two opposing trading styles behave in different market conditions and fail in different ways.", content: include_str!("../../../marketing/blog-posts/trend-following-vs-mean-reversion.html"), tags: &["Trading Strategies", "Market Regimes"] },
    SeedBlogPost { slug: "intraday-vs-daily-backtests", title: "Intraday vs Daily Backtests: Why Timeframe Changes the Result", excerpt: "More bars can mean more noise, turnover, and opportunities to overfit—not more evidence.", content: include_str!("../../../marketing/blog-posts/intraday-vs-daily-backtests.html"), tags: &["Backtesting", "Quantitative Trading"] },
    SeedBlogPost { slug: "trading-data-quality", title: "Trading Data Quality: The Hidden Risk in Every Backtest", excerpt: "How timestamp errors, missing stress periods, and inconsistent fields can reverse a research conclusion.", content: include_str!("../../../marketing/blog-posts/trading-data-quality.html"), tags: &["Backtesting", "Data Science"] },
    SeedBlogPost { slug: "survivorship-bias-crypto", title: "Survivorship Bias in Crypto Trading Research", excerpt: "Why missing assets and missing stress events can make a historical strategy look safer than it was.", content: include_str!("../../../marketing/blog-posts/survivorship-bias-crypto.html"), tags: &["Backtesting", "Research"] },
    SeedBlogPost { slug: "choosing-a-trading-benchmark", title: "How to Choose the Right Benchmark for a Trading Strategy", excerpt: "A positive return is not enough: learn how to compare strategy, risk, and opportunity cost honestly.", content: include_str!("../../../marketing/blog-posts/choosing-a-trading-benchmark.html"), tags: &["Portfolio Management", "Education"] },
    SeedBlogPost { slug: "t-statistic-trading-research", title: "T-Statistics in Trading Research: What They Mean and What They Miss", excerpt: "How to interpret a t-statistic without mistaking it for a promise of future profit.", content: include_str!("../../../marketing/blog-posts/t-statistic-trading-research.html"), tags: &["Statistics", "Research"] },
    SeedBlogPost { slug: "information-coefficient-explained", title: "Information Coefficient Explained for Trading Signals", excerpt: "Why a predictive feature can still fail as a standalone trade after real-world costs.", content: include_str!("../../../marketing/blog-posts/information-coefficient-explained.html"), tags: &["Quantitative Trading", "Statistics"] },
    SeedBlogPost { slug: "bootstrap-testing-trading", title: "Bootstrap Testing for Trading Strategies", excerpt: "How resampling reveals dependence on lucky trades—and where it cannot replace a holdout.", content: include_str!("../../../marketing/blog-posts/bootstrap-testing-trading.html"), tags: &["Backtesting", "Statistics"] },
    SeedBlogPost { slug: "portfolio-correlation-crypto", title: "Portfolio Correlation in Crypto: What Diversification Really Means", excerpt: "Why strategies that look different can still lose together when market stress arrives.", content: include_str!("../../../marketing/blog-posts/portfolio-correlation-crypto.html"), tags: &["Portfolio Management", "Risk Management"] },
    SeedBlogPost { slug: "convexity-crypto-options", title: "Options Convexity in Crypto: Understanding Nonlinear Risk", excerpt: "A practical guide to the tail-risk trade-off between long and short option exposure.", content: include_str!("../../../marketing/blog-posts/convexity-crypto-options.html"), tags: &["Options", "Risk Management"] },
    SeedBlogPost { slug: "stop-losses-crypto-trading", title: "Stop-Losses in Crypto Trading: What They Can and Cannot Do", excerpt: "Why a backtest stop price is not a guaranteed exit and how to evaluate protection honestly.", content: include_str!("../../../marketing/blog-posts/stop-losses-crypto-trading.html"), tags: &["Risk Management", "Education"] },
    SeedBlogPost { slug: "trading-bot-kill-switch", title: "Why Every Trading Bot Needs a Kill Switch", excerpt: "The operational safeguards that pause automation when its assumptions are no longer safe.", content: include_str!("../../../marketing/blog-posts/trading-bot-kill-switch.html"), tags: &["Automation", "Risk Management"] },
    SeedBlogPost { slug: "paper-trading-algorithmic-strategies", title: "Paper Trading Algorithmic Strategies: What It Actually Validates", excerpt: "How a live-data rehearsal exposes the implementation gap before capital is at risk.", content: include_str!("../../../marketing/blog-posts/paper-trading-algorithmic-strategies.html"), tags: &["Algorithmic Trading", "Risk Management"] },
    SeedBlogPost { slug: "reproducible-trading-research", title: "Why Reproducible Trading Research Matters", excerpt: "The data, assumptions, and outputs a credible strategy report should preserve.", content: include_str!("../../../marketing/blog-posts/reproducible-trading-research.html"), tags: &["Research", "Transparency"] },
    SeedBlogPost { slug: "perpetual-futures-mechanics", title: "Perpetual Futures Mechanics: What Every Crypto Trader Should Know", excerpt: "A plain-language guide to funding, margin, leverage, and why contract mechanics belong in a backtest.", content: include_str!("../../../marketing/blog-posts/perpetual-futures-mechanics.html"), tags: &["Perpetual Futures", "Education"] },
    SeedBlogPost { slug: "funding-rate-vs-basis", title: "Funding Rate vs Basis: What Is the Difference?", excerpt: "Two related derivatives concepts, two different mechanisms, and why the distinction matters.", content: include_str!("../../../marketing/blog-posts/funding-rate-vs-basis.html"), tags: &["Perpetual Futures", "Market Structure"] },
    SeedBlogPost { slug: "limit-orders-vs-market-orders", title: "Limit Orders vs Market Orders in Crypto Trading", excerpt: "The execution trade-off between certainty, price, fills, and adverse selection.", content: include_str!("../../../marketing/blog-posts/limit-orders-vs-market-orders.html"), tags: &["Execution", "Education"] },
    SeedBlogPost { slug: "maker-taker-fees-crypto", title: "Maker-Taker Fees in Crypto: Why Lower Fees Are Not an Edge", excerpt: "How passive execution, fill risk, and adverse selection change the real economics.", content: include_str!("../../../marketing/blog-posts/maker-taker-fees-crypto.html"), tags: &["Execution", "Trading Costs"] },
    SeedBlogPost { slug: "order-book-liquidity", title: "Order Book Liquidity: The Capacity Constraint Behind a Trading Strategy", excerpt: "Why displayed depth, spread, and market stress determine whether a signal can scale.", content: include_str!("../../../marketing/blog-posts/order-book-liquidity.html"), tags: &["Market Structure", "Execution"] },
    SeedBlogPost { slug: "volatility-clustering-crypto", title: "Volatility Clustering in Crypto: Why Risk Changes Faster Than Position Size", excerpt: "How persistent volatility changes support sizing discipline without predicting direction.", content: include_str!("../../../marketing/blog-posts/volatility-clustering-crypto.html"), tags: &["Volatility", "Risk Management"] },
    SeedBlogPost { slug: "maximum-drawdown-explained", title: "Maximum Drawdown Explained for Crypto Investors", excerpt: "How to interpret peak-to-trough loss, recovery pressure, and a strategy’s real pain profile.", content: include_str!("../../../marketing/blog-posts/maximum-drawdown-explained.html"), tags: &["Risk Management", "Education"] },
    SeedBlogPost { slug: "cagr-vs-sharpe-ratio", title: "CAGR vs Sharpe Ratio: Which Trading Metric Matters?", excerpt: "Why return and risk-adjusted return answer different questions and need a complete scorecard.", content: include_str!("../../../marketing/blog-posts/cagr-vs-sharpe-ratio.html"), tags: &["Statistics", "Portfolio Management"] },
    SeedBlogPost { slug: "drawdown-recovery-math", title: "Drawdown Recovery Math: Why Large Crypto Losses Are So Hard to Recover", excerpt: "The asymmetry of losses and why limiting the left tail can matter more than win rate.", content: include_str!("../../../marketing/blog-posts/drawdown-recovery-math.html"), tags: &["Risk Management", "Education"] },
    SeedBlogPost { slug: "risk-parity-crypto-portfolios", title: "Risk Parity for Crypto Portfolios", excerpt: "What risk-based weighting does, what it assumes, and how to compare it with equal weight.", content: include_str!("../../../marketing/blog-posts/risk-parity-crypto-portfolios.html"), tags: &["Portfolio Management", "Risk Management"] },
    SeedBlogPost { slug: "kelly-criterion-crypto", title: "Kelly Criterion in Crypto Trading: Why Sizing Formulas Need Humility", excerpt: "The theory behind growth-optimal sizing and the uncertainty that limits its live use.", content: include_str!("../../../marketing/blog-posts/kelly-criterion-crypto.html"), tags: &["Position Sizing", "Risk Management"] },
    SeedBlogPost { slug: "portfolio-rebalancing-crypto", title: "Portfolio Rebalancing in Crypto: A Risk Policy, Not a Free Return", excerpt: "How target weights, turnover, and concentration risk shape a rebalancing strategy.", content: include_str!("../../../marketing/blog-posts/portfolio-rebalancing-crypto.html"), tags: &["Portfolio Management", "Education"] },
    SeedBlogPost { slug: "trading-research-journal", title: "Why Quant Traders Need a Research Journal", excerpt: "A simple process for preserving hypotheses, failed tests, decisions, and reproducible evidence.", content: include_str!("../../../marketing/blog-posts/trading-research-journal.html"), tags: &["Research", "Education"] },
    SeedBlogPost { slug: "parameter-sensitivity-analysis", title: "Parameter Sensitivity Analysis: How to Spot a Fragile Backtest", excerpt: "Why a strategy that only works at one magical setting is often fitting historical noise.", content: include_str!("../../../marketing/blog-posts/parameter-sensitivity-analysis.html"), tags: &["Backtesting", "Research"] },
    SeedBlogPost { slug: "outliers-trading-strategy-returns", title: "Outliers in Trading Strategy Returns: The Trades That Drive the Backtest", excerpt: "How to inspect exceptional wins and losses without hiding the distribution that matters.", content: include_str!("../../../marketing/blog-posts/outliers-trading-strategy-returns.html"), tags: &["Backtesting", "Risk Management"] },
    SeedBlogPost { slug: "lookahead-bias-backtesting", title: "Look-Ahead Bias in Backtesting: How Future Data Sneaks In", excerpt: "The subtle timing errors that can manufacture a strategy edge from information unavailable live.", content: include_str!("../../../marketing/blog-posts/lookahead-bias-backtesting.html"), tags: &["Backtesting", "Data Science"] },
    SeedBlogPost { slug: "data-leakage-machine-learning-trading", title: "Data Leakage in Machine-Learning Trading Models", excerpt: "Why model evaluation boundaries matter more than model complexity.", content: include_str!("../../../marketing/blog-posts/data-leakage-machine-learning-trading.html"), tags: &["AI Trading", "Backtesting"] },
    SeedBlogPost { slug: "correlation-causation-trading-signals", title: "Correlation vs Causation in Trading Signals", excerpt: "How to turn an interesting relationship into an honest test rather than a compelling story.", content: include_str!("../../../marketing/blog-posts/correlation-causation-trading-signals.html"), tags: &["Quantitative Trading", "Research"] },
    SeedBlogPost { slug: "signal-decay-trading", title: "Signal Decay in Trading: Why a Predictive Feature Can Still Lose Money", excerpt: "The gap between observing information and converting it into executable P&amp;L.", content: include_str!("../../../marketing/blog-posts/signal-decay-trading.html"), tags: &["Execution", "Quantitative Trading"] },
    SeedBlogPost { slug: "regime-detection-trading", title: "Regime Detection in Trading: Why the Switch Needs Its Own Backtest", excerpt: "Conditional strategy behavior is real; reliably identifying the condition is the harder hypothesis.", content: include_str!("../../../marketing/blog-posts/regime-detection-trading.html"), tags: &["Market Regimes", "Research"] },
    SeedBlogPost { slug: "execution-risk-algorithmic-trading", title: "Execution Risk in Algorithmic Trading", excerpt: "How delays, partial fills, stale data, and venue failures can erase a modeled edge.", content: include_str!("../../../marketing/blog-posts/execution-risk-algorithmic-trading.html"), tags: &["Execution", "Automation"] },
    SeedBlogPost { slug: "api-key-security-trading-bots", title: "API Key Security for Trading Bots", excerpt: "How least privilege, IP restrictions, rotation, and safe failure protect automated trading access.", content: include_str!("../../../marketing/blog-posts/api-key-security-trading-bots.html"), tags: &["Security", "Automation"] },
    SeedBlogPost { slug: "centralized-exchange-risk", title: "Centralized Exchange Risk for Crypto Traders", excerpt: "Why custody, outages, rules, and venue concentration belong in every trading plan.", content: include_str!("../../../marketing/blog-posts/centralized-exchange-risk.html"), tags: &["Risk Management", "Exchanges"] },
    SeedBlogPost { slug: "custody-risk-crypto-trading", title: "Custody Risk in Crypto Trading", excerpt: "How key management, access, and venue exposure determine the conditions under which a strategy can operate.", content: include_str!("../../../marketing/blog-posts/custody-risk-crypto-trading.html"), tags: &["Security", "Risk Management"] },
    SeedBlogPost { slug: "dex-vs-cex-trading", title: "DEX vs CEX Trading: Execution and Risk Differences", excerpt: "A practical comparison of order books, AMMs, custody, gas, MEV, and settlement.", content: include_str!("../../../marketing/blog-posts/dex-vs-cex-trading.html"), tags: &["Exchanges", "Execution"] },
    SeedBlogPost { slug: "crypto-arbitrage-reality", title: "Crypto Arbitrage: Why the Spread Is Not the Profit", excerpt: "The fees, inventory, latency, settlement, and execution risks behind an apparent opportunity.", content: include_str!("../../../marketing/blog-posts/crypto-arbitrage-reality.html"), tags: &["Arbitrage", "Market Structure"] },
    SeedBlogPost { slug: "triangular-arbitrage-crypto", title: "Triangular Arbitrage in Crypto: A Realistic Guide", excerpt: "Why three-pair price math must include executable quotes, fees, fills, and latency.", content: include_str!("../../../marketing/blog-posts/triangular-arbitrage-crypto.html"), tags: &["Arbitrage", "Execution"] },
    SeedBlogPost { slug: "cross-exchange-arbitrage-risk", title: "Cross-Exchange Arbitrage Risk", excerpt: "How inventory, one-leg fills, rebalancing, and venue risk shape cross-market execution.", content: include_str!("../../../marketing/blog-posts/cross-exchange-arbitrage-risk.html"), tags: &["Arbitrage", "Risk Management"] },
    SeedBlogPost { slug: "trading-bot-access-controls", title: "Trading Bot Access Controls: Why Least Privilege Matters", excerpt: "How approvals, roles, and audit logs prevent experimental changes from becoming live exposure.", content: include_str!("../../../marketing/blog-posts/trading-bot-access-controls.html"), tags: &["Security", "Automation"] },
    SeedBlogPost { slug: "trading-bot-incident-response", title: "Trading Bot Incident Response: What to Do When Automation Misbehaves", excerpt: "A practical framework for containing, reconciling, reviewing, and safely resuming a system.", content: include_str!("../../../marketing/blog-posts/trading-bot-incident-response.html"), tags: &["Automation", "Risk Management"] },
    SeedBlogPost { slug: "risk-budget-trading", title: "Risk Budgets in Trading: Setting Limits Before the Trade", excerpt: "How explicit exposure and loss limits turn risk tolerance into an operational policy.", content: include_str!("../../../marketing/blog-posts/risk-budget-trading.html"), tags: &["Risk Management", "Portfolio Management"] },
    SeedBlogPost { slug: "crypto-leverage-risk", title: "Crypto Leverage Risk: Why More Exposure Is Not More Edge", excerpt: "How leverage magnifies model error, funding, liquidation risk, and drawdown.", content: include_str!("../../../marketing/blog-posts/crypto-leverage-risk.html"), tags: &["Risk Management", "Perpetual Futures"] },
    SeedBlogPost { slug: "concentration-risk-crypto", title: "Concentration Risk in Crypto Portfolios", excerpt: "Why multi-coin and multi-strategy labels can hide a single shared source of risk.", content: include_str!("../../../marketing/blog-posts/concentration-risk-crypto.html"), tags: &["Portfolio Management", "Risk Management"] },
    SeedBlogPost { slug: "daily-loss-limit-trading", title: "Daily Loss Limits in Trading: A Guardrail, Not a Forecast", excerpt: "How to design a pause rule that controls an uncontrolled session without promising to avoid losses.", content: include_str!("../../../marketing/blog-posts/daily-loss-limit-trading.html"), tags: &["Risk Management", "Automation"] },
    SeedBlogPost { slug: "circuit-breakers-trading-bots", title: "Circuit Breakers for Trading Bots", excerpt: "Why automated systems should pause when market or system assumptions become uncertain.", content: include_str!("../../../marketing/blog-posts/circuit-breakers-trading-bots.html"), tags: &["Automation", "Risk Management"] },
    SeedBlogPost { slug: "trading-bot-monitoring", title: "Trading Bot Monitoring: What a Safe System Watches", excerpt: "The data, order, position, and risk signals that make automation observable.", content: include_str!("../../../marketing/blog-posts/trading-bot-monitoring.html"), tags: &["Automation", "Operations"] },
    SeedBlogPost { slug: "strategy-version-control", title: "Strategy Version Control: Preventing Silent Trading Drift", excerpt: "How to track code, configuration, data assumptions, and deployment state as one strategy specification.", content: include_str!("../../../marketing/blog-posts/strategy-version-control.html"), tags: &["Research", "Operations"] },
    SeedBlogPost { slug: "can-crypto-bots-guarantee-profits", title: "Can Crypto Trading Bots Guarantee Profits?", excerpt: "Why the honest answer is no—and what evidence and safeguards to evaluate instead.", content: include_str!("../../../marketing/blog-posts/can-crypto-bots-guarantee-profits.html"), tags: &["Education", "Risk Management"] },
    SeedBlogPost { slug: "expected-value-trading", title: "Expected Value in Trading: The Metric Behind Every Strategy", excerpt: "Why frequency of wins is not enough and how costs and losses determine the full expectation.", content: include_str!("../../../marketing/blog-posts/expected-value-trading.html"), tags: &["Education", "Statistics"] },
    SeedBlogPost { slug: "win-rate-vs-risk-reward", title: "Win Rate vs Risk-Reward: What Traders Should Actually Compare", excerpt: "How a strategy can win often and still fail when its loss distribution is ignored.", content: include_str!("../../../marketing/blog-posts/win-rate-vs-risk-reward.html"), tags: &["Risk Management", "Education"] },
    SeedBlogPost { slug: "tail-risk-crypto", title: "Tail Risk in Crypto: The Losses Average Metrics Can Hide", excerpt: "Why rare, large events deserve explicit modeling before a strategy is trusted.", content: include_str!("../../../marketing/blog-posts/tail-risk-crypto.html"), tags: &["Risk Management", "Volatility"] },
    SeedBlogPost { slug: "volatility-vs-risk", title: "Volatility vs Risk: Why They Are Not the Same", excerpt: "A practical guide to the risks standard deviation cannot capture by itself.", content: include_str!("../../../marketing/blog-posts/volatility-vs-risk.html"), tags: &["Risk Management", "Education"] },
    SeedBlogPost { slug: "backtest-paper-live-trading", title: "Backtest vs Paper Trading vs Live Trading", excerpt: "The three validation stages an algorithmic strategy should pass before it earns more exposure.", content: include_str!("../../../marketing/blog-posts/backtest-paper-live-trading.html"), tags: &["Backtesting", "Automation"] },
    SeedBlogPost { slug: "why-simple-trading-strategies-win", title: "Why Simple Trading Strategies Often Beat Complex Ones", excerpt: "Complexity must earn its place by improving a simple baseline across unseen data after costs.", content: include_str!("../../../marketing/blog-posts/why-simple-trading-strategies-win.html"), tags: &["Quantitative Trading", "Research"] },
    SeedBlogPost { slug: "trading-strategy-deployment-lifecycle", title: "The Trading Strategy Deployment Lifecycle", excerpt: "From hypothesis to retirement: a controlled path for moving research toward live capital.", content: include_str!("../../../marketing/blog-posts/trading-strategy-deployment-lifecycle.html"), tags: &["Automation", "Research"] },
    SeedBlogPost { slug: "trading-bot-audit-logs", title: "Why Trading Bots Need Audit Logs", excerpt: "The records that make automated decisions, configuration changes, and incidents reviewable.", content: include_str!("../../../marketing/blog-posts/trading-bot-audit-logs.html"), tags: &["Automation", "Operations"] },
    SeedBlogPost { slug: "false-discovery-rate-trading", title: "False Discovery Rate in Trading Research", excerpt: "Why broad strategy searches produce lucky winners and how to control the research process.", content: include_str!("../../../marketing/blog-posts/false-discovery-rate-trading.html"), tags: &["Statistics", "Backtesting"] },
    SeedBlogPost { slug: "stress-testing-trading-strategies", title: "How to Stress Test a Trading Strategy", excerpt: "A framework for evaluating the conditions most likely to break a backtest.", content: include_str!("../../../marketing/blog-posts/stress-testing-trading-strategies.html"), tags: &["Risk Management", "Backtesting"] },
    SeedBlogPost { slug: "scenario-analysis-trading", title: "Scenario Analysis for Trading Strategies", excerpt: "How named market and operational scenarios reveal a strategy’s trade-offs beyond average returns.", content: include_str!("../../../marketing/blog-posts/scenario-analysis-trading.html"), tags: &["Risk Management", "Market Regimes"] },
    SeedBlogPost { slug: "trading-model-risk", title: "Trading Model Risk: The Assumptions Behind Every Backtest", excerpt: "How overfitting, data flaws, implementation gaps, and false certainty become strategy risk.", content: include_str!("../../../marketing/blog-posts/trading-model-risk.html"), tags: &["Research", "Risk Management"] },
];

async fn seed_default_posts(pool: &PgPool) -> Result<(), BlogError> {
    // Earlier releases seeded these titles with empty bodies. Keep the records for auditability,
    // but do not expose blank articles once the research library is available.
    const LEGACY_PLACEHOLDER_SLUGS: &[&str] = &[
        "understanding-market-volatility",
        "monte-carlo-simulations",
        "multi-exchange-trading",
        "first-automated-strategy",
        "real-time-analytics",
        "security-best-practices",
    ];
    sqlx::query(
        "UPDATE blog_posts SET published = FALSE WHERE slug = ANY($1) AND BTRIM(content) = ''",
    )
    .bind(LEGACY_PLACEHOLDER_SLUGS)
    .execute(pool)
    .await
    .map_err(|e| BlogError::Database(e.to_string()))?;

    for (idx, post) in DEFAULT_BLOG_POSTS.iter().enumerate() {
        let offset_days = (DEFAULT_BLOG_POSTS.len() - idx) as i64;
        let tags = post
            .tags
            .iter()
            .map(|tag| (*tag).to_string())
            .collect::<Vec<_>>();
        sqlx::query(
            r#"
            INSERT INTO blog_posts (slug, title, excerpt, content, image_url, tags, published, created_at, updated_at)
            VALUES ($1, $2, $3, $4, NULL, $5, TRUE, NOW() - ($6 * INTERVAL '1 day'), NOW() - ($6 * INTERVAL '1 day'))
            ON CONFLICT (slug) DO NOTHING
            "#,
        )
        .bind(post.slug)
        .bind(post.title)
        .bind(post.excerpt)
        .bind(post.content)
        .bind(tags)
        .bind(offset_days)
        .execute(pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;
    }

    Ok(())
}
