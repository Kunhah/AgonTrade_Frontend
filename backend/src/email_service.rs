use axum::{
    extract::{Json, Path},
    http::StatusCode,
    response::IntoResponse,
    Extension,
};
use chrono::{DateTime, NaiveDate, Utc};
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

mod marketing;
pub use marketing::{unsubscribe_confirm, unsubscribe_page};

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
    // Ordered provider chain: `primary` is tried first, then each configured
    // `fallbacks` entry in turn until one succeeds. Lets us stack several free
    // tiers (Resend → Brevo → Mailjet → SMTP2GO → SMTP) so exhausting one
    // provider's daily/monthly free quota transparently rolls over to the next.
    primary: EmailProviderKind,
    fallbacks: Vec<EmailProviderKind>,
    resend_api_key: String,
    resend_base_url: String,
    brevo_api_key: String,
    mailjet_api_key: String,
    mailjet_secret_key: String,
    smtp2go_api_key: String,
    from_email: String,
    app_base_url: String,
    allow_confirmation_fallback: bool,
    smtp_mailer: Option<AsyncSmtpTransport<Tokio1Executor>>,
    client: reqwest::Client,
    // Cost circuit-breaker / IP-warmup / reputation kill-switch state. All of
    // these are fail-open: if Valkey is unreachable the SES account quota and
    // SES's own throttling remain the hard backstop, so a Redis outage never
    // blocks transactional mail.
    redis: Option<redis::Client>,
    daily_cap: Option<u64>,
    warmup_start: Option<NaiveDate>,
}

/// Reputation kill-switch flag key. Flipped to a non-empty reason string by the
/// AWS auto-pause Lambda (see `aws/ses-autopause/`) when SES bounce/complaint
/// rates approach the limits that get accounts suspended. Recovery is manual:
/// `redis-cli DEL email:paused` once SES sending is re-enabled.
const EMAIL_PAUSED_KEY: &str = "email:paused";

/// Internal IP-warmup ramp: max sends allowed on day N after
/// `EMAIL_WARMUP_START_DATE`. Past the end of the schedule there is no warmup
/// limit (SES production quota governs). Keeps a cold sending identity from
/// tripping spam filters before it has positive reputation.
const WARMUP_SCHEDULE: &[u64] = &[
    50, 100, 500, 1000, 5000, 10000, 20000, 35000, 50000, 75000, 100000,
];

/// One sending backend. Each maps to an `EmailAdapter`-style `send_via` arm and
/// an `is_configured` check; adding a provider is a new variant plus those two
/// arms and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EmailProviderKind {
    Resend,
    Brevo,
    Mailjet,
    Smtp2go,
    Smtp,
}

impl EmailProviderKind {
    fn name(self) -> &'static str {
        match self {
            EmailProviderKind::Resend => "resend",
            EmailProviderKind::Brevo => "brevo",
            EmailProviderKind::Mailjet => "mailjet",
            EmailProviderKind::Smtp2go => "smtp2go",
            EmailProviderKind::Smtp => "smtp",
        }
    }

    fn from_name(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "resend" => Some(Self::Resend),
            "brevo" | "sendinblue" => Some(Self::Brevo),
            "mailjet" => Some(Self::Mailjet),
            "smtp2go" => Some(Self::Smtp2go),
            "smtp" => Some(Self::Smtp),
            _ => None,
        }
    }
}

