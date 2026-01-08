use std::sync::Arc;

use axum::{extract::{Json, Path}, http::StatusCode, Extension};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, PgPool, Row};
use thiserror::Error;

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

        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| BlogError::Database("DATABASE_URL not set".into()))?;

        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&database_url)
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS blog_posts (
                slug TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                excerpt TEXT NOT NULL,
                content TEXT NOT NULL,
                image_url TEXT,
                tags TEXT[] DEFAULT '{}',
                published BOOLEAN DEFAULT FALSE,
                created_at TIMESTAMPTZ DEFAULT NOW(),
                updated_at TIMESTAMPTZ DEFAULT NOW()
            )
            "#,
        )
        .execute(&pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

        println!("📦 BlogService initialized with PostgreSQL database");

        Ok(Self { pool })
    }

    pub async fn list_published(&self) -> Result<Vec<BlogPost>, BlogError> {
        let rows = sqlx::query(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at FROM blog_posts WHERE published = true ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

        Ok(rows_to_posts(&rows))
    }

    pub async fn list_all(&self) -> Result<Vec<BlogPost>, BlogError> {
        let rows = sqlx::query(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at FROM blog_posts ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

        Ok(rows_to_posts(&rows))
    }

    pub async fn create_post(
        &self,
        payload: BlogPostCreateRequest,
    ) -> Result<BlogPost, BlogError> {
        validate_post_fields(&payload.slug, &payload.title, &payload.excerpt)?;

        let image_url = normalize_optional(payload.image_url);
        
        sqlx::query(
            r#"
            INSERT INTO blog_posts (slug, title, excerpt, content, image_url, tags, published)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(&payload.slug)
        .bind(&payload.title)
        .bind(&payload.excerpt)
        .bind(&payload.content)
        .bind(&image_url)
        .bind(&payload.tags)
        .bind(payload.published)
        .execute(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

        self.get_post(&payload.slug)
            .await?
            .ok_or(BlogError::Database("blog post write failed".into()))
    }

    pub async fn update_post(
        &self,
        slug: &str,
        payload: BlogPostUpdateRequest,
    ) -> Result<BlogPost, BlogError> {
        let current = self
            .get_post(slug)
            .await?
            .ok_or(BlogError::NotFound)?;

        let title = payload.title.unwrap_or(current.title);
        let excerpt = payload.excerpt.unwrap_or(current.excerpt);
        let content = payload.content.unwrap_or(current.content);
        let image_url = payload
            .image_url
            .map(|v| normalize_optional(Some(v)))
            .unwrap_or(current.image_url);
        let tags = payload.tags.unwrap_or(current.tags);
        let published = payload.published.unwrap_or(current.published);

        validate_post_fields(slug, &title, &excerpt)?;

        sqlx::query(
            "UPDATE blog_posts SET title = $1, excerpt = $2, content = $3, image_url = $4, tags = $5, published = $6, updated_at = NOW() WHERE slug = $7",
        )
        .bind(&title)
        .bind(&excerpt)
        .bind(&content)
        .bind(&image_url)
        .bind(&tags)
        .bind(published)
        .bind(slug)
        .execute(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

        self.get_post(slug)
            .await?
            .ok_or(BlogError::Database("blog post update failed".into()))
    }

    pub async fn delete_post(&self, slug: &str) -> Result<(), BlogError> {
        sqlx::query("DELETE FROM blog_posts WHERE slug = $1")
            .bind(slug)
            .execute(&self.pool)
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        Ok(())
    }

    pub async fn get_post(&self, slug: &str) -> Result<Option<BlogPost>, BlogError> {
        let row = sqlx::query(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at FROM blog_posts WHERE slug = $1",
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| BlogError::Database(e.to_string()))?;

        Ok(row.map(|r| BlogPost {
            slug: r.get("slug"),
            title: r.get("title"),
            excerpt: r.get("excerpt"),
            content: r.get("content"),
            image_url: r.get("image_url"),
            tags: r.get("tags"),
            published: r.get("published"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        }))
    }
}

fn rows_to_posts(rows: &[sqlx::postgres::PgRow]) -> Vec<BlogPost> {
    rows.iter()
        .map(|r| BlogPost {
            slug: r.get("slug"),
            title: r.get("title"),
            excerpt: r.get("excerpt"),
            content: r.get("content"),
            image_url: r.get("image_url"),
            tags: r.get("tags"),
            published: r.get("published"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        })
        .collect()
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
