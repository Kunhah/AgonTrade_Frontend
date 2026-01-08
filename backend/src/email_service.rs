use axum::{extract::Json, http::StatusCode, response::IntoResponse, Extension};
use chrono::{DateTime, Utc};
use scylla::{Consistency, IntoTypedRows, Query, Session, SessionBuilder};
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

#[derive(Debug, Serialize)]
pub struct ActionResponse {
    pub success: bool,
    pub message: String,
}

impl EmailService {
    pub async fn new_from_env() -> Result<Self, EmailError> {
        let contact_points = env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "kairos_auth".to_string());

        validate_keyspace(&keyspace).map_err(EmailError::Configuration)?;

        let resend_api_key =
            env::var("RESEND_API_KEY").unwrap_or_else(|_| "".to_string());
        let from_email =
            env::var("RESEND_FROM_EMAIL").unwrap_or_else(|_| "Kairos <no-reply@kairos.trading>".to_string());
        let app_base_url =
            env::var("APP_BASE_URL").unwrap_or_else(|_| "http://localhost:5000".to_string());

        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| EmailError::Database(e.to_string()))?,
        );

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
            "Confirm your Kairos login",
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
            "Welcome to Kairos",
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
            "Welcome to the Kairos newsletter",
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
            "Your Kairos subscription is active",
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
    <h2 style="margin-top: 0;">Finish your Kairos checkout</h2>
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
            "Complete your Kairos subscription",
            &html,
        )
        .await
    }

    pub async fn subscribe_newsletter(
        &self,
        email: &str,
    ) -> Result<(), EmailError> {
        validate_email(email)?;
        let mut delete_query =
            Query::new("DELETE FROM newsletter_subscribers WHERE status = ? AND email = ?");
        delete_query.set_consistency(EMAIL_CONSISTENCY);
        let _ = self
            .session
            .query(delete_query, ("unsubscribed", email))
            .await;

        let mut insert_query = Query::new(
            "INSERT INTO newsletter_subscribers (status, email, subscribed_at) VALUES (?, ?, toTimestamp(now()))",
        );
        insert_query.set_consistency(EMAIL_CONSISTENCY);
        self.session
            .query(insert_query, ("subscribed", email))
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        self.send_newsletter_welcome_email(email).await
    }

    pub async fn unsubscribe_newsletter(
        &self,
        email: &str,
    ) -> Result<(), EmailError> {
        validate_email(email)?;
        let mut delete_query =
            Query::new("DELETE FROM newsletter_subscribers WHERE status = ? AND email = ?");
        delete_query.set_consistency(EMAIL_CONSISTENCY);
        let _ = self
            .session
            .query(delete_query, ("subscribed", email))
            .await;

        let mut insert_query = Query::new(
            "INSERT INTO newsletter_subscribers (status, email, unsubscribed_at) VALUES (?, ?, toTimestamp(now()))",
        );
        insert_query.set_consistency(EMAIL_CONSISTENCY);
        self.session
            .query(insert_query, ("unsubscribed", email))
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        Ok(())
    }

    pub async fn list_newsletter_subscribers(
        &self,
    ) -> Result<Vec<NewsletterSubscriber>, EmailError> {
        let mut query = Query::new(
            "SELECT email, subscribed_at FROM newsletter_subscribers WHERE status = ?",
        );
        query.set_consistency(EMAIL_CONSISTENCY);

        let result = self
            .session
            .query(query, ("subscribed",))
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let rows = result.rows.unwrap_or_default();
        let mut subscribers = Vec::with_capacity(rows.len());

        for row in rows
            .into_typed::<(String, Option<DateTime<Utc>>)>()
            .map_err(|e| EmailError::Database(e.to_string()))?
        {
            let (email, subscribed_at) = row;
            subscribers.push(NewsletterSubscriber { email, subscribed_at });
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
        let mut insert_query = Query::new(
            "INSERT INTO email_campaigns (id, name, subject, html, status, created_at, recipient_count) VALUES (?, ?, ?, ?, ?, ?, ?)",
        );
        insert_query.set_consistency(EMAIL_CONSISTENCY);
        self.session
            .query(
                insert_query,
                (
                    campaign_id,
                    payload.name.clone(),
                    payload.subject.clone(),
                    payload.html.clone(),
                    "sending",
                    created_at,
                    recipients.len() as i32,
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

        let mut update_query = Query::new(
            "UPDATE email_campaigns SET status = ?, sent_at = ? WHERE id = ?",
        );
        update_query.set_consistency(EMAIL_CONSISTENCY);
        let _ = self
            .session
            .query(update_query, (status, sent_at, campaign_id))
            .await;

        send_result.map_err(|e| e)?;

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
        let mut query = Query::new(
            "SELECT id, name, subject, status, recipient_count, created_at, sent_at FROM email_campaigns",
        );
        query.set_consistency(EMAIL_CONSISTENCY);

        let result = self
            .session
            .query(query, ())
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;

        let rows = result.rows.unwrap_or_default();
        let mut campaigns = Vec::with_capacity(rows.len());

        for row in rows
            .into_typed::<(Uuid, String, String, String, i32, DateTime<Utc>, Option<DateTime<Utc>>)>()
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

fn confirmation_email_html(username: &str, link: &str) -> String {
    format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <title>Confirm your Kairos account</title>
  <style>
    :root {{
      --bg: #0b1324;
      --panel: #0f1a2f;
      --accent: #4ade80;
      --muted: #9fb3c8;
      --border: #1e2b45;
    }}
    body {{
      margin: 0;
      padding: 0;
      font-family: 'Inter', Arial, sans-serif;
      background: radial-gradient(circle at 20% 20%, rgba(74, 222, 128, 0.08), transparent 32%), radial-gradient(circle at 80% 10%, rgba(80, 140, 255, 0.08), transparent 30%), var(--bg);
      color: #e8f0ff;
    }}
    .wrapper {{
      padding: 32px 12px;
    }}
    .card {{
      max-width: 640px;
      margin: 0 auto;
      background: linear-gradient(180deg, rgba(20, 32, 55, 0.85), rgba(12, 19, 34, 0.95));
      border: 1px solid var(--border);
      border-radius: 18px;
      box-shadow: 0 25px 80px rgba(0, 0, 0, 0.35);
      overflow: hidden;
    }}
    .header {{
      padding: 24px 28px 0 28px;
      display: flex;
      align-items: center;
      gap: 12px;
    }}
    .logo {{
      width: 40px;
      height: 40px;
      border-radius: 12px;
      background: linear-gradient(135deg, #60f3a6, #2dd4bf);
      display: grid;
      place-items: center;
      color: #0b1324;
      font-weight: 800;
      letter-spacing: 0.5px;
    }}
    .title {{
      font-size: 1.4rem;
      font-weight: 700;
      letter-spacing: 0.3px;
    }}
    .hero {{
      padding: 12px 28px 24px 28px;
    }}
    .badge {{
      display: inline-flex;
      align-items: center;
      gap: 8px;
      padding: 8px 12px;
      border-radius: 999px;
      background: rgba(74, 222, 128, 0.1);
      color: var(--accent);
      font-size: 0.9rem;
      border: 1px solid rgba(74, 222, 128, 0.2);
    }}
    h1 {{
      margin: 14px 0 6px 0;
      font-size: 1.9rem;
      line-height: 1.25;
    }}
    p {{
      margin: 10px 0;
      color: var(--muted);
      line-height: 1.6;
      font-size: 1rem;
    }}
    .cta {{
      display: inline-block;
      margin-top: 18px;
      padding: 14px 22px;
      background: linear-gradient(135deg, #4ade80, #22c55e);
      color: #0b1324;
      font-weight: 700;
      text-decoration: none;
      border-radius: 12px;
      box-shadow: 0 18px 45px rgba(34, 197, 94, 0.3);
    }}
    .metrics {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
      gap: 12px;
      margin-top: 22px;
    }}
    .metric {{
      padding: 12px 14px;
      border: 1px solid var(--border);
      border-radius: 12px;
      background: rgba(255, 255, 255, 0.02);
    }}
    .metric .label {{
      color: var(--muted);
      font-size: 0.9rem;
    }}
    .metric .value {{
      color: #e8f0ff;
      font-size: 1.1rem;
      font-weight: 700;
    }}
    .footer {{
      padding: 18px 28px 26px 28px;
      border-top: 1px solid var(--border);
      color: var(--muted);
      font-size: 0.9rem;
      background: rgba(255, 255, 255, 0.02);
    }}
  </style>
</head>
<body>
  <div class=\"wrapper\">
    <div class=\"card\">
      <div class=\"header\">
        <div class=\"logo\">K</div>
        <div class=\"title\">Kairos</div>
      </div>
      <div class=\"hero\">
        <div class=\"badge\">Secure login</div>
        <h1>Hi {username}, confirm your account</h1>
        <p>Thanks for joining Kairos. We keep your trading cockpit locked until you confirm your email. Click below to activate your account and access your dashboard.</p>
        <a class=\"cta\" href=\"{link}\">Confirm my account</a>
        <div class=\"metrics\">
          <div class=\"metric\">
            <div class=\"label\">Strategy slots</div>
            <div class=\"value\">Up to 3 bots on Free</div>
          </div>
          <div class=\"metric\">
            <div class=\"label\">Security first</div>
            <div class=\"value\">Keyless login & alerts</div>
          </div>
          <div class=\"metric\">
            <div class=\"label\">Live analytics</div>
            <div class=\"value\">Latency tuned streams</div>
          </div>
        </div>
        <p>If you did not create an account, ignore this email and your login will remain locked.</p>
      </div>
      <div class=\"footer\">
        Kairos · Fortune's Right Moment · https://kairos.trading
      </div>
    </div>
  </div>
</body>
</html>
"#,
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
  <title>Welcome to Kairos</title>
  <style>
    :root {{
      --bg: #0b1324;
      --panel: #0f1a2f;
      --accent: #4ade80;
      --muted: #9fb3c8;
      --border: #1e2b45;
    }}
    body {{
      margin: 0;
      padding: 0;
      font-family: 'Inter', Arial, sans-serif;
      background: radial-gradient(circle at 20% 20%, rgba(74, 222, 128, 0.08), transparent 32%), radial-gradient(circle at 80% 10%, rgba(80, 140, 255, 0.08), transparent 30%), var(--bg);
      color: #e8f0ff;
    }}
    .wrapper {{
      padding: 32px 12px;
    }}
    .card {{
      max-width: 640px;
      margin: 0 auto;
      background: linear-gradient(180deg, rgba(20, 32, 55, 0.85), rgba(12, 19, 34, 0.95));
      border: 1px solid var(--border);
      border-radius: 18px;
      box-shadow: 0 25px 80px rgba(0, 0, 0, 0.35);
      overflow: hidden;
    }}
    .header {{
      padding: 24px 28px 0 28px;
      display: flex;
      align-items: center;
      gap: 12px;
    }}
    .logo {{
      width: 40px;
      height: 40px;
      border-radius: 12px;
      background: linear-gradient(135deg, #60f3a6, #2dd4bf);
      display: grid;
      place-items: center;
      color: #0b1324;
      font-weight: 800;
      letter-spacing: 0.5px;
    }}
    .title {{
      font-size: 1.4rem;
      font-weight: 700;
      letter-spacing: 0.3px;
    }}
    .hero {{
      padding: 12px 28px 24px 28px;
    }}
    h1 {{
      margin: 14px 0 6px 0;
      font-size: 1.9rem;
      line-height: 1.25;
    }}
    p {{
      margin: 10px 0;
      color: var(--muted);
      line-height: 1.6;
      font-size: 1rem;
    }}
    .cta {{
      display: inline-block;
      margin-top: 18px;
      padding: 14px 22px;
      background: linear-gradient(135deg, #4ade80, #22c55e);
      color: #0b1324;
      font-weight: 700;
      text-decoration: none;
      border-radius: 12px;
      box-shadow: 0 18px 45px rgba(34, 197, 94, 0.3);
    }}
    .footer {{
      padding: 18px 28px 26px 28px;
      border-top: 1px solid var(--border);
      color: var(--muted);
      font-size: 0.9rem;
      background: rgba(255, 255, 255, 0.02);
    }}
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="header">
        <div class="logo">K</div>
        <div class="title">Kairos</div>
      </div>
      <div class="hero">
        <h1>Welcome aboard, {username}</h1>
        <p>Your cockpit is ready. Explore the dashboard, connect your exchange, and launch your first bot.</p>
        <a class="cta" href="https://kairos.trading/dashboard">Go to dashboard</a>
        <p>If you need anything, reply to this email and our team will help.</p>
      </div>
      <div class="footer">
        Kairos · Fortune's Right Moment · https://kairos.trading
      </div>
    </div>
  </div>
</body>
</html>
"#,
        username = username
    )
}

fn newsletter_welcome_html() -> String {
    r#"<!doctype html>
<html>
<head>
  <meta charset="UTF-8" />
  <title>Welcome to the Kairos newsletter</title>
  <style>
    :root {
      --bg: #0b1324;
      --panel: #0f1a2f;
      --accent: #4ade80;
      --muted: #9fb3c8;
      --border: #1e2b45;
    }
    body {
      margin: 0;
      padding: 0;
      font-family: 'Inter', Arial, sans-serif;
      background: radial-gradient(circle at 20% 20%, rgba(74, 222, 128, 0.08), transparent 32%), radial-gradient(circle at 80% 10%, rgba(80, 140, 255, 0.08), transparent 30%), var(--bg);
      color: #e8f0ff;
    }
    .wrapper {
      padding: 32px 12px;
    }
    .card {
      max-width: 640px;
      margin: 0 auto;
      background: linear-gradient(180deg, rgba(20, 32, 55, 0.85), rgba(12, 19, 34, 0.95));
      border: 1px solid var(--border);
      border-radius: 18px;
      box-shadow: 0 25px 80px rgba(0, 0, 0, 0.35);
      overflow: hidden;
    }
    .hero {
      padding: 24px 28px;
    }
    h1 {
      margin: 0 0 10px 0;
      font-size: 1.9rem;
    }
    p {
      margin: 10px 0;
      color: var(--muted);
      line-height: 1.6;
      font-size: 1rem;
    }
    .cta {
      display: inline-block;
      margin-top: 16px;
      padding: 12px 18px;
      background: linear-gradient(135deg, #4ade80, #22c55e);
      color: #0b1324;
      font-weight: 700;
      text-decoration: none;
      border-radius: 12px;
    }
    .footer {
      padding: 18px 28px 26px 28px;
      border-top: 1px solid var(--border);
      color: var(--muted);
      font-size: 0.9rem;
      background: rgba(255, 255, 255, 0.02);
    }
  </style>
</head>
<body>
  <div class="wrapper">
    <div class="card">
      <div class="hero">
        <h1>You're in.</h1>
        <p>Thanks for subscribing. We will send product drops, market signals, and strategy guides.</p>
        <a class="cta" href="https://kairos.trading/blog">Read the latest</a>
      </div>
      <div class="footer">
        Kairos · Fortune's Right Moment · https://kairos.trading
      </div>
    </div>
  </div>
</body>
</html>
"#
        .to_string()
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
  <title>Your Kairos subscription is active</title>
  <style>
    :root {{
      --bg: #0b1324;
      --panel: #0f1a2f;
      --accent: #4ade80;
      --muted: #9fb3c8;
      --border: #1e2b45;
    }}
    body {{
      margin: 0;
      padding: 0;
      font-family: 'Inter', Arial, sans-serif;
      background: radial-gradient(circle at 20% 20%, rgba(74, 222, 128, 0.08), transparent 32%), radial-gradient(circle at 80% 10%, rgba(80, 140, 255, 0.08), transparent 30%), var(--bg);
      color: #e8f0ff;
    }}
    .wrapper {{
      padding: 32px 12px;
    }}
    .card {{
      max-width: 640px;
      margin: 0 auto;
      background: linear-gradient(180deg, rgba(20, 32, 55, 0.85), rgba(12, 19, 34, 0.95));
      border: 1px solid var(--border);
      border-radius: 18px;
      box-shadow: 0 25px 80px rgba(0, 0, 0, 0.35);
      overflow: hidden;
    }}
    .hero {{
      padding: 24px 28px;
    }}
    h1 {{
      margin: 0 0 10px 0;
      font-size: 1.9rem;
    }}
    p {{
      margin: 10px 0;
      color: var(--muted);
      line-height: 1.6;
      font-size: 1rem;
    }}
    .highlight {{
      color: #e8f0ff;
      font-weight: 700;
    }}
    .cta {{
      display: inline-block;
      margin-top: 16px;
      padding: 12px 18px;
      background: linear-gradient(135deg, #4ade80, #22c55e);
      color: #0b1324;
      font-weight: 700;
      text-decoration: none;
      border-radius: 12px;
    }}
    .footer {{
      padding: 18px 28px 26px 28px;
      border-top: 1px solid var(--border);
      color: var(--muted);
      font-size: 0.9rem;
      background: rgba(255, 255, 255, 0.02);
    }}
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
        <a class="cta" href="https://kairos.trading/dashboard">Open dashboard</a>
      </div>
      <div class="footer">
        Kairos · Fortune's Right Moment · https://kairos.trading
      </div>
    </div>
  </div>
</body>
</html>
"#,
        tier_name = tier_name,
        billing_period = billing_period,
        amount_line = amount_line,
        coupon_line = coupon_line
    )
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
            "CREATE TABLE IF NOT EXISTS newsletter_subscribers (status text, email text, subscribed_at timestamp, unsubscribed_at timestamp, PRIMARY KEY (status, email))",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS email_campaigns (id uuid PRIMARY KEY, name text, subject text, html text, status text, created_at timestamp, sent_at timestamp, recipient_count int)",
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