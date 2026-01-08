use std::{env, sync::Arc};

use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::Duration;
use dotenvy::dotenv;
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::response::query_result::QueryResult;
use scylla::value::{CqlValue, Row};
use serde::{Deserialize, Serialize};
use thiserror::Error;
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
    session: Arc<Session>,
    email_service: Arc<EmailService>,
}

impl AuthService {
    pub async fn new_from_env(email_service: Arc<EmailService>) -> Result<Self, AuthError> {
        dotenv().ok();
        let contact_points = env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "kairos_auth".to_string());
            
        validate_keyspace(&keyspace).map_err(AuthError::Configuration)?;

        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| AuthError::Database(e.to_string()))?,
        );

        Ok(Self {
            session,
            email_service,
        })
    }

    pub async fn register_user(
        &self,
        payload: RegisterRequest,
    ) -> Result<RegisterResponse, AuthError> {
        let username = payload.username.trim().to_string();
        let email = payload.email.trim().to_lowercase();
        if username.is_empty()
            || payload.password.trim().is_empty()
            || email.is_empty()
        {
            return Err(AuthError::Validation(
                "Username, email, and password are required".into(),
            ));
        }

        if self.fetch_user(&username).await?.is_some() {
            return Err(AuthError::AlreadyExists(
                "Username already exists".into(),
            ));
        }

        if self.email_exists(&email).await? {
            return Err(AuthError::AlreadyExists("Email already in use".into()));
        }

        let password_hash = hash(payload.password, DEFAULT_COST)
            .map_err(|e| AuthError::Validation(e.to_string()))?;
        let confirmation_token = Uuid::new_v4().to_string();
        let user_id = Uuid::new_v4();
        let created_at = chrono::Utc::now();

        let email_result = self
            .session
            .query_unpaged(
                "INSERT INTO users_by_email (email, username, id, created_at) VALUES (?, ?, ?, ?) IF NOT EXISTS",
                (email.clone(), username.clone(), user_id, created_at),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if !lwt_was_applied(email_result)? {
            return Err(AuthError::AlreadyExists("Email already in use".into()));
        }

        let user_result = self.session
            .query_unpaged(
                "INSERT INTO users (username, id, email, password_hash, confirmed, confirmation_token, created_at) \
                 VALUES (?, ?, ?, ?, false, ?, ?) IF NOT EXISTS",
                (
                    username.clone(),
                    user_id,
                    email.clone(),
                    password_hash,
                    confirmation_token.clone(),
                    created_at,
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if !lwt_was_applied(user_result)? {
            let _ = self
                .session
                .query_unpaged(
                    "DELETE FROM users_by_email WHERE email = ?",
                    (email.clone(),),
                )
                .await;
            return Err(AuthError::AlreadyExists("Username already exists".into()));
        }

        self.send_confirmation_email(
            &email,
            &username,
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
                "SELECT email FROM users_by_email WHERE email = ?",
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
        self.email_service
            .send_confirmation_email(email, username, token)
            .await
            .map_err(|e| AuthError::Email(e.to_string()))
    }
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
            "CREATE TABLE IF NOT EXISTS users (username text PRIMARY KEY, id uuid, email text, password_hash text, confirmed boolean, confirmation_token text, created_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS users_by_email (email text PRIMARY KEY, username text, id uuid, created_at timestamp)",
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

fn lwt_was_applied(result: QueryResult) -> Result<bool, AuthError> {
    let rows_result = result
        .into_rows_result()
        .map_err(|e| AuthError::Database(e.to_string()))?;
    let applied_idx = rows_result
        .column_specs()
        .get_by_name("[applied]")
        .map(|(idx, _)| idx)
        .ok_or_else(|| AuthError::Database("LWT result missing [applied] column".into()))?;
    let row = rows_result
        .maybe_first_row::<Row>()
        .map_err(|e| AuthError::Database(e.to_string()))?
        .ok_or_else(|| AuthError::Database("LWT result missing row".into()))?;
    match row.columns.get(applied_idx).and_then(|value| value.as_ref()) {
        Some(CqlValue::Boolean(applied)) => Ok(*applied),
        Some(other) => Err(AuthError::Database(format!(
            "LWT result returned unexpected [applied] value: {other}"
        ))),
        None => Ok(false),
    }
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
