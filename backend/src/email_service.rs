use axum::{
    extract::{Json, Path},
    http::StatusCode,
    response::IntoResponse,
    Extension,
};
use chrono::{DateTime, Utc};
use lettre::message::{header::ContentType, Mailbox, Message};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::statement::{Consistency, Statement};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{env, sync::Arc};
use thiserror::Error;
use uuid::Uuid;

use crate::shared::cassandra;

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
    session: Option<Arc<Session>>,
    keyspace: String,
    email_provider: EmailProvider,
    resend_api_key: String,
    from_email: String,
    app_base_url: String,
    allow_confirmation_fallback: bool,
    smtp_mailer: Option<AsyncSmtpTransport<Tokio1Executor>>,
    client: reqwest::Client,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EmailProvider {
    Smtp,
    Resend,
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

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailCampaignVariantSummary {
    pub campaign_id: Uuid,
    pub label: String,
    pub subject: String,
    pub allocation_percent: i32,
    pub recipient_count: i32,
    pub status: String,
    pub sent_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailCampaignVariantReport {
    pub campaign_id: Uuid,
    pub winner_label: Option<String>,
    pub winner_basis: String,
    pub variants: Vec<EmailCampaignVariantSummary>,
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
    pub ab_test: Option<CampaignAbTestRequest>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CampaignAbTestRequest {
    pub variants: Vec<CampaignVariantRequest>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CampaignVariantRequest {
    pub label: String,
    pub subject: String,
    pub html: String,
    pub allocation_percent: Option<u8>,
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

        let contact_points =
            env::var("CASSANDRA_CONTACT_POINTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace =
            env::var("CASSANDRA_KEYSPACE").unwrap_or_else(|_| "epochalquant_auth".to_string());

        validate_keyspace(&keyspace).map_err(EmailError::Configuration)?;

        let email_provider = EmailProvider::from_env()?;
        let resend_api_key = env::var("RESEND_API_KEY").unwrap_or_else(|_| "".to_string());
        let from_email = env::var("RESEND_FROM_EMAIL")
            .unwrap_or_else(|_| "EpochalQuant <no-reply@epochalquant.cloud>".to_string());
        let app_base_url =
            env::var("APP_BASE_URL").unwrap_or_else(|_| "http://localhost:5000".to_string());
        let allow_confirmation_fallback = env::var("ALLOW_EMAIL_DELIVERY_FALLBACK")
            .map(|value| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
            })
            .unwrap_or(false);
        let smtp_mailer = match email_provider {
            EmailProvider::Smtp => Some(build_smtp_mailer_from_env()?),
            EmailProvider::Resend => None,
        };

        let session = match build_session(&contact_points, &keyspace).await {
            Ok(s) => {
                println!("📦 EmailService initialized with Cassandra database");
                Some(Arc::new(s))
            }
            Err(e) => {
                tracing::warn!(
                    "⚠️  EmailService: Cassandra unavailable ({}); email features disabled",
                    e
                );
                None
            }
        };

        tracing::info!(
            provider = ?email_provider,
            from_email = %from_email,
            resend_api_key_set = !resend_api_key.trim().is_empty(),
            "EmailService configured"
        );

        Ok(Self {
            session,
            keyspace,
            email_provider,
            resend_api_key,
            from_email,
            app_base_url,
            allow_confirmation_fallback,
            smtp_mailer,
            client: reqwest::Client::new(),
        })
    }

    fn session_ref(&self) -> Result<&Arc<Session>, EmailError> {
        self.session.as_ref().ok_or_else(|| {
            EmailError::Database("Cassandra unavailable - email features disabled".to_string())
        })
    }

    pub async fn cassandra_diagnostics(
        &self,
    ) -> Result<cassandra::CassandraDiagnosticsReport, EmailError> {
        cassandra::fetch_diagnostics(self.session_ref()?, &self.keyspace, EMAIL_CONSISTENCY)
            .await
            .map_err(EmailError::Database)
    }

    pub async fn send_confirmation_email(
        &self,
        email: &str,
        username: &str,
        token: &str,
    ) -> Result<(), EmailError> {
        let confirmation_link = format!("{}/api/auth/confirm/{}", self.app_base_url, token);
        let html = confirmation_email_html(username, &confirmation_link);
        match self
            .send_email(
                &[email.to_string()],
                "Confirm your EpochalQuant login",
                &html,
            )
            .await
        {
            Ok(()) => Ok(()),
            Err(err)
                if self.allow_confirmation_fallback && can_fallback_confirmation_email(&err) =>
            {
                tracing::warn!(
                    email = %email,
                    username = %username,
                    confirmation_link = %confirmation_link,
                    error = %err,
                    "confirmation email delivery failed; using logged-link fallback"
                );
                Ok(())
            }
            Err(err) => Err(err),
        }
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
        let html = brand_email_document(
            "EpochalQuant security code",
            &format!(
                r#"<div class="hero">
  <h1>Security code</h1>
  <p>Hi {username},</p>
  <p>{reason_text}</p>
  <p class="code-block">{code}</p>
  <p>This code expires in 10 minutes.</p>
  <p class="subtle">If you did not request this login, reset your password immediately.</p>
</div>"#,
                username = username,
                reason_text = reason_text,
                code = code
            ),
        );
        self.send_email(&[email.to_string()], "Your EpochalQuant 2FA code", &html)
            .await
    }

    pub async fn send_password_reset_email(
        &self,
        email: &str,
        username: &str,
        token: &str,
    ) -> Result<(), EmailError> {
        let reset_link = format!(
            "{}/en-us/reset-password?token={}",
            self.app_base_url.trim_end_matches('/'),
            token
        );
        let html = password_reset_email_html(username, &reset_link);
        self.send_email(
            &[email.to_string()],
            "Reset your EpochalQuant password",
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
        let html = brand_email_document(
            "Admin login blocked pending approval",
            &format!(
                r#"<div class="hero">
  <h1>Admin login blocked pending approval</h1>
  <p>An admin login attempt was blocked because both IP and machine fingerprint changed.</p>
  <p><strong>Admin:</strong> {target_username} ({target_email})</p>
  <p><strong>IP:</strong> {ip_value}</p>
  <p><strong>Machine fingerprint:</strong> {fp_value}</p>
  <p><strong>Request ID:</strong> {request_id}</p>
  <p>Approve this request from the admin security endpoint to allow login.</p>
</div>"#,
                target_username = target_username,
                target_email = target_email,
                ip_value = ip_value,
                fp_value = fp_value,
                request_id = request_id
            ),
        );
        self.send_email(
            recipients,
            "EpochalQuant admin login approval required",
            &html,
        )
        .await
    }

    pub async fn send_welcome_email(&self, email: &str, username: &str) -> Result<(), EmailError> {
        let html = welcome_email_html(username);
        self.send_email(&[email.to_string()], "Welcome to EpochalQuant", &html)
            .await
    }

    pub async fn send_newsletter_welcome_email(&self, email: &str) -> Result<(), EmailError> {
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
        self.send_email(&[email.to_string()], subject, &html).await
    }

    pub async fn send_custom_email(
        &self,
        email: &str,
        subject: &str,
        heading: &str,
        body: &str,
        action_url: Option<&str>,
        action_label: Option<&str>,
    ) -> Result<(), EmailError> {
        validate_email(email)?;
        let action_html = match action_url {
            Some(url) if !url.trim().is_empty() => format!(
                r#"<p style="margin:24px 0 0;"><a href="{url}" style="display:inline-block;padding:12px 18px;border-radius:10px;background:#16a34a;color:#04130a;text-decoration:none;font-weight:700;">{}</a></p>"#,
                action_label.unwrap_or("Open workspace"),
            ),
            _ => String::new(),
        };
        let html = format!(
            r#"<!DOCTYPE html>
<html>
<body style="margin:0;background:#0b1220;color:#e5eef8;font-family:Arial,sans-serif;">
  <div style="max-width:640px;margin:0 auto;padding:32px 20px;">
    <div style="background:#111827;border:1px solid rgba(255,255,255,0.08);border-radius:18px;padding:28px;">
      <div style="font-size:12px;letter-spacing:0.1em;text-transform:uppercase;color:#7dd3fc;margin-bottom:14px;">EpochalQuant</div>
      <h1 style="margin:0 0 14px;font-size:28px;line-height:1.15;color:#f8fafc;">{heading}</h1>
      <p style="margin:0;color:#cbd5e1;font-size:15px;line-height:1.7;">{body}</p>
      {action_html}
    </div>
  </div>
</body>
</html>"#
        );
        self.send_email(&[email.to_string()], subject, &html).await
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
        let name = payload.name.clone().unwrap_or_else(|| "trader".to_string());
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
            format!("<ul class=\"list\">{}</ul>", items)
        };

        let html = brand_email_document(
            "Finish your EpochalQuant checkout",
            &format!(
                r#"<div class="hero">
  <h1>Finish your checkout</h1>
  <p>Hi {name},</p>
  <p>You left a subscription checkout in progress. Your plan is still reserved.</p>
  {items_block}
  <a class="cta" href="{checkout_url}">Resume checkout</a>
  <p class="subtle">If you did not start this checkout, you can ignore this email.</p>
</div>"#,
                name = name,
                checkout_url = payload.checkout_url,
                items_block = items_block
            ),
        );

        self.send_email(
            &[payload.email],
            "Complete your EpochalQuant subscription",
            &html,
        )
        .await
    }

    pub async fn subscribe_newsletter(&self, email: &str) -> Result<(), EmailError> {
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
                    self.session_ref()?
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
        self.session_ref()?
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
        self.session_ref()?
            .query_unpaged(
                by_status,
                (true, now, email.as_str(), Option::<DateTime<Utc>>::None),
            )
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        self.send_newsletter_welcome_email(&email).await
    }

    pub async fn unsubscribe_newsletter(&self, email: &str) -> Result<(), EmailError> {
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
                    self.session_ref()?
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
        self.session_ref()?
            .query_unpaged(update, (email.as_str(), false, subscribed_at, Some(now)))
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
            .session_ref()?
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
        if payload.name.trim().is_empty() {
            return Err(EmailError::Validation("name is required".into()));
        }
        let ab_test = normalize_ab_test(payload.ab_test.clone())?;
        if ab_test.is_none() {
            if payload.subject.trim().is_empty() {
                return Err(EmailError::Validation("subject is required".into()));
            }
            if payload.html.trim().is_empty() {
                return Err(EmailError::Validation("html is required".into()));
            }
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
            return Err(EmailError::Validation("no recipients available".into()));
        }

        let campaign_id = Uuid::new_v4();
        let created_at = Utc::now();
        let campaign_subject = ab_test
            .as_ref()
            .map(|variants| {
                format!(
                    "A/B test: {}",
                    variants
                        .iter()
                        .map(|variant| variant.label.as_str())
                        .collect::<Vec<_>>()
                        .join(" vs ")
                )
            })
            .unwrap_or_else(|| payload.subject.clone());
        let campaign_html = if ab_test.is_some() {
            "<p>A/B test campaign variants stored separately.</p>".to_string()
        } else {
            payload.html.clone()
        };

        let mut insert = Statement::new(
            "INSERT INTO email_campaigns (id, name, subject, html, status, recipient_count, created_at, sent_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        );
        insert.set_consistency(EMAIL_CONSISTENCY);
        self.session_ref()?
            .query_unpaged(
                insert,
                (
                    campaign_id,
                    &payload.name,
                    &campaign_subject,
                    &campaign_html,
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
        self.session_ref()?
            .query_unpaged(
                insert_index,
                (
                    "all",
                    created_at,
                    campaign_id,
                    &payload.name,
                    &campaign_subject,
                    "sending",
                    recipients.len() as i32,
                    Option::<DateTime<Utc>>::None,
                ),
            )
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let send_result = if let Some(variants) = ab_test {
            self.send_ab_test_campaign(campaign_id, created_at, &recipients, &variants)
                .await
        } else {
            self.send_email(&recipients, &payload.subject, &payload.html)
                .await
        };

        let (status, sent_at) = match send_result {
            Ok(_) => ("sent", Some(Utc::now())),
            Err(_) => ("failed", None),
        };

        let mut update =
            Statement::new("UPDATE email_campaigns SET status = ?, sent_at = ? WHERE id = ?");
        update.set_consistency(EMAIL_CONSISTENCY);
        if let Ok(s) = self.session_ref() {
            let _ = s
                .query_unpaged(update, (status, sent_at, campaign_id))
                .await;
        }

        let mut update_index = Statement::new(
            "UPDATE email_campaigns_by_created SET status = ?, sent_at = ? WHERE bucket = ? AND created_at = ? AND id = ?",
        );
        update_index.set_consistency(EMAIL_CONSISTENCY);
        if let Ok(s) = self.session_ref() {
            let _ = s
                .query_unpaged(
                    update_index,
                    (status, sent_at, "all", created_at, campaign_id),
                )
                .await;
        }

        send_result?;

        Ok(EmailCampaignSummary {
            id: campaign_id,
            name: payload.name,
            subject: campaign_subject,
            status: status.to_string(),
            recipient_count: recipients.len() as i32,
            created_at,
            sent_at,
        })
    }

    async fn send_ab_test_campaign(
        &self,
        campaign_id: Uuid,
        created_at: DateTime<Utc>,
        recipients: &[String],
        variants: &[CampaignVariant],
    ) -> Result<(), EmailError> {
        let recipient_groups = assign_recipients_to_variants(recipients, variants);
        for (variant, assigned) in variants.iter().zip(recipient_groups.iter()) {
            self.persist_campaign_variant(
                campaign_id,
                created_at,
                variant,
                assigned.len() as i32,
                "sending",
                None,
            )
            .await?;
        }

        let mut first_err: Option<EmailError> = None;
        for (variant, assigned) in variants.iter().zip(recipient_groups.iter()) {
            let send_outcome = if assigned.is_empty() {
                Ok(())
            } else {
                self.send_email(assigned, &variant.subject, &variant.html)
                    .await
            };
            let (status, sent_at) = match send_outcome {
                Ok(()) => ("sent", Some(Utc::now())),
                Err(err) => {
                    if first_err.is_none() {
                        first_err = Some(err);
                    }
                    ("failed", None)
                }
            };
            let _ = self
                .persist_campaign_variant(
                    campaign_id,
                    created_at,
                    variant,
                    assigned.len() as i32,
                    status,
                    sent_at,
                )
                .await;
        }

        if let Some(err) = first_err {
            return Err(err);
        }
        Ok(())
    }

    async fn persist_campaign_variant(
        &self,
        campaign_id: Uuid,
        created_at: DateTime<Utc>,
        variant: &CampaignVariant,
        recipient_count: i32,
        status: &str,
        sent_at: Option<DateTime<Utc>>,
    ) -> Result<(), EmailError> {
        let mut insert = Statement::new(
            "INSERT INTO email_campaign_variants (campaign_id, label, subject, html, allocation_percent, recipient_count, status, created_at, sent_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        );
        insert.set_consistency(EMAIL_CONSISTENCY);
        self.session_ref()?
            .query_unpaged(
                insert,
                (
                    campaign_id,
                    &variant.label,
                    &variant.subject,
                    &variant.html,
                    variant.allocation_percent as i32,
                    recipient_count,
                    status,
                    created_at,
                    sent_at,
                ),
            )
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn list_campaigns(&self) -> Result<Vec<EmailCampaignSummary>, EmailError> {
        let mut query = Statement::new(
            "SELECT id, name, subject, status, recipient_count, created_at, sent_at FROM email_campaigns_by_created WHERE bucket = ?",
        );
        query.set_consistency(EMAIL_CONSISTENCY);
        let result = self
            .session_ref()?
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

    pub async fn campaign_variant_report(
        &self,
        campaign_id: Uuid,
    ) -> Result<EmailCampaignVariantReport, EmailError> {
        let mut query = Statement::new(
            "SELECT label, subject, allocation_percent, recipient_count, status, sent_at FROM email_campaign_variants WHERE campaign_id = ?",
        );
        query.set_consistency(EMAIL_CONSISTENCY);
        let result = self
            .session_ref()?
            .query_unpaged(query, (campaign_id,))
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| EmailError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(String, String, i32, i32, String, Option<DateTime<Utc>>)>()
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let mut variants = Vec::new();
        while let Some(row) = rows
            .next()
            .transpose()
            .map_err(|e| EmailError::Database(e.to_string()))?
        {
            let (label, subject, allocation_percent, recipient_count, status, sent_at) = row;
            variants.push(EmailCampaignVariantSummary {
                campaign_id,
                label,
                subject,
                allocation_percent,
                recipient_count,
                status,
                sent_at,
            });
        }

        variants.sort_by(|left, right| left.label.cmp(&right.label));
        let winner_label = variants
            .iter()
            .filter(|variant| variant.status == "sent")
            .max_by(|left, right| {
                left.recipient_count
                    .cmp(&right.recipient_count)
                    .then_with(|| right.allocation_percent.cmp(&left.allocation_percent))
                    .then_with(|| left.label.cmp(&right.label))
            })
            .map(|variant| variant.label.clone());

        Ok(EmailCampaignVariantReport {
            campaign_id,
            winner_label,
            winner_basis: "delivery_count".to_string(),
            variants,
        })
    }

    async fn send_email(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        match self.email_provider {
            EmailProvider::Smtp => self.send_email_via_smtp(recipients, subject, html).await,
            EmailProvider::Resend => self.send_email_via_resend(recipients, subject, html).await,
        }
    }

    pub async fn send_internal_email(
        &self,
        recipient: &str,
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        validate_email(recipient)?;
        self.send_email(&[recipient.to_string()], subject, html).await
    }

    async fn send_email_via_smtp(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        let mailer = self.smtp_mailer.as_ref().ok_or_else(|| {
            EmailError::Configuration("SMTP provider selected but SMTP mailer missing".into())
        })?;
        let from: Mailbox = self.from_email.parse().map_err(|e| {
            EmailError::Configuration(format!("invalid RESEND_FROM_EMAIL/SMTP from address: {e}"))
        })?;
        let mut builder = Message::builder().from(from).subject(subject);
        for recipient in recipients {
            let mailbox: Mailbox = recipient.parse().map_err(|e| {
                EmailError::Validation(format!("invalid recipient email {recipient}: {e}"))
            })?;
            builder = builder.to(mailbox);
        }
        let message = builder
            .header(ContentType::TEXT_HTML)
            .body(html.to_string())
            .map_err(|e| EmailError::Validation(format!("failed to build SMTP message: {e}")))?;
        mailer.send(message).await.map_err(|e| {
            tracing::error!(
                recipients = ?recipients,
                subject = %subject,
                error = %e,
                "email delivery via SMTP failed"
            );
            EmailError::Delivery(e.to_string())
        })?;
        Ok(())
    }

    async fn send_email_via_resend(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        if self.resend_api_key.trim().is_empty() {
            tracing::error!(
                recipients = ?recipients,
                subject = %subject,
                "email delivery blocked: RESEND_API_KEY missing"
            );
            return Err(EmailError::Configuration("RESEND_API_KEY missing".into()));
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
            .map_err(|e| {
                tracing::error!(
                    recipients = ?recipients,
                    subject = %subject,
                    error = %e,
                    "email delivery request failed"
                );
                EmailError::Delivery(e.to_string())
            })?;

        if response.status().is_success() {
            Ok(())
        } else {
            let status = response.status();
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".into());
            tracing::error!(
                recipients = ?recipients,
                subject = %subject,
                from = %self.from_email,
                status = %status,
                body = %text,
                "email delivery rejected by provider"
            );
            Err(EmailError::Delivery(text))
        }
    }

    async fn fetch_subscriber(&self, email: &str) -> Result<Option<SubscriberRecord>, EmailError> {
        let mut query = Statement::new(
            "SELECT subscribed, subscribed_at, unsubscribed_at FROM newsletter_subscribers WHERE email = ?",
        );
        query.set_consistency(EMAIL_CONSISTENCY);
        let result = self
            .session_ref()?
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
        Ok(row.map(
            |(subscribed, subscribed_at, unsubscribed_at)| SubscriberRecord {
                subscribed,
                subscribed_at,
                unsubscribed_at,
            },
        ))
    }
}

impl EmailProvider {
    fn from_env() -> Result<Self, EmailError> {
        let provider = env::var("EMAIL_DELIVERY_PROVIDER")
            .unwrap_or_else(|_| "auto".to_string())
            .trim()
            .to_ascii_lowercase();
        match provider.as_str() {
            "auto" => {
                if env::var("SMTP_HOST")
                    .ok()
                    .map(|value| !value.trim().is_empty())
                    .unwrap_or(false)
                {
                    Ok(Self::Smtp)
                } else {
                    Ok(Self::Resend)
                }
            }
            "smtp" => Ok(Self::Smtp),
            "resend" => Ok(Self::Resend),
            other => Err(EmailError::Configuration(format!(
                "unsupported EMAIL_DELIVERY_PROVIDER: {other}"
            ))),
        }
    }
}

fn build_smtp_mailer_from_env() -> Result<AsyncSmtpTransport<Tokio1Executor>, EmailError> {
    let host = env::var("SMTP_HOST").map_err(|_| {
        EmailError::Configuration("SMTP_HOST must be set when EMAIL_DELIVERY_PROVIDER=smtp".into())
    })?;
    let port = env::var("SMTP_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(587);
    let username = env::var("SMTP_USERNAME")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let password = env::var("SMTP_PASSWORD")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let use_starttls = env::var("SMTP_USE_STARTTLS")
        .map(|value| {
            !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off"
            )
        })
        .unwrap_or(true);

    let mut builder = if use_starttls {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host).map_err(|e| {
            EmailError::Configuration(format!("failed to configure SMTP STARTTLS relay: {e}"))
        })?
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host)
    };
    builder = builder.port(port);
    if let (Some(username), Some(password)) = (username, password) {
        builder = builder.credentials(Credentials::new(username, password));
    }
    Ok(builder.build())
}

fn can_fallback_confirmation_email(err: &EmailError) -> bool {
    match err {
        EmailError::Delivery(message) => {
            let msg = message.to_ascii_lowercase();
            msg.contains("you can only send testing emails to your own email address")
                || (msg.contains("verify a domain") && msg.contains("onboarding@resend.dev"))
        }
        _ => false,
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

pub async fn campaign_variant_report(
    Path(campaign_id): Path<Uuid>,
    Extension(email_service): Extension<Arc<EmailService>>,
) -> Result<Json<EmailCampaignVariantReport>, StatusCode> {
    let report = email_service
        .campaign_variant_report(campaign_id)
        .await
        .map_err(map_email_error)?;
    Ok(Json(report))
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
        EmailError::Database(_) | EmailError::Delivery(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn validate_email(email: &str) -> Result<(), EmailError> {
    let email = email.trim();
    if email.is_empty() || email.len() > 254 {
        return Err(EmailError::Validation("invalid email".into()));
    }
    let parts: Vec<&str> = email.splitn(2, '@').collect();
    if parts.len() != 2 {
        return Err(EmailError::Validation("invalid email".into()));
    }
    let local = parts[0];
    let domain = parts[1];
    if local.is_empty() || local.len() > 64 {
        return Err(EmailError::Validation("invalid email".into()));
    }
    if domain.is_empty()
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return Err(EmailError::Validation("invalid email".into()));
    }
    Ok(())
}

async fn build_session(contact_points: &str, keyspace: &str) -> Result<Session, NewSessionError> {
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
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS email_campaign_variants (campaign_id uuid, label text, subject text, html text, allocation_percent int, recipient_count int, status text, created_at timestamp, sent_at timestamp, PRIMARY KEY (campaign_id, label))",
            &[],
        )
        .await;

    Ok(session)
}

#[derive(Debug, Clone)]
struct CampaignVariant {
    label: String,
    subject: String,
    html: String,
    allocation_percent: u8,
}

fn normalize_ab_test(
    ab_test: Option<CampaignAbTestRequest>,
) -> Result<Option<Vec<CampaignVariant>>, EmailError> {
    let Some(ab_test) = ab_test else {
        return Ok(None);
    };
    if ab_test.variants.len() != 2 {
        return Err(EmailError::Validation(
            "A/B testing currently requires exactly 2 variants".into(),
        ));
    }

    let mut variants = Vec::with_capacity(2);
    let mut total_allocation: u16 = 0;
    for variant in ab_test.variants {
        if variant.label.trim().is_empty()
            || variant.subject.trim().is_empty()
            || variant.html.trim().is_empty()
        {
            return Err(EmailError::Validation(
                "A/B test variant label, subject, and html are required".into(),
            ));
        }
        let allocation = variant.allocation_percent.unwrap_or(50);
        if allocation == 0 {
            return Err(EmailError::Validation(
                "A/B test allocation percent must be greater than 0".into(),
            ));
        }
        total_allocation += allocation as u16;
        variants.push(CampaignVariant {
            label: variant.label.trim().to_string(),
            subject: variant.subject,
            html: variant.html,
            allocation_percent: allocation,
        });
    }

    if total_allocation != 100 {
        return Err(EmailError::Validation(
            "A/B test allocation percents must sum to 100".into(),
        ));
    }
    if variants[0].label == variants[1].label {
        return Err(EmailError::Validation(
            "A/B test variant labels must be unique".into(),
        ));
    }

    Ok(Some(variants))
}

fn assign_recipients_to_variants(
    recipients: &[String],
    variants: &[CampaignVariant],
) -> Vec<Vec<String>> {
    let mut groups = vec![Vec::new(); variants.len()];
    let cumulative_thresholds: Vec<u16> = variants
        .iter()
        .scan(0_u16, |state, variant| {
            *state += variant.allocation_percent as u16;
            Some(*state)
        })
        .collect();

    for recipient in recipients {
        let bucket = deterministic_recipient_bucket(recipient);
        let variant_idx = cumulative_thresholds
            .iter()
            .position(|threshold| bucket < *threshold)
            .unwrap_or(variants.len().saturating_sub(1));
        groups[variant_idx].push(recipient.clone());
    }

    groups
}

fn deterministic_recipient_bucket(recipient: &str) -> u16 {
    let mut hasher = Sha256::new();
    hasher.update(recipient.trim().to_ascii_lowercase().as_bytes());
    let digest = hasher.finalize();
    let raw = u16::from_be_bytes([digest[0], digest[1]]);
    raw % 100
}

fn validate_keyspace(keyspace: &str) -> Result<(), String> {
    let mut chars = keyspace.chars();
    let first = chars
        .next()
        .ok_or_else(|| "Keyspace name is empty".to_string())?;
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

pub fn brand_email_document_public(title: &str, content_html: &str) -> String {
    brand_email_document(title, content_html)
}

/// Public site origin for links and branding in transactional emails. Reads the
/// same `APP_BASE_URL` the service uses elsewhere (cached for the process), with
/// the trailing slash trimmed so callers can append `/path` safely. Avoids the
/// hard-coded domain that previously pointed emails at the wrong host.
fn email_site_url() -> &'static str {
    use std::sync::OnceLock;
    static URL: OnceLock<String> = OnceLock::new();
    URL.get_or_init(|| {
        env::var("APP_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:5000".to_string())
            .trim_end_matches('/')
            .to_string()
    })
}

fn brand_email_document(title: &str, content_html: &str) -> String {
    format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{title}</title>
  <style>
    body {{ margin: 0; padding: 0; font-family: Inter, Arial, sans-serif; background: #060a10; color: #ffffff; }}
    .wrapper {{ padding: 28px 12px; background: linear-gradient(160deg, #060a10 0%, #0f1722 45%, #0d1824 100%); }}
    .card {{ max-width: 640px; margin: 0 auto; border-radius: 16px; overflow: hidden; background: #0f1722; border: 1px solid rgba(255,255,255,0.08); }}
    .header {{ padding: 18px 24px; border-bottom: 1px solid rgba(255,255,255,0.08); background: linear-gradient(130deg, rgba(0,200,150,0.12), rgba(15,23,34,0.95)); }}
    .brand {{ margin: 0; font-size: 20px; font-weight: 800; color: #00c896; letter-spacing: 0.2px; }}
    .tag {{ margin: 6px 0 0 0; color: #8b9cb3; font-size: 13px; }}
    .hero {{ padding: 22px 24px; }}
    h1 {{ margin: 0 0 10px 0; font-size: 28px; line-height: 1.2; color: #ffffff; }}
    p {{ margin: 10px 0; color: #8b9cb3; line-height: 1.6; }}
    strong {{ color: #eafef8; }}
    a {{ color: #00f5b4; }}
    .highlight {{ color: #eafef8; font-weight: 700; }}
    .cta {{ display: inline-block; margin-top: 16px; padding: 12px 18px; border-radius: 10px; text-decoration: none; font-weight: 700; color: #04130f; background: linear-gradient(135deg, #00c896, #00f5b4); }}
    .cta-gold {{ background: linear-gradient(135deg, #f4c46b, #f59e0b); color: #1f1300; }}
    .code-block {{ display: inline-block; margin: 8px 0; padding: 10px 14px; border-radius: 10px; letter-spacing: 5px; font-size: 22px; font-weight: 800; color: #eafef8; background: rgba(0, 200, 150, 0.14); border: 1px solid rgba(0, 200, 150, 0.4); }}
    .list {{ margin: 14px 0; padding-left: 18px; color: #b5c4d8; }}
    .subtle {{ color: #8b9cb3; font-size: 12px; }}
    .footer {{ padding: 16px 24px 22px 24px; border-top: 1px solid rgba(255,255,255,0.08); color: #8b9cb3; font-size: 12px; background: rgba(255,255,255,0.02); }}
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="header">
        <p class="brand">EpochalQuant</p>
        <p class="tag">Automated trading intelligence</p>
      </div>
      {content_html}
      <div class="footer">EpochalQuant · {site}</div>
    </div>
  </div>
</body>
</html>"#,
        title = title,
        content_html = content_html,
        site = email_site_url()
    )
}

fn confirmation_email_html(username: &str, link: &str) -> String {
    brand_email_document(
        "Confirm your EpochalQuant account",
        &format!(
            r#"<div class="hero">
  <h1>Hi {username}, confirm your account</h1>
  <p>Thanks for joining EpochalQuant. Click below to activate your account and access your dashboard.</p>
  <a class="cta" href="{link}">Confirm my account</a>
  <p>If you did not create an account, ignore this email.</p>
</div>"#,
            username = username,
            link = link
        ),
    )
}

fn welcome_email_html(username: &str) -> String {
    brand_email_document(
        "Welcome to EpochalQuant",
        &format!(
            r#"<div class="hero">
  <h1>Welcome aboard, {username}</h1>
  <p>Your cockpit is ready. Explore the dashboard, connect your exchange, and launch your first bot.</p>
  <a class="cta" href="{base}/dashboard">Go to dashboard</a>
  <p>If you need anything, reply to this email and our team will help.</p>
</div>"#,
            username = username,
            base = email_site_url()
        ),
    )
}

fn password_reset_email_html(username: &str, link: &str) -> String {
    brand_email_document(
        "Reset your EpochalQuant password",
        &format!(
            r#"<div class="hero">
  <h1>Password reset request</h1>
  <p>Hi {username},</p>
  <p>Use the secure link below to choose a new password for your EpochalQuant account.</p>
  <a class="cta" href="{link}">Reset my password</a>
  <p>This link expires in 30 minutes and can be used only once.</p>
  <p>If you did not request this, you can ignore this email.</p>
</div>"#,
            username = username,
            link = link
        ),
    )
}

fn newsletter_welcome_html() -> String {
    brand_email_document(
        "Welcome to the EpochalQuant newsletter",
        &format!(
            r#"<div class="hero">
  <h1>You're in.</h1>
  <p>Thanks for subscribing. We will send product drops, market signals, and strategy guides.</p>
  <a class="cta" href="{base}/blog">Read the latest</a>
</div>"#,
            base = email_site_url()
        ),
    )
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
            format!(
                "<p>Coupon applied: <strong>{}</strong> ({}% off)</p>",
                code, percent
            )
        }
        _ => "".to_string(),
    };

    brand_email_document(
        "Your EpochalQuant subscription is active",
        &format!(
            r#"<div class="hero">
  <h1>Subscription active</h1>
  <p>Plan: <span class="highlight">{tier_name}</span></p>
  <p>Billing: <span class="highlight">{billing_period}</span></p>
  <p>Charged: <span class="highlight">{amount_line}</span></p>
  {coupon_line}
  <a class="cta" href="{base}/dashboard">Open dashboard</a>
</div>"#,
            tier_name = tier_name,
            billing_period = billing_period,
            amount_line = amount_line,
            coupon_line = coupon_line,
            base = email_site_url()
        ),
    )
}

fn freebies_email_html(name: &str, app_base_url: &str) -> String {
    let vault_url = format!("{}/freebies", app_base_url.trim_end_matches('/'));
    brand_email_document(
        "Your EpochalQuant resource vault is ready",
        &format!(
            r#"<div class="hero">
  <h1>Your resource vault is ready</h1>
  <p>Hi {name},</p>
  <p>Your starter library is unlocked. Grab the e-books and playbooks, then activate your free month to try EpochalQuant end-to-end.</p>
  <a class="cta cta-gold" href="{vault_url}">Open the vault</a>
</div>"#,
            name = name,
            vault_url = vault_url
        ),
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

fn trial_sequence_html(day: TrialEmailDay, username: &str, app_base_url: &str) -> String {
    let name = if username.trim().is_empty() {
        "there"
    } else {
        username
    };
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

    brand_email_document(
        headline,
        &format!(
            r#"<div class="hero">
  <h1>{headline}</h1>
  <p>Hi {name},</p>
  <p>{body}</p>
  <a class="cta" href="{dashboard_url}">{cta_label}</a>
</div>"#,
            headline = headline,
            name = name,
            body = body,
            dashboard_url = dashboard_url,
            cta_label = cta_label
        ),
    )
}
