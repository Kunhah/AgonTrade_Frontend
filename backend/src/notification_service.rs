use std::{env, sync::Arc, time::Duration};

use axum::{
    Extension,
    extract::{Json, Query},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use chrono::{DateTime, Datelike, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use thiserror::Error;
use tokio::time::sleep;
use uuid::Uuid;

use crate::{
    auth::{AuthService, UserIdentity},
    email_service::{EmailService, TrialEmailDay},
    event_bus::{EventBus, EventEnvelope},
    shared::postgres,
};

#[derive(Debug, Error)]
pub enum NotificationError {
    #[error("database error: {0}")]
    Database(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("delivery error: {0}")]
    Delivery(String),
    #[error("unauthorized")]
    Unauthorized,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationPreferences {
    pub email_enabled: bool,
    pub telegram_enabled: bool,
    pub telegram_chat_id: Option<String>,
    pub discord_enabled: bool,
    pub discord_webhook_url: Option<String>,
    pub trial_notifications: bool,
    pub upgrade_notifications: bool,
    pub incident_notifications: bool,
    pub support_notifications: bool,
    pub bot_alert_notifications: bool,
    /// Bot lifecycle events (started / stopped / warmup complete / error).
    pub bot_lifecycle_notifications: bool,
    /// Realized-equity drawdown warnings.
    pub drawdown_notifications: bool,
    /// Master toggle for user-defined price-alert deliveries.
    pub price_alert_notifications: bool,
    pub pnl_gain_threshold_pct: Option<f64>,
    pub pnl_loss_threshold_pct: Option<f64>,
    /// Peak-to-trough realized-PnL drawdown (percent) that triggers a warning.
    /// `None` falls back to `DEFAULT_DRAWDOWN_THRESHOLD_PCT`.
    pub drawdown_threshold_pct: Option<f64>,
    /// Scheduled performance report cadence: `off` | `daily` | `weekly`.
    pub report_frequency: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateNotificationPreferencesRequest {
    pub email_enabled: Option<bool>,
    pub telegram_enabled: Option<bool>,
    pub telegram_chat_id: Option<String>,
    pub discord_enabled: Option<bool>,
    pub discord_webhook_url: Option<String>,
    pub trial_notifications: Option<bool>,
    pub upgrade_notifications: Option<bool>,
    pub incident_notifications: Option<bool>,
    pub support_notifications: Option<bool>,
    pub bot_alert_notifications: Option<bool>,
    pub bot_lifecycle_notifications: Option<bool>,
    pub drawdown_notifications: Option<bool>,
    pub price_alert_notifications: Option<bool>,
    pub pnl_gain_threshold_pct: Option<f64>,
    pub pnl_loss_threshold_pct: Option<f64>,
    pub drawdown_threshold_pct: Option<f64>,
    pub report_frequency: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotificationHistoryItem {
    pub id: Uuid,
    pub event_type: String,
    pub category: String,
    pub channel: String,
    pub severity: String,
    pub subject: String,
    pub message: String,
    pub status: String,
    pub provider_message_id: Option<String>,
    pub error_message: Option<String>,
    pub metadata: Value,
    pub created_at: DateTime<Utc>,
    pub delivered_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncidentRecord {
    pub id: Uuid,
    pub title: String,
    pub message: String,
    pub severity: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct NotificationTestRequest {
    pub title: Option<String>,
    pub message: Option<String>,
    pub channels: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct AdminBroadcastRequest {
    pub event_type: Option<String>,
    pub category: String,
    pub severity: Option<String>,
    pub title: String,
    pub message: String,
    pub action_url: Option<String>,
    pub channels: Option<Vec<String>>,
    /// Segment target: deliver to every active user at or above this tier. Used
    /// only when no explicit recipients (`user_ids`/`user_emails`/`usernames`)
    /// are supplied. `None` here with no explicit recipients = all active users.
    pub tier_at_least: Option<i32>,
    /// Explicit recipients by raw user id. Combined (union, de-duplicated) with
    /// `user_emails` and `usernames` when any are present.
    pub user_ids: Option<Vec<Uuid>>,
    /// Explicit recipients by email (case-insensitive).
    pub user_emails: Option<Vec<String>>,
    /// Explicit recipients by username (case-insensitive).
    pub usernames: Option<Vec<String>>,
}

impl AdminBroadcastRequest {
    /// True when the admin pinned explicit recipients rather than a segment.
    fn has_explicit_targets(&self) -> bool {
        self.user_ids.as_ref().is_some_and(|v| !v.is_empty())
            || self.user_emails.as_ref().is_some_and(|v| !v.is_empty())
            || self.usernames.as_ref().is_some_and(|v| !v.is_empty())
    }
}

#[derive(Debug, Deserialize)]
pub struct AdminIncidentRequest {
    pub title: String,
    pub message: String,
    pub severity: Option<String>,
    pub status: Option<String>,
    pub broadcast: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct InboxItem {
    pub id: Uuid,
    pub event_type: String,
    pub category: String,
    pub severity: String,
    pub title: String,
    pub message: String,
    pub action_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub read: bool,
}

#[derive(Debug, Serialize)]
pub struct InboxResponse {
    pub items: Vec<InboxItem>,
    pub unread_count: i64,
}

#[derive(Debug, Default, Deserialize)]
pub struct InboxReadRequest {
    /// Specific entries to mark read. Omit (or empty) to mark everything read.
    #[serde(default)]
    pub ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Clone)]
pub struct NotificationService {
    pool: PgPool,
    client: Client,
    telegram_bot_token: Option<String>,
}

#[derive(Debug, Clone)]
struct NotificationTarget {
    user_id: Uuid,
    username: String,
    email: String,
    tier: i32,
    prefs: NotificationPreferences,
}

#[derive(Debug, Clone)]
struct NotificationEvent {
    event_type: String,
    category: String,
    severity: String,
    title: String,
    message: String,
    action_url: Option<String>,
    metadata: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceAlert {
    pub id: Uuid,
    pub symbol: String,
    pub direction: String,
    pub target_price: f64,
    pub note: Option<String>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub triggered_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePriceAlertRequest {
    pub symbol: String,
    /// `above` or `below`.
    pub direction: String,
    pub target_price: f64,
    pub note: Option<String>,
}

impl NotificationService {
    pub async fn new_from_env() -> Result<Self, NotificationError> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env().map_err(|_| {
            NotificationError::Validation(
                "POSTGRES_DATABASE_URL or DATABASE_URL must be set".into(),
            )
        })?;
        let pool = postgres::connect(&database_url, 1, 10)
            .await
            .map_err(|e| NotificationError::Database(e.to_string()))?;
        initialize_schema(&pool).await?;
        let telegram_bot_token = env::var("TELEGRAM_NOTIFICATION_BOT_TOKEN")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                env::var("TELOXIDE_TOKEN")
                    .ok()
                    .filter(|value| !value.trim().is_empty())
            });
        Ok(Self {
            pool,
            client: Client::new(),
            telegram_bot_token,
        })
    }

    pub async fn get_preferences(
        &self,
        user_id: Uuid,
    ) -> Result<NotificationPreferences, NotificationError> {
        self.ensure_preferences(user_id).await?;
        let row = sqlx::query(
            r#"
            SELECT email_enabled, telegram_enabled, telegram_chat_id,
                   discord_enabled, discord_webhook_url, trial_notifications,
                   upgrade_notifications, incident_notifications, support_notifications,
                   bot_alert_notifications, bot_lifecycle_notifications, drawdown_notifications,
                   price_alert_notifications, pnl_gain_threshold_pct, pnl_loss_threshold_pct,
                   drawdown_threshold_pct, report_frequency, updated_at
            FROM notification_preferences
            WHERE user_id = $1
            "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(map_preferences_row(&row))
    }

    pub async fn update_preferences(
        &self,
        user_id: Uuid,
        patch: UpdateNotificationPreferencesRequest,
    ) -> Result<NotificationPreferences, NotificationError> {
        self.ensure_preferences(user_id).await?;
        let current = self.get_preferences(user_id).await?;
        let telegram_chat_id = patch
            .telegram_chat_id
            .map(|value| normalize_optional_string(Some(value)))
            .unwrap_or(current.telegram_chat_id.clone());
        let discord_webhook_url = patch
            .discord_webhook_url
            .map(|value| normalize_optional_string(Some(value)))
            .unwrap_or(current.discord_webhook_url.clone());
        let next_gain_threshold = patch
            .pnl_gain_threshold_pct
            .or(current.pnl_gain_threshold_pct)
            .filter(|value| value.is_finite() && *value >= 0.0);
        let next_loss_threshold = patch
            .pnl_loss_threshold_pct
            .or(current.pnl_loss_threshold_pct)
            .filter(|value| value.is_finite() && *value >= 0.0);
        let next_drawdown_threshold = patch
            .drawdown_threshold_pct
            .or(current.drawdown_threshold_pct)
            .filter(|value| value.is_finite() && *value > 0.0);
        let report_frequency = patch
            .report_frequency
            .map(|value| normalize_report_frequency(&value))
            .unwrap_or(current.report_frequency.clone());

        sqlx::query(
            r#"
            UPDATE notification_preferences
            SET email_enabled = $1,
                telegram_enabled = $2,
                telegram_chat_id = $3,
                discord_enabled = $4,
                discord_webhook_url = $5,
                trial_notifications = $6,
                upgrade_notifications = $7,
                incident_notifications = $8,
                support_notifications = $9,
                bot_alert_notifications = $10,
                bot_lifecycle_notifications = $11,
                drawdown_notifications = $12,
                price_alert_notifications = $13,
                pnl_gain_threshold_pct = $14,
                pnl_loss_threshold_pct = $15,
                drawdown_threshold_pct = $16,
                report_frequency = $17,
                updated_at = NOW()
            WHERE user_id = $18
            "#,
        )
        .bind(patch.email_enabled.unwrap_or(current.email_enabled))
        .bind(patch.telegram_enabled.unwrap_or(current.telegram_enabled))
        .bind(telegram_chat_id)
        .bind(patch.discord_enabled.unwrap_or(current.discord_enabled))
        .bind(discord_webhook_url)
        .bind(
            patch
                .trial_notifications
                .unwrap_or(current.trial_notifications),
        )
        .bind(
            patch
                .upgrade_notifications
                .unwrap_or(current.upgrade_notifications),
        )
        .bind(
            patch
                .incident_notifications
                .unwrap_or(current.incident_notifications),
        )
        .bind(
            patch
                .support_notifications
                .unwrap_or(current.support_notifications),
        )
        .bind(
            patch
                .bot_alert_notifications
                .unwrap_or(current.bot_alert_notifications),
        )
        .bind(
            patch
                .bot_lifecycle_notifications
                .unwrap_or(current.bot_lifecycle_notifications),
        )
        .bind(
            patch
                .drawdown_notifications
                .unwrap_or(current.drawdown_notifications),
        )
        .bind(
            patch
                .price_alert_notifications
                .unwrap_or(current.price_alert_notifications),
        )
        .bind(next_gain_threshold)
        .bind(next_loss_threshold)
        .bind(next_drawdown_threshold)
        .bind(report_frequency)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        self.get_preferences(user_id).await
    }

    pub async fn list_history(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> Result<Vec<NotificationHistoryItem>, NotificationError> {
        let rows = sqlx::query(
            r#"
            SELECT id, event_type, category, channel, severity, subject, message, status,
                   provider_message_id, error_message, metadata, created_at, delivered_at
            FROM notification_deliveries
            WHERE user_id = $1
            ORDER BY created_at DESC
            LIMIT $2
            "#,
        )
        .bind(user_id)
        .bind(limit.clamp(1, 100))
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        Ok(rows.into_iter().map(map_delivery_row).collect())
    }

    pub async fn list_incidents(&self) -> Result<Vec<IncidentRecord>, NotificationError> {
        let rows = sqlx::query(
            r#"
            SELECT id, title, message, severity, status, created_at, updated_at, resolved_at
            FROM notification_incidents
            ORDER BY created_at DESC
            LIMIT 50
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(map_incident_row).collect())
    }

    pub async fn send_test_notification(
        &self,
        user: &UserIdentity,
        email_service: &EmailService,
        payload: NotificationTestRequest,
    ) -> Result<(), NotificationError> {
        let event = NotificationEvent {
            event_type: "test_notification".to_string(),
            category: "support".to_string(),
            severity: "info".to_string(),
            title: payload
                .title
                .unwrap_or_else(|| "EpochalQuant notification test".to_string()),
            message: payload.message.unwrap_or_else(|| {
                "This is a test message from your notification center.".to_string()
            }),
            action_url: None,
            metadata: json!({ "kind": "test" }),
        };
        self.notify_user_by_id(
            user.user_id,
            Some(payload.channels.unwrap_or_default()),
            &event,
            email_service,
        )
        .await
    }

    pub async fn notify_trial_started_by_email(
        &self,
        email: &str,
        username_hint: Option<&str>,
        trial_ends_at: Option<DateTime<Utc>>,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let Some(target) = self.lookup_target_by_email(email).await? else {
            return Ok(());
        };
        let message = if let Some(ends_at) = trial_ends_at {
            format!(
                "Your free trial is active. Launch a bot, track performance, and review the workspace before {}.",
                ends_at.format("%Y-%m-%d %H:%M UTC")
            )
        } else {
            "Your free trial is active. Launch a bot and validate your setup quickly.".to_string()
        };
        let event = NotificationEvent {
            event_type: "trial_started".to_string(),
            category: "trial".to_string(),
            severity: "info".to_string(),
            title: format!(
                "Trial activated for {}",
                username_hint.unwrap_or(target.username.as_str())
            ),
            message,
            action_url: Some("/en-us/dashboard".to_string()),
            metadata: json!({ "kind": "trial_started" }),
        };
        self.notify_target(target, None, &event, email_service)
            .await
    }

    pub async fn notify_plan_upgraded_by_email(
        &self,
        email: &str,
        tier_name: &str,
        billing_period: &str,
        amount_cents: Option<i64>,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let Some(target) = self.lookup_target_by_email(email).await? else {
            return Ok(());
        };
        let amount = amount_cents
            .map(|value| format!("${:.2}", value as f64 / 100.0))
            .unwrap_or_else(|| "your new billing amount".to_string());
        let event = NotificationEvent {
            event_type: "plan_upgraded".to_string(),
            category: "upgrade".to_string(),
            severity: "success".to_string(),
            title: format!("Plan upgraded to {}", tier_name),
            message: format!(
                "Your workspace is now on the {} plan with {} billing. Charge recorded: {}.",
                tier_name, billing_period, amount
            ),
            action_url: Some("/en-us/profile".to_string()),
            metadata: json!({
                "tier_name": tier_name,
                "billing_period": billing_period,
                "amount_cents": amount_cents,
            }),
        };
        self.notify_target(target, None, &event, email_service)
            .await
    }

    pub async fn create_incident(
        &self,
        author: &UserIdentity,
        payload: AdminIncidentRequest,
        email_service: &EmailService,
    ) -> Result<IncidentRecord, NotificationError> {
        let id = Uuid::new_v4();
        let severity = payload.severity.unwrap_or_else(|| "warning".to_string());
        let status = payload
            .status
            .unwrap_or_else(|| "investigating".to_string());
        let resolved_at = if status.eq_ignore_ascii_case("resolved") {
            Some(Utc::now())
        } else {
            None
        };
        let row = sqlx::query(
            r#"
            INSERT INTO notification_incidents (id, title, message, severity, status, created_by, resolved_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id, title, message, severity, status, created_at, updated_at, resolved_at
            "#,
        )
        .bind(id)
        .bind(payload.title)
        .bind(payload.message)
        .bind(severity)
        .bind(status)
        .bind(author.user_id)
        .bind(resolved_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        let incident = map_incident_row(row);

        if payload.broadcast.unwrap_or(true) {
            let event = NotificationEvent {
                event_type: format!("incident:{}", incident.id),
                category: "incident".to_string(),
                severity: incident.severity.clone(),
                title: incident.title.clone(),
                message: incident.message.clone(),
                action_url: Some("/en-us/profile".to_string()),
                metadata: json!({ "incident_id": incident.id, "status": incident.status }),
            };
            self.broadcast(&event, None, None, email_service).await?;
        }

        Ok(incident)
    }

    pub async fn broadcast_admin_message(
        &self,
        payload: AdminBroadcastRequest,
        email_service: &EmailService,
    ) -> Result<usize, NotificationError> {
        if payload.title.trim().is_empty() || payload.message.trim().is_empty() {
            return Err(NotificationError::Validation(
                "Notification title and message are required".into(),
            ));
        }

        let explicit = payload.has_explicit_targets();
        let channels = payload.channels.clone();
        let tier_at_least = payload.tier_at_least;
        let event = NotificationEvent {
            event_type: payload
                .event_type
                .clone()
                .unwrap_or_else(|| format!("broadcast:{}", Uuid::new_v4())),
            category: payload.category.clone(),
            severity: payload
                .severity
                .clone()
                .unwrap_or_else(|| "info".to_string()),
            title: payload.title.clone(),
            message: payload.message.clone(),
            action_url: payload.action_url.clone(),
            metadata: json!({ "kind": "admin_broadcast" }),
        };

        // Explicit recipients (by id / email / username) take precedence over the
        // tier segment. When none are supplied we fall back to the segment
        // broadcast (tier_at_least = None means every active user).
        if explicit {
            let target_ids = self.resolve_explicit_target_ids(&payload).await?;
            let mut sent = 0usize;
            for user_id in target_ids {
                if self
                    .notify_user_by_id(user_id, channels.clone(), &event, email_service)
                    .await
                    .is_ok()
                {
                    sent += 1;
                }
            }
            return Ok(sent);
        }

        self.broadcast(&event, channels, tier_at_least, email_service)
            .await
    }

    /// Resolve the union of explicit recipients (ids + emails + usernames) to a
    /// de-duplicated set of existing, active user ids. Unknown handles are
    /// silently skipped so a single bad address doesn't fail the whole send.
    async fn resolve_explicit_target_ids(
        &self,
        payload: &AdminBroadcastRequest,
    ) -> Result<Vec<Uuid>, NotificationError> {
        let mut seen = std::collections::HashSet::new();
        let mut ordered = Vec::new();

        let mut push = |id: Uuid, ordered: &mut Vec<Uuid>| {
            if seen.insert(id) {
                ordered.push(id);
            }
        };

        if let Some(ids) = &payload.user_ids {
            let rows = sqlx::query("SELECT id FROM users WHERE id = ANY($1) AND is_active = TRUE")
                .bind(ids)
                .fetch_all(&self.pool)
                .await
                .map_err(|e| NotificationError::Database(e.to_string()))?;
            for row in rows {
                push(row.try_get("id").map_err(db_err)?, &mut ordered);
            }
        }

        if let Some(emails) = &payload.user_emails {
            let normalized: Vec<String> = emails
                .iter()
                .map(|e| e.trim().to_lowercase())
                .filter(|e| !e.is_empty())
                .collect();
            if !normalized.is_empty() {
                let rows = sqlx::query(
                    "SELECT id FROM users WHERE lower(email) = ANY($1) AND is_active = TRUE",
                )
                .bind(&normalized)
                .fetch_all(&self.pool)
                .await
                .map_err(|e| NotificationError::Database(e.to_string()))?;
                for row in rows {
                    push(row.try_get("id").map_err(db_err)?, &mut ordered);
                }
            }
        }

        if let Some(usernames) = &payload.usernames {
            let normalized: Vec<String> = usernames
                .iter()
                .map(|u| u.trim().to_lowercase())
                .filter(|u| !u.is_empty())
                .collect();
            if !normalized.is_empty() {
                let rows = sqlx::query(
                    "SELECT id FROM users WHERE lower(username) = ANY($1) AND is_active = TRUE",
                )
                .bind(&normalized)
                .fetch_all(&self.pool)
                .await
                .map_err(|e| NotificationError::Database(e.to_string()))?;
                for row in rows {
                    push(row.try_get("id").map_err(db_err)?, &mut ordered);
                }
            }
        }

        Ok(ordered)
    }

    pub async fn run_trial_nudge_worker(self: Arc<Self>, email_service: Arc<EmailService>) {
        loop {
            if let Err(err) = self.dispatch_due_trial_nudges(email_service.as_ref()).await {
                tracing::warn!("trial nudge worker failed: {}", err);
            }
            sleep(Duration::from_secs(60 * 60 * 6)).await;
        }
    }

    pub async fn run_bot_event_worker(self: Arc<Self>, email_service: Arc<EmailService>) {
        loop {
            if let Err(err) = self.dispatch_bot_events(email_service.as_ref()).await {
                tracing::warn!("bot notification worker failed: {}", err);
            }
            sleep(Duration::from_secs(45)).await;
        }
    }

    pub async fn run_bot_event_stream_worker(
        self: Arc<Self>,
        event_bus: EventBus,
        email_service: Arc<EmailService>,
    ) {
        loop {
            if let Err(err) = event_bus.ensure_group().await {
                tracing::warn!("bot event stream group setup failed: {}", err);
                sleep(Duration::from_secs(5)).await;
                continue;
            }

            match event_bus.read(25, 5_000).await {
                Ok(events) => {
                    for event in events {
                        let stream_id = event.stream_id.clone();
                        match self
                            .dispatch_stream_bot_event(event.envelope, email_service.as_ref())
                            .await
                        {
                            Ok(()) => {
                                if let Err(err) = event_bus.ack(&stream_id).await {
                                    tracing::warn!(
                                        "failed to ack bot event stream entry {}: {}",
                                        stream_id,
                                        err
                                    );
                                }
                            }
                            Err(err) => {
                                tracing::warn!(
                                    "bot event stream entry {} failed delivery: {}",
                                    stream_id,
                                    err
                                );
                            }
                        }
                    }
                }
                Err(err) => {
                    tracing::warn!("bot event stream read failed: {}", err);
                    sleep(Duration::from_secs(5)).await;
                }
            }
        }
    }

    async fn dispatch_stream_bot_event(
        &self,
        envelope: EventEnvelope,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        match envelope.event_type.as_str() {
            "order.lifecycle_changed" => {
                self.dispatch_stream_order_lifecycle_event(envelope, email_service)
                    .await
            }
            "audit.event_recorded" => {
                self.dispatch_stream_audit_event(envelope, email_service)
                    .await
            }
            "order.executed" => {
                self.dispatch_stream_order_executed_event(envelope, email_service)
                    .await
            }
            "order.failed" => {
                self.dispatch_stream_order_failed_event(envelope, email_service)
                    .await
            }
            "subscription.expired" => {
                self.dispatch_stream_subscription_expired_event(envelope, email_service)
                    .await
            }
            _ => Ok(()),
        }
    }

    /// `order.executed` → a "Trade executed" alert. Only entries (`side = buy`)
    /// notify here; exits are already covered by the `audit.event_recorded`
    /// (`trade.sell`) handler, so this avoids a duplicate on the closing leg.
    async fn dispatch_stream_order_executed_event(
        &self,
        envelope: EventEnvelope,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let Some(user_id) = envelope.user_id else {
            return Ok(());
        };
        let side = envelope
            .payload
            .get("side")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_lowercase();
        if !matches!(side.as_str(), "buy" | "long" | "open") {
            return Ok(());
        }
        let Some(target) = self.lookup_target_by_id(user_id).await? else {
            return Ok(());
        };
        if !target.prefs.bot_alert_notifications {
            return Ok(());
        }

        let event_key = format!("order_executed:{}", envelope.event_id);
        if self.has_event_delivery(user_id, &event_key).await? {
            return Ok(());
        }
        let symbol = envelope
            .payload
            .get("symbol")
            .and_then(|v| v.as_str())
            .unwrap_or("--");
        let event = NotificationEvent {
            event_type: event_key,
            category: "bot_alert".to_string(),
            severity: "success".to_string(),
            title: format!("Trade executed: {symbol}"),
            message: format!("A position was opened for {symbol}."),
            action_url: Some("/en-us/dashboard".to_string()),
            metadata: envelope.payload.clone(),
        };
        self.notify_target(target, None, &event, email_service)
            .await
    }

    /// `order.failed` → a "Trade failed" alert (the direct executor failure,
    /// distinct from lifecycle `rejected/cancelled/expired`).
    async fn dispatch_stream_order_failed_event(
        &self,
        envelope: EventEnvelope,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let Some(user_id) = envelope.user_id else {
            return Ok(());
        };
        let Some(target) = self.lookup_target_by_id(user_id).await? else {
            return Ok(());
        };
        if !target.prefs.bot_alert_notifications {
            return Ok(());
        }
        let event_key = format!("order_failed:{}", envelope.event_id);
        if self.has_event_delivery(user_id, &event_key).await? {
            return Ok(());
        }
        let symbol = envelope
            .payload
            .get("symbol")
            .and_then(|v| v.as_str())
            .unwrap_or("--");
        let reason = envelope
            .payload
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("No additional detail was provided.");
        let event = NotificationEvent {
            event_type: event_key,
            category: "bot_alert".to_string(),
            severity: "error".to_string(),
            title: format!("Trade failed: {symbol}"),
            message: format!("A trade for {symbol} could not be executed. {reason}"),
            action_url: Some("/en-us/dashboard".to_string()),
            metadata: envelope.payload.clone(),
        };
        self.notify_target(target, None, &event, email_service)
            .await
    }

    /// `subscription.expired` → a billing alert that the plan lapsed back to the
    /// free tier. Gated on the user's `upgrade_notifications` preference.
    async fn dispatch_stream_subscription_expired_event(
        &self,
        envelope: EventEnvelope,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let Some(user_id) = envelope.user_id else {
            return Ok(());
        };
        let Some(target) = self.lookup_target_by_id(user_id).await? else {
            return Ok(());
        };
        if !target.prefs.upgrade_notifications {
            return Ok(());
        }
        let event_key = format!("subscription_expired:{}", envelope.event_id);
        if self.has_event_delivery(user_id, &event_key).await? {
            return Ok(());
        }
        let event = NotificationEvent {
            event_type: event_key,
            category: "upgrade".to_string(),
            severity: "warning".to_string(),
            title: "Your subscription has expired".to_string(),
            message:
                "Your plan lapsed and your account was moved to the free tier. Renew any time to restore your previous limits."
                    .to_string(),
            action_url: Some("/en-us/pricing".to_string()),
            metadata: envelope.payload.clone(),
        };
        self.notify_target(target, None, &event, email_service)
            .await
    }

    async fn dispatch_stream_order_lifecycle_event(
        &self,
        envelope: EventEnvelope,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let Some(user_id) = envelope.user_id else {
            return Ok(());
        };
        let status = envelope
            .payload
            .get("status")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if !matches!(status, "rejected" | "failed" | "cancelled" | "expired") {
            return Ok(());
        }

        let event_key = format!("order_failure:{}", envelope.event_id);
        if self.has_event_delivery(user_id, &event_key).await? {
            return Ok(());
        }

        let metadata = envelope
            .payload
            .get("metadata")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let symbol = metadata
            .get("symbol")
            .and_then(|value| value.as_str())
            .unwrap_or("--");
        let bot_id = metadata
            .get("bot_id")
            .and_then(|value| value.as_str())
            .unwrap_or("--");
        let order_id = envelope
            .payload
            .get("order_id")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let reason = envelope
            .payload
            .get("reason")
            .and_then(|value| value.as_str())
            .unwrap_or("No additional reason was provided.");

        let event = NotificationEvent {
            event_type: event_key,
            category: "bot_alert".to_string(),
            severity: "error".to_string(),
            title: format!("Order failed for {}", symbol),
            message: format!(
                "Bot {} recorded a {} lifecycle event on order {}. {}",
                bot_id, status, order_id, reason
            ),
            action_url: Some("/en-us/dashboard".to_string()),
            metadata,
        };
        self.notify_user_by_id(user_id, None, &event, email_service)
            .await
    }

    async fn dispatch_stream_audit_event(
        &self,
        envelope: EventEnvelope,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let Some(user_id) = envelope.user_id else {
            return Ok(());
        };
        let action = envelope
            .payload
            .get("action")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if action != "trade.sell" {
            return Ok(());
        }
        let Some(target) = self.lookup_target_by_id(user_id).await? else {
            return Ok(());
        };
        if !target.prefs.bot_alert_notifications {
            return Ok(());
        }

        let metadata = envelope
            .payload
            .get("metadata")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let profit_loss = metadata
            .get("net_profit_loss")
            .and_then(parse_decimalish)
            .unwrap_or(0.0);
        let total_amount = metadata
            .get("total_amount")
            .and_then(parse_decimalish)
            .unwrap_or(0.0);
        let pnl_pct = if total_amount.abs() > f64::EPSILON {
            (profit_loss / total_amount) * 100.0
        } else {
            0.0
        };
        let symbol = metadata
            .get("symbol")
            .and_then(|value| value.as_str())
            .unwrap_or("--");
        let trade_id = metadata
            .get("trade_id")
            .and_then(|value| value.as_str())
            .unwrap_or("--");
        let explicit_exit = metadata
            .get("exit_reason")
            .and_then(|value| value.as_str())
            .or_else(|| metadata.get("exit_event").and_then(|value| value.as_str()))
            .and_then(notification_exit_alert);

        if let Some(exit_alert) = explicit_exit {
            let event_key = format!("{}:{}", exit_alert.event_key_prefix, envelope.event_id);
            if !self.has_event_delivery(user_id, &event_key).await? {
                let event = NotificationEvent {
                    event_type: event_key,
                    category: "bot_alert".to_string(),
                    severity: exit_alert.severity.to_string(),
                    title: format!("{} on {}", exit_alert.title_prefix, symbol),
                    message: format!(
                        "Trade {} closed because {}. Realized P/L: {:.4} ({:.2}%).",
                        trade_id, exit_alert.message_reason, profit_loss, pnl_pct
                    ),
                    action_url: Some("/en-us/dashboard".to_string()),
                    metadata: metadata.clone(),
                };
                self.notify_target(target.clone(), None, &event, email_service)
                    .await?;
            }
        }

        if explicit_exit.is_none() && profit_loss < 0.0 {
            let event_key = format!("loss_exit:{}", envelope.event_id);
            if !self.has_event_delivery(user_id, &event_key).await? {
                let event = NotificationEvent {
                    event_type: event_key,
                    category: "bot_alert".to_string(),
                    severity: "warning".to_string(),
                    title: format!("Loss exit on {}", symbol),
                    message: format!(
                        "Trade {} closed with a realized loss of {:.4} ({:.2}%). This may reflect a stop-loss or defensive exit.",
                        trade_id, profit_loss, pnl_pct
                    ),
                    action_url: Some("/en-us/dashboard".to_string()),
                    metadata: metadata.clone(),
                };
                self.notify_target(target.clone(), None, &event, email_service)
                    .await?;
            }
        }

        if let Some(threshold) = target.prefs.pnl_gain_threshold_pct {
            let event_key = format!("pnl_gain:{}", envelope.event_id);
            if pnl_pct >= threshold && !self.has_event_delivery(user_id, &event_key).await? {
                let event = NotificationEvent {
                    event_type: event_key,
                    category: "bot_alert".to_string(),
                    severity: "success".to_string(),
                    title: format!("PnL gain threshold reached on {}", symbol),
                    message: format!(
                        "Trade {} realized {:.4} profit ({:.2}%), crossing your gain threshold of {:.2}%.",
                        trade_id, profit_loss, pnl_pct, threshold
                    ),
                    action_url: Some("/en-us/dashboard".to_string()),
                    metadata: metadata.clone(),
                };
                self.notify_target(target.clone(), None, &event, email_service)
                    .await?;
            }
        }

        if let Some(threshold) = target.prefs.pnl_loss_threshold_pct {
            let event_key = format!("pnl_loss:{}", envelope.event_id);
            if pnl_pct <= -threshold && !self.has_event_delivery(user_id, &event_key).await? {
                let event = NotificationEvent {
                    event_type: event_key,
                    category: "bot_alert".to_string(),
                    severity: "warning".to_string(),
                    title: format!("PnL loss threshold reached on {}", symbol),
                    message: format!(
                        "Trade {} realized {:.4} profit/loss ({:.2}%), crossing your loss threshold of -{:.2}%.",
                        trade_id, profit_loss, pnl_pct, threshold
                    ),
                    action_url: Some("/en-us/dashboard".to_string()),
                    metadata,
                };
                self.notify_target(target, None, &event, email_service)
                    .await?;
            }
        }

        Ok(())
    }

    async fn dispatch_due_trial_nudges(
        &self,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let rows = sqlx::query(
            r#"
            SELECT u.id, u.username, u.email, u.tier, ut.started_at, ut.ends_at
            FROM user_trials ut
            JOIN users u ON u.id = ut.user_id
            WHERE ut.converted_at IS NULL
              AND ut.ends_at > NOW()
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        for row in rows {
            let user_id: Uuid = row.try_get("id").map_err(db_err)?;
            let username: String = row.try_get("username").map_err(db_err)?;
            let email: String = row.try_get("email").map_err(db_err)?;
            let tier: i32 = row.try_get("tier").map_err(db_err)?;
            let started_at: DateTime<Utc> = row.try_get("started_at").map_err(db_err)?;
            let elapsed_days = (Utc::now().date_naive() - started_at.date_naive()).num_days();
            let Some(day) = trial_nudge_day(elapsed_days) else {
                continue;
            };
            let event_type = format!("trial_nudge_day_{}", elapsed_days);
            if self.has_event_delivery(user_id, &event_type).await? {
                continue;
            }
            let target = NotificationTarget {
                user_id,
                username,
                email,
                tier,
                prefs: self.get_preferences(user_id).await?,
            };
            let event = NotificationEvent {
                event_type,
                category: "trial".to_string(),
                severity: "info".to_string(),
                title: "Trial reminder".to_string(),
                message: match elapsed_days {
                    1 => "Your trial is live. Keep momentum and launch your first monitored strategy.".to_string(),
                    3 => "Use the middle of the trial to tune risk controls and check reports.".to_string(),
                    5 => "Your trial window is narrowing. Review plan limits and lock in the setup you want to keep.".to_string(),
                    _ => "Your trial ends soon. Upgrade before the trial expires to avoid interruptions.".to_string(),
                },
                action_url: Some("/en-us/profile".to_string()),
                metadata: json!({ "day": elapsed_days }),
            };
            self.notify_target(target.clone(), None, &event, email_service)
                .await?;
            if target.prefs.email_enabled && target.prefs.trial_notifications {
                if let Err(err) = email_service
                    .send_trial_sequence_email(&target.email, &target.username, day)
                    .await
                {
                    tracing::warn!("trial nudge email failed for {}: {}", target.email, err);
                }
            }
        }

        Ok(())
    }

    async fn dispatch_bot_events(
        &self,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let lifecycle_rows = sqlx::query(
            r#"
            SELECT user_id, order_id, event_id, status, reason, metadata
            FROM order_lifecycle_events
            WHERE created_at >= NOW() - INTERVAL '20 minutes'
            ORDER BY created_at DESC
            LIMIT 250
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        for row in lifecycle_rows {
            let user_id: Uuid = row.try_get("user_id").map_err(db_err)?;
            let event_id: Uuid = row.try_get("event_id").map_err(db_err)?;
            let status: String = row.try_get("status").map_err(db_err)?;
            if !matches!(
                status.as_str(),
                "rejected" | "failed" | "cancelled" | "expired"
            ) {
                continue;
            }

            let event_key = format!("order_failure:{event_id}");
            if self.has_event_delivery(user_id, &event_key).await? {
                continue;
            }

            let order_id: String = row.try_get("order_id").unwrap_or_default();
            let reason: Option<String> = row.try_get("reason").ok();
            let metadata: Value = row.try_get("metadata").unwrap_or_else(|_| json!({}));
            let symbol = metadata
                .get("symbol")
                .and_then(|value| value.as_str())
                .unwrap_or("--");
            let bot_id = metadata
                .get("bot_id")
                .and_then(|value| value.as_str())
                .unwrap_or("--");

            let event = NotificationEvent {
                event_type: event_key,
                category: "bot_alert".to_string(),
                severity: "error".to_string(),
                title: format!("Order failed for {}", symbol),
                message: format!(
                    "Bot {} recorded a {} lifecycle event on order {}. {}",
                    bot_id,
                    status,
                    order_id,
                    reason.unwrap_or_else(|| "No additional reason was provided.".to_string())
                ),
                action_url: Some("/en-us/dashboard".to_string()),
                metadata,
            };
            self.notify_user_by_id(user_id, None, &event, email_service)
                .await?;
        }

        let audit_rows = sqlx::query(
            r#"
            SELECT user_id, event_id, action, metadata
            FROM audit_events
            WHERE created_at >= NOW() - INTERVAL '20 minutes'
            ORDER BY created_at DESC
            LIMIT 250
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        for row in audit_rows {
            let user_id: Uuid = row.try_get("user_id").map_err(db_err)?;
            let event_id: Uuid = row.try_get("event_id").map_err(db_err)?;
            let action: String = row.try_get("action").map_err(db_err)?;
            if action != "trade.sell" {
                continue;
            }
            let Some(target) = self.lookup_target_by_id(user_id).await? else {
                continue;
            };
            if !target.prefs.bot_alert_notifications {
                continue;
            }

            let metadata: Value = row.try_get("metadata").unwrap_or_else(|_| json!({}));
            let profit_loss = metadata
                .get("net_profit_loss")
                .and_then(parse_decimalish)
                .unwrap_or(0.0);
            let total_amount = metadata
                .get("total_amount")
                .and_then(parse_decimalish)
                .unwrap_or(0.0);
            let pnl_pct = if total_amount.abs() > f64::EPSILON {
                (profit_loss / total_amount) * 100.0
            } else {
                0.0
            };
            let symbol = metadata
                .get("symbol")
                .and_then(|value| value.as_str())
                .unwrap_or("--");
            let trade_id = metadata
                .get("trade_id")
                .and_then(|value| value.as_str())
                .unwrap_or("--");
            let explicit_exit = metadata
                .get("exit_reason")
                .and_then(|value| value.as_str())
                .or_else(|| metadata.get("exit_event").and_then(|value| value.as_str()))
                .and_then(notification_exit_alert);

            if let Some(exit_alert) = explicit_exit {
                let event_key = format!("{}:{event_id}", exit_alert.event_key_prefix);
                if !self.has_event_delivery(user_id, &event_key).await? {
                    let event = NotificationEvent {
                        event_type: event_key,
                        category: "bot_alert".to_string(),
                        severity: exit_alert.severity.to_string(),
                        title: format!("{} on {}", exit_alert.title_prefix, symbol),
                        message: format!(
                            "Trade {} closed because {}. Realized P/L: {:.4} ({:.2}%).",
                            trade_id, exit_alert.message_reason, profit_loss, pnl_pct
                        ),
                        action_url: Some("/en-us/dashboard".to_string()),
                        metadata: metadata.clone(),
                    };
                    self.notify_target(target.clone(), None, &event, email_service)
                        .await?;
                }
            }

            if explicit_exit.is_none() && profit_loss < 0.0 {
                let event_key = format!("loss_exit:{event_id}");
                if !self.has_event_delivery(user_id, &event_key).await? {
                    let event = NotificationEvent {
                        event_type: event_key,
                        category: "bot_alert".to_string(),
                        severity: "warning".to_string(),
                        title: format!("Loss exit on {}", symbol),
                        message: format!(
                            "Trade {} closed with a realized loss of {:.4} ({:.2}%). This may reflect a stop-loss or defensive exit.",
                            trade_id, profit_loss, pnl_pct
                        ),
                        action_url: Some("/en-us/dashboard".to_string()),
                        metadata: metadata.clone(),
                    };
                    self.notify_target(target.clone(), None, &event, email_service)
                        .await?;
                }
            }

            if let Some(threshold) = target.prefs.pnl_gain_threshold_pct {
                let event_key = format!("pnl_gain:{event_id}");
                if pnl_pct >= threshold && !self.has_event_delivery(user_id, &event_key).await? {
                    let event = NotificationEvent {
                        event_type: event_key,
                        category: "bot_alert".to_string(),
                        severity: "success".to_string(),
                        title: format!("PnL gain threshold reached on {}", symbol),
                        message: format!(
                            "Trade {} realized {:.4} profit ({:.2}%), crossing your gain threshold of {:.2}%.",
                            trade_id, profit_loss, pnl_pct, threshold
                        ),
                        action_url: Some("/en-us/dashboard".to_string()),
                        metadata: metadata.clone(),
                    };
                    self.notify_target(target.clone(), None, &event, email_service)
                        .await?;
                }
            }

            if let Some(threshold) = target.prefs.pnl_loss_threshold_pct {
                let event_key = format!("pnl_loss:{event_id}");
                if pnl_pct <= -threshold && !self.has_event_delivery(user_id, &event_key).await? {
                    let event = NotificationEvent {
                        event_type: event_key,
                        category: "bot_alert".to_string(),
                        severity: "warning".to_string(),
                        title: format!("PnL loss threshold reached on {}", symbol),
                        message: format!(
                            "Trade {} realized {:.4} profit/loss ({:.2}%), crossing your loss threshold of -{:.2}%.",
                            trade_id, profit_loss, pnl_pct, threshold
                        ),
                        action_url: Some("/en-us/dashboard".to_string()),
                        metadata,
                    };
                    self.notify_target(target, None, &event, email_service)
                        .await?;
                }
            }
        }

        Ok(())
    }

    async fn broadcast(
        &self,
        event: &NotificationEvent,
        channels: Option<Vec<String>>,
        tier_at_least: Option<i32>,
        email_service: &EmailService,
    ) -> Result<usize, NotificationError> {
        let rows = sqlx::query(
            r#"
            SELECT u.id, u.username, u.email, u.tier,
                   p.email_enabled, p.telegram_enabled, p.telegram_chat_id,
                   p.discord_enabled, p.discord_webhook_url, p.trial_notifications,
                   p.upgrade_notifications, p.incident_notifications,
                   p.support_notifications, p.bot_alert_notifications,
                   p.bot_lifecycle_notifications, p.drawdown_notifications,
                   p.price_alert_notifications,
                   p.pnl_gain_threshold_pct, p.pnl_loss_threshold_pct,
                   p.drawdown_threshold_pct, p.report_frequency, p.updated_at
            FROM users u
            JOIN notification_preferences p ON p.user_id = u.id
            WHERE u.is_active = TRUE
              AND ($1::INT IS NULL OR u.tier >= $1)
              AND u.email IS NOT NULL
            "#,
        )
        .bind(tier_at_least)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        let mut sent = 0usize;
        for row in rows {
            let target = NotificationTarget {
                user_id: row.try_get("id").map_err(db_err)?,
                username: row.try_get("username").map_err(db_err)?,
                email: row.try_get("email").map_err(db_err)?,
                tier: row.try_get("tier").map_err(db_err)?,
                prefs: map_preferences_row(&row),
            };
            if self
                .notify_target(target, channels.clone(), event, email_service)
                .await
                .is_ok()
            {
                sent += 1;
            }
        }
        Ok(sent)
    }

    async fn notify_user_by_id(
        &self,
        user_id: Uuid,
        channels: Option<Vec<String>>,
        event: &NotificationEvent,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let Some(target) = self.lookup_target_by_id(user_id).await? else {
            return Ok(());
        };
        self.notify_target(target, channels, event, email_service)
            .await
    }

    pub async fn notify_bot_stopped(
        &self,
        user_id: Uuid,
        bot_id: Uuid,
        bot_name: Option<&str>,
        symbol: Option<&str>,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let event = NotificationEvent {
            event_type: format!("bot_stopped:{bot_id}:{}", Utc::now().timestamp_millis()),
            category: "bot_lifecycle".to_string(),
            severity: "info".to_string(),
            title: match bot_name {
                Some(name) if !name.is_empty() => format!("Bot stopped: {name}"),
                _ => "Bot stopped".to_string(),
            },
            message: match (bot_name, symbol) {
                (Some(name), Some(sym)) if !name.is_empty() => {
                    format!("{name} for {sym} has been stopped.")
                }
                (_, Some(sym)) => format!("A bot for {sym} has been stopped."),
                _ => "A bot has been stopped.".to_string(),
            },
            action_url: Some("/en-us/dashboard".to_string()),
            metadata: json!({ "bot_id": bot_id, "bot_name": bot_name, "symbol": symbol }),
        };
        self.notify_user_by_id(user_id, None, &event, email_service)
            .await
    }

    pub async fn notify_bot_started(
        &self,
        user_id: Uuid,
        bot_id: Uuid,
        bot_name: Option<&str>,
        symbol: Option<&str>,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let event = NotificationEvent {
            event_type: format!("bot_started:{bot_id}:{}", Utc::now().timestamp_millis()),
            category: "bot_lifecycle".to_string(),
            severity: "success".to_string(),
            title: match bot_name {
                Some(name) if !name.is_empty() => format!("Bot started: {name}"),
                _ => "Bot started".to_string(),
            },
            message: match (bot_name, symbol) {
                (Some(name), Some(sym)) if !name.is_empty() => {
                    format!("{name} is now live and monitoring {sym}.")
                }
                (_, Some(sym)) => format!("A bot is now live and monitoring {sym}."),
                _ => "A bot is now live.".to_string(),
            },
            action_url: Some("/en-us/dashboard".to_string()),
            metadata: json!({ "bot_id": bot_id, "bot_name": bot_name, "symbol": symbol }),
        };
        self.notify_user_by_id(user_id, None, &event, email_service)
            .await
    }

    // ----------------------------------------------------------------------
    // Price alerts (user-defined "notify me when SYMBOL crosses PRICE")
    // ----------------------------------------------------------------------

    pub async fn list_price_alerts(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PriceAlert>, NotificationError> {
        let rows = sqlx::query(
            r#"
            SELECT id, symbol, direction, target_price, note, active, created_at, triggered_at
            FROM price_alerts
            WHERE user_id = $1
            ORDER BY active DESC, created_at DESC
            LIMIT 200
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(map_price_alert_row).collect())
    }

    pub async fn create_price_alert(
        &self,
        user_id: Uuid,
        req: CreatePriceAlertRequest,
    ) -> Result<PriceAlert, NotificationError> {
        let symbol = normalize_symbol(&req.symbol);
        if symbol.is_empty() {
            return Err(NotificationError::Validation(
                "A trading symbol (e.g. BTCUSDT) is required".into(),
            ));
        }
        let direction = match req.direction.trim().to_ascii_lowercase().as_str() {
            "above" | "up" | ">" | ">=" => "above".to_string(),
            "below" | "down" | "<" | "<=" => "below".to_string(),
            other => {
                return Err(NotificationError::Validation(format!(
                    "Direction must be 'above' or 'below', got '{other}'"
                )));
            }
        };
        if !req.target_price.is_finite() || req.target_price <= 0.0 {
            return Err(NotificationError::Validation(
                "Target price must be a positive number".into(),
            ));
        }
        // Cap how many live alerts a single user can hold so the poller stays cheap.
        let active_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM price_alerts WHERE user_id = $1 AND active")
                .bind(user_id)
                .fetch_one(&self.pool)
                .await
                .map_err(|e| NotificationError::Database(e.to_string()))?;
        if active_count >= 50 {
            return Err(NotificationError::Validation(
                "You already have the maximum of 50 active price alerts".into(),
            ));
        }
        let note = normalize_optional_string(req.note);
        let id = Uuid::new_v4();
        let row = sqlx::query(
            r#"
            INSERT INTO price_alerts (id, user_id, symbol, direction, target_price, note)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, symbol, direction, target_price, note, active, created_at, triggered_at
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(&symbol)
        .bind(&direction)
        .bind(req.target_price)
        .bind(note)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(map_price_alert_row(row))
    }

    pub async fn delete_price_alert(
        &self,
        user_id: Uuid,
        alert_id: Uuid,
    ) -> Result<bool, NotificationError> {
        let result = sqlx::query("DELETE FROM price_alerts WHERE id = $1 AND user_id = $2")
            .bind(alert_id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }

    /// Poll spot prices and fire any active alert whose target was crossed.
    /// Firing flips the row to `active = FALSE` (records `triggered_at`), which is
    /// the dedup guard — a one-shot alert.
    pub async fn run_price_alert_worker(self: Arc<Self>, email_service: Arc<EmailService>) {
        loop {
            if let Err(err) = self.dispatch_price_alerts(email_service.as_ref()).await {
                tracing::warn!("price alert worker failed: {}", err);
            }
            sleep(Duration::from_secs(60)).await;
        }
    }

    async fn dispatch_price_alerts(
        &self,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let symbols: Vec<String> =
            sqlx::query_scalar("SELECT DISTINCT symbol FROM price_alerts WHERE active")
                .fetch_all(&self.pool)
                .await
                .map_err(|e| NotificationError::Database(e.to_string()))?;
        if symbols.is_empty() {
            return Ok(());
        }
        let prices = self.fetch_spot_prices().await?;

        let rows = sqlx::query(
            r#"
            SELECT id, user_id, symbol, direction, target_price, note
            FROM price_alerts
            WHERE active
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        for row in rows {
            let symbol: String = row.try_get("symbol").map_err(db_err)?;
            let Some(&price) = prices.get(&symbol) else {
                continue;
            };
            let direction: String = row.try_get("direction").map_err(db_err)?;
            let target: f64 = row.try_get("target_price").map_err(db_err)?;
            let crossed = match direction.as_str() {
                "above" => price >= target,
                "below" => price <= target,
                _ => false,
            };
            if !crossed {
                continue;
            }
            let id: Uuid = row.try_get("id").map_err(db_err)?;
            // Atomically claim the alert; if another worker already fired it the
            // update affects zero rows and we skip the duplicate notification.
            let claimed = sqlx::query(
                "UPDATE price_alerts SET active = FALSE, triggered_at = NOW() WHERE id = $1 AND active",
            )
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| NotificationError::Database(e.to_string()))?;
            if claimed.rows_affected() == 0 {
                continue;
            }
            let user_id: Uuid = row.try_get("user_id").map_err(db_err)?;
            let note: Option<String> = row.try_get("note").ok();
            let arrow = if direction == "above" { "≥" } else { "≤" };
            let note_suffix = note
                .as_deref()
                .filter(|n| !n.trim().is_empty())
                .map(|n| format!(" Note: {n}"))
                .unwrap_or_default();
            let event = NotificationEvent {
                event_type: format!("price_alert:{id}"),
                category: "price_alert".to_string(),
                severity: "info".to_string(),
                title: format!("Price alert: {symbol} {arrow} {target}"),
                message: format!(
                    "{symbol} is now {price} (your {direction} target was {target}).{note_suffix}"
                ),
                action_url: Some("/en-us/dashboard".to_string()),
                metadata: json!({
                    "symbol": symbol,
                    "direction": direction,
                    "target_price": target,
                    "price": price,
                    "alert_id": id,
                }),
            };
            if let Err(err) = self
                .notify_user_by_id(user_id, None, &event, email_service)
                .await
            {
                tracing::warn!("price alert delivery failed for {user_id}: {err}");
            }
        }
        Ok(())
    }

    /// Fetch the full Binance spot price book as `symbol -> price`.
    async fn fetch_spot_prices(
        &self,
    ) -> Result<std::collections::HashMap<String, f64>, NotificationError> {
        let base = env::var("PRICE_FEED_BASE_URL")
            .unwrap_or_else(|_| "https://api.binance.com".to_string());
        let response = self
            .client
            .get(format!("{base}/api/v3/ticker/price"))
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| NotificationError::Delivery(e.to_string()))?;
        if !response.status().is_success() {
            return Err(NotificationError::Delivery(format!(
                "price feed returned {}",
                response.status()
            )));
        }
        let tickers: Vec<Value> = response
            .json()
            .await
            .map_err(|e| NotificationError::Delivery(e.to_string()))?;
        let mut map = std::collections::HashMap::with_capacity(tickers.len());
        for ticker in tickers {
            if let (Some(symbol), Some(price)) = (
                ticker.get("symbol").and_then(|v| v.as_str()),
                ticker.get("price").and_then(parse_decimalish),
            ) {
                map.insert(symbol.to_string(), price);
            }
        }
        Ok(map)
    }

    // ----------------------------------------------------------------------
    // Scheduled performance reports (daily / weekly account digests)
    // ----------------------------------------------------------------------

    pub async fn run_report_worker(self: Arc<Self>, email_service: Arc<EmailService>) {
        loop {
            if let Err(err) = self
                .dispatch_scheduled_reports(email_service.as_ref())
                .await
            {
                tracing::warn!("report worker failed: {}", err);
            }
            sleep(Duration::from_secs(60 * 30)).await;
        }
    }

    async fn dispatch_scheduled_reports(
        &self,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let now = Utc::now();
        let daily_bucket = now.format("%Y-%m-%d").to_string();
        let weekly_bucket = now.format("%G-W%V").to_string();

        let rows = sqlx::query(
            "SELECT user_id, report_frequency FROM notification_preferences WHERE report_frequency IN ('daily','weekly')",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        for row in rows {
            let user_id: Uuid = row.try_get("user_id").map_err(db_err)?;
            let frequency: String = row.try_get("report_frequency").map_err(db_err)?;
            let (window_days, bucket, label) = match frequency.as_str() {
                "weekly" => {
                    // Weekly reports go out once, on Mondays.
                    if now.weekday() != chrono::Weekday::Mon {
                        continue;
                    }
                    (7i64, format!("report_weekly:{weekly_bucket}"), "Weekly")
                }
                _ => (1i64, format!("report_daily:{daily_bucket}"), "Daily"),
            };
            if self.has_event_delivery(user_id, &bucket).await? {
                continue;
            }
            let Some(target) = self.lookup_target_by_id(user_id).await? else {
                continue;
            };
            let summary = self.build_performance_summary(user_id, window_days).await?;
            let event = NotificationEvent {
                event_type: bucket,
                category: "report".to_string(),
                severity: "info".to_string(),
                title: format!("{label} performance report"),
                message: summary,
                action_url: Some("/en-us/analytics".to_string()),
                metadata: json!({ "kind": "scheduled_report", "frequency": frequency }),
            };
            if let Err(err) = self
                .notify_target(target, None, &event, email_service)
                .await
            {
                tracing::warn!("scheduled report delivery failed for {user_id}: {err}");
            }
        }
        Ok(())
    }

    /// Compose a plain-text performance digest for a user over the trailing
    /// `window_days`, aggregated from the shared `audit_events` trade ledger and
    /// `order_lifecycle_events`. Tokenless — reads only backend-owned tables.
    async fn build_performance_summary(
        &self,
        user_id: Uuid,
        window_days: i64,
    ) -> Result<String, NotificationError> {
        let rows = sqlx::query(
            r#"
            SELECT metadata
            FROM audit_events
            WHERE user_id = $1
              AND action = 'trade.sell'
              AND created_at >= NOW() - ($2 || ' days')::interval
            "#,
        )
        .bind(user_id)
        .bind(window_days.to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        let mut trades = 0i64;
        let mut wins = 0i64;
        let mut losses = 0i64;
        let mut net_pnl = 0.0f64;
        let mut best: Option<(String, f64)> = None;
        let mut worst: Option<(String, f64)> = None;
        for row in rows {
            let metadata: Value = row.try_get("metadata").unwrap_or_else(|_| json!({}));
            let pnl = metadata
                .get("net_profit_loss")
                .and_then(parse_decimalish)
                .unwrap_or(0.0);
            let symbol = metadata
                .get("symbol")
                .and_then(|v| v.as_str())
                .unwrap_or("--")
                .to_string();
            trades += 1;
            net_pnl += pnl;
            if pnl > 0.0 {
                wins += 1;
            } else if pnl < 0.0 {
                losses += 1;
            }
            if best.as_ref().map(|(_, v)| pnl > *v).unwrap_or(true) {
                best = Some((symbol.clone(), pnl));
            }
            if worst.as_ref().map(|(_, v)| pnl < *v).unwrap_or(true) {
                worst = Some((symbol, pnl));
            }
        }

        let failed: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM order_lifecycle_events
            WHERE user_id = $1
              AND status IN ('rejected','failed','cancelled','expired')
              AND created_at >= NOW() - ($2 || ' days')::interval
            "#,
        )
        .bind(user_id)
        .bind(window_days.to_string())
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0);

        let win_rate = if trades > 0 {
            (wins as f64 / trades as f64) * 100.0
        } else {
            0.0
        };
        let period = if window_days <= 1 {
            "last 24 hours".to_string()
        } else {
            format!("last {window_days} days")
        };
        if trades == 0 && failed == 0 {
            return Ok(format!(
                "No closed trades in the {period}. Your bots may be waiting for a signal — open the workspace to review their status."
            ));
        }
        let mut out = format!(
            "Your account over the {period}:\n\n• Closed trades: {trades} (win rate {win_rate:.0}%)\n• Realized P/L: {net_pnl:+.2}\n• Wins / losses: {wins} / {losses}"
        );
        if let Some((sym, pnl)) = best {
            out.push_str(&format!("\n• Best trade: {sym} ({pnl:+.2})"));
        }
        if let Some((sym, pnl)) = worst {
            out.push_str(&format!("\n• Worst trade: {sym} ({pnl:+.2})"));
        }
        if failed > 0 {
            out.push_str(&format!("\n• Failed / rejected orders: {failed}"));
        }
        Ok(out)
    }

    // ----------------------------------------------------------------------
    // Drawdown / risk warnings (realized-PnL equity curve)
    // ----------------------------------------------------------------------

    pub async fn run_drawdown_worker(self: Arc<Self>, email_service: Arc<EmailService>) {
        loop {
            if let Err(err) = self
                .dispatch_drawdown_warnings(email_service.as_ref())
                .await
            {
                tracing::warn!("drawdown worker failed: {}", err);
            }
            sleep(Duration::from_secs(60 * 30)).await;
        }
    }

    async fn dispatch_drawdown_warnings(
        &self,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        // Only users who traded in the trailing month can be in drawdown; scope
        // the scan to them rather than every account.
        let rows = sqlx::query(
            r#"
            SELECT DISTINCT ae.user_id
            FROM audit_events ae
            JOIN notification_preferences p ON p.user_id = ae.user_id
            WHERE ae.action = 'trade.sell'
              AND ae.created_at >= NOW() - INTERVAL '30 days'
              AND p.drawdown_notifications
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        let day_bucket = Utc::now().format("%Y-%m-%d").to_string();
        for row in rows {
            let user_id: Uuid = row.try_get("user_id").map_err(db_err)?;
            let Some(target) = self.lookup_target_by_id(user_id).await? else {
                continue;
            };
            let threshold = target
                .prefs
                .drawdown_threshold_pct
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(DEFAULT_DRAWDOWN_THRESHOLD_PCT);
            let Some(dd) = self.compute_realized_drawdown(user_id).await? else {
                continue;
            };
            if dd.drawdown_pct < threshold {
                continue;
            }
            // One drawdown warning per user per day so a sustained slump doesn't spam.
            let event_key = format!("drawdown_warning:{user_id}:{day_bucket}");
            if self.has_event_delivery(user_id, &event_key).await? {
                continue;
            }
            let event = NotificationEvent {
                event_type: event_key,
                category: "drawdown".to_string(),
                severity: "warning".to_string(),
                title: format!("Drawdown warning: -{:.1}%", dd.drawdown_pct),
                message: format!(
                    "Your realized equity is {:.1}% below its 30-day high of {:+.2} (now {:+.2}), past your {:.0}% warning threshold. Consider reviewing bot risk settings.",
                    dd.drawdown_pct, dd.peak, dd.current, threshold
                ),
                action_url: Some("/en-us/analytics".to_string()),
                metadata: json!({
                    "drawdown_pct": dd.drawdown_pct,
                    "peak": dd.peak,
                    "current": dd.current,
                    "threshold_pct": threshold,
                }),
            };
            if let Err(err) = self
                .notify_target(target, None, &event, email_service)
                .await
            {
                tracing::warn!("drawdown warning delivery failed for {user_id}: {err}");
            }
        }
        Ok(())
    }

    /// Build a cumulative realized-PnL equity curve from the trailing 30 days of
    /// `trade.sell` events and return the current peak-to-trough drawdown.
    /// `None` when there is no positive peak to draw down from.
    async fn compute_realized_drawdown(
        &self,
        user_id: Uuid,
    ) -> Result<Option<DrawdownSnapshot>, NotificationError> {
        let rows = sqlx::query(
            r#"
            SELECT metadata
            FROM audit_events
            WHERE user_id = $1
              AND action = 'trade.sell'
              AND created_at >= NOW() - INTERVAL '30 days'
            ORDER BY created_at ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        let mut equity = 0.0f64;
        let mut peak = 0.0f64;
        let mut max_dd_pct = 0.0f64;
        let mut peak_at_max = 0.0f64;
        let mut current_dd_pct = 0.0f64;
        for row in rows {
            let metadata: Value = row.try_get("metadata").unwrap_or_else(|_| json!({}));
            let pnl = metadata
                .get("net_profit_loss")
                .and_then(parse_decimalish)
                .unwrap_or(0.0);
            equity += pnl;
            if equity > peak {
                peak = equity;
            }
            if peak > 0.0 {
                let dd = ((peak - equity) / peak) * 100.0;
                current_dd_pct = dd;
                if dd > max_dd_pct {
                    max_dd_pct = dd;
                    peak_at_max = peak;
                }
            }
        }
        if peak <= 0.0 {
            return Ok(None);
        }
        Ok(Some(DrawdownSnapshot {
            drawdown_pct: current_dd_pct,
            peak: peak_at_max.max(peak),
            current: equity,
        }))
    }

    async fn notify_target(
        &self,
        target: NotificationTarget,
        channels: Option<Vec<String>>,
        event: &NotificationEvent,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let requested = normalize_channels(channels);
        let mut last_error = None;

        // Always record a canonical in-app inbox entry (marked delivered) so the
        // notification bell shows it even when the user has external channels off.
        if let Err(err) = self.record_inapp(target.user_id, event).await {
            tracing::warn!("failed to record in-app notification: {}", err);
        }

        if should_send_channel("email", &requested)
            && target.prefs.email_enabled
            && category_enabled(&target.prefs, &event.category)
            && !target.email.trim().is_empty()
        {
            match self.deliver_email(&target, event, email_service).await {
                Ok(()) => {}
                Err(err) => last_error = Some(err.to_string()),
            }
        }

        if should_send_channel("telegram", &requested)
            && target.prefs.telegram_enabled
            && category_enabled(&target.prefs, &event.category)
        {
            match self.deliver_telegram(&target, event).await {
                Ok(()) => {}
                Err(err) => last_error = Some(err.to_string()),
            }
        }

        if should_send_channel("discord", &requested)
            && target.prefs.discord_enabled
            && category_enabled(&target.prefs, &event.category)
        {
            match self.deliver_discord(&target, event).await {
                Ok(()) => {}
                Err(err) => last_error = Some(err.to_string()),
            }
        }

        if let Some(err) = last_error {
            return Err(NotificationError::Delivery(err));
        }

        Ok(())
    }

    async fn deliver_email(
        &self,
        target: &NotificationTarget,
        event: &NotificationEvent,
        email_service: &EmailService,
    ) -> Result<(), NotificationError> {
        let id = self.insert_delivery(target.user_id, event, "email").await?;
        match email_service
            .send_custom_email(
                &target.email,
                &event.title,
                &event.title,
                &event.message,
                event.action_url.as_deref(),
                Some("Open workspace"),
            )
            .await
        {
            Ok(()) => self
                .mark_delivery_success(id, None)
                .await
                .map_err(|e| NotificationError::Database(e.to_string())),
            Err(err) => {
                self.mark_delivery_failure(id, &err.to_string()).await?;
                Err(NotificationError::Delivery(err.to_string()))
            }
        }
    }

    async fn deliver_telegram(
        &self,
        target: &NotificationTarget,
        event: &NotificationEvent,
    ) -> Result<(), NotificationError> {
        let bot_token = self.telegram_bot_token.as_ref().ok_or_else(|| {
            NotificationError::Validation(
                "Telegram delivery unavailable: missing TELEGRAM_NOTIFICATION_BOT_TOKEN".into(),
            )
        })?;
        let chat_id =
            target.prefs.telegram_chat_id.as_deref().ok_or_else(|| {
                NotificationError::Validation("Telegram chat id is missing".into())
            })?;
        let id = self
            .insert_delivery(target.user_id, event, "telegram")
            .await?;
        let text = render_chat_message(event);
        let response = self
            .client
            .post(format!(
                "https://api.telegram.org/bot{}/sendMessage",
                bot_token
            ))
            .json(&json!({
                "chat_id": chat_id,
                "text": text,
                "disable_web_page_preview": true,
            }))
            .send()
            .await
            .map_err(|e| NotificationError::Delivery(e.to_string()))?;
        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            self.mark_delivery_failure(id, &body).await?;
            return Err(NotificationError::Delivery(body));
        }
        self.mark_delivery_success(id, None).await?;
        Ok(())
    }

    async fn deliver_discord(
        &self,
        target: &NotificationTarget,
        event: &NotificationEvent,
    ) -> Result<(), NotificationError> {
        let webhook_url = target.prefs.discord_webhook_url.as_deref().ok_or_else(|| {
            NotificationError::Validation("Discord webhook URL is missing".into())
        })?;
        let id = self
            .insert_delivery(target.user_id, event, "discord")
            .await?;
        let response = self
            .client
            .post(webhook_url)
            .json(&json!({ "content": render_chat_message(event) }))
            .send()
            .await
            .map_err(|e| NotificationError::Delivery(e.to_string()))?;
        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            self.mark_delivery_failure(id, &body).await?;
            return Err(NotificationError::Delivery(body));
        }
        self.mark_delivery_success(id, None).await?;
        Ok(())
    }

    async fn lookup_target_by_id(
        &self,
        user_id: Uuid,
    ) -> Result<Option<NotificationTarget>, NotificationError> {
        self.ensure_preferences(user_id).await?;
        let row = sqlx::query(
            r#"
            SELECT u.id, u.username, u.email, u.tier,
                   p.email_enabled, p.telegram_enabled, p.telegram_chat_id,
                   p.discord_enabled, p.discord_webhook_url, p.trial_notifications,
                   p.upgrade_notifications, p.incident_notifications,
                   p.support_notifications, p.bot_alert_notifications,
                   p.bot_lifecycle_notifications, p.drawdown_notifications,
                   p.price_alert_notifications,
                   p.pnl_gain_threshold_pct, p.pnl_loss_threshold_pct,
                   p.drawdown_threshold_pct, p.report_frequency, p.updated_at
            FROM users u
            JOIN notification_preferences p ON p.user_id = u.id
            WHERE u.id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(row.map(|row| NotificationTarget {
            user_id: row.try_get("id").unwrap_or(user_id),
            username: row.try_get("username").unwrap_or_default(),
            email: row.try_get("email").unwrap_or_default(),
            tier: row.try_get("tier").unwrap_or_default(),
            prefs: map_preferences_row(&row),
        }))
    }

    async fn lookup_target_by_email(
        &self,
        email: &str,
    ) -> Result<Option<NotificationTarget>, NotificationError> {
        let normalized = email.trim().to_lowercase();
        if normalized.is_empty() {
            return Ok(None);
        }
        let row = sqlx::query("SELECT id FROM users WHERE lower(email) = $1")
            .bind(&normalized)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| NotificationError::Database(e.to_string()))?;
        match row {
            Some(row) => {
                let user_id: Uuid = row.try_get("id").map_err(db_err)?;
                self.lookup_target_by_id(user_id).await
            }
            None => Ok(None),
        }
    }

    async fn ensure_preferences(&self, user_id: Uuid) -> Result<(), NotificationError> {
        sqlx::query(
            r#"
            INSERT INTO notification_preferences (user_id)
            VALUES ($1)
            ON CONFLICT (user_id) DO NOTHING
            "#,
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(())
    }

    async fn insert_delivery(
        &self,
        user_id: Uuid,
        event: &NotificationEvent,
        channel: &str,
    ) -> Result<Uuid, NotificationError> {
        let id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO notification_deliveries
                (id, user_id, event_type, category, channel, severity, subject, message, status, metadata)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'pending', $9)
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(&event.event_type)
        .bind(&event.category)
        .bind(channel)
        .bind(&event.severity)
        .bind(&event.title)
        .bind(&event.message)
        .bind(&event.metadata)
        .execute(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(id)
    }

    async fn mark_delivery_success(
        &self,
        id: Uuid,
        provider_message_id: Option<String>,
    ) -> Result<(), NotificationError> {
        sqlx::query(
            "UPDATE notification_deliveries SET status = 'sent', provider_message_id = $1, delivered_at = NOW() WHERE id = $2",
        )
        .bind(provider_message_id)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(())
    }

    async fn mark_delivery_failure(
        &self,
        id: Uuid,
        error_message: &str,
    ) -> Result<(), NotificationError> {
        sqlx::query(
            "UPDATE notification_deliveries SET status = 'failed', error_message = $1 WHERE id = $2",
        )
        .bind(error_message)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(())
    }

    async fn has_event_delivery(
        &self,
        user_id: Uuid,
        event_type: &str,
    ) -> Result<bool, NotificationError> {
        // Count BOTH externally-sent ('sent') and in-app ('delivered') rows.
        // The in-app inbox row is always written with status 'delivered'; if a
        // user has external channels off (or their email delivery failed),
        // checking only 'sent' never sees the prior delivery and the 30-minute
        // scheduled-report / drawdown worker re-sends every tick — up to 48
        // duplicate in-app rows per day. Either delivery counts as "already
        // notified for this bucket".
        let row = sqlx::query(
            "SELECT 1 FROM notification_deliveries WHERE user_id = $1 AND event_type = $2 AND status IN ('sent', 'delivered') LIMIT 1",
        )
        .bind(user_id)
        .bind(event_type)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(row.is_some())
    }

    /// Insert the canonical in-app inbox row for a notification. Marked
    /// `delivered` immediately (the inbox is local, nothing to send) and left
    /// unread (`read_at IS NULL`).
    async fn record_inapp(
        &self,
        user_id: Uuid,
        event: &NotificationEvent,
    ) -> Result<(), NotificationError> {
        // Fold the click-through target into metadata so the inbox can surface a
        // link without widening the deliveries table.
        let mut metadata = event.metadata.clone();
        if let (Some(url), Value::Object(map)) = (event.action_url.as_ref(), &mut metadata) {
            map.entry("action_url")
                .or_insert_with(|| Value::String(url.clone()));
        }
        sqlx::query(
            r#"
            INSERT INTO notification_deliveries
                (id, user_id, event_type, category, channel, severity, subject, message, status, metadata, delivered_at)
            VALUES ($1, $2, $3, $4, 'in_app', $5, $6, $7, 'delivered', $8, NOW())
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(&event.event_type)
        .bind(&event.category)
        .bind(&event.severity)
        .bind(&event.title)
        .bind(&event.message)
        .bind(&metadata)
        .execute(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;
        Ok(())
    }

    /// List the user's in-app inbox (most recent first) plus the unread count.
    pub async fn list_inbox(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> Result<InboxResponse, NotificationError> {
        let limit = limit.clamp(1, 100);
        let rows = sqlx::query(
            r#"
            SELECT id, event_type, category, severity, subject, message,
                   metadata, created_at, read_at
            FROM notification_deliveries
            WHERE user_id = $1 AND channel = 'in_app'
            ORDER BY created_at DESC
            LIMIT $2
            "#,
        )
        .bind(user_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        let items = rows
            .into_iter()
            .map(|row| InboxItem {
                id: row.try_get("id").unwrap_or_else(|_| Uuid::new_v4()),
                event_type: row.try_get("event_type").unwrap_or_default(),
                category: row.try_get("category").unwrap_or_default(),
                severity: row.try_get("severity").unwrap_or_default(),
                title: row.try_get("subject").unwrap_or_default(),
                message: row.try_get("message").unwrap_or_default(),
                action_url: row.try_get::<Value, _>("metadata").ok().and_then(|m| {
                    m.get("action_url")
                        .and_then(|v| v.as_str().map(String::from))
                }),
                created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
                read: row
                    .try_get::<Option<DateTime<Utc>>, _>("read_at")
                    .ok()
                    .flatten()
                    .is_some(),
            })
            .collect();

        let unread_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM notification_deliveries WHERE user_id = $1 AND channel = 'in_app' AND read_at IS NULL",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

        Ok(InboxResponse {
            items,
            unread_count,
        })
    }

    /// Mark inbox entries read. `ids = None` marks every unread entry read.
    /// Returns the number of rows updated.
    pub async fn mark_inbox_read(
        &self,
        user_id: Uuid,
        ids: Option<Vec<Uuid>>,
    ) -> Result<u64, NotificationError> {
        let result = match ids {
            Some(ids) if !ids.is_empty() => sqlx::query(
                "UPDATE notification_deliveries SET read_at = NOW() WHERE user_id = $1 AND channel = 'in_app' AND read_at IS NULL AND id = ANY($2)",
            )
            .bind(user_id)
            .bind(&ids)
            .execute(&self.pool)
            .await,
            _ => sqlx::query(
                "UPDATE notification_deliveries SET read_at = NOW() WHERE user_id = $1 AND channel = 'in_app' AND read_at IS NULL",
            )
            .bind(user_id)
            .execute(&self.pool)
            .await,
        };
        result
            .map(|r| r.rows_affected())
            .map_err(|e| NotificationError::Database(e.to_string()))
    }
}

pub async fn preferences_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    headers: HeaderMap,
) -> Result<Json<NotificationPreferences>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    notification_service
        .get_preferences(identity.user_id)
        .await
        .map(Json)
        .map_err(map_notification_error)
}

pub async fn preferences_update_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    headers: HeaderMap,
    Json(payload): Json<UpdateNotificationPreferencesRequest>,
) -> Result<Json<NotificationPreferences>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    notification_service
        .update_preferences(identity.user_id, payload)
        .await
        .map(Json)
        .map_err(map_notification_error)
}

pub async fn history_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    headers: HeaderMap,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<NotificationHistoryItem>>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    notification_service
        .list_history(identity.user_id, query.limit.unwrap_or(25))
        .await
        .map(Json)
        .map_err(map_notification_error)
}

pub async fn inbox_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    headers: HeaderMap,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<InboxResponse>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    notification_service
        .list_inbox(identity.user_id, query.limit.unwrap_or(25))
        .await
        .map(Json)
        .map_err(map_notification_error)
}

pub async fn inbox_read_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    headers: HeaderMap,
    Json(payload): Json<InboxReadRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    let updated = notification_service
        .mark_inbox_read(identity.user_id, payload.ids)
        .await
        .map_err(map_notification_error)?;
    Ok(Json(json!({ "success": true, "updated": updated })))
}

pub async fn incidents_handler(
    Extension(notification_service): Extension<Arc<NotificationService>>,
) -> Result<Json<Vec<IncidentRecord>>, (StatusCode, String)> {
    notification_service
        .list_incidents()
        .await
        .map(Json)
        .map_err(map_notification_error)
}

pub async fn price_alerts_list_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    headers: HeaderMap,
) -> Result<Json<Vec<PriceAlert>>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    notification_service
        .list_price_alerts(identity.user_id)
        .await
        .map(Json)
        .map_err(map_notification_error)
}

pub async fn price_alerts_create_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    headers: HeaderMap,
    Json(payload): Json<CreatePriceAlertRequest>,
) -> Result<Json<PriceAlert>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    notification_service
        .create_price_alert(identity.user_id, payload)
        .await
        .map(Json)
        .map_err(map_notification_error)
}

pub async fn price_alerts_delete_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    headers: HeaderMap,
    axum::extract::Path(alert_id): axum::extract::Path<Uuid>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    let deleted = notification_service
        .delete_price_alert(identity.user_id, alert_id)
        .await
        .map_err(map_notification_error)?;
    Ok(Json(json!({ "success": deleted })))
}

pub async fn test_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    headers: HeaderMap,
    Json(payload): Json<NotificationTestRequest>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    notification_service
        .send_test_notification(&identity, email_service.as_ref(), payload)
        .await
        .map_err(map_notification_error)?;
    Ok(Json(json!({ "success": true })))
}

pub async fn admin_broadcast_handler(
    Extension(notification_service): Extension<Arc<NotificationService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    Json(payload): Json<AdminBroadcastRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let sent = notification_service
        .broadcast_admin_message(payload, email_service.as_ref())
        .await
        .map_err(map_notification_error)?;
    Ok(Json(json!({ "success": true, "sent": sent })))
}

pub async fn admin_incident_create_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    headers: HeaderMap,
    Json(payload): Json<AdminIncidentRequest>,
) -> Result<Json<IncidentRecord>, (StatusCode, String)> {
    let identity = current_identity(&auth_service, &headers).await?;
    notification_service
        .create_incident(&identity, payload, email_service.as_ref())
        .await
        .map(Json)
        .map_err(map_notification_error)
}

fn map_preferences_row(row: &sqlx::postgres::PgRow) -> NotificationPreferences {
    NotificationPreferences {
        email_enabled: row.try_get("email_enabled").unwrap_or(true),
        telegram_enabled: row.try_get("telegram_enabled").unwrap_or(false),
        telegram_chat_id: row.try_get("telegram_chat_id").ok(),
        discord_enabled: row.try_get("discord_enabled").unwrap_or(false),
        discord_webhook_url: row.try_get("discord_webhook_url").ok(),
        trial_notifications: row.try_get("trial_notifications").unwrap_or(true),
        upgrade_notifications: row.try_get("upgrade_notifications").unwrap_or(true),
        incident_notifications: row.try_get("incident_notifications").unwrap_or(true),
        support_notifications: row.try_get("support_notifications").unwrap_or(true),
        bot_alert_notifications: row.try_get("bot_alert_notifications").unwrap_or(true),
        bot_lifecycle_notifications: row.try_get("bot_lifecycle_notifications").unwrap_or(true),
        drawdown_notifications: row.try_get("drawdown_notifications").unwrap_or(true),
        price_alert_notifications: row.try_get("price_alert_notifications").unwrap_or(true),
        pnl_gain_threshold_pct: row.try_get("pnl_gain_threshold_pct").ok(),
        pnl_loss_threshold_pct: row.try_get("pnl_loss_threshold_pct").ok(),
        drawdown_threshold_pct: row.try_get("drawdown_threshold_pct").ok(),
        report_frequency: row
            .try_get::<String, _>("report_frequency")
            .unwrap_or_else(|_| "off".to_string()),
        updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
    }
}

fn map_delivery_row(row: sqlx::postgres::PgRow) -> NotificationHistoryItem {
    NotificationHistoryItem {
        id: row.try_get("id").unwrap_or_else(|_| Uuid::new_v4()),
        event_type: row.try_get("event_type").unwrap_or_default(),
        category: row.try_get("category").unwrap_or_default(),
        channel: row.try_get("channel").unwrap_or_default(),
        severity: row.try_get("severity").unwrap_or_default(),
        subject: row.try_get("subject").unwrap_or_default(),
        message: row.try_get("message").unwrap_or_default(),
        status: row.try_get("status").unwrap_or_default(),
        provider_message_id: row.try_get("provider_message_id").ok(),
        error_message: row.try_get("error_message").ok(),
        metadata: row.try_get("metadata").unwrap_or_else(|_| json!({})),
        created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
        delivered_at: row.try_get("delivered_at").ok(),
    }
}

fn map_incident_row(row: sqlx::postgres::PgRow) -> IncidentRecord {
    IncidentRecord {
        id: row.try_get("id").unwrap_or_else(|_| Uuid::new_v4()),
        title: row.try_get("title").unwrap_or_default(),
        message: row.try_get("message").unwrap_or_default(),
        severity: row.try_get("severity").unwrap_or_default(),
        status: row.try_get("status").unwrap_or_default(),
        created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
        updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
        resolved_at: row.try_get("resolved_at").ok(),
    }
}

fn render_chat_message(event: &NotificationEvent) -> String {
    match &event.action_url {
        Some(url) => format!("{}\n\n{}\n\nOpen: {}", event.title, event.message, url),
        None => format!("{}\n\n{}", event.title, event.message),
    }
}

fn normalize_optional_string(value: Option<String>) -> Option<String> {
    value.and_then(|item| {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

/// Current peak-to-trough realized-PnL drawdown for a user.
#[derive(Debug, Clone, Copy)]
struct DrawdownSnapshot {
    drawdown_pct: f64,
    peak: f64,
    current: f64,
}

fn map_price_alert_row(row: sqlx::postgres::PgRow) -> PriceAlert {
    PriceAlert {
        id: row.try_get("id").unwrap_or_else(|_| Uuid::new_v4()),
        symbol: row.try_get("symbol").unwrap_or_default(),
        direction: row.try_get("direction").unwrap_or_default(),
        target_price: row.try_get("target_price").unwrap_or_default(),
        note: row.try_get("note").ok(),
        active: row.try_get("active").unwrap_or(false),
        created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
        triggered_at: row.try_get("triggered_at").ok(),
    }
}

/// Uppercase and strip a symbol to the alnum characters an exchange pair uses
/// (e.g. "btc/usdt" -> "BTCUSDT"). Empty result = invalid input.
fn normalize_symbol(symbol: &str) -> String {
    symbol
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase()
}

fn normalize_channels(channels: Option<Vec<String>>) -> Vec<String> {
    channels
        .unwrap_or_default()
        .into_iter()
        .map(|item| item.trim().to_ascii_lowercase())
        .filter(|item| !item.is_empty())
        .collect()
}

fn should_send_channel(channel: &str, requested: &[String]) -> bool {
    requested.is_empty() || requested.iter().any(|item| item == channel)
}

fn category_enabled(prefs: &NotificationPreferences, category: &str) -> bool {
    match category {
        "trial" => prefs.trial_notifications,
        "upgrade" => prefs.upgrade_notifications,
        "incident" => prefs.incident_notifications,
        "bot_alert" => prefs.bot_alert_notifications,
        "bot_lifecycle" => prefs.bot_lifecycle_notifications,
        "drawdown" => prefs.drawdown_notifications,
        "price_alert" => prefs.price_alert_notifications,
        // Scheduled reports are opt-in via `report_frequency`; the worker only
        // dispatches to subscribed users, so channel delivery is never blocked
        // here. `security` piggy-backs on the general support toggle.
        "report" => true,
        _ => prefs.support_notifications,
    }
}

/// Sanitize a requested report cadence to a known value. Unknown / empty inputs
/// collapse to `off` so a bad string can never leave a user silently subscribed.
fn normalize_report_frequency(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "daily" => "daily".to_string(),
        "weekly" => "weekly".to_string(),
        _ => "off".to_string(),
    }
}

/// Default realized-PnL drawdown (percent) warned on when a user hasn't set one.
const DEFAULT_DRAWDOWN_THRESHOLD_PCT: f64 = 20.0;

/// Nudge schedule across the 14-day Pro trial (`TRIAL_DAYS` in the bot's
/// `api/trials.rs`). Day 7 is the halfway check-in; day 12 is the closing
/// nudge, two days before the tier expires.
fn trial_nudge_day(elapsed_days: i64) -> Option<TrialEmailDay> {
    match elapsed_days {
        1 => Some(TrialEmailDay::Day1),
        3 => Some(TrialEmailDay::Day3),
        5 => Some(TrialEmailDay::Day5),
        7 => Some(TrialEmailDay::Day7),
        12 => Some(TrialEmailDay::Day12),
        _ => None,
    }
}

fn db_err(err: sqlx::Error) -> NotificationError {
    NotificationError::Database(err.to_string())
}

fn map_notification_error(err: NotificationError) -> (StatusCode, String) {
    match err {
        NotificationError::Validation(message) => (StatusCode::BAD_REQUEST, message),
        NotificationError::Unauthorized => (StatusCode::UNAUTHORIZED, "Unauthorized".into()),
        NotificationError::Database(message) | NotificationError::Delivery(message) => {
            (StatusCode::INTERNAL_SERVER_ERROR, message)
        }
    }
}

async fn current_identity(
    auth_service: &AuthService,
    headers: &HeaderMap,
) -> Result<UserIdentity, (StatusCode, String)> {
    let token = extract_auth_token(headers)?;
    auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))
}

fn extract_auth_token(headers: &HeaderMap) -> Result<String, (StatusCode, String)> {
    if let Some(auth_header) = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())
    {
        if let Some(token) = auth_header.strip_prefix("Bearer ") {
            return Ok(token.to_string());
        }
    }

    if let Some(cookie_header) = headers
        .get(axum::http::header::COOKIE)
        .and_then(|v| v.to_str().ok())
    {
        for part in cookie_header.split(';').map(|value| value.trim()) {
            if let Some(token) = part.strip_prefix("access_token=") {
                return Ok(token.to_string());
            }
        }
    }

    Err((StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))
}

async fn initialize_schema(pool: &PgPool) -> Result<(), NotificationError> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS notification_preferences (
            user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            email_enabled BOOLEAN NOT NULL DEFAULT TRUE,
            telegram_enabled BOOLEAN NOT NULL DEFAULT FALSE,
            telegram_chat_id TEXT,
            discord_enabled BOOLEAN NOT NULL DEFAULT FALSE,
            discord_webhook_url TEXT,
            trial_notifications BOOLEAN NOT NULL DEFAULT TRUE,
            upgrade_notifications BOOLEAN NOT NULL DEFAULT TRUE,
            incident_notifications BOOLEAN NOT NULL DEFAULT TRUE,
            support_notifications BOOLEAN NOT NULL DEFAULT TRUE,
            bot_alert_notifications BOOLEAN NOT NULL DEFAULT TRUE,
            pnl_gain_threshold_pct DOUBLE PRECISION,
            pnl_loss_threshold_pct DOUBLE PRECISION,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| NotificationError::Database(e.to_string()))?;

    for statement in [
        "ALTER TABLE notification_preferences ADD COLUMN IF NOT EXISTS pnl_gain_threshold_pct DOUBLE PRECISION",
        "ALTER TABLE notification_preferences ADD COLUMN IF NOT EXISTS pnl_loss_threshold_pct DOUBLE PRECISION",
        "ALTER TABLE notification_preferences ADD COLUMN IF NOT EXISTS bot_lifecycle_notifications BOOLEAN NOT NULL DEFAULT TRUE",
        "ALTER TABLE notification_preferences ADD COLUMN IF NOT EXISTS drawdown_notifications BOOLEAN NOT NULL DEFAULT TRUE",
        "ALTER TABLE notification_preferences ADD COLUMN IF NOT EXISTS price_alert_notifications BOOLEAN NOT NULL DEFAULT TRUE",
        "ALTER TABLE notification_preferences ADD COLUMN IF NOT EXISTS drawdown_threshold_pct DOUBLE PRECISION",
        "ALTER TABLE notification_preferences ADD COLUMN IF NOT EXISTS report_frequency TEXT NOT NULL DEFAULT 'off'",
    ] {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|e| NotificationError::Database(e.to_string()))?;
    }

    // User-defined price alerts. `active = TRUE` alerts are polled by
    // `run_price_alert_worker`; on a cross the row flips to `active = FALSE` with
    // `triggered_at` set, which both records the fire and prevents re-alerting.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS price_alerts (
            id UUID PRIMARY KEY,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            symbol TEXT NOT NULL,
            direction TEXT NOT NULL,
            target_price DOUBLE PRECISION NOT NULL,
            note TEXT,
            active BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            triggered_at TIMESTAMPTZ
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| NotificationError::Database(e.to_string()))?;

    for statement in [
        "CREATE INDEX IF NOT EXISTS price_alerts_active_symbol_idx ON price_alerts(symbol) WHERE active",
        "CREATE INDEX IF NOT EXISTS price_alerts_user_idx ON price_alerts(user_id, created_at DESC)",
    ] {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|e| NotificationError::Database(e.to_string()))?;
    }

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS notification_deliveries (
            id UUID PRIMARY KEY,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            event_type TEXT NOT NULL,
            category TEXT NOT NULL,
            channel TEXT NOT NULL,
            severity TEXT NOT NULL,
            subject TEXT NOT NULL,
            message TEXT NOT NULL,
            status TEXT NOT NULL,
            provider_message_id TEXT,
            error_message TEXT,
            metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            delivered_at TIMESTAMPTZ
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| NotificationError::Database(e.to_string()))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS notification_incidents (
            id UUID PRIMARY KEY,
            title TEXT NOT NULL,
            message TEXT NOT NULL,
            severity TEXT NOT NULL,
            status TEXT NOT NULL,
            created_by UUID REFERENCES users(id) ON DELETE SET NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            resolved_at TIMESTAMPTZ
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| NotificationError::Database(e.to_string()))?;

    // `read_at` powers the in-app inbox: NULL = unread. Every notification also
    // lands one canonical `channel = 'in_app'` delivery row regardless of the
    // user's email/telegram/discord preferences, so the bell always reflects it.
    sqlx::query("ALTER TABLE notification_deliveries ADD COLUMN IF NOT EXISTS read_at TIMESTAMPTZ")
        .execute(pool)
        .await
        .map_err(|e| NotificationError::Database(e.to_string()))?;

    for statement in [
        "CREATE INDEX IF NOT EXISTS notification_deliveries_user_idx ON notification_deliveries(user_id, created_at DESC)",
        "CREATE INDEX IF NOT EXISTS notification_deliveries_event_idx ON notification_deliveries(user_id, event_type, status)",
        "CREATE INDEX IF NOT EXISTS notification_deliveries_inbox_idx ON notification_deliveries(user_id, channel, read_at)",
        "CREATE INDEX IF NOT EXISTS notification_incidents_created_idx ON notification_incidents(created_at DESC)",
    ] {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|e| NotificationError::Database(e.to_string()))?;
    }

    Ok(())
}

fn parse_decimalish(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse::<f64>().ok(),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
struct ExitAlertDescriptor {
    event_key_prefix: &'static str,
    title_prefix: &'static str,
    message_reason: &'static str,
    severity: &'static str,
}

fn notification_exit_alert(exit_reason: &str) -> Option<ExitAlertDescriptor> {
    match exit_reason {
        "stop_loss" | "stop_loss_triggered" => Some(ExitAlertDescriptor {
            event_key_prefix: "stop_loss",
            title_prefix: "Stop-loss triggered",
            message_reason: "the stop-loss was triggered",
            severity: "warning",
        }),
        "take_profit" | "take_profit_hit" => Some(ExitAlertDescriptor {
            event_key_prefix: "take_profit",
            title_prefix: "Take-profit hit",
            message_reason: "the take-profit target was hit",
            severity: "success",
        }),
        "trailing_stop" | "trailing_stop_triggered" => Some(ExitAlertDescriptor {
            event_key_prefix: "trailing_stop",
            title_prefix: "Trailing stop triggered",
            message_reason: "the trailing stop was triggered",
            severity: "warning",
        }),
        "risk" | "risk_exit" => Some(ExitAlertDescriptor {
            event_key_prefix: "risk_exit",
            title_prefix: "Risk exit triggered",
            message_reason: "a risk control closed the position",
            severity: "warning",
        }),
        _ => None,
    }
}
