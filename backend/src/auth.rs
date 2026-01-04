use std::{env, sync::Arc};

use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::Duration;
use dotenvy::dotenv;
use scylla::{Session, SessionBuilder};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
    pub affiliate_address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub success: bool,
    pub username: String,
    pub user_id: Uuid,
    pub email: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterResponse {
    pub success: bool,
    pub message: String,
    pub user_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmationResponse {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentUserResponse {
    pub username: String,
    pub email: String,
    pub confirmed: bool,
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("database error: {0}")]
    Database(String),
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("user not confirmed")]
    Unconfirmed,
    #[error("already exists: {0}")]
    AlreadyExists(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("email send failed: {0}")]
    Email(String),
    #[error("not found")]
    NotFound,
    #[error("configuration error: {0}")]
    Configuration(String),
}

#[derive(Debug, Clone)]
struct UserRecord {
    username: String,
    id: Uuid,
    email: String,
    password_hash: String,
    confirmed: bool,
    confirmation_token: Option<String>,
    // Timestamp stored in Cassandra; not required in responses today
}

#[derive(Clone)]
pub struct AuthService {
    session: Arc<Session>,
    resend_api_key: String,
    app_base_url: String,
}

impl AuthService {
    pub async fn new_from_env() -> Result<Self, AuthError> {
        dotenv().ok();
        let contact_points = env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "kairos_auth".to_string());
        let resend_api_key =
            env::var("RESEND_API_KEY").unwrap_or_else(|_| "".to_string());
        let app_base_url = env::var("APP_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:5000".to_string());

        let session = Arc::new(build_session(&contact_points, &keyspace)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?);

