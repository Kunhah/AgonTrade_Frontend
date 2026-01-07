use std::{collections::HashMap, env, sync::Arc};

use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::Duration;
use dotenvy::dotenv;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::RwLock;
use uuid::Uuid;
use crate::email_service::EmailService;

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
}

#[derive(Clone)]
pub struct AuthService {
<<<<<<< HEAD
    session: Arc<Session>,
    email_service: Arc<EmailService>,
=======
    users: Arc<RwLock<HashMap<String, UserRecord>>>,
    emails: Arc<RwLock<HashMap<String, String>>>,
    sessions: Arc<RwLock<HashMap<String, String>>>,
    confirmation_tokens: Arc<RwLock<HashMap<String, String>>>,
    resend_api_key: String,
    app_base_url: String,
>>>>>>> 0f42d0d (Make authentication service use in-memory storage instead of a database)
}

impl AuthService {
    pub async fn new_from_env(email_service: Arc<EmailService>) -> Result<Self, AuthError> {
        dotenv().ok();
<<<<<<< HEAD
        let contact_points = env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "kairos_auth".to_string());
=======
        let resend_api_key =
            env::var("RESEND_API_KEY").unwrap_or_else(|_| "".to_string());
        let app_base_url = env::var("APP_BASE_URL")
            .unwrap_or_else(|_| {
                env::var("REPLIT_DEV_DOMAIN")
                    .map(|d| format!("https://{}", d))
                    .unwrap_or_else(|_| "http://localhost:5000".to_string())
            });
>>>>>>> 0f42d0d (Make authentication service use in-memory storage instead of a database)

        println!("📦 AuthService initialized with in-memory storage (no database required)");

