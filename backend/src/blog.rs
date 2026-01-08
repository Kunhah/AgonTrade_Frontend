use std::{env, sync::Arc};

use axum::{extract::{Json, Path}, http::StatusCode, Extension};
use chrono::{DateTime, Utc};
use scylla::{Consistency, IntoTypedRows, Query, Session, SessionBuilder};
use serde::{Deserialize, Serialize};
use thiserror::Error;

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
            .unwrap_or_else(|_| "kairos_auth".to_string());

        validate_keyspace(&keyspace).map_err(BlogError::Validation)?;
        
        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| BlogError::Database(e.to_string()))?,
        );

        Ok(Self { session })
    }

    pub async fn list_published(&self) -> Result<Vec<BlogPost>, BlogError> {
        let mut query = Query::new(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at \
             FROM blog_posts_by_published WHERE published = ?",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        let result = self
            .session
            .query(query, (true,))
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        rows_to_posts(result.rows)
    }

    pub async fn list_all(&self) -> Result<Vec<BlogPost>, BlogError> {
        let mut query = Query::new(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at \
             FROM blog_posts_all WHERE bucket = ?",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        let result = self
            .session
            .query(query, ("all",))
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        rows_to_posts(result.rows)
    }

    pub async fn create_post(
        &self,
        payload: BlogPostCreateRequest,
    ) -> Result<BlogPost, BlogError> {
        validate_post_fields(&payload.slug, &payload.title, &payload.excerpt)?;
        let now = Utc::now();

        let mut query = Query::new(
            "INSERT INTO blog_posts (slug, title, excerpt, content, image_url, tags, published, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        let image_url = normalize_optional(payload.image_url);
        self.session
            .query(
                query,
                (
                    payload.slug,
                    payload.title,
                    payload.excerpt,
                    payload.content,
                    image_url.clone(),
                    payload.tags,
                    payload.published,
                    now,
                    now,
                ),
            )
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        let mut published_query = Query::new(
            "INSERT INTO blog_posts_by_published \
             (published, created_at, slug, title, excerpt, content, image_url, tags, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        published_query.set_consistency(BLOG_CONSISTENCY);
        self.session
            .query(
                published_query,
                (
                    payload.published,
                    now,
                    payload.slug.clone(),
                    payload.title.clone(),
                    payload.excerpt.clone(),
                    payload.content.clone(),
                    image_url.clone(),
                    payload.tags.clone(),
                    now,
                ),
            )
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        let mut all_query = Query::new(
            "INSERT INTO blog_posts_all \
             (bucket, created_at, slug, title, excerpt, content, image_url, tags, published, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        all_query.set_consistency(BLOG_CONSISTENCY);
        self.session
            .query(
                all_query,
                (
                    "all",
                    now,
                    payload.slug.clone(),
                    payload.title,
                    payload.excerpt,
                    payload.content,
                    image_url,
                    payload.tags,
                    payload.published,
                    now,
                ),
            )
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
            .map(normalize_optional)
            .unwrap_or(current.image_url);
        let tags = payload.tags.unwrap_or(current.tags);
        let published = payload.published.unwrap_or(current.published);
        let created_at = current.created_at.unwrap_or_else(Utc::now);
        let updated_at = Utc::now();

        validate_post_fields(slug, &title, &excerpt)?;

        let mut query = Query::new(
            "UPDATE blog_posts SET title = ?, excerpt = ?, content = ?, image_url = ?, tags = ?, published = ?, updated_at = ? WHERE slug = ?",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        self.session
            .query(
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
            let mut delete_query = Query::new(
                "DELETE FROM blog_posts_by_published WHERE published = ? AND created_at = ? AND slug = ?",
            );
            delete_query.set_consistency(BLOG_CONSISTENCY);
            self.session
                .query(delete_query, (current.published, created_at, slug))
                .await
                .map_err(|e| BlogError::Database(e.to_string()))?;
        }

        let mut published_query = Query::new(
            "UPDATE blog_posts_by_published SET title = ?, excerpt = ?, content = ?, image_url = ?, tags = ?, updated_at = ? \
             WHERE published = ? AND created_at = ? AND slug = ?",
        );
        published_query.set_consistency(BLOG_CONSISTENCY);
        self.session
            .query(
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

        let mut all_query = Query::new(
            "UPDATE blog_posts_all SET title = ?, excerpt = ?, content = ?, image_url = ?, tags = ?, published = ?, updated_at = ? \
             WHERE bucket = ? AND created_at = ? AND slug = ?",
        );
        all_query.set_consistency(BLOG_CONSISTENCY);
        self.session
            .query(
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
        let mut query = Query::new("DELETE FROM blog_posts WHERE slug = ?");
        query.set_consistency(BLOG_CONSISTENCY);

        self.session
            .query(query, (slug,))
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        if let Some(post) = current {
            if let Some(created_at) = post.created_at {
                let mut delete_published = Query::new(
                    "DELETE FROM blog_posts_by_published WHERE published = ? AND created_at = ? AND slug = ?",
                );
                delete_published.set_consistency(BLOG_CONSISTENCY);
                self.session
                    .query(delete_published, (post.published, created_at, slug))
                    .await
                    .map_err(|e| BlogError::Database(e.to_string()))?;

                let mut delete_all = Query::new(
                    "DELETE FROM blog_posts_all WHERE bucket = ? AND created_at = ? AND slug = ?",
                );
                delete_all.set_consistency(BLOG_CONSISTENCY);
                self.session
                    .query(delete_all, ("all", created_at, slug))
                    .await
                    .map_err(|e| BlogError::Database(e.to_string()))?;
            }
        }

        Ok(())
    }

    pub async fn get_post(&self, slug: &str) -> Result<Option<BlogPost>, BlogError> {
        let mut query = Query::new(
            "SELECT slug, title, excerpt, content, image_url, tags, published, created_at, updated_at FROM blog_posts WHERE slug = ?",
        );
        query.set_consistency(BLOG_CONSISTENCY);

        let result = self
            .session
            .query(query, (slug,))
            .await
            .map_err(|e| BlogError::Database(e.to_string()))?;

        let rows = result.rows.unwrap_or_default();
        let mut iter = rows
            .into_typed::<(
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

        if let Some(row) = iter
            .next()
            .transpose()
            .map_err(|e| BlogError::Database(e.to_string()))?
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

fn rows_to_posts(
    rows: Option<Vec<scylla::frame::response::result::Row>>,
) -> Result<Vec<BlogPost>, BlogError> {
    let rows = rows.unwrap_or_default();
    let mut posts = Vec::with_capacity(rows.len());

    for row in rows
        .into_typed::<(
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
        .map_err(|e| BlogError::Database(e.to_string()))?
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

async fn build_session(
    contact_points: &str,
    keyspace: &str,
) -> Result<Session, scylla::transport::errors::NewSessionError> {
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
