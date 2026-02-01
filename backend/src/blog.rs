use std::{env, sync::Arc};

use ammonia::Builder;
use axum::{extract::{Json, Path}, http::StatusCode, Extension};
use chrono::{DateTime, Utc};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::response::query_result::QueryResult;
use scylla::statement::{Consistency, Statement};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

const BLOG_CONSISTENCY: Consistency = Consistency::Quorum;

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
    session: Arc<Session>,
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
        let contact_points = env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "epochalquant_auth".to_string());

        validate_keyspace(&keyspace).map_err(BlogError::Validation)?;
        
        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| BlogError::Database(e.to_string()))?,
        );

        Ok(Self { session })
    }

    pub async fn list_published(&self) -> Result<Vec<BlogPost>, BlogError> {
        let mut query = Statement::new(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at \
             FROM blog_posts_by_published WHERE published = ?",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        let result = self
            .session
            .query_unpaged(query, (true,))
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        rows_to_posts(result)
    }

    pub async fn list_all(&self) -> Result<Vec<BlogPost>, BlogError> {
        let mut query = Statement::new(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at \
             FROM blog_posts_all WHERE bucket = ?",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        let result = self
            .session
            .query_unpaged(query, ("all",))
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        rows_to_posts(result)
    }

    pub async fn create_post(
        &self,
        payload: BlogPostCreateRequest,
    ) -> Result<BlogPost, BlogError> {
        validate_post_fields(&payload.slug, &payload.title, &payload.excerpt)?;
        let now = Utc::now();

        let slug = payload.slug;
        let title = payload.title;
        let excerpt = payload.excerpt;
        let content = sanitize_html(&payload.content);
        let tags = payload.tags;
        let published = payload.published;
        let image_url = sanitize_image_url(payload.image_url)?;
        let mut query = Statement::new(
            "INSERT INTO blog_posts (slug, title, excerpt, content, image_url, tags, published, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        self.session
            .query_unpaged(
                query,
                (
                    slug.clone(),
                    title.clone(),
                    excerpt.clone(),
                    content.clone(),
                    image_url.clone(),
                    tags.clone(),
                    published,
                    now,
                    now,
                ),
            )
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        let mut published_query = Statement::new(
            "INSERT INTO blog_posts_by_published \
             (published, created_at, slug, title, excerpt, content, image_url, tags, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        published_query.set_consistency(BLOG_CONSISTENCY);
        self.session
            .query_unpaged(
                published_query,
                (
                    published,
                    now,
                    slug.clone(),
                    title.clone(),
                    excerpt.clone(),
                    content.clone(),
                    image_url.clone(),
                    tags.clone(),
                    now,
                ),
            )
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        let mut all_query = Statement::new(
            "INSERT INTO blog_posts_all \
             (bucket, created_at, slug, title, excerpt, content, image_url, tags, published, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        all_query.set_consistency(BLOG_CONSISTENCY);
        self.session
            .query_unpaged(
                all_query,
                (
                    "all",
                    now,
                    slug.clone(),
                    title,
                    excerpt,
                    content,
                    image_url,
                    tags,
                    published,
                    now,
                ),
            )
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        self.get_post(&slug)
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
        let content = sanitize_html(&payload.content.unwrap_or(current.content));
        let image_url = if payload.image_url.is_some() {
            sanitize_image_url(payload.image_url)?
        } else {
            current.image_url
        };
        let tags = payload.tags.unwrap_or(current.tags);
        let published = payload.published.unwrap_or(current.published);
        let created_at = current.created_at.unwrap_or_else(Utc::now);
        let updated_at = Utc::now();

        validate_post_fields(slug, &title, &excerpt)?;

        let mut query = Statement::new(
            "UPDATE blog_posts SET title = ?, excerpt = ?, content = ?, image_url = ?, tags = ?, published = ?, updated_at = ? WHERE slug = ?",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        self.session
            .query_unpaged(
                query,
                (
                    title.clone(),
                    excerpt.clone(),
                    content.clone(),
                    image_url.clone(),
                    tags.clone(),
                    published,
                    updated_at,
                    slug,
                ),
            )
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        if current.published != published {
            let mut delete_query = Statement::new(
                "DELETE FROM blog_posts_by_published WHERE published = ? AND created_at = ? AND slug = ?",
            );
            delete_query.set_consistency(BLOG_CONSISTENCY);
            self.session
                .query_unpaged(delete_query, (current.published, created_at, slug))
                .await
                .map_err(|e| BlogError::Database(e.to_string()))?;
        }

        let mut published_query = Statement::new(
            "UPDATE blog_posts_by_published SET title = ?, excerpt = ?, content = ?, image_url = ?, tags = ?, updated_at = ? \
             WHERE published = ? AND created_at = ? AND slug = ?",
        );
        published_query.set_consistency(BLOG_CONSISTENCY);
        self.session
            .query_unpaged(
                published_query,
                (
                    title.clone(),
                    excerpt.clone(),
                    content.clone(),
                    image_url.clone(),
                    tags.clone(),
                    updated_at,
                    published,
                    created_at,
                    slug,
                ),
            )
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        let mut all_query = Statement::new(
            "UPDATE blog_posts_all SET title = ?, excerpt = ?, content = ?, image_url = ?, tags = ?, published = ?, updated_at = ? \
             WHERE bucket = ? AND created_at = ? AND slug = ?",
        );
        all_query.set_consistency(BLOG_CONSISTENCY);
        self.session
            .query_unpaged(
                all_query,
                (
                    title,
                    excerpt,
                    content,
                    image_url,
                    tags,
                    published,
                    updated_at,
                    "all",
                    created_at,
                    slug,
                ),
            )
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        self.get_post(slug)
            .await?
            .ok_or(BlogError::Database("blog post update failed".into()))
    }

    pub async fn delete_post(&self, slug: &str) -> Result<(), BlogError> {
        let current = self.get_post(slug).await?;
        let mut query = Statement::new("DELETE FROM blog_posts WHERE slug = ?");
        query.set_consistency(BLOG_CONSISTENCY);

        self.session
            .query_unpaged(query, (slug,))
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        if let Some(post) = current {
            if let Some(created_at) = post.created_at {
                let mut delete_published = Statement::new(
                    "DELETE FROM blog_posts_by_published WHERE published = ? AND created_at = ? AND slug = ?",
                );
                delete_published.set_consistency(BLOG_CONSISTENCY);
                self.session
                    .query_unpaged(delete_published, (post.published, created_at, slug))
                    .await
                    .map_err(|e| BlogError::Database(e.to_string()))?;

                let mut delete_all = Statement::new(
                    "DELETE FROM blog_posts_all WHERE bucket = ? AND created_at = ? AND slug = ?",
                );
                delete_all.set_consistency(BLOG_CONSISTENCY);
                self.session
                    .query_unpaged(delete_all, ("all", created_at, slug))
                    .await
                    .map_err(|e| BlogError::Database(e.to_string()))?;
            }
        }

        Ok(())
    }

    pub async fn get_post(&self, slug: &str) -> Result<Option<BlogPost>, BlogError> {
        let mut query = Statement::new(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at FROM blog_posts WHERE slug = ?",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        let result = self
            .session
            .query_unpaged(query, (slug,))
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| BlogError::Database(e.to_string()))?;
        let mut iter = rows_result
            .rows::<(
                String,
                String,
                String,
                String,
                Option<String>,
                Vec<String>,
                bool,
                Option<DateTime<Utc>>,
                Option<DateTime<Utc>>,
            )>()
            .map_err(|e| BlogError::Database(e.to_string()))?;

        if let Some(row) = iter.next().transpose().map_err(|e| BlogError::Database(e.to_string()))?
        {
            let (slug, title, excerpt, content, image_url, tags, published, created_at, updated_at) =
                row;
            return Ok(Some(BlogPost {
                slug,
                title,
                excerpt,
                content,
                image_url,
                tags,
                published,
                created_at,
                updated_at,
            }));
        }

        Ok(None)
    }
}

fn rows_to_posts(result: QueryResult) -> Result<Vec<BlogPost>, BlogError> {
    let rows_result = result
        .into_rows_result()
        .map_err(|e| BlogError::Database(e.to_string()))?;
    let mut rows = rows_result
        .rows::<(
            String,
            String,
            String,
            String,
            Option<String>,
            Vec<String>,
            bool,
            Option<DateTime<Utc>>,
            Option<DateTime<Utc>>,
        )>()
        .map_err(|e| BlogError::Database(e.to_string()))?;
    let mut posts = Vec::new();

    while let Some(row) = rows.next().transpose().map_err(|e| BlogError::Database(e.to_string()))?
    {
        let (slug, title, excerpt, content, image_url, tags, published, created_at, updated_at) =
            row;
        posts.push(BlogPost {
            slug,
            title,
            excerpt,
            content,
            image_url,
            tags,
            published,
            created_at,
            updated_at,
        });
    }

    Ok(posts)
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
        let parsed = Url::parse(&raw)
            .map_err(|_| BlogError::Validation("Invalid image URL".into()))?;
        let scheme = parsed.scheme().to_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(BlogError::Validation("Invalid image URL scheme".into()));
        }
        return Ok(Some(parsed.to_string()));
    }
    Ok(None)
}

async fn build_session(
    contact_points: &str,
    keyspace: &str,
) -> Result<Session, NewSessionError> {
    let mut builder = SessionBuilder::new();
    for point in contact_points
        .split(',')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
    {
        builder = builder.known_node(point);
    }

    let session = builder.build().await?;

    let _ = session
        .query_unpaged(
            format!(
                "CREATE KEYSPACE IF NOT EXISTS {} WITH REPLICATION = {{ 'class' : 'SimpleStrategy', 'replication_factor' : 1 }}",
                keyspace
            ),
            &[],
        )
        .await;

    session.use_keyspace(keyspace, true).await.ok();

    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS blog_posts (slug text PRIMARY KEY, title text, excerpt text, content text, image_url text, tags list<text>, published boolean, created_at timestamp, updated_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS blog_posts_by_published (published boolean, created_at timestamp, slug text, title text, excerpt text, content text, image_url text, tags list<text>, updated_at timestamp, PRIMARY KEY (published, created_at, slug)) WITH CLUSTERING ORDER BY (created_at DESC, slug ASC)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS blog_posts_all (bucket text, created_at timestamp, slug text, title text, excerpt text, content text, image_url text, tags list<text>, published boolean, updated_at timestamp, PRIMARY KEY (bucket, created_at, slug)) WITH CLUSTERING ORDER BY (created_at DESC, slug ASC)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE INDEX IF NOT EXISTS blog_posts_published_idx ON blog_posts (published)",
            &[],
        )
        .await;

    Ok(session)
}

fn validate_keyspace(keyspace: &str) -> Result<(), String> {
    let mut chars = keyspace.chars();
    let first = chars.next().ok_or_else(|| "Keyspace name is empty".to_string())?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err("Invalid keyspace name: must start with a letter or underscore".to_string());
    }
    for ch in chars {
        if !(ch.is_ascii_alphanumeric() || ch == '_') {
            return Err(
                "Invalid keyspace name: only letters, numbers, and underscores allowed".to_string(),
            );
        }
    }
    Ok(())
}