        Ok(Self {
<<<<<<< HEAD
            session,
            email_service,
=======
            users: Arc::new(RwLock::new(HashMap::new())),
            emails: Arc::new(RwLock::new(HashMap::new())),
            sessions: Arc::new(RwLock::new(HashMap::new())),
            confirmation_tokens: Arc::new(RwLock::new(HashMap::new())),
            resend_api_key,
            app_base_url,
>>>>>>> 0f42d0d (Make authentication service use in-memory storage instead of a database)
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

        {
            let users = self.users.read().await;
            if users.contains_key(&payload.username) {
                return Err(AuthError::AlreadyExists(
                    "Username already exists".into(),
                ));
            }
        }

        {
            let emails = self.emails.read().await;
            if emails.contains_key(&payload.email) {
                return Err(AuthError::AlreadyExists("Email already in use".into()));
            }
        }

        let password_hash = hash(&payload.password, DEFAULT_COST)
            .map_err(|e| AuthError::Validation(e.to_string()))?;
        let confirmation_token = Uuid::new_v4().to_string();
        let user_id = Uuid::new_v4();

        let user = UserRecord {
            username: payload.username.clone(),
            id: user_id,
            email: payload.email.clone(),
            password_hash,
            confirmed: false,
            confirmation_token: Some(confirmation_token.clone()),
        };

        {
            let mut users = self.users.write().await;
            users.insert(payload.username.clone(), user);
        }
        {
            let mut emails = self.emails.write().await;
            emails.insert(payload.email.clone(), payload.username.clone());
        }
        {
            let mut tokens = self.confirmation_tokens.write().await;
            tokens.insert(confirmation_token.clone(), payload.username.clone());
        }

        if let Err(e) = self.send_confirmation_email(
            &payload.email,
            &payload.username,
            &confirmation_token,
        ).await {
            println!("⚠️ Email sending failed (will auto-confirm for dev): {}", e);
            let mut users = self.users.write().await;
            if let Some(user) = users.get_mut(&payload.username) {
                user.confirmed = true;
            }
        }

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
        let users = self.users.read().await;
        let user = users.get(&login.username)
            .ok_or(AuthError::InvalidCredentials)?;

        if !user.confirmed {
            return Err(AuthError::Unconfirmed);
        }

        if !verify(&login.password, &user.password_hash)
            .map_err(|e| AuthError::Validation(e.to_string()))?
        {
            return Err(AuthError::InvalidCredentials);
        }

        let session_token = Uuid::new_v4().to_string();
        
        {
            let mut sessions = self.sessions.write().await;
            sessions.insert(session_token.clone(), user.username.clone());
        }

        Ok(LoginResponse {
            success: true,
            username: user.username.clone(),
            user_id: user.id,
            email: user.email.clone(),
            access_token: session_token.clone(),
            refresh_token: session_token,
            expires_in: Duration::hours(24).num_seconds(),
        })
    }

    pub async fn confirm_user(
        &self,
        token: &str,
    ) -> Result<ConfirmationResponse, AuthError> {
<<<<<<< HEAD
        let result = self
            .session
            .query_unpaged(
                "SELECT username, confirmed, email FROM users WHERE confirmation_token = ? ALLOW FILTERING",
                (token,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(String, bool, String)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (username, confirmed, email) =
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

            if let Err(err) = self
                .email_service
                .send_welcome_email(&email, &username)
                .await
            {
                tracing::warn!("welcome email failed: {}", err);
            }

            return Ok(ConfirmationResponse {
                success: true,
                message: "Email confirmed. You can now login.".into(),
            });
=======
        let username = {
            let tokens = self.confirmation_tokens.read().await;
            tokens.get(token).cloned()
        };

        let username = username.ok_or(AuthError::NotFound)?;

        {
            let mut users = self.users.write().await;
            if let Some(user) = users.get_mut(&username) {
                if user.confirmed {
                    return Ok(ConfirmationResponse {
                        success: true,
                        message: "Account already confirmed. You can login.".into(),
                    });
                }
                user.confirmed = true;
                user.confirmation_token = None;
            }
>>>>>>> 0f42d0d (Make authentication service use in-memory storage instead of a database)
        }

        {
            let mut tokens = self.confirmation_tokens.write().await;
            tokens.remove(token);
        }

        Ok(ConfirmationResponse {
            success: true,
            message: "Email confirmed. You can now login.".into(),
        })
    }

    pub async fn get_current_user(
        &self,
        token: &str,
    ) -> Result<CurrentUserResponse, AuthError> {
        let username = {
            let sessions = self.sessions.read().await;
            sessions.get(token).cloned()
        };

        let username = username.ok_or(AuthError::InvalidCredentials)?;

        let users = self.users.read().await;
        let user = users.get(&username)
            .ok_or(AuthError::InvalidCredentials)?;

        Ok(CurrentUserResponse {
            username: user.username.clone(),
            email: user.email.clone(),
            confirmed: user.confirmed,
        })
    }

    async fn send_confirmation_email(
        &self,
        email: &str,
        username: &str,
        token: &str,
    ) -> Result<(), AuthError> {
        self.email_service
            .send_confirmation_email(email, username, token)
            .await
            .map_err(|e| AuthError::Email(e.to_string()))
    }
}
<<<<<<< HEAD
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
=======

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
  <div class="wrapper">
    <div class="card">
      <div class="header">
        <div class="logo">K</div>
        <div class="title">Kairos</div>
      </div>
      <div class="hero">
        <div class="badge">Secure login</div>
        <h1>Hi {username}, confirm your account</h1>
        <p>Thanks for joining Kairos. We keep your trading cockpit locked until you confirm your email. Click below to activate your account and access your dashboard.</p>
        <a class="cta" href="{link}">Confirm my account</a>
        <div class="metrics">
          <div class="metric">
            <div class="label">Strategy slots</div>
            <div class="value">Up to 3 bots on Free</div>
          </div>
          <div class="metric">
            <div class="label">Security first</div>
            <div class="value">Keyless login & alerts</div>
          </div>
          <div class="metric">
            <div class="label">Live analytics</div>
            <div class="value">Latency tuned streams</div>
          </div>
        </div>
        <p>If you did not create an account, ignore this email and your login will remain locked.</p>
      </div>
      <div class="footer">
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
>>>>>>> 0f42d0d (Make authentication service use in-memory storage instead of a database)
}
