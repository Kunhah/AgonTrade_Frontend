use axum::{extract::Json, http::StatusCode, response::IntoResponse, Extension};
use chrono::{DateTime, Utc};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::statement::{Consistency, Statement};
use serde::{Deserialize, Serialize};
use std::{env, sync::Arc};
use thiserror::Error;
use uuid::Uuid;

const EMAIL_CONSISTENCY: Consistency = Consistency::Quorum;

#[derive(Debug, Error)]
pub enum EmailError {
    #[error("database error: {0}")]
    Database(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("configuration error: {0}")]
    Configuration(String),
    #[error("delivery error: {0}")]
    Delivery(String),
}

#[derive(Clone)]
pub struct EmailService {
    session: Arc<Session>,
    resend_api_key: String,
    from_email: String,
    app_base_url: String,
    client: reqwest::Client,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NewsletterSubscriber {
    pub email: String,
    pub subscribed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailCampaignSummary {
    pub id: Uuid,
    pub name: String,
    pub subject: String,
    pub status: String,
    pub recipient_count: i32,
    pub created_at: DateTime<Utc>,
    pub sent_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct NewsletterSubscribeRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct NewsletterUnsubscribeRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct CampaignRequest {
    pub name: String,
    pub subject: String,
    pub html: String,
    pub recipients: Option<Vec<String>>,
    pub send_to_newsletter: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct AbandonedCartRequest {
    pub email: String,
    pub name: Option<String>,
    pub checkout_url: String,
    pub items: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct FreebiesEmailRequest {
    pub email: String,
    pub name: Option<String>,
    pub subscribe_newsletter: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct ActionResponse {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum TrialEmailDay {
    Day0,
    Day1,
    Day3,
    Day5,
    Day7,
}

#[derive(Debug, Clone)]
struct SubscriberRecord {
    subscribed: bool,
    subscribed_at: Option<DateTime<Utc>>,
    unsubscribed_at: Option<DateTime<Utc>>,
}

impl EmailService {
    pub async fn new_from_env() -> Result<Self, EmailError> {
        dotenvy::dotenv().ok();

        let contact_points = env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "epochalquant_auth".to_string());

        validate_keyspace(&keyspace).map_err(EmailError::Configuration)?;

        let resend_api_key =
            env::var("RESEND_API_KEY").unwrap_or_else(|_| "".to_string());
        let from_email =
            env::var("RESEND_FROM_EMAIL").unwrap_or_else(|_| "EpochalQuant <no-reply@epochalquant.trading>".to_string());
        let app_base_url =
            env::var("APP_BASE_URL").unwrap_or_else(|_| "http://localhost:5000".to_string());

        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| EmailError::Database(e.to_string()))?,
        );

        println!("📦 EmailService initialized with Cassandra database");

        Ok(Self {
            session,
            resend_api_key,
            from_email,
            app_base_url,
            client: reqwest::Client::new(),
        })
    }

    pub async fn send_confirmation_email(
        &self,
        email: &str,
        username: &str,
        token: &str,
    ) -> Result<(), EmailError> {
        let confirmation_link =
            format!("{}/api/auth/confirm/{}", self.app_base_url, token);
        let html = confirmation_email_html(username, &confirmation_link);
        self.send_email(
            &[email.to_string()],
            "Confirm your EpochalQuant login",
            &html,
        )
        .await
    }

    pub async fn send_two_factor_code_email(
        &self,
        email: &str,
        username: &str,
        code: &str,
        reason: &str,
    ) -> Result<(), EmailError> {
        let reason_text = match reason {
            "admin_login" => "Admin login requires mandatory two-factor verification.",
            "device_change" => "We detected a login from a new IP and machine fingerprint.",
            _ => "Two-factor verification is required for this login.",
        };
        let html = format!(
            r#"<!doctype html>
<html>
<body style="font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; padding: 24px;">
  <div style="max-width: 640px; margin: 0 auto; background: #0f1a2f; padding: 24px; border-radius: 12px;">
    <h2 style="margin-top: 0;">EpochalQuant security code</h2>
    <p>Hi {username},</p>
    <p>{reason_text}</p>
    <p style="font-size: 24px; font-weight: bold; letter-spacing: 4px; margin: 18px 0;">{code}</p>
    <p>This code expires in 10 minutes.</p>
    <p style="color: #9fb3c8; font-size: 12px;">If you did not request this login, reset your password immediately.</p>
  </div>
</body>
</html>"#,
            username = username,
            reason_text = reason_text,
            code = code
        );
        self.send_email(
            &[email.to_string()],
            "Your EpochalQuant 2FA code",
            &html,
        )
        .await
    }

    pub async fn send_admin_login_approval_alert(
        &self,
        recipients: &[String],
        target_username: &str,
        target_email: &str,
        request_id: Uuid,
        ip: Option<&str>,
        machine_fingerprint: Option<&str>,
    ) -> Result<(), EmailError> {
        if recipients.is_empty() {
            return Ok(());
        }
        let ip_value = ip.unwrap_or("unknown");
        let fp_value = machine_fingerprint.unwrap_or("unknown");
        let html = format!(
            r#"<!doctype html>
<html>
<body style="font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; padding: 24px;">
  <div style="max-width: 680px; margin: 0 auto; background: #0f1a2f; padding: 24px; border-radius: 12px;">
    <h2 style="margin-top: 0;">Admin login blocked pending approval</h2>
    <p>An admin login attempt was blocked because both IP and machine fingerprint changed.</p>
    <p><strong>Admin:</strong> {target_username} ({target_email})</p>
    <p><strong>IP:</strong> {ip_value}</p>
    <p><strong>Machine fingerprint:</strong> {fp_value}</p>
    <p><strong>Request ID:</strong> {request_id}</p>
    <p>Approve this request from the admin security endpoint to allow login.</p>
  </div>
</body>
</html>"#,
            target_username = target_username,
            target_email = target_email,
            ip_value = ip_value,
            fp_value = fp_value,
            request_id = request_id
        );
        self.send_email(
            recipients,
            "EpochalQuant admin login approval required",
            &html,
        )
        .await
    }

    pub async fn send_welcome_email(
        &self,
        email: &str,
        username: &str,
    ) -> Result<(), EmailError> {
        let html = welcome_email_html(username);
        self.send_email(
            &[email.to_string()],
            "Welcome to EpochalQuant",
            &html,
        )
        .await
    }

    pub async fn send_newsletter_welcome_email(
        &self,
        email: &str,
    ) -> Result<(), EmailError> {
        let html = newsletter_welcome_html();
        self.send_email(
            &[email.to_string()],
            "Welcome to the EpochalQuant newsletter",
            &html,
        )
        .await
    }

    pub async fn send_subscription_confirmation_email(
        &self,
        email: &str,
        tier_name: &str,
        billing_period: &str,
        amount_cents: Option<i64>,
        coupon_code: Option<&str>,
        coupon_percent: Option<i32>,
    ) -> Result<(), EmailError> {
        let html = subscription_confirmation_html(
            tier_name,
            billing_period,
            amount_cents,
            coupon_code,
            coupon_percent,
        );
        self.send_email(
            &[email.to_string()],
            "Your EpochalQuant subscription is active",
            &html,
        )
        .await
    }

    pub async fn send_trial_sequence_email(
        &self,
        email: &str,
        username: &str,
        day: TrialEmailDay,
    ) -> Result<(), EmailError> {
        let subject = trial_email_subject(day);
        let html = trial_sequence_html(day, username, &self.app_base_url);
        self.send_email(&[email.to_string()], subject, &html)
            .await
    }

    pub async fn send_freebies_email(
        &self,
        email: &str,
        name: Option<&str>,
    ) -> Result<(), EmailError> {
        validate_email(email)?;
        let html = freebies_email_html(name.unwrap_or("trader"), &self.app_base_url);
        self.send_email(
            &[email.to_string()],
            "Your EpochalQuant resource vault is ready",
            &html,
        )
        .await
    }

    pub async fn send_abandoned_cart_email(
        &self,
        payload: AbandonedCartRequest,
    ) -> Result<(), EmailError> {
        let name = payload
            .name
            .clone()
            .unwrap_or_else(|| "trader".to_string());
        let items = payload
            .items
            .unwrap_or_default()
            .into_iter()
            .map(|item| format!("<li>{}</li>", item))
            .collect::<Vec<String>>()
            .join("");
        let items_block = if items.is_empty() {
            "".to_string()
        } else {
            format!("<ul>{}</ul>", items)
        };

        let html = format!(
            r#"<!doctype html>
<html>
<body style="font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; padding: 24px;">
  <div style="max-width: 640px; margin: 0 auto; background: #0f1a2f; padding: 24px; border-radius: 12px;">
    <h2 style="margin-top: 0;">Finish your EpochalQuant checkout</h2>
    <p>Hi {name},</p>
    <p>You left a subscription checkout in progress. Your plan is still reserved.</p>
    {items_block}
    <p style="margin-top: 24px;">
      <a href="{checkout_url}" style="background: #4ade80; color: #0b1324; padding: 12px 18px; border-radius: 8px; text-decoration: none;">Resume checkout</a>
    </p>
    <p style="color: #9fb3c8; font-size: 12px;">If you didn't start this checkout, you can ignore this email.</p>
  </div>
</body>
</html>"#,
            name = name,
            checkout_url = payload.checkout_url,
            items_block = items_block
        );

        self.send_email(
            &[payload.email],
            "Complete your EpochalQuant subscription",
            &html,
        )
        .await
    }

    pub async fn subscribe_newsletter(
        &self,
        email: &str,
    ) -> Result<(), EmailError> {
        validate_email(email)?;
        let email = email.trim().to_lowercase();

        let existing = self.fetch_subscriber(&email).await?;
        if let Some(record) = existing {
            if record.subscribed {
                if let Some(subscribed_at) = record.subscribed_at {
                    let mut delete_query = Statement::new(
                        "DELETE FROM newsletter_subscribers_by_status WHERE subscribed = ? AND subscribed_at = ? AND email = ?",
                    );
                    delete_query.set_consistency(EMAIL_CONSISTENCY);
                    self.session
                        .query_unpaged(delete_query, (true, subscribed_at, email.as_str()))
                        .await
                        .ok();
                }
            }
        }

        let now = Utc::now();
        let mut upsert = Statement::new(
            "INSERT INTO newsletter_subscribers (email, subscribed, subscribed_at, unsubscribed_at) VALUES (?, ?, ?, ?)",
        );
        upsert.set_consistency(EMAIL_CONSISTENCY);
        self.session
            .query_unpaged(
                upsert,
                (email.as_str(), true, now, Option::<DateTime<Utc>>::None),
            )
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let mut by_status = Statement::new(
            "INSERT INTO newsletter_subscribers_by_status (subscribed, subscribed_at, email, unsubscribed_at) VALUES (?, ?, ?, ?)",
        );
        by_status.set_consistency(EMAIL_CONSISTENCY);
        self.session
            .query_unpaged(
                by_status,
                (true, now, email.as_str(), Option::<DateTime<Utc>>::None),
            )
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        self.send_newsletter_welcome_email(&email).await
    }

    pub async fn unsubscribe_newsletter(
        &self,
        email: &str,
    ) -> Result<(), EmailError> {
        validate_email(email)?;
        let email = email.trim().to_lowercase();

        let existing = self.fetch_subscriber(&email).await?;
        if let Some(record) = existing.as_ref() {
            if record.subscribed {
                if let Some(subscribed_at) = record.subscribed_at {
                    let mut delete_query = Statement::new(
                        "DELETE FROM newsletter_subscribers_by_status WHERE subscribed = ? AND subscribed_at = ? AND email = ?",
                    );
                    delete_query.set_consistency(EMAIL_CONSISTENCY);
                    self.session
                        .query_unpaged(delete_query, (true, subscribed_at, email.as_str()))
                        .await
                        .ok();
                }
            }
        }

        let now = Utc::now();
        let subscribed_at = existing
            .as_ref()
            .and_then(|record| record.subscribed_at)
            .unwrap_or(now);
        let mut update = Statement::new(
            "INSERT INTO newsletter_subscribers (email, subscribed, subscribed_at, unsubscribed_at) VALUES (?, ?, ?, ?)",
        );
        update.set_consistency(EMAIL_CONSISTENCY);
        self.session
            .query_unpaged(
                update,
                (email.as_str(), false, subscribed_at, Some(now)),
            )
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        Ok(())
    }

    pub async fn list_newsletter_subscribers(
        &self,
    ) -> Result<Vec<NewsletterSubscriber>, EmailError> {
        let mut query = Statement::new(
            "SELECT email, subscribed_at FROM newsletter_subscribers_by_status WHERE subscribed = ?",
        );
        query.set_consistency(EMAIL_CONSISTENCY);

        let result = self
            .session
            .query_unpaged(query, (true,))
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| EmailError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(String, Option<DateTime<Utc>>)>()
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let mut subscribers = Vec::new();
        while let Some(row) = rows
            .next()
            .transpose()
            .map_err(|e| EmailError::Database(e.to_string()))?
        {
            let (email, subscribed_at) = row;
            subscribers.push(NewsletterSubscriber {
                email,
                subscribed_at,
            });
        }

        Ok(subscribers)
    }

    pub async fn send_campaign(
        &self,
        payload: CampaignRequest,
    ) -> Result<EmailCampaignSummary, EmailError> {
        if payload.name.trim().is_empty() || payload.subject.trim().is_empty() {
            return Err(EmailError::Validation(
                "name and subject are required".into(),
            ));
        }
        if payload.html.trim().is_empty() {
            return Err(EmailError::Validation("html is required".into()));
        }

        let mut recipients = payload.recipients.unwrap_or_default();
        if payload.send_to_newsletter.unwrap_or(false) {
            let subscribers = self.list_newsletter_subscribers().await?;
            for sub in subscribers {
                recipients.push(sub.email);
            }
        }

        recipients.retain(|email| !email.trim().is_empty());
        recipients.sort();
        recipients.dedup();

        if recipients.is_empty() {
            return Err(EmailError::Validation(
                "no recipients available".into(),
            ));
        }

        let campaign_id = Uuid::new_v4();
        let created_at = Utc::now();

        let mut insert = Statement::new(
            "INSERT INTO email_campaigns (id, name, subject, html, status, recipient_count, created_at, sent_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        );
        insert.set_consistency(EMAIL_CONSISTENCY);
        self.session
            .query_unpaged(
                insert,
                (
                    campaign_id,
                    &payload.name,
                    &payload.subject,
                    &payload.html,
                    "sending",
                    recipients.len() as i32,
                    created_at,
                    Option::<DateTime<Utc>>::None,
                ),
            )
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let mut insert_index = Statement::new(
            "INSERT INTO email_campaigns_by_created (bucket, created_at, id, name, subject, status, recipient_count, sent_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        );
        insert_index.set_consistency(EMAIL_CONSISTENCY);
        self.session
            .query_unpaged(
                insert_index,
                (
                    "all",
                    created_at,
                    campaign_id,
                    &payload.name,
                    &payload.subject,
                    "sending",
                    recipients.len() as i32,
                    Option::<DateTime<Utc>>::None,
                ),
            )
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let send_result = self
            .send_email(&recipients, &payload.subject, &payload.html)
            .await;

        let (status, sent_at) = match send_result {
            Ok(_) => ("sent", Some(Utc::now())),
            Err(_) => ("failed", None),
        };

        let mut update = Statement::new(
            "UPDATE email_campaigns SET status = ?, sent_at = ? WHERE id = ?",
        );
        update.set_consistency(EMAIL_CONSISTENCY);
        let _ = self
            .session
            .query_unpaged(update, (status, sent_at, campaign_id))
            .await;

        let mut update_index = Statement::new(
            "UPDATE email_campaigns_by_created SET status = ?, sent_at = ? WHERE bucket = ? AND created_at = ? AND id = ?",
        );
        update_index.set_consistency(EMAIL_CONSISTENCY);
        let _ = self
            .session
            .query_unpaged(update_index, (status, sent_at, "all", created_at, campaign_id))
            .await;

        send_result?;

        Ok(EmailCampaignSummary {
            id: campaign_id,
            name: payload.name,
            subject: payload.subject,
            status: status.to_string(),
            recipient_count: recipients.len() as i32,
            created_at,
            sent_at,
        })
    }

    pub async fn list_campaigns(
        &self,
    ) -> Result<Vec<EmailCampaignSummary>, EmailError> {
        let mut query = Statement::new(
            "SELECT id, name, subject, status, recipient_count, created_at, sent_at FROM email_campaigns_by_created WHERE bucket = ?",
        );
        query.set_consistency(EMAIL_CONSISTENCY);
        let result = self
            .session
            .query_unpaged(query, ("all",))
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| EmailError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(
                Uuid,
                String,
                String,
                String,
                i32,
                DateTime<Utc>,
                Option<DateTime<Utc>>,
            )>()
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let mut campaigns = Vec::new();
        while let Some(row) = rows
            .next()
            .transpose()
            .map_err(|e| EmailError::Database(e.to_string()))?
        {
            let (id, name, subject, status, recipient_count, created_at, sent_at) = row;
            campaigns.push(EmailCampaignSummary {
                id,
                name,
                subject,
                status,
                recipient_count,
                created_at,
                sent_at,
            });
        }

        Ok(campaigns)
    }

    async fn send_email(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        if self.resend_api_key.trim().is_empty() {
            return Err(EmailError::Configuration(
                "RESEND_API_KEY missing".into(),
            ));
        }
        let payload = serde_json::json!({
            "from": self.from_email,
            "to": recipients,
            "subject": subject,
            "html": html,
        });

        let response = self
            .client
            .post("https://api.resend.com/emails")
            .header("Authorization", format!("Bearer {}", self.resend_api_key))
            .json(&payload)
            .send()
            .await
            .map_err(|e| EmailError::Delivery(e.to_string()))?;

        if response.status().is_success() {
            Ok(())
        } else {
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".into());
            Err(EmailError::Delivery(text))
        }
    }

    async fn fetch_subscriber(
        &self,
        email: &str,
    ) -> Result<Option<SubscriberRecord>, EmailError> {
        let mut query = Statement::new(
            "SELECT subscribed, subscribed_at, unsubscribed_at FROM newsletter_subscribers WHERE email = ?",
        );
        query.set_consistency(EMAIL_CONSISTENCY);
        let result = self
            .session
            .query_unpaged(query, (email,))
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| EmailError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(bool, Option<DateTime<Utc>>, Option<DateTime<Utc>>)>()
            .map_err(|e| EmailError::Database(e.to_string()))?;
        let row = rows
            .next()
            .transpose()
            .map_err(|e| EmailError::Database(e.to_string()))?;
        Ok(row.map(|(subscribed, subscribed_at, unsubscribed_at)| SubscriberRecord {
            subscribed,
            subscribed_at,
            unsubscribed_at,
        }))
    }
}

pub async fn subscribe_newsletter(
    Extension(email_service): Extension<Arc<EmailService>>,
    Json(payload): Json<NewsletterSubscribeRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    email_service
        .subscribe_newsletter(&payload.email)
        .await
        .map_err(map_email_error)?;
    Ok(Json(ActionResponse {
        success: true,
        message: "Subscribed to newsletter.".to_string(),
    }))
}

pub async fn unsubscribe_newsletter(
    Extension(email_service): Extension<Arc<EmailService>>,
    Json(payload): Json<NewsletterUnsubscribeRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    email_service
        .unsubscribe_newsletter(&payload.email)
        .await
        .map_err(map_email_error)?;
    Ok(Json(ActionResponse {
        success: true,
        message: "Unsubscribed from newsletter.".to_string(),
    }))
}

pub async fn list_newsletter_subscribers(
    Extension(email_service): Extension<Arc<EmailService>>,
) -> Result<Json<Vec<NewsletterSubscriber>>, StatusCode> {
    let subscribers = email_service
        .list_newsletter_subscribers()
        .await
        .map_err(map_email_error)?;
    Ok(Json(subscribers))
}

pub async fn send_campaign(
    Extension(email_service): Extension<Arc<EmailService>>,
    Json(payload): Json<CampaignRequest>,
) -> Result<Json<EmailCampaignSummary>, StatusCode> {
    let summary = email_service
        .send_campaign(payload)
        .await
        .map_err(map_email_error)?;
    Ok(Json(summary))
}

pub async fn list_campaigns(
    Extension(email_service): Extension<Arc<EmailService>>,
) -> Result<Json<Vec<EmailCampaignSummary>>, StatusCode> {
    let campaigns = email_service
        .list_campaigns()
        .await
        .map_err(map_email_error)?;
    Ok(Json(campaigns))
}

pub async fn send_abandoned_cart(
    Extension(email_service): Extension<Arc<EmailService>>,
    Json(payload): Json<AbandonedCartRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    email_service
        .send_abandoned_cart_email(payload)
        .await
        .map_err(map_email_error)?;
    Ok(Json(ActionResponse {
        success: true,
        message: "Abandoned cart email sent.".to_string(),
    }))
}

pub async fn send_freebies_email(
    Extension(email_service): Extension<Arc<EmailService>>,
    Json(payload): Json<FreebiesEmailRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let email = payload.email.trim().to_lowercase();
    email_service
        .send_freebies_email(&email, payload.name.as_deref())
        .await
        .map_err(map_email_error)?;

    if payload.subscribe_newsletter.unwrap_or(false) {
        if let Err(err) = email_service.subscribe_newsletter(&email).await {
            tracing::warn!("newsletter subscribe failed: {}", err);
        }
    }

    Ok(Json(ActionResponse {
        success: true,
        message: "Freebies email sent.".to_string(),
    }))
}

fn map_email_error(err: EmailError) -> StatusCode {
    match err {
        EmailError::Validation(_) => StatusCode::BAD_REQUEST,
        EmailError::Configuration(_) => StatusCode::FAILED_DEPENDENCY,
        EmailError::Database(_) | EmailError::Delivery(_) => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

fn validate_email(email: &str) -> Result<(), EmailError> {
    if email.trim().is_empty() || !email.contains('@') {
        return Err(EmailError::Validation("invalid email".into()));
    }
    Ok(())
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
            "CREATE TABLE IF NOT EXISTS newsletter_subscribers (email text PRIMARY KEY, subscribed boolean, subscribed_at timestamp, unsubscribed_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS newsletter_subscribers_by_status (subscribed boolean, subscribed_at timestamp, email text, unsubscribed_at timestamp, PRIMARY KEY (subscribed, subscribed_at, email)) WITH CLUSTERING ORDER BY (subscribed_at DESC, email ASC)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS email_campaigns (id uuid PRIMARY KEY, name text, subject text, html text, status text, recipient_count int, created_at timestamp, sent_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS email_campaigns_by_created (bucket text, created_at timestamp, id uuid, name text, subject text, status text, recipient_count int, sent_at timestamp, PRIMARY KEY (bucket, created_at, id)) WITH CLUSTERING ORDER BY (created_at DESC, id ASC)",
            &[],
        )
        .await;

    Ok(session)
}

fn validate_keyspace(keyspace: &str) -> Result<(), String> {
    let mut chars = keyspace.chars();
    let first = chars
        .next()
        .ok_or_else(|| "Keyspace name is empty".to_string())?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(
            "Invalid keyspace name: must start with a letter or underscore".to_string(),
        );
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

fn confirmation_email_html(username: &str, link: &str) -> String {
    format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <title>Confirm your EpochalQuant account</title>
  <style>
    body {{ margin: 0; padding: 0; font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; }}
    .wrapper {{ padding: 32px 12px; }}
    .card {{ max-width: 640px; margin: 0 auto; background: #0f1a2f; border: 1px solid #1e2b45; border-radius: 18px; overflow: hidden; }}
    .header {{ padding: 24px 28px 0 28px; display: flex; align-items: center; gap: 12px; }}
    .logo {{ width: 40px; height: 40px; border-radius: 12px; background: linear-gradient(135deg, #60f3a6, #2dd4bf); display: grid; place-items: center; color: #0b1324; font-weight: 800; }}
    .title {{ font-size: 1.4rem; font-weight: 700; }}
    .hero {{ padding: 12px 28px 24px 28px; }}
    h1 {{ margin: 14px 0 6px 0; font-size: 1.9rem; }}
    p {{ margin: 10px 0; color: #9fb3c8; line-height: 1.6; }}
    .cta {{ display: inline-block; margin-top: 18px; padding: 14px 22px; background: linear-gradient(135deg, #4ade80, #22c55e); color: #0b1324; font-weight: 700; text-decoration: none; border-radius: 12px; }}
    .footer {{ padding: 18px 28px 26px 28px; border-top: 1px solid #1e2b45; color: #9fb3c8; font-size: 0.9rem; background: rgba(255, 255, 255, 0.02); }}
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="header">
        <div class="logo">K</div>
        <div class="title">EpochalQuant</div>
      </div>
      <div class="hero">
        <h1>Hi {username}, confirm your account</h1>
        <p>Thanks for joining EpochalQuant. Click below to activate your account and access your dashboard.</p>
        <a class="cta" href="{link}">Confirm my account</a>
        <p>If you did not create an account, ignore this email.</p>
      </div>
      <div class="footer">
        EpochalQuant · Trading bots for a new era · https://epochalquant.trading
      </div>
    </div>
  </div>
</body>
</html>"#,
        username = username,
        link = link
    )
}

fn welcome_email_html(username: &str) -> String {
    format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <title>Welcome to EpochalQuant</title>
  <style>
    body {{ margin: 0; padding: 0; font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; }}
    .wrapper {{ padding: 32px 12px; }}
    .card {{ max-width: 640px; margin: 0 auto; background: #0f1a2f; border: 1px solid #1e2b45; border-radius: 18px; overflow: hidden; }}
    .header {{ padding: 24px 28px 0 28px; display: flex; align-items: center; gap: 12px; }}
    .logo {{ width: 40px; height: 40px; border-radius: 12px; background: linear-gradient(135deg, #60f3a6, #2dd4bf); display: grid; place-items: center; color: #0b1324; font-weight: 800; }}
    .title {{ font-size: 1.4rem; font-weight: 700; }}
    .hero {{ padding: 12px 28px 24px 28px; }}
    h1 {{ margin: 14px 0 6px 0; font-size: 1.9rem; }}
    p {{ margin: 10px 0; color: #9fb3c8; line-height: 1.6; }}
    .cta {{ display: inline-block; margin-top: 18px; padding: 14px 22px; background: linear-gradient(135deg, #4ade80, #22c55e); color: #0b1324; font-weight: 700; text-decoration: none; border-radius: 12px; }}
    .footer {{ padding: 18px 28px 26px 28px; border-top: 1px solid #1e2b45; color: #9fb3c8; font-size: 0.9rem; background: rgba(255, 255, 255, 0.02); }}
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="header">
        <div class="logo">K</div>
        <div class="title">EpochalQuant</div>
      </div>
      <div class="hero">
        <h1>Welcome aboard, {username}</h1>
        <p>Your cockpit is ready. Explore the dashboard, connect your exchange, and launch your first bot.</p>
        <a class="cta" href="https://epochalquant.trading/dashboard">Go to dashboard</a>
        <p>If you need anything, reply to this email and our team will help.</p>
      </div>
      <div class="footer">
        EpochalQuant · Trading bots for a new era · https://epochalquant.trading
      </div>
    </div>
  </div>
</body>
</html>"#,
        username = username
    )
}

fn newsletter_welcome_html() -> String {
    r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <title>Welcome to the EpochalQuant newsletter</title>
  <style>
    body { margin: 0; padding: 0; font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; }
    .wrapper { padding: 32px 12px; }
    .card { max-width: 640px; margin: 0 auto; background: #0f1a2f; border: 1px solid #1e2b45; border-radius: 18px; overflow: hidden; }
    .hero { padding: 24px 28px; }
    h1 { margin: 0 0 10px 0; font-size: 1.9rem; }
    p { margin: 10px 0; color: #9fb3c8; line-height: 1.6; }
    .cta { display: inline-block; margin-top: 16px; padding: 12px 18px; background: linear-gradient(135deg, #4ade80, #22c55e); color: #0b1324; font-weight: 700; text-decoration: none; border-radius: 12px; }
    .footer { padding: 18px 28px 26px 28px; border-top: 1px solid #1e2b45; color: #9fb3c8; font-size: 0.9rem; background: rgba(255, 255, 255, 0.02); }
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="hero">
        <h1>You're in.</h1>
        <p>Thanks for subscribing. We will send product drops, market signals, and strategy guides.</p>
        <a class="cta" href="https://epochalquant.trading/blog">Read the latest</a>
      </div>
      <div class="footer">
        EpochalQuant · Trading bots for a new era · https://epochalquant.trading
      </div>
    </div>
  </div>
</body>
</html>"#.to_string()
}

fn subscription_confirmation_html(
    tier_name: &str,
    billing_period: &str,
    amount_cents: Option<i64>,
    coupon_code: Option<&str>,
    coupon_percent: Option<i32>,
) -> String {
    let amount_line = amount_cents
        .map(|amount| format!("${:.2}", (amount as f64) / 100.0))
        .unwrap_or_else(|| "N/A".to_string());
    let coupon_line = match (coupon_code, coupon_percent) {
        (Some(code), Some(percent)) => {
            format!("<p>Coupon applied: <strong>{}</strong> ({}% off)</p>", code, percent)
        }
        _ => "".to_string(),
    };

    format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <title>Your EpochalQuant subscription is active</title>
  <style>
    body {{ margin: 0; padding: 0; font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; }}
    .wrapper {{ padding: 32px 12px; }}
    .card {{ max-width: 640px; margin: 0 auto; background: #0f1a2f; border: 1px solid #1e2b45; border-radius: 18px; overflow: hidden; }}
    .hero {{ padding: 24px 28px; }}
    h1 {{ margin: 0 0 10px 0; font-size: 1.9rem; }}
    p {{ margin: 10px 0; color: #9fb3c8; line-height: 1.6; }}
    .highlight {{ color: #e8f0ff; font-weight: 700; }}
    .cta {{ display: inline-block; margin-top: 16px; padding: 12px 18px; background: linear-gradient(135deg, #4ade80, #22c55e); color: #0b1324; font-weight: 700; text-decoration: none; border-radius: 12px; }}
    .footer {{ padding: 18px 28px 26px 28px; border-top: 1px solid #1e2b45; color: #9fb3c8; font-size: 0.9rem; background: rgba(255, 255, 255, 0.02); }}
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="hero">
        <h1>Subscription active</h1>
        <p>Plan: <span class="highlight">{tier_name}</span></p>
        <p>Billing: <span class="highlight">{billing_period}</span></p>
        <p>Charged: <span class="highlight">{amount_line}</span></p>
        {coupon_line}
        <a class="cta" href="https://epochalquant.trading/dashboard">Open dashboard</a>
      </div>
      <div class="footer">
        EpochalQuant · Trading bots for a new era · https://epochalquant.trading
      </div>
    </div>
  </div>
</body>
</html>"#,
        tier_name = tier_name,
        billing_period = billing_period,
        amount_line = amount_line,
        coupon_line = coupon_line
    )
}

fn freebies_email_html(name: &str, app_base_url: &str) -> String {
    let vault_url = format!("{}/freebies", app_base_url.trim_end_matches('/'));
    format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <title>Your EpochalQuant resource vault is ready</title>
  <style>
    body {{ margin: 0; padding: 0; font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; }}
    .wrapper {{ padding: 32px 12px; }}
    .card {{ max-width: 640px; margin: 0 auto; background: #0f1a2f; border: 1px solid #1e2b45; border-radius: 18px; overflow: hidden; }}
    .hero {{ padding: 24px 28px; }}
    h1 {{ margin: 0 0 10px 0; font-size: 1.9rem; }}
    p {{ margin: 10px 0; color: #9fb3c8; line-height: 1.6; }}
    .cta {{ display: inline-block; margin-top: 16px; padding: 12px 18px; background: linear-gradient(135deg, #f4c46b, #f59e0b); color: #0b1324; font-weight: 700; text-decoration: none; border-radius: 12px; }}
    .footer {{ padding: 18px 28px 26px 28px; border-top: 1px solid #1e2b45; color: #9fb3c8; font-size: 0.9rem; background: rgba(255, 255, 255, 0.02); }}
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="hero">
        <h1>Your resource vault is ready</h1>
        <p>Hi {name},</p>
        <p>Your starter library is unlocked. Grab the e-books and playbooks, then activate your free month to try EpochalQuant end-to-end.</p>
        <a class="cta" href="{vault_url}">Open the vault</a>
      </div>
      <div class="footer">
        EpochalQuant · Trading bots for a new era · https://epochalquant.trading
      </div>
    </div>
  </div>
</body>
</html>"#,
        name = name,
        vault_url = vault_url
    )
}

fn trial_email_subject(day: TrialEmailDay) -> &'static str {
    match day {
        TrialEmailDay::Day0 => "Your EpochalQuant free month is active",
        TrialEmailDay::Day1 => "Why most trading bots fail (and how to avoid it)",
        TrialEmailDay::Day3 => "A conservative bot setup you can copy",
        TrialEmailDay::Day5 => "Risk, drawdown, and capital: straight answers",
        TrialEmailDay::Day7 => "Your trial is ending soon - lock in your discount",
    }
}

fn trial_sequence_html(
    day: TrialEmailDay,
    username: &str,
    app_base_url: &str,
) -> String {
    let name = if username.trim().is_empty() { "there" } else { username };
    let dashboard_url = format!("{}/dashboard", app_base_url.trim_end_matches('/'));
    let (headline, body, cta_label) = match day {
        TrialEmailDay::Day0 => (
            "Your free month is live",
            r#"Your 30-day trial is active. The fastest way to see value is to launch a conservative bot and watch the first cycle complete.
<br /><br />
Your next step: deploy one bot using the starter playbook, then let it run for a full day."#,
            "Launch my first bot",
        ),
        TrialEmailDay::Day1 => (
            "Why most bots fail",
            r#"Most bots fail because they overtrade, ignore risk limits, or run with no clear thesis.
<br /><br />
EpochalQuant is designed to keep you in control: tighter risk caps, clear guardrails, and a focus on repeatable setups."#,
            "Review the risk checklist",
        ),
        TrialEmailDay::Day3 => (
            "A setup you can copy today",
            r#"Try a conservative momentum setup using RSI + MACD confirmation.
<br /><br />
Keep position sizing small, use a stop-loss, and run it in a calm market window before scaling."#,
            "Open the playbook",
        ),
        TrialEmailDay::Day5 => (
            "Risk, drawdown, capital: honest answers",
            r#"You do not need huge capital to start. The goal of the trial is to validate your process, not max returns.
<br /><br />
Focus on repeatability, low drawdown, and a clear exit plan before you scale."#,
            "See risk controls",
        ),
        TrialEmailDay::Day7 => (
            "Your trial is ending soon",
            r#"If EpochalQuant has helped you build a repeatable process, this is the moment to lock in your first-year discount.
<br /><br />
Upgrade before your trial ends to keep your bots running without interruption."#,
            "Claim my discount",
        ),
    };

    format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <title>{headline}</title>
  <style>
    body {{ margin: 0; padding: 0; font-family: Arial, sans-serif; background: #0b1324; color: #e8f0ff; }}
    .wrapper {{ padding: 32px 12px; }}
    .card {{ max-width: 640px; margin: 0 auto; background: #0f1a2f; border: 1px solid #1e2b45; border-radius: 18px; overflow: hidden; }}
    .hero {{ padding: 24px 28px; }}
    h1 {{ margin: 0 0 10px 0; font-size: 1.9rem; }}
    p {{ margin: 12px 0; color: #9fb3c8; line-height: 1.6; }}
    .cta {{ display: inline-block; margin-top: 16px; padding: 12px 18px; background: linear-gradient(135deg, #4ade80, #22c55e); color: #0b1324; font-weight: 700; text-decoration: none; border-radius: 12px; }}
    .footer {{ padding: 18px 28px 26px 28px; border-top: 1px solid #1e2b45; color: #9fb3c8; font-size: 0.9rem; background: rgba(255, 255, 255, 0.02); }}
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="hero">
        <h1>{headline}</h1>
        <p>Hi {name},</p>
        <p>{body}</p>
        <a class="cta" href="{dashboard_url}">{cta_label}</a>
      </div>
      <div class="footer">
        EpochalQuant · Trading bots for a new era · https://epochalquant.trading
      </div>
    </div>
  </div>
</body>
</html>"#,
        headline = headline,
        name = name,
        body = body,
        dashboard_url = dashboard_url,
        cta_label = cta_label
    )
}