/// Pure chain resolution (unit-tested): start from `primary`, then walk
/// `fallbacks` in order, dropping duplicates (including the primary if it is
/// listed again) and any provider that is not configured.
fn resolve_provider_chain(
    primary: EmailProviderKind,
    fallbacks: &[EmailProviderKind],
    is_configured: impl Fn(EmailProviderKind) -> bool,
) -> Vec<EmailProviderKind> {
    let mut chain: Vec<EmailProviderKind> = Vec::with_capacity(1 + fallbacks.len());
    for kind in std::iter::once(primary).chain(fallbacks.iter().copied()) {
        if chain.contains(&kind) {
            continue;
        }
        if !is_configured(kind) {
            continue;
        }
        chain.push(kind);
    }
    chain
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
    /// Locale segment of the guide links ("en-us", "pt-br", "es"). The guides
    /// are localised routes, so sending an English link to a pt-BR visitor
    /// drops them on the wrong version of the page. Optional for backwards
    /// compatibility; unrecognised values fall back to en-us.
    pub lang: Option<String>,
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
    /// Halfway through the 14-day trial. This used to be the "ending soon"
    /// nudge back when the trial was shorter; the closing nudge is `Day12`.
    Day7,
    Day12,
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

        // Primary provider (`EMAIL_PROVIDER`, or the legacy
        // `EMAIL_DELIVERY_PROVIDER`; `auto`/unset → resend). The ordered
        // free-tier fallback chain is `EMAIL_FALLBACKS` (comma-separated);
        // unknown names are ignored, so it is safe to list all of them.
        let smtp_configured = env::var("SMTP_HOST")
            .ok()
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false);
        let (primary, fallbacks) = parse_provider_chain_from_env(smtp_configured);

        let resend_api_key = env::var("RESEND_API_KEY").unwrap_or_else(|_| "".to_string());
        // Configurable so the same Resend adapter can target a self-hosted
        // Freesend relay (Resend-API-compatible) with zero code change.
        let resend_base_url = env::var("RESEND_BASE_URL")
            .ok()
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "https://api.resend.com".to_string());
        let brevo_api_key = env::var("BREVO_API_KEY").unwrap_or_default();
        let mailjet_api_key = env::var("MAILJET_API_KEY").unwrap_or_default();
        let mailjet_secret_key = env::var("MAILJET_SECRET_KEY").unwrap_or_default();
        let smtp2go_api_key = env::var("SMTP2GO_API_KEY").unwrap_or_default();
        // From address: prefer the new `EMAIL_FROM`, fall back to the existing
        // `RESEND_FROM_EMAIL`. Stored as the full "Name <addr>" string; Brevo
        // and Mailjet (which need name/email split) parse it via `from_parts`.
        let from_email = env::var("EMAIL_FROM")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| env::var("RESEND_FROM_EMAIL").ok())
            .unwrap_or_else(|| "EpochalQuant <no-reply@epochalquant.cloud>".to_string());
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
        // Build the SMTP mailer whenever SMTP is configured, even when it is not
        // the primary, so it can serve as the last-resort fallback in the chain.
        let smtp_mailer = if smtp_configured {
            Some(build_smtp_mailer_from_env()?)
        } else {
            None
        };

        // Cost cap + IP warmup are opt-in via env. Unset/0 disables the cap;
        // an unset warmup start disables warmup. The Valkey client is shared
        // with the rest of the app (same VALKEY_URL as the event bus).
        let daily_cap = env::var("EMAIL_DAILY_CAP")
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .filter(|cap| *cap > 0);
        let warmup_start = env::var("EMAIL_WARMUP_START_DATE")
            .ok()
            .and_then(|value| NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok());
        let redis = env::var("VALKEY_URL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .and_then(|url| redis::Client::open(url).ok());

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
            primary = primary.name(),
            fallbacks = ?fallbacks.iter().map(|k| k.name()).collect::<Vec<_>>(),
            from_email = %from_email,
            resend_api_key_set = !resend_api_key.trim().is_empty(),
            brevo_api_key_set = !brevo_api_key.trim().is_empty(),
            mailjet_api_key_set = !mailjet_api_key.trim().is_empty(),
            smtp2go_api_key_set = !smtp2go_api_key.trim().is_empty(),
            smtp_configured,
            "EmailService configured"
        );

        Ok(Self {
            session,
            keyspace,
            primary,
            fallbacks,
            resend_api_key,
            resend_base_url,
            brevo_api_key,
            mailjet_api_key,
            mailjet_secret_key,
            smtp2go_api_key,
            from_email,
            app_base_url,
            allow_confirmation_fallback,
            smtp_mailer,
            client: reqwest::Client::new(),
            redis,
            daily_cap,
            warmup_start,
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
            .send_email_transactional(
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
        self.send_email_transactional(&[email.to_string()], "Your EpochalQuant 2FA code", &html)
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
        self.send_email_transactional(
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
        self.send_email_transactional(
            recipients,
            "EpochalQuant admin login approval required",
            &html,
        )
        .await
    }

    pub async fn send_welcome_email(&self, email: &str, username: &str) -> Result<(), EmailError> {
        let html = welcome_email_html(username);
        self.send_marketing(&[email.to_string()], "Welcome to EpochalQuant", &html)
            .await
    }

    pub async fn send_newsletter_welcome_email(&self, email: &str) -> Result<(), EmailError> {
        let html = newsletter_welcome_html();
        self.send_marketing(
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
        self.send_marketing(&[email.to_string()], subject, &html).await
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
        lang: Option<&str>,
    ) -> Result<(), EmailError> {
        validate_email(email)?;
        let html = freebies_email_html(
            name.unwrap_or("trader"),
            &self.app_base_url,
            guide_locale(lang),
        );
        self.send_marketing(
            &[email.to_string()],
            "Your three EpochalQuant guides",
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

        self.send_marketing(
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
            self.send_marketing(&recipients, &payload.subject, &payload.html)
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
                self.send_marketing(assigned, &variant.subject, &variant.html)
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

    /// Non-critical service send (alerts, reports, confirmations). Subject to
    /// the suppression list, the daily cost cap, the IP-warmup ceiling, and the
    /// reputation kill-switch. Marketing goes through `send_marketing` instead,
    /// which adds the unsubscribe link and company details.
    async fn send_email(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        self.deliver(recipients, subject, html, false).await
    }

    /// Critical-path send (login confirmation, 2FA codes, password reset,
    /// admin security alerts). Bypasses the daily cap, the warmup ceiling, the
    /// reputation pause, and the suppression list so a runaway marketing job or
    /// a reputation pause can never lock a user out of their account.
    async fn send_email_transactional(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        self.deliver(recipients, subject, html, true).await
    }

    /// Core delivery path shared by every send. Applies the reputation and cost
    /// guardrails (unless `transactional`), then runs the primary provider with
    /// automatic fallback to direct SMTP so hitting Resend's send limit never
    /// drops mail.
    async fn deliver(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
        transactional: bool,
    ) -> Result<(), EmailError> {
        // Filter known-bad addresses (hard bounces / complaints) before doing
        // anything else — re-mailing them is what gets the account suspended.
        // Transactional mail is exempt: a user fixing a bounced address still
        // needs the verification email to arrive.
        let recipients: Vec<String> = if transactional {
            recipients.to_vec()
        } else {
            let mut allowed = Vec::with_capacity(recipients.len());
            for recipient in recipients {
                if self.is_suppressed(recipient).await {
                    tracing::info!(
                        recipient = %recipient,
                        "skipping suppressed recipient (prior bounce/complaint)"
                    );
                    continue;
                }
                allowed.push(recipient.clone());
            }
            allowed
        };
        if recipients.is_empty() {
            // Every recipient was suppressed; treat as a successful no-op.
            return Ok(());
        }

        if !transactional {
            // Reputation kill-switch: refuse before AWS suspends the account.
            if self.is_paused().await {
                tracing::error!(
                    subject = %subject,
                    recipient_count = recipients.len(),
                    "email send refused: reputation kill-switch (email:paused) is set"
                );
                return Err(EmailError::Delivery(
                    "sending is paused pending reputation review".into(),
                ));
            }
            // Cost circuit-breaker + IP warmup ceiling.
            if !self
                .check_and_increment_daily_cap(recipients.len() as u64)
                .await
            {
                tracing::warn!(
                    subject = %subject,
                    recipient_count = recipients.len(),
                    "email send refused: daily cap / warmup ceiling reached"
                );
                return Err(EmailError::Delivery("daily send ceiling reached".into()));
            }
        }

        // Walk the provider chain (primary first, then each configured
        // fallback). Reactive switching: try the next only when the current one
        // fails, stop at the first success. Hitting one free tier's quota rolls
        // straight over to the next provider.
        let chain = resolve_provider_chain(self.primary, &self.fallbacks, |kind| {
            self.is_configured(kind)
        });
        if chain.is_empty() {
            tracing::error!("email send blocked: no email provider is configured");
            return Err(EmailError::Configuration(
                "no email provider configured".into(),
            ));
        }

        let mut errors: Vec<String> = Vec::new();
        for kind in chain {
            match self.send_via(kind, &recipients, subject, html).await {
                Ok(()) => {
                    if !errors.is_empty() {
                        tracing::warn!(
                            provider = kind.name(),
                            subject = %subject,
                            prior_failures = ?errors,
                            "email delivered via fallback provider"
                        );
                    }
                    return Ok(());
                }
                Err(err) => {
                    tracing::warn!(
                        provider = kind.name(),
                        subject = %subject,
                        error = %err,
                        "email provider failed; trying next in fallback chain"
                    );
                    errors.push(format!("{}: {}", kind.name(), err));
                }
            }
        }

        tracing::error!(
            subject = %subject,
            recipient_count = recipients.len(),
            failures = ?errors,
            "email delivery failed on every configured provider"
        );
        Err(EmailError::Delivery(errors.join("; ")))
    }

    /// True only when `kind`'s credentials/transport are present.
    fn is_configured(&self, kind: EmailProviderKind) -> bool {
        match kind {
            EmailProviderKind::Resend => !self.resend_api_key.trim().is_empty(),
            EmailProviderKind::Brevo => !self.brevo_api_key.trim().is_empty(),
            EmailProviderKind::Mailjet => {
                !self.mailjet_api_key.trim().is_empty()
                    && !self.mailjet_secret_key.trim().is_empty()
            }
            EmailProviderKind::Smtp2go => !self.smtp2go_api_key.trim().is_empty(),
            EmailProviderKind::Smtp => self.smtp_mailer.is_some(),
        }
    }

    /// Dispatch one send to a single provider. Each arm has a 10s timeout and
    /// never panics — failures come back as `Err(EmailError::Delivery)`.
    async fn send_via(
        &self,
        kind: EmailProviderKind,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        match kind {
            EmailProviderKind::Resend => {
                self.send_email_via_resend(recipients, subject, html).await
            }
            EmailProviderKind::Brevo => self.send_email_via_brevo(recipients, subject, html).await,
            EmailProviderKind::Mailjet => {
                self.send_email_via_mailjet(recipients, subject, html).await
            }
            EmailProviderKind::Smtp2go => {
                self.send_email_via_smtp2go(recipients, subject, html).await
            }
            EmailProviderKind::Smtp => self.send_email_via_smtp(recipients, subject, html).await,
        }
    }

    /// Split the configured `from` ("Name <addr>") into (name, email) for the
    /// providers (Brevo, Mailjet) that require them as separate fields.
    fn from_parts(&self) -> Result<(String, String), EmailError> {
        let mailbox: Mailbox = self.from_email.parse().map_err(|e| {
            EmailError::Configuration(format!("invalid from address {:?}: {e}", self.from_email))
        })?;
        let email = mailbox.email.to_string();
        let name = mailbox.name.clone().unwrap_or_default();
        Ok((name, email))
    }

    /// Account or billing notice the subscriber must get even after opting
    /// out of marketing (e.g. the renewal notice). No unsubscribe footer.
    pub async fn send_account_notice(
        &self,
        recipient: &str,
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        validate_email(recipient)?;
        self.send_email(&[recipient.to_string()], subject, html)
            .await
    }

    pub async fn send_internal_email(
        &self,
        recipient: &str,
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        validate_email(recipient)?;
        self.send_email(&[recipient.to_string()], subject, html)
            .await
    }

    /// Returns true if `address` is on the bounce/complaint suppression list.
    /// Fail-open: a Cassandra error returns false so a database blip never
    /// silently drops legitimate mail.
    async fn is_suppressed(&self, address: &str) -> bool {
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        let address = address.trim().to_ascii_lowercase();
        let mut query = Statement::new("SELECT address FROM email_suppression WHERE address = ?");
        query.set_consistency(EMAIL_CONSISTENCY);
        match session.query_unpaged(query, (address.as_str(),)).await {
            Ok(result) => match result.into_rows_result() {
                Ok(rows) => rows.rows_num() > 0,
                Err(_) => false,
            },
            Err(err) => {
                tracing::warn!(error = %err, "suppression lookup failed; failing open");
                false
            }
        }
    }

    /// Idempotently add `address` to the suppression list. Called by the SES
    /// bounce/complaint feedback path (or an admin) so the address is never
    /// re-mailed. `reason` is one of `bounce` | `complaint` | `manual`.
    pub async fn suppress(
        &self,
        address: &str,
        reason: &str,
        detail: Option<&str>,
    ) -> Result<(), EmailError> {
        let session = self.session_ref()?;
        let address = address.trim().to_ascii_lowercase();
        if address.is_empty() {
            return Err(EmailError::Validation("address is required".into()));
        }
        let mut upsert = Statement::new(
            "INSERT INTO email_suppression (address, reason, detail, created_at) VALUES (?, ?, ?, ?)",
        );
        upsert.set_consistency(EMAIL_CONSISTENCY);
        session
            .query_unpaged(
                upsert,
                (address.as_str(), reason, detail.unwrap_or(""), Utc::now()),
            )
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "suppression upsert failed");
                EmailError::Database(e.to_string())
            })?;
        tracing::warn!(address = %address, reason = %reason, "address suppressed");
        Ok(())
    }

    /// Reputation kill-switch check. Fail-open: a Valkey outage returns false so
    /// transactional mail is never blocked by infrastructure problems.
    async fn is_paused(&self) -> bool {
        let Some(client) = self.redis.as_ref() else {
            return false;
        };
        let Ok(mut conn) = client.get_multiplexed_async_connection().await else {
            return false;
        };
        let value: Option<String> = redis::cmd("GET")
            .arg(EMAIL_PAUSED_KEY)
            .query_async(&mut conn)
            .await
            .unwrap_or(None);
        value.map(|v| !v.trim().is_empty()).unwrap_or(false)
    }

    /// Counts this send attempt against the effective daily ceiling
    /// (`min(EMAIL_DAILY_CAP, warmup-step)`). Counts attempts (recipients), not
    /// just successes, and INCRs before sending so a runaway loop is throttled.
    /// Returns true if the send is allowed. Fail-open when no ceiling is
    /// configured or Valkey is unavailable — the SES account quota is the hard
    /// backstop.
    async fn check_and_increment_daily_cap(&self, count: u64) -> bool {
        let ceiling = match self.effective_daily_cap() {
            Some(ceiling) => ceiling,
            None => return true,
        };
        let Some(client) = self.redis.as_ref() else {
            return true;
        };
        let Ok(mut conn) = client.get_multiplexed_async_connection().await else {
            return true;
        };
        let date = Utc::now().format("%Y-%m-%d").to_string();
        let key = format!("email:sent:{date}");
        let total: i64 = match redis::cmd("INCRBY")
            .arg(&key)
            .arg(count as i64)
            .query_async(&mut conn)
            .await
        {
            Ok(total) => total,
            Err(_) => return true,
        };
        if total <= count as i64 {
            // First write of the UTC day — expire after 48h to self-clean.
            let _: Result<(), _> = redis::cmd("EXPIRE")
                .arg(&key)
                .arg(172800)
                .query_async(&mut conn)
                .await;
        }
        (total as u64) <= ceiling
    }

    /// The effective daily ceiling: the lower of the hard cost cap and the
    /// current IP-warmup step. `None` means no ceiling.
    fn effective_daily_cap(&self) -> Option<u64> {
        let warmup = self
            .warmup_start
            .and_then(|start| warmup_limit(start, Utc::now().date_naive()));
        effective_daily_cap(self.daily_cap, warmup)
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
            .post(format!("{}/emails", self.resend_base_url))
            .timeout(PROVIDER_TIMEOUT)
            .header("Authorization", format!("Bearer {}", self.resend_api_key))
            .json(&payload)
            .send()
            .await
            .map_err(|e| EmailError::Delivery(e.to_string()))?;

        if response.status().is_success() {
            Ok(())
        } else {
            let status = response.status();
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".into());
            Err(EmailError::Delivery(format!("{status}: {text}")))
        }
    }

    /// Brevo (ex-Sendinblue). Free tier ~300/day. Needs the sender name+email as
    /// separate fields. https://api.brevo.com/v3/smtp/email, `api-key` header.
    async fn send_email_via_brevo(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        let (name, email) = self.from_parts()?;
        let to: Vec<serde_json::Value> = recipients
            .iter()
            .map(|r| serde_json::json!({ "email": r }))
            .collect();
        let payload = serde_json::json!({
            "sender": { "email": email, "name": name },
            "to": to,
            "subject": subject,
            "htmlContent": html,
        });
        let response = self
            .client
            .post("https://api.brevo.com/v3/smtp/email")
            .timeout(PROVIDER_TIMEOUT)
            .header("api-key", self.brevo_api_key.trim())
            .header("accept", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| EmailError::Delivery(e.to_string()))?;
        if response.status().is_success() {
            Ok(())
        } else {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            Err(EmailError::Delivery(format!("{status}: {text}")))
        }
    }

    /// Mailjet. Free tier 6,000/mo (200/day). HTTP Basic auth (key:secret), and
    /// a 2xx with a non-`success` message status is still a failure.
    async fn send_email_via_mailjet(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        let (name, email) = self.from_parts()?;
        let to: Vec<serde_json::Value> = recipients
            .iter()
            .map(|r| serde_json::json!({ "Email": r }))
            .collect();
        let payload = serde_json::json!({
            "Messages": [{
                "From": { "Email": email, "Name": name },
                "To": to,
                "Subject": subject,
                "HTMLPart": html,
            }],
        });
        let response = self
            .client
            .post("https://api.mailjet.com/v3.1/send")
            .timeout(PROVIDER_TIMEOUT)
            .basic_auth(
                self.mailjet_api_key.trim(),
                Some(self.mailjet_secret_key.trim()),
            )
            .json(&payload)
            .send()
            .await
            .map_err(|e| EmailError::Delivery(e.to_string()))?;
        let status = response.status();
        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| EmailError::Delivery(format!("{status}: invalid response: {e}")))?;
        if !status.is_success() {
            return Err(EmailError::Delivery(format!("{status}: {body}")));
        }
        let all_ok = body["Messages"]
            .as_array()
            .map(|messages| {
                !messages.is_empty()
                    && messages
                        .iter()
                        .all(|message| message["Status"] == "success")
            })
            .unwrap_or(false);
        if all_ok {
            Ok(())
        } else {
            Err(EmailError::Delivery(format!(
                "non-success response: {body}"
            )))
        }
    }

    /// SMTP2GO. Free tier ~1,000/mo. `X-Smtp2go-Api-Key` header; sender is the
    /// full "Name <addr>" string. A 2xx with `data.succeeded < 1` is a failure.
    async fn send_email_via_smtp2go(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        let payload = serde_json::json!({
            "sender": self.from_email,
            "to": recipients,
            "subject": subject,
            "html_body": html,
        });
        let response = self
            .client
            .post("https://api.smtp2go.com/v3/email/send")
            .timeout(PROVIDER_TIMEOUT)
            .header("X-Smtp2go-Api-Key", self.smtp2go_api_key.trim())
            .header("accept", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| EmailError::Delivery(e.to_string()))?;
        let status = response.status();
        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| EmailError::Delivery(format!("{status}: invalid response: {e}")))?;
        if !status.is_success() {
            return Err(EmailError::Delivery(format!("{status}: {body}")));
        }
        let succeeded = body["data"]["succeeded"].as_i64().unwrap_or(0);
        if succeeded >= 1 {
            Ok(())
        } else {
            Err(EmailError::Delivery(format!("succeeded=0: {body}")))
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

/// Per-request HTTP timeout for the API-based providers. SMTP has its own
/// transport-level timeouts.
const PROVIDER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Resolve the primary provider + ordered fallback chain from the environment.
/// `EMAIL_PROVIDER` (or legacy `EMAIL_DELIVERY_PROVIDER`) picks the primary;
/// `auto`/unset/unknown → resend, except `auto` with SMTP-only configured
/// preserves the previous SMTP-first behaviour. `EMAIL_FALLBACKS` is the
/// comma-separated ordered fallback list (unknown names ignored).
fn parse_provider_chain_from_env(
    smtp_configured: bool,
) -> (EmailProviderKind, Vec<EmailProviderKind>) {
    let raw_primary = env::var("EMAIL_PROVIDER")
        .ok()
        .or_else(|| env::var("EMAIL_DELIVERY_PROVIDER").ok())
        .unwrap_or_else(|| "auto".to_string());
    let primary = match raw_primary.trim().to_ascii_lowercase().as_str() {
        "" | "auto" => {
            // Back-compat: `auto` historically meant "SMTP if configured, else
            // Resend". Keep that, but the fallback chain now covers the rest.
            if smtp_configured
                && env::var("RESEND_API_KEY")
                    .ok()
                    .map_or(true, |k| k.trim().is_empty())
            {
                EmailProviderKind::Smtp
            } else {
                EmailProviderKind::Resend
            }
        }
        other => EmailProviderKind::from_name(other).unwrap_or(EmailProviderKind::Resend),
    };

    let fallbacks = env::var("EMAIL_FALLBACKS")
        .unwrap_or_else(|_| "brevo,mailjet,smtp2go,smtp".to_string())
        .split(',')
        .filter_map(EmailProviderKind::from_name)
        .collect::<Vec<_>>();

    (primary, fallbacks)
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
        .send_freebies_email(&email, payload.name.as_deref(), payload.lang.as_deref())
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
    // Bounce/complaint suppression list (the core SES reputation defence).
    // `address` is stored lowercased; `reason` is bounce | complaint | manual.
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS email_suppression (address text PRIMARY KEY, reason text, detail text, created_at timestamp)",
            &[],
        )
        .await;
    // Marketing opt-outs from the unsubscribe link (see `marketing`). Separate
    // from the suppression list: an opted-out address still gets account and
    // billing mail.
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS email_marketing_optout (address text PRIMARY KEY, created_at timestamp)",
            &[],
        )
        .await;

    Ok(session)
}

/// Max sends permitted on the day that is `today`, given an IP-warmup that
/// started on `start`. A future start clamps to the first (smallest) step; once
/// `today` is past the end of the schedule there is no warmup limit (`None`).
fn warmup_limit(start: NaiveDate, today: NaiveDate) -> Option<u64> {
    let day_index = (today - start).num_days();
    if day_index < 0 {
        // Warmup hasn't started yet — be maximally cautious.
        return WARMUP_SCHEDULE.first().copied();
    }
    WARMUP_SCHEDULE.get(day_index as usize).copied()
}

/// The effective daily ceiling: the lower of the hard cost cap and the current
/// warmup step. Either may be `None` (disabled); `None` overall means no limit.
fn effective_daily_cap(hard_cap: Option<u64>, warmup: Option<u64>) -> Option<u64> {
    match (hard_cap, warmup) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// A single user-safe sentence per failure, suitable for surfacing on the
/// marketing send paths. Never leaks recipient addresses, provider responses,
/// or secrets. The OTP/verification path must NOT echo this to the client (it
/// stays opaque for anti-enumeration) — it logs the raw error instead.
pub fn email_could_not_be_sent_message(err: &EmailError) -> String {
    let reason = match err {
        EmailError::Validation(_) => "the email address is invalid",
        EmailError::Configuration(_) => "email delivery is not configured",
        EmailError::Database(_) => "a temporary storage error occurred",
        EmailError::Delivery(_) => "the email provider could not deliver it right now",
    };
    format!("Email could not be sent: {reason}.")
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
    .header {{ padding: 18px 24px; border-bottom: 1px solid rgba(255,255,255,0.08); background: linear-gradient(130deg, rgba(0, 178, 252, 0.084), rgba(15,23,34,0.95)); }}
    .brand {{ margin: 0; font-size: 20px; font-weight: 800; color: #00b2fc; letter-spacing: 0.2px; }}
    .tag {{ margin: 6px 0 0 0; color: #8b9cb3; font-size: 13px; }}
    .hero {{ padding: 22px 24px; }}
    h1 {{ margin: 0 0 10px 0; font-size: 28px; line-height: 1.2; color: #ffffff; }}
    p {{ margin: 10px 0; color: #8b9cb3; line-height: 1.6; }}
    strong {{ color: #eafef8; }}
    a {{ color: #00b2fc; }}
    .highlight {{ color: #eafef8; font-weight: 700; }}
    .cta {{ display: inline-block; margin-top: 16px; padding: 12px 18px; border-radius: 10px; text-decoration: none; font-weight: 700; color: #04130f; background: linear-gradient(135deg, #00b2fc, #00b2fc); }}
    .cta-gold {{ background: linear-gradient(135deg, #f4c46b, #f59e0b); color: #1f1300; }}
    .code-block {{ display: inline-block; margin: 8px 0; padding: 10px 14px; border-radius: 10px; letter-spacing: 5px; font-size: 22px; font-weight: 800; color: #eafef8; background: rgba(0, 178, 252, 0.098); border: 1px solid rgba(0, 178, 252, 0.28); }}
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

/// Normalise a client-supplied language into a locale segment we actually
/// route. Anything unrecognised (or absent) becomes en-us rather than being
/// interpolated into a URL — the value ends up in a link, so it must never be
/// passed through unchecked.
fn guide_locale(lang: Option<&str>) -> &'static str {
    match lang.unwrap_or("").to_ascii_lowercase().as_str() {
        "pt-br" | "pt" => "pt-br",
        "es" | "es-es" | "es-mx" => "es",
        _ => "en-us",
    }
}

/// The three workflow guides, keyed by locale: (route, title, one-line
/// description). They complement Vision rather than pretending a guide is the
/// downloadable product someone asked for.
fn freebies_guides(locale: &str) -> [(&'static str, &'static str, &'static str); 3] {
    match locale {
        "pt-br" => [
            (
                "beginner-guide",
                "Encontre sua estratégia em 1 minuto",
                "Responda algumas perguntas e receba um preset compatível — cada um marcado como validado ou experimental.",
            ),
            (
                "broker-api-guide",
                "Conecte sua corretora com segurança",
                "Quais permissões de API ativar e quais deixar desligadas. Chaves com permissão de saque são recusadas na conexão.",
            ),
            (
                "bot-json-guide",
                "Cada opção do bot, explicada",
                "A referência completa de configuração, do formulário até o JSON bruto que o motor lê.",
            ),
        ],
        "es" => [
            (
                "beginner-guide",
                "Encuentra tu estrategia en 1 minuto",
                "Responde unas preguntas y recibe un preset compatible — cada uno etiquetado como validado o experimental.",
            ),
            (
                "broker-api-guide",
                "Conecta tu exchange con seguridad",
                "Qué permisos de API activar y cuáles dejar apagados. Las claves con permiso de retiro se rechazan al conectar.",
            ),
            (
                "bot-json-guide",
                "Cada opción del bot, explicada",
                "La referencia completa de configuración, del formulario al JSON crudo que lee el motor.",
            ),
        ],
        _ => [
            (
                "beginner-guide",
                "Find your strategy in 1 minute",
                "Answer a few questions and get matched to a preset — each one labelled validated or experimental.",
            ),
            (
                "broker-api-guide",
                "Connect your exchange safely",
                "Which API permissions to switch on and which to leave off. Keys carrying withdrawal rights are rejected at connect time.",
            ),
            (
                "bot-json-guide",
                "Every bot option, explained",
                "The full configuration reference, from the wizard fields down to the raw JSON the engine reads.",
            ),
        ],
    }
}

/// Copy for the focused downloadable tool at the top of the freebie offer.
fn vision_email_copy(locale: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    match locale {
        "pt-br" => (
            "Seu leitor de gráficos grátis",
            "EpochalQuant Vision",
            "Fotografe um gráfico, recupere as barras e inspecione o setup, a invalidação e os avisos de qualidade. É um app Android gratuito para uma tarefa específica — sem chave de corretora nem conta com saldo.",
            "Baixar Vision para Android",
        ),
        "es" => (
            "Tu lector de gráficos gratuito",
            "EpochalQuant Vision",
            "Fotografía un gráfico, recupera las barras e inspecciona el setup, la invalidación y los avisos de calidad. Es una app Android gratuita para una tarea específica, sin clave de exchange ni cuenta con fondos.",
            "Descargar Vision para Android",
        ),
        _ => (
            "Your free chart reader",
            "EpochalQuant Vision",
            "Photograph a chart, recover the bars, and inspect the setup, invalidation, and quality warnings. It is a free Android app for one focused job — no exchange key or funded account needed.",
            "Download Vision for Android",
        ),
    }
}

fn risk_card_email_copy(locale: &str) -> (&'static str, &'static str, &'static str) {
    match locale {
        "pt-br" => (
            "Seu cartão de risco grátis",
            "Um pequeno arquivo offline que calcula tamanho de posição, perda máxima e alvo a partir do saldo, entrada e stop. Não exige conta nem envia dados para lugar algum.",
            "Baixar o Cartão de Risco (.zip)",
        ),
        "es" => (
            "Tu tarjeta de riesgo gratuita",
            "Un pequeño archivo offline que calcula tamaño de posición, pérdida máxima y objetivo desde saldo, entrada y stop. No requiere cuenta ni envía datos a ningún lugar.",
            "Descargar la Tarjeta de Riesgo (.zip)",
        ),
        _ => (
            "Your free Trade Risk Card",
            "A small offline file that calculates position size, maximum loss, and a target from your account size, entry, and stop. It needs no account and sends your numbers nowhere.",
            "Download the Trade Risk Card (.zip)",
        ),
    }
}

fn journal_analyzer_email_copy(locale: &str) -> (&'static str, &'static str, &'static str) {
    match locale {
        "pt-br" => ("Seu analisador de diário grátis", "Importe um CSV de P&L realizado e veja taxa de acerto, fator de lucro, expectativa, drawdown e sequências — tudo lido localmente no seu navegador.", "Baixar o Analisador de Diário (.zip)"),
        "es" => ("Tu analizador de diario gratuito", "Importa un CSV de P&L realizado y ve tasa de acierto, factor de beneficio, expectativa, drawdown y rachas; todo se lee localmente en tu navegador.", "Descargar el Analizador de Diario (.zip)"),
        _ => ("Your free Trade Journal Analyzer", "Import a CSV of closed P&L to see win rate, profit factor, expectancy, drawdown, and streaks — all read locally in your browser.", "Download the Journal Analyzer (.zip)"),
    }
}

fn freebies_email_html(name: &str, app_base_url: &str, locale: &str) -> String {
    let base = app_base_url.trim_end_matches('/');
    let guides = freebies_guides(locale);
    let register_url = format!("{base}/{locale}/register");
    let risk_card_url = format!("{base}/static/downloads/epochalquant-trade-risk-card.zip");
    let journal_url = format!("{base}/static/downloads/epochalquant-trade-journal-analyzer.zip");
    let vision_url = format!("{base}/static/downloads/epochalquant-vision-android-arm64.apk");
    let (vision_heading, vision_name, vision_body, vision_cta) = vision_email_copy(locale);
    let (risk_heading, risk_body, risk_cta) = risk_card_email_copy(locale);
    let (journal_heading, journal_body, journal_cta) = journal_analyzer_email_copy(locale);

    let guide_html = guides
        .iter()
        .enumerate()
        .map(|(index, (route, title, blurb))| {
            format!(
                r#"<div style="margin:0 0 18px;padding:16px 18px;border:1px solid #1e293b;border-radius:12px;background:#0b1118;">
  <div style="margin:0 0 6px;font-family:monospace;font-size:12px;letter-spacing:2px;color:#00b2fc;">{index:02}</div>
  <a href="{base}/{locale}/{route}" style="display:block;margin:0 0 6px;font-size:17px;font-weight:700;color:#f8fafc;text-decoration:none;">{title}</a>
  <p style="margin:0;color:#94a3b8;font-size:14px;line-height:1.6;">{blurb}</p>
</div>"#,
                index = index + 1,
                base = base,
                locale = locale,
                route = route,
                title = title,
                blurb = blurb,
            )
        })
        .collect::<String>();

    brand_email_document(
        "Your EpochalQuant free tools + guides",
        &format!(
            r#"<div class="hero">
  <h1>{risk_heading}</h1>
  <p>Hi {name},</p>
  <p>Here are the free tools and workflow guides you requested.</p>
</div>
<div style="margin:0 0 18px;padding:18px;border:1px solid #1e293b;border-radius:12px;background:#0b1118;">
  <div style="margin:0 0 6px;font-family:monospace;font-size:12px;letter-spacing:2px;color:#00b2fc;">OFFLINE MICRO-TOOL</div>
  <h2 style="margin:0 0 8px;color:#f8fafc;font-size:20px;">{journal_heading}</h2>
  <p style="margin:0 0 14px;color:#94a3b8;font-size:14px;line-height:1.6;">{journal_body}</p>
  <a class="cta" href="{journal_url}">{journal_cta}</a>
</div>
<div style="margin:0 0 18px;padding:18px;border:1px solid #26785c;border-radius:12px;background:#0b1118;">
  <div style="margin:0 0 6px;font-family:monospace;font-size:12px;letter-spacing:2px;color:#00b2fc;">OFFLINE MICRO-TOOL</div>
  <h2 style="margin:0 0 8px;color:#f8fafc;font-size:20px;">{risk_heading}</h2>
  <p style="margin:0 0 14px;color:#94a3b8;font-size:14px;line-height:1.6;">{risk_body}</p>
  <a class="cta" href="{risk_card_url}">{risk_cta}</a>
</div>
<div style="margin:0 0 18px;padding:18px;border:1px solid #26785c;border-radius:12px;background:#0b1118;">
  <div style="margin:0 0 6px;font-family:monospace;font-size:12px;letter-spacing:2px;color:#00b2fc;">FREE ANDROID APP</div>
  <p style="margin:0 0 4px;color:#94a3b8;font-size:14px;line-height:1.5;">{vision_heading}</p>
  <h2 style="margin:0 0 8px;color:#f8fafc;font-size:20px;">{vision_name}</h2>
  <p style="margin:0 0 14px;color:#94a3b8;font-size:14px;line-height:1.6;">{vision_body}</p>
  <a class="cta" href="{vision_url}">{vision_cta}</a>
  <p style="margin:12px 0 0;color:#64748b;font-size:12px;line-height:1.5;">Android 7+ · arm64 phones · free account includes 20 readings a day</p>
</div>
{guide_html}
<div class="hero">
  <p>The guides help you turn a chart reading into a testable workflow. When you are ready, the free tier is permanent — 3 bots, 10 backtests a day, paper trading — and there is no card involved.</p>
  <a class="cta" href="{register_url}">Create a free account</a>
</div>"#,
            name = name,
            risk_heading = risk_heading,
            risk_body = risk_body,
            risk_card_url = risk_card_url,
            risk_cta = risk_cta,
            journal_heading = journal_heading,
            journal_body = journal_body,
            journal_url = journal_url,
            journal_cta = journal_cta,
            vision_heading = vision_heading,
            vision_name = vision_name,
            vision_body = vision_body,
            vision_url = vision_url,
            vision_cta = vision_cta,
            guide_html = guide_html,
            register_url = register_url,
        ),
    )
}

fn trial_email_subject(day: TrialEmailDay) -> &'static str {
    match day {
        TrialEmailDay::Day0 => "Your 14-day EpochalQuant Pro trial is active",
        TrialEmailDay::Day1 => "Why most trading bots fail (and how to avoid it)",
        TrialEmailDay::Day3 => "A conservative bot setup you can copy",
        TrialEmailDay::Day5 => "Risk, drawdown, and capital: straight answers",
        TrialEmailDay::Day7 => "Halfway through your trial - what to test next",
        TrialEmailDay::Day12 => "Two days left on your Pro trial",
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
            "Your Pro trial is live",
            r#"You have 14 days of Pro. The fastest way to judge whether it is worth keeping is to put one strategy through the full loop: backtest it, walk it forward, then let it paper trade.
<br /><br />
Your next step: build one bot, run a backtest on it, and leave the paper run going overnight."#,
            "Build my first bot",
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
            "You are halfway through",
            r#"Seven days left. If you have only backtested so far, this is the week to walk a strategy forward and let it paper trade — that is the part that actually tells you whether an idea holds up.
<br /><br />
A strategy that fails walk-forward has told you something valuable. Rejecting it now costs nothing."#,
            "Run a walk-forward",
        ),
        TrialEmailDay::Day12 => (
            "Two days left on your Pro trial",
            r#"When the trial ends, your account drops to the free tier — it does not close, and nothing is deleted. Free keeps 3 bots, 10 backtests a day, and paper trading.
<br /><br />
If the higher limits earned their place over the last two weeks, you can upgrade any time. If they did not, staying on free is a perfectly good answer."#,
            "Compare the plans",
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

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn warmup_day_zero_is_first_step() {
        let start = date("2026-06-10");
        assert_eq!(warmup_limit(start, start), Some(50));
    }

    #[test]
    fn warmup_mid_schedule_picks_correct_step() {
        let start = date("2026-06-10");
        // Day index 4 → schedule[4] == 5000.
        assert_eq!(warmup_limit(start, date("2026-06-14")), Some(5000));
    }

    #[test]
    fn warmup_past_end_has_no_limit() {
        let start = date("2026-06-10");
        // Schedule has 11 entries (indices 0..=10); day 11 is past the end.
        assert_eq!(warmup_limit(start, date("2026-06-21")), None);
    }

    #[test]
    fn warmup_future_start_clamps_to_first_step() {
        let start = date("2026-06-10");
        // `today` before the start date → clamp to the smallest step.
        assert_eq!(warmup_limit(start, date("2026-06-01")), Some(50));
    }

    #[test]
    fn effective_cap_is_min_of_hard_cap_and_warmup() {
        assert_eq!(effective_daily_cap(Some(1000), Some(50)), Some(50));
        assert_eq!(effective_daily_cap(Some(20), Some(50)), Some(20));
        assert_eq!(effective_daily_cap(Some(1000), None), Some(1000));
        assert_eq!(effective_daily_cap(None, Some(500)), Some(500));
        assert_eq!(effective_daily_cap(None, None), None);
    }

    #[test]
    fn friendly_message_never_leaks_detail() {
        let msg = email_could_not_be_sent_message(&EmailError::Delivery(
            "secret@example.com rejected: 550 blacklisted".into(),
        ));
        assert!(msg.starts_with("Email could not be sent:"));
        assert!(!msg.contains("secret@example.com"));
        assert!(!msg.contains("550"));
    }

    use EmailProviderKind::*;

    #[test]
    fn chain_puts_primary_first_drops_dupes_and_honors_order() {
        // Primary repeated in the fallback list is dropped; order preserved.
        let chain = resolve_provider_chain(Resend, &[Brevo, Resend, Mailjet], |_| true);
        assert_eq!(chain, vec![Resend, Brevo, Mailjet]);
    }

    #[test]
    fn chain_skips_unconfigured_providers() {
        // Only Brevo + SMTP are configured; primary Resend and Mailjet drop out.
        let configured = |k| matches!(k, Brevo | Smtp);
        let chain = resolve_provider_chain(Resend, &[Brevo, Mailjet, Smtp], configured);
        assert_eq!(chain, vec![Brevo, Smtp]);
    }

    #[test]
    fn chain_is_empty_when_nothing_configured() {
        let chain = resolve_provider_chain(Resend, &[Brevo, Mailjet, Smtp2go, Smtp], |_| false);
        assert!(chain.is_empty());
    }

    #[test]
    fn from_name_parses_known_aliases_and_rejects_unknown() {
        assert_eq!(EmailProviderKind::from_name("BREVO"), Some(Brevo));
        assert_eq!(EmailProviderKind::from_name("sendinblue"), Some(Brevo));
        assert_eq!(EmailProviderKind::from_name(" smtp2go "), Some(Smtp2go));
        assert_eq!(EmailProviderKind::from_name("postmark"), None);
    }

    #[test]
    fn combined_error_lists_every_provider_in_order() {
        // Mirrors how `deliver` accumulates per-provider failures.
        let errors = vec![
            format!("{}: quota exceeded", Resend.name()),
            format!("{}: 401 unauthorized", Brevo.name()),
        ];
        assert_eq!(
            errors.join("; "),
            "resend: quota exceeded; brevo: 401 unauthorized"
        );
    }
}
