//! Announcements: the news feed plus the public site banner.
//!
//! One row is one announcement. It always appears in the news feed once published; giving it a
//! non-empty `banner_text` additionally promotes it to the strip at the top of the marketing site.
//!
//! The two timestamps do different jobs, which is the whole point of the split:
//!   * `starts_at` gates publication — the row is invisible everywhere until it passes, so a post
//!     can be written now and go out on Tuesday.
//!   * `ends_at` retires the *banner only*. The news item stays in the feed forever; taking the
//!     strip down must not erase the history of what was announced.
//!
//! Publishing can optionally fan out to the notification inbox (`notify_inbox`). That send is
//! guarded by `notified_at` so editing an already-announced item never re-notifies, and it is
//! restricted to items that are live at save time — see `create_admin_announcement`.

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

use crate::email_service::EmailService;
use crate::notification_service::{AdminBroadcastRequest, NotificationService};
use crate::shared::postgres;

/// The banner strip has no room for markup and no reason to trust any: render-as-text only.
const BANNER_TEXT_MAX: usize = 240;
const IMAGE_URL_MAX: usize = 600;

#[derive(Debug, Error)]
pub enum AnnouncementError {
    #[error("database error: {0}")]
    Database(String),
    #[error("validation error: {0}")]
    Validation(String),
}