        Ok(Self {
            session,
            resend_api_key,
            app_base_url,
        })
    }

    pub async fn register_user(
        &self,
        payload: RegisterRequest,
    ) -> Result<RegisterResponse, AuthError> {
        if payload.username.trim().is_empty()
            || payload.password.trim().is_empty()
            || payload.email.trim().is_empty()
        {
            return Err(AuthError::Validation(
                "Username, email, and password are required".into(),
            ));
        }

        if self.fetch_user(&payload.username).await?.is_some() {
            return Err(AuthError::AlreadyExists(
                "Username already exists".into(),
            ));
        }

        if self.email_exists(&payload.email).await? {
            return Err(AuthError::AlreadyExists("Email already in use".into()));
        }

        let password_hash = hash(payload.password, DEFAULT_COST)
            .map_err(|e| AuthError::Validation(e.to_string()))?;
        let confirmation_token = Uuid::new_v4().to_string();
        let user_id = Uuid::new_v4();

        self.session
            .query_unpaged(
                "INSERT INTO users (username, id, email, password_hash, confirmed, confirmation_token, created_at) VALUES (?, ?, ?, ?, false, ?, toTimestamp(now()))",
                (
                    payload.username.clone(),
                    user_id,
                    payload.email.clone(),
                    password_hash,
                    confirmation_token.clone(),
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        self.send_confirmation_email(
            &payload.email,
            &payload.username,
            &confirmation_token,
        )
        .await?;

        Ok(RegisterResponse {
            success: true,
            message: "Account created. Check your email to confirm.".into(),
            user_id: Some(user_id),
        })
    }

    pub async fn authenticate(
        &self,
        login: LoginRequest,
    ) -> Result<LoginResponse, AuthError> {
        let user = self
            .fetch_user(&login.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;

        if !user.confirmed {
            return Err(AuthError::Unconfirmed);
        }

        if !verify(login.password, &user.password_hash)
            .map_err(|e| AuthError::Validation(e.to_string()))?
        {
            return Err(AuthError::InvalidCredentials);
        }

        let session_token = Uuid::new_v4().to_string();
        self.session
            .query_unpaged(
                "INSERT INTO sessions (token, username, created_at) VALUES (?, ?, toTimestamp(now()))",
                (session_token.clone(), user.username.clone()),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        Ok(LoginResponse {
            success: true,
            username: user.username,
            user_id: user.id,
            email: user.email,
            access_token: session_token.clone(),
            refresh_token: session_token,
            expires_in: Duration::hours(24).num_seconds(),
        })
    }

    pub async fn confirm_user(
        &self,
        token: &str,
    ) -> Result<ConfirmationResponse, AuthError> {
        let result = self
            .session
            .query_unpaged(
                "SELECT username, confirmed FROM users WHERE confirmation_token = ? ALLOW FILTERING",
                (token,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(String, bool)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (username, confirmed) =
                row.map_err(|e| AuthError::Database(e.to_string()))?;

            if confirmed {
                return Ok(ConfirmationResponse {
                    success: true,
                    message: "Account already confirmed. You can login.".into(),
                });
            }

            self.session
                .query_unpaged(
                    "UPDATE users SET confirmed = true, confirmation_token = null WHERE username = ?",
                    (username.clone(),),
                )
                .await
                .map_err(|e| AuthError::Database(e.to_string()))?;

            return Ok(ConfirmationResponse {
                success: true,
                message: "Email confirmed. You can now login.".into(),
            });
        }

        Err(AuthError::NotFound)
    }

    pub async fn get_current_user(
        &self,
        token: &str,
    ) -> Result<CurrentUserResponse, AuthError> {
        let result = self
            .session
            .query_unpaged(
                "SELECT username FROM sessions WHERE token = ?",
                (token,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let session_rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut session_rows = session_rows_result
            .rows::<(String,)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let (username,) = session_rows
            .next()
            .ok_or(AuthError::InvalidCredentials)?
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let user = self
            .fetch_user(&username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;

        Ok(CurrentUserResponse {
            username: user.username,
            email: user.email,
            confirmed: user.confirmed,
        })
    }

    async fn fetch_user(
        &self,
        username: &str,
    ) -> Result<Option<UserRecord>, AuthError> {
        let result = self
            .session
            .query_unpaged(
                "SELECT username, id, email, password_hash, confirmed, confirmation_token FROM users WHERE username = ?",
                (username,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(String, Uuid, String, String, bool, Option<String>)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (username, id, email, password_hash, confirmed, confirmation_token) =
                row.map_err(|e| AuthError::Database(e.to_string()))?;
            return Ok(Some(UserRecord {
                username,
                id,
                email,
                password_hash,
                confirmed,
                confirmation_token,
            }));
        }

        Ok(None)
    }

    async fn email_exists(&self, email: &str) -> Result<bool, AuthError> {
        let result = self
            .session
            .query_unpaged(
                "SELECT username FROM users WHERE email = ? ALLOW FILTERING",
                (email,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(String,)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        Ok(rows.next().is_some())
    }

    async fn send_confirmation_email(
        &self,
        email: &str,
        username: &str,
        token: &str,
    ) -> Result<(), AuthError> {
        if self.resend_api_key.trim().is_empty() {
            return Err(AuthError::Configuration(
                "RESEND_API_KEY missing".into(),
            ));
        }

        let confirmation_link =
            format!("{}/api/auth/confirm/{}", self.app_base_url, token);
        let html = confirmation_email_html(username, &confirmation_link);

        let payload = serde_json::json!({
            "from": "Kairos <no-reply@kairos.trading>",
            "to": [email],
            "subject": "Confirm your Kairos login",
            "html": html,
        });

        let client = reqwest::Client::new();
        let response = client
            .post("https://api.resend.com/emails")
            .header("Authorization", format!("Bearer {}", self.resend_api_key))
            .json(&payload)
            .send()
            .await
            .map_err(|e| AuthError::Email(e.to_string()))?;

        if response.status().is_success() {
            Ok(())
        } else {
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".into());
            Err(AuthError::Email(text))
        }
    }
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

async fn build_session(contact_points: &str, keyspace: &str) -> Result<Session, scylla::transport::errors::NewSessionError> {
    let mut builder = SessionBuilder::new();
    for point in contact_points.split(',').map(|p| p.trim()).filter(|p| !p.is_empty()) {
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
            "CREATE TABLE IF NOT EXISTS users (username text PRIMARY KEY, id uuid, email text, password_hash text, confirmed boolean, confirmation_token text, created_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE INDEX IF NOT EXISTS users_email_idx ON users (email)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE INDEX IF NOT EXISTS users_confirmation_idx ON users (confirmation_token)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS sessions (token text PRIMARY KEY, username text, created_at timestamp)",
            &[],
        )
        .await;

    Ok(session)
}
