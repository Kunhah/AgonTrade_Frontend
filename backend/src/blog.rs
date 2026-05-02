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
    SeedBlogPost {
        slug: "understanding-market-volatility",
        title: "Understanding Market Volatility: How EpochalQuant Adapts to Rapid Price Changes",
        excerpt: "Cryptocurrency markets are known for their volatility. Learn how EpochalQuant trading bots automatically adjust strategies to capitalize on market movements while managing risk.",
        content: "",
        tags: &["Market Analysis", "Risk Management"],
    },
    SeedBlogPost {
        slug: "monte-carlo-simulations",
        title: "The Power of Monte Carlo Simulations in Trading Strategy Optimization",
        excerpt: "Discover how Monte Carlo simulations help validate trading strategies and assess potential risks before deploying capital in live markets.",
        content: "",
        tags: &["Strategy", "Analytics"],
    },
    SeedBlogPost {
        slug: "multi-exchange-trading",
        title: "Multi-Exchange Trading: Maximizing Opportunities Across Platforms",
        excerpt: "Learn how to leverage multiple cryptocurrency exchanges simultaneously to access better liquidity, pricing, and trading opportunities.",
        content: "",
        tags: &["Trading", "Exchanges"],
    },
    SeedBlogPost {
        slug: "first-automated-strategy",
        title: "Building Your First Automated Trading Strategy with EpochalQuant",
        excerpt: "A step-by-step guide to creating your first automated trading strategy, from setting up technical indicators to implementing risk management rules.",
        content: "",
        tags: &["Tutorial", "Beginner"],
    },
    SeedBlogPost {
        slug: "real-time-analytics",
        title: "Real-time Analytics: Making Data-Driven Trading Decisions",
        excerpt: "Explore how real-time market data analysis and performance metrics can improve your trading decisions and overall portfolio performance.",
        content: "",
        tags: &["Analytics", "Data Science"],
    },
    SeedBlogPost {
        slug: "security-best-practices",
        title: "Security Best Practices for Cryptocurrency Trading Bots",
        excerpt: "Learn essential security measures to protect your trading bots, API keys, and funds while maintaining optimal trading performance.",
        content: "",
        tags: &["Security", "Best Practices"],
    },
];

async fn seed_default_posts(pool: &PgPool) -> Result<(), BlogError> {
    let existing_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM blog_posts")
        .fetch_one(pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

    if existing_count > 0 {
        return Ok(());
    }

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