#[derive(Clone)]
pub struct AnnouncementService {
    pool: PgPool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Announcement {
    pub slug: String,
    pub title: String,
    pub body: String,
    pub banner_text: Option<String>,
    /// Optional image shown at the left of the banner strip (e.g. a sponsor
    /// logo). Must be an `https://` URL — the app's CSP blocks plain-http images.
    pub image_url: Option<String>,
    pub published: bool,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    /// When the inbox fan-out fired. Non-null means "already announced" — the guard that stops a
    /// re-save from notifying everyone a second time.
    pub notified_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl Announcement {
    /// Published and started: visible in the feed right now. `ends_at` is not consulted — it only
    /// retires the banner, not the item.
    fn is_live_now(&self) -> bool {
        self.published && self.starts_at.map(|s| s <= Utc::now()).unwrap_or(true)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnnouncementCreateRequest {
    pub slug: String,
    pub title: String,
    pub body: String,
    pub banner_text: Option<String>,
    #[serde(default)]
    pub image_url: Option<String>,
    pub published: bool,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    /// Fan out to every active user's notification inbox on save. Not a column: the persisted
    /// record of the send is `notified_at`.
    #[serde(default)]
    pub notify_inbox: bool,
}

/// What the banner strip needs. Deliberately not the whole row.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveBanner {
    pub slug: String,
    pub text: String,
    /// Optional sponsor/logo image shown at the left of the strip.
    #[serde(default)]
    pub image_url: Option<String>,
}

/// Just enough for the navbar's unread dot — the feed itself is far too heavy to fetch on every
/// page load merely to decide whether to draw a dot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatestAnnouncement {
    pub slug: String,
    pub title: String,
}

// --- Handlers ------------------------------------------------------------------------------

/// Public: the news feed. Everything published whose `starts_at` has passed, newest first.
pub async fn list_public_announcements(
    Extension(service): Extension<Arc<AnnouncementService>>,
) -> Result<Json<Vec<Announcement>>, StatusCode> {
    let items = service.list_live().await.map_err(map_error)?;
    Ok(Json(items))
}

/// Public: the single banner to show right now, if any.
pub async fn active_banner(
    Extension(service): Extension<Arc<AnnouncementService>>,
) -> Result<Json<Option<ActiveBanner>>, StatusCode> {
    let banner = service.active_banner().await.map_err(map_error)?;
    Ok(Json(banner))
}

/// Public: the newest live item, for the navbar unread dot.
pub async fn latest_announcement(
    Extension(service): Extension<Arc<AnnouncementService>>,
) -> Result<Json<Option<LatestAnnouncement>>, StatusCode> {
    let latest = service.latest().await.map_err(map_error)?;
    Ok(Json(latest))
}

pub async fn list_admin_announcements(
    Extension(service): Extension<Arc<AnnouncementService>>,
) -> Result<Json<Vec<Announcement>>, StatusCode> {
    let items = service.list_all().await.map_err(map_error)?;
    Ok(Json(items))
}

/// Save (upsert), then optionally announce to the notification inbox.
///
/// The fan-out deliberately happens here rather than in the service: broadcasting needs the
/// notification and email services, while `AnnouncementService` owns only the pool.
///
/// Two guards make the send safe to expose as a plain checkbox:
///   * `notified_at` — set once the send succeeds, so re-saving an announced item is a no-op.
///     Without this, every edit to a published item would re-notify every user.
///   * live-at-save-time — enforced in `create`. There is no scheduler here, so a future-dated
///     item cannot notify later; announcing it now would point users at a page that does not yet
///     show it. That combination is rejected rather than silently dropped.
pub async fn create_admin_announcement(
    Extension(service): Extension<Arc<AnnouncementService>>,
    Extension(notifications): Extension<Arc<NotificationService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    Json(payload): Json<AnnouncementCreateRequest>,
) -> Result<Json<Announcement>, StatusCode> {
    let notify_requested = payload.notify_inbox;
    let item = service.create(payload).await.map_err(map_error)?;

    if !notify_requested || item.notified_at.is_some() {
        return Ok(Json(item));
    }

    let request = AdminBroadcastRequest {
        event_type: Some(format!("announcement:{}", item.slug)),
        category: "product".to_string(),
        severity: Some("info".to_string()),
        title: item.title.clone(),
        message: inbox_message(&item),
        action_url: Some("/news".to_string()),
        // in_app only. An empty channel list would mean "every channel the user has enabled",
        // mailing the whole user base for a product note; the broadcast panel already exists for
        // that. `record_inapp` runs regardless of this list, so the bell still lights up.
        channels: Some(vec!["in_app".to_string()]),
        tier_at_least: None,
        user_ids: None,
        user_emails: None,
        usernames: None,
    };

    match notifications
        .broadcast_admin_message(request, &email_service)
        .await
    {
        Ok(sent) => {
            tracing::info!("announcement {} notified {} users", item.slug, sent);
            // Only stamp after a successful send, so a failed fan-out can be retried by saving
            // again rather than being silently swallowed.
            let stamped = service.mark_notified(&item.slug).await.map_err(map_error)?;
            Ok(Json(stamped.unwrap_or(item)))
        }
        Err(err) => {
            tracing::error!("announcement {} inbox fan-out failed: {}", item.slug, err);
            Err(StatusCode::BAD_GATEWAY)
        }
    }
}

/// The inbox renders plain text, and the body is sanitized HTML. Strip it back to text and fall
/// back to the banner text or headline when there is no body.
fn inbox_message(item: &Announcement) -> String {
    let stripped = Builder::empty().clean(&item.body).to_string();
    let text = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.trim().is_empty() {
        return text;
    }
    item.banner_text
        .clone()
        .unwrap_or_else(|| item.title.clone())
}

pub async fn delete_admin_announcement(
    Extension(service): Extension<Arc<AnnouncementService>>,
    Path(slug): Path<String>,
) -> Result<StatusCode, StatusCode> {
    service.delete(&slug).await.map_err(map_error)?;
    Ok(StatusCode::NO_CONTENT)
}

fn map_error(err: AnnouncementError) -> StatusCode {
    match err {
        AnnouncementError::Validation(_) => StatusCode::BAD_REQUEST,
        AnnouncementError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

// --- Service -------------------------------------------------------------------------------

impl AnnouncementService {
    pub async fn new_from_env() -> Result<Self, AnnouncementError> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env()
            .map_err(|_| AnnouncementError::Database("POSTGRES_DATABASE_URL is required".into()))?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| AnnouncementError::Database(e.to_string()))?;
        initialize_schema(&pool).await?;
        Ok(Self { pool })
    }

    /// Published and started. Note there is no `ends_at` clause: expiry retires the banner, not
    /// the news item.
    pub async fn list_live(&self) -> Result<Vec<Announcement>, AnnouncementError> {
        let rows = sqlx::query(
            r#"
            SELECT slug, title, body, banner_text, image_url, published, starts_at, ends_at, notified_at, created_at, updated_at
            FROM announcements
            WHERE published = TRUE
              AND (starts_at IS NULL OR starts_at <= NOW())
            ORDER BY COALESCE(starts_at, created_at) DESC, slug ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(announcement_from_row).collect())
    }

    /// The newest announcement that is published, started, not expired, and carries banner text.
    /// Only one banner shows at a time — stacking strips would push the page down without limit.
    pub async fn active_banner(&self) -> Result<Option<ActiveBanner>, AnnouncementError> {
        let row = sqlx::query(
            r#"
            SELECT slug, banner_text, image_url
            FROM announcements
            WHERE published = TRUE
              AND banner_text IS NOT NULL
              AND banner_text <> ''
              AND (starts_at IS NULL OR starts_at <= NOW())
              AND (ends_at IS NULL OR ends_at > NOW())
            ORDER BY COALESCE(starts_at, created_at) DESC, slug ASC
            LIMIT 1
            "#,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;

        Ok(row.and_then(|row| {
            let slug: String = row.try_get("slug").unwrap_or_default();
            let text: Option<String> = row.try_get("banner_text").unwrap_or(None);
            let image_url: Option<String> = row.try_get("image_url").unwrap_or(None);
            text.map(|text| ActiveBanner {
                slug,
                text,
                image_url,
            })
        }))
    }

    /// Newest live item, slug + title only.
    pub async fn latest(&self) -> Result<Option<LatestAnnouncement>, AnnouncementError> {
        let row = sqlx::query(
            r#"
            SELECT slug, title
            FROM announcements
            WHERE published = TRUE
              AND (starts_at IS NULL OR starts_at <= NOW())
            ORDER BY COALESCE(starts_at, created_at) DESC, slug ASC
            LIMIT 1
            "#,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;

        Ok(row.map(|row| LatestAnnouncement {
            slug: row.try_get("slug").unwrap_or_default(),
            title: row.try_get("title").unwrap_or_default(),
        }))
    }

    /// Stamp the inbox fan-out. Idempotent: `notified_at IS NULL` means a concurrent save that
    /// already announced this item wins and this one becomes a no-op.
    pub async fn mark_notified(
        &self,
        slug: &str,
    ) -> Result<Option<Announcement>, AnnouncementError> {
        sqlx::query(
            "UPDATE announcements SET notified_at = NOW() WHERE slug = $1 AND notified_at IS NULL",
        )
        .bind(slug)
        .execute(&self.pool)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;
        self.get(slug).await
    }

    pub async fn list_all(&self) -> Result<Vec<Announcement>, AnnouncementError> {
        let rows = sqlx::query(
            r#"
            SELECT slug, title, body, banner_text, image_url, published, starts_at, ends_at, notified_at, created_at, updated_at
            FROM announcements
            ORDER BY COALESCE(starts_at, created_at) DESC, slug ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(announcement_from_row).collect())
    }

    pub async fn create(
        &self,
        payload: AnnouncementCreateRequest,
    ) -> Result<Announcement, AnnouncementError> {
        let slug = normalize_slug(&payload.slug)?;
        let title = payload.title.trim().to_string();
        if title.is_empty() {
            return Err(AnnouncementError::Validation("title is required".into()));
        }
        validate_window(payload.starts_at, payload.ends_at)?;
        validate_notify(payload.notify_inbox, payload.published, payload.starts_at)?;
        let body = sanitize_html(&payload.body);
        let banner_text = sanitize_banner_text(payload.banner_text)?;
        let image_url = sanitize_image_url(payload.image_url)?;

        // `notified_at` is intentionally absent from DO UPDATE: it must survive edits, or every
        // re-save of an announced item would notify the whole user base again.
        sqlx::query(
            r#"
            INSERT INTO announcements
                (slug, title, body, banner_text, image_url, published, starts_at, ends_at, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW(), NOW())
            ON CONFLICT (slug)
            DO UPDATE SET
                title = EXCLUDED.title,
                body = EXCLUDED.body,
                banner_text = EXCLUDED.banner_text,
                image_url = EXCLUDED.image_url,
                published = EXCLUDED.published,
                starts_at = EXCLUDED.starts_at,
                ends_at = EXCLUDED.ends_at,
                updated_at = NOW()
            "#,
        )
        .bind(&slug)
        .bind(title)
        .bind(body)
        .bind(banner_text)
        .bind(image_url)
        .bind(payload.published)
        .bind(payload.starts_at)
        .bind(payload.ends_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;

        self.get(&slug)
            .await?
            .ok_or_else(|| AnnouncementError::Database("announcement write failed".into()))
    }

    pub async fn delete(&self, slug: &str) -> Result<(), AnnouncementError> {
        sqlx::query("DELETE FROM announcements WHERE slug = $1")
            .bind(slug)
            .execute(&self.pool)
            .await
            .map_err(|e| AnnouncementError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn get(&self, slug: &str) -> Result<Option<Announcement>, AnnouncementError> {
        let row = sqlx::query(
            r#"
            SELECT slug, title, body, banner_text, image_url, published, starts_at, ends_at, notified_at, created_at, updated_at
            FROM announcements
            WHERE slug = $1
            "#,
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;
        Ok(row.map(announcement_from_row))
    }
}

// --- Schema --------------------------------------------------------------------------------

async fn initialize_schema(pool: &PgPool) -> Result<(), AnnouncementError> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS announcements (
            slug TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            body TEXT NOT NULL DEFAULT '',
            banner_text TEXT,
            image_url TEXT,
            published BOOLEAN NOT NULL DEFAULT FALSE,
            starts_at TIMESTAMPTZ,
            ends_at TIMESTAMPTZ,
            notified_at TIMESTAMPTZ,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    // `image_url` was added after the table shipped, so bring existing databases
    // up to date (CREATE TABLE IF NOT EXISTS never alters an existing table).
    sqlx::query("ALTER TABLE announcements ADD COLUMN IF NOT EXISTS image_url TEXT")
        .execute(pool)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    // The banner lookup runs on every marketing page load, so it gets its own partial index.
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS announcements_banner_idx
         ON announcements (starts_at DESC)
         WHERE published = TRUE AND banner_text IS NOT NULL",
    )
    .execute(pool)
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS announcements_published_starts_idx
         ON announcements (published, starts_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    maybe_seed_demo_banner(pool).await?;
    maybe_seed_blofin_promo_banner(pool).await?;

    Ok(())
}

/// Plants the BloFin-promo banner when the promo itself is running (`BLOFIN_PROMO_ENABLED`).
///
/// The banner is tied to the same flag as the promo backend on purpose: the promo panel and its
/// `/api/promos/blofin/status` endpoint both go dark when the flag is off, so advertising the
/// promo while it is disabled would send users to a hidden panel. Flip the one flag and both the
/// promo and its banner light up together.
///
/// Seeded once (`ON CONFLICT DO NOTHING`), so editing it in the Vault admin — adding an image,
/// rewording, scheduling an end date — sticks. Deleting it while the flag is still on re-seeds on
/// the next restart; turn the flag off first if you mean to retire it.
async fn maybe_seed_blofin_promo_banner(pool: &PgPool) -> Result<(), AnnouncementError> {
    let enabled = std::env::var("BLOFIN_PROMO_ENABLED")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !enabled {
        return Ok(());
    }

    // image_url is left NULL: the operator adds artwork later via the admin panel. banner_text is
    // plain text (the strip renders text only); the body carries the CTA link to the profile,
    // where the promo is redeemed.
    let result = sqlx::query(
        r#"
        INSERT INTO announcements
            (slug, title, body, banner_text, image_url, published, starts_at, ends_at, created_at, updated_at)
        VALUES (
            'blofin-promo',
            'Free month of Pro with BloFin',
            '<p>Connect a valid <strong>BloFin</strong> API key to your account and we will upgrade you to <strong>Pro, free for one month</strong>. Limited-time offer while the promo runs.</p><p><a href="/profile">Redeem it on your profile &rarr;</a></p>',
            'Free month of Pro — connect a BloFin API key and we will upgrade your account. Limited-time promo.',
            NULL,
            TRUE,
            NULL,
            NULL,
            NOW(),
            NOW()
        )
        ON CONFLICT (slug) DO NOTHING
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    if result.rows_affected() > 0 {
        tracing::info!("seeded BloFin promo banner (BLOFIN_PROMO_ENABLED)");
    }
    Ok(())
}

/// Optional smoke-test banner, planted on boot only when `ANNOUNCEMENTS_SEED_DEMO` is truthy.
///
/// The banner is otherwise pure data — no env gates it — so with no announcements there is
/// nothing to show. This exists so a fresh deploy can confirm the whole path (backend route →
/// marketing strip) end-to-end without first clicking through the Vault admin. Turn the flag off
/// (or delete the row in the admin panel) once verified.
///
/// `ON CONFLICT DO NOTHING` keeps it idempotent and stops it clobbering an edited row. Caveat: if
/// you delete the demo row while the flag is still set, the next restart re-seeds it — clear the
/// flag first.
async fn maybe_seed_demo_banner(pool: &PgPool) -> Result<(), AnnouncementError> {
    let enabled = std::env::var("ANNOUNCEMENTS_SEED_DEMO")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !enabled {
        return Ok(());
    }

    let result = sqlx::query(
        r#"
        INSERT INTO announcements
            (slug, title, body, banner_text, published, starts_at, ends_at, created_at, updated_at)
        VALUES (
            'demo-banner',
            'Welcome to EpochalQuant',
            '<p>This is a demo announcement seeded by <code>ANNOUNCEMENTS_SEED_DEMO</code>. Delete it from the Vault admin panel once you have confirmed banners work.</p>',
            'This is a test banner — you can dismiss it, and delete it from the Vault admin.',
            TRUE,
            NULL,
            NULL,
            NOW(),
            NOW()
        )
        ON CONFLICT (slug) DO NOTHING
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    if result.rows_affected() > 0 {
        tracing::info!("seeded demo announcement banner (ANNOUNCEMENTS_SEED_DEMO)");
    }
    Ok(())
}

// --- Helpers -------------------------------------------------------------------------------

fn announcement_from_row(row: sqlx::postgres::PgRow) -> Announcement {
    Announcement {
        slug: row.try_get("slug").unwrap_or_default(),
        title: row.try_get("title").unwrap_or_default(),
        body: row.try_get("body").unwrap_or_default(),
        banner_text: row.try_get("banner_text").unwrap_or(None),
        image_url: row.try_get("image_url").unwrap_or(None),
        published: row.try_get("published").unwrap_or(false),
        starts_at: row.try_get("starts_at").unwrap_or(None),
        ends_at: row.try_get("ends_at").unwrap_or(None),
        notified_at: row.try_get("notified_at").unwrap_or(None),
        created_at: row.try_get("created_at").unwrap_or(None),
        updated_at: row.try_get("updated_at").unwrap_or(None),
    }
}

fn sanitize_html(value: &str) -> String {
    Builder::default().clean(value).to_string()
}

/// Strips every tag rather than sanitizing them: the banner renders as plain text, so markup
/// arriving here is either a mistake or an attempt.
fn sanitize_banner_text(value: Option<String>) -> Result<Option<String>, AnnouncementError> {
    let Some(raw) = value else { return Ok(None) };
    let stripped = Builder::empty().clean(&raw).to_string();
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > BANNER_TEXT_MAX {
        return Err(AnnouncementError::Validation(format!(
            "banner text must be {BANNER_TEXT_MAX} characters or fewer"
        )));
    }
    Ok(Some(trimmed.to_string()))
}

/// Validate an optional banner image URL. Must be `https://` — the app's CSP is
/// `img-src 'self' data: https:`, so a plain-http URL would be silently blocked
/// by the browser and render as a broken image. Rejecting it here turns that
/// into an obvious save-time error instead. The value is a bare attribute, not
/// markup, so there's nothing to HTML-sanitize; we just bound the length.
fn sanitize_image_url(value: Option<String>) -> Result<Option<String>, AnnouncementError> {
    let Some(raw) = value else { return Ok(None) };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > IMAGE_URL_MAX {
        return Err(AnnouncementError::Validation(format!(
            "image URL must be {IMAGE_URL_MAX} characters or fewer"
        )));
    }
    if !trimmed.starts_with("https://") {
        return Err(AnnouncementError::Validation(
            "image URL must start with https:// (http images are blocked by the page's security policy)".into(),
        ));
    }
    Ok(Some(trimmed.to_string()))
}

/// Slugs are the localStorage dismissal key, so they have to be stable and URL-safe.
fn normalize_slug(value: &str) -> Result<String, AnnouncementError> {
    let slug = value.trim().to_lowercase();
    if slug.is_empty() {
        return Err(AnnouncementError::Validation("slug is required".into()));
    }
    if !slug
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AnnouncementError::Validation(
            "slug may only contain letters, numbers, hyphens and underscores".into(),
        ));
    }
    Ok(slug)
}

fn validate_window(
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
) -> Result<(), AnnouncementError> {
    if let (Some(start), Some(end)) = (starts_at, ends_at) {
        if end <= start {
            return Err(AnnouncementError::Validation(
                "ends_at must be after starts_at".into(),
            ));
        }
    }
    Ok(())
}

/// The inbox fan-out fires at save time and nothing re-checks it later, so it can only be
/// requested for an item that is live the moment it is saved. Notifying about a draft, or about a
/// post scheduled for next week, would send users to a page that does not show it. Reject the
/// combination loudly rather than dropping the request on the floor.
fn validate_notify(
    notify_inbox: bool,
    published: bool,
    starts_at: Option<DateTime<Utc>>,
) -> Result<(), AnnouncementError> {
    if !notify_inbox {
        return Ok(());
    }
    if !published {
        return Err(AnnouncementError::Validation(
            "cannot notify for an unpublished announcement".into(),
        ));
    }
    if starts_at.map(|s| s > Utc::now()).unwrap_or(false) {
        return Err(AnnouncementError::Validation(
            "cannot notify for a scheduled announcement: publish it first, then notify".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_text_is_stripped_to_plain_text() {
        let cleaned = sanitize_banner_text(Some("<b>Maintenance</b> tonight".into()))
            .unwrap()
            .unwrap();
        assert_eq!(cleaned, "Maintenance tonight");
    }

    #[test]
    fn banner_script_is_removed_entirely() {
        let cleaned = sanitize_banner_text(Some("<script>alert(1)</script>Hi".into()))
            .unwrap()
            .unwrap();
        assert_eq!(cleaned, "Hi");
    }

    #[test]
    fn blank_banner_text_becomes_none() {
        assert!(sanitize_banner_text(Some("   ".into())).unwrap().is_none());
        assert!(sanitize_banner_text(None).unwrap().is_none());
    }

    #[test]
    fn overlong_banner_text_is_rejected() {
        let long = "a".repeat(BANNER_TEXT_MAX + 1);
        assert!(matches!(
            sanitize_banner_text(Some(long)),
            Err(AnnouncementError::Validation(_))
        ));
    }

    #[test]
    fn slug_rejects_unsafe_characters() {
        assert!(normalize_slug("hello world").is_err());
        assert!(normalize_slug("../etc").is_err());
        assert!(normalize_slug("").is_err());
        assert_eq!(
            normalize_slug("  Launch-2026_Q3 ").unwrap(),
            "launch-2026_q3"
        );
    }

    fn sample(body: &str, banner: Option<&str>) -> Announcement {
        Announcement {
            slug: "s".into(),
            title: "Headline".into(),
            body: body.into(),
            banner_text: banner.map(str::to_string),
            image_url: None,
            published: true,
            starts_at: None,
            ends_at: None,
            notified_at: None,
            created_at: None,
            updated_at: None,
        }
    }

    #[test]
    fn image_url_requires_https() {
        // http is blocked by the page CSP, so reject it at save time rather than
        // storing a URL that will silently render as a broken image.
        assert!(sanitize_image_url(Some("http://x.com/a.png".into())).is_err());
        assert!(sanitize_image_url(Some("javascript:alert(1)".into())).is_err());
        assert_eq!(
            sanitize_image_url(Some("  https://cdn.x.com/logo.png  ".into())).unwrap(),
            Some("https://cdn.x.com/logo.png".into())
        );
    }

    #[test]
    fn image_url_empty_is_none() {
        assert_eq!(sanitize_image_url(None).unwrap(), None);
        assert_eq!(sanitize_image_url(Some("   ".into())).unwrap(), None);
    }

    #[test]
    fn inbox_message_strips_html_and_collapses_whitespace() {
        let item = sample("<p>Shipped   <b>faster</b>\n fills</p>", None);
        assert_eq!(inbox_message(&item), "Shipped faster fills");
    }

    #[test]
    fn inbox_message_falls_back_to_banner_then_headline() {
        assert_eq!(
            inbox_message(&sample("", Some("Banner line"))),
            "Banner line"
        );
        assert_eq!(inbox_message(&sample("", None)), "Headline");
        // Markup that sanitizes down to nothing must not produce an empty inbox row.
        assert_eq!(
            inbox_message(&sample("<script>x()</script>", None)),
            "Headline"
        );
    }

    #[test]
    fn notify_requires_a_published_item() {
        assert!(validate_notify(true, false, None).is_err());
        assert!(validate_notify(true, true, None).is_ok());
    }

    #[test]
    fn notify_rejects_a_future_dated_item_but_allows_a_past_one() {
        let future = Utc::now() + chrono::Duration::days(2);
        let past = Utc::now() - chrono::Duration::hours(1);
        assert!(validate_notify(true, true, Some(future)).is_err());
        assert!(validate_notify(true, true, Some(past)).is_ok());
    }

    #[test]
    fn notify_unchecked_never_validates() {
        // A draft scheduled for the future is fine to save; it just cannot notify.
        let future = Utc::now() + chrono::Duration::days(2);
        assert!(validate_notify(false, false, Some(future)).is_ok());
    }

    #[test]
    fn is_live_now_ignores_ends_at() {
        let mut item = sample("", None);
        item.ends_at = Some(Utc::now() - chrono::Duration::hours(1));
        // Banner expired, but the news item is still live.
        assert!(item.is_live_now());

        item.published = false;
        assert!(!item.is_live_now());
    }

    #[test]
    fn window_must_not_end_before_it_starts() {
        let start = Utc::now();
        let end = start - chrono::Duration::hours(1);
        assert!(validate_window(Some(start), Some(end)).is_err());
        assert!(validate_window(Some(start), Some(start + chrono::Duration::hours(1))).is_ok());
        assert!(validate_window(None, None).is_ok());
        assert!(validate_window(Some(start), None).is_ok());
    }
}
