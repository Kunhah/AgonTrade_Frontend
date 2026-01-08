use std::sync::Arc;

use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::Duration;
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, PgPool, Row};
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

#[derive(Clone)]
pub struct AuthService {
    pool: PgPool,
    email_service: Arc<EmailService>,
}

impl AuthService {
    pub async fn new_from_env(email_service: Arc<EmailService>) -> Result<Self, AuthError> {
        dotenvy::dotenv().ok();

        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| AuthError::Configuration("DATABASE_URL not set".into()))?;

        let pool = PgPoolOptions::new()
            .max_connections(10)
            .connect(&database_url)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS users (
                id UUID PRIMARY KEY,
                username TEXT UNIQUE NOT NULL,
                email TEXT UNIQUE NOT NULL,
                password_hash TEXT NOT NULL,
                confirmed BOOLEAN DEFAULT FALSE,
                confirmation_token TEXT,
                created_at TIMESTAMPTZ DEFAULT NOW()
            )
            "#,
        )
        .execute(&pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                username TEXT NOT NULL,
                created_at TIMESTAMPTZ DEFAULT NOW()
            )
            "#,
        )
        .execute(&pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        println!("📦 AuthService initialized with PostgreSQL database");

        Ok(Self { pool, email_service })
    }

    pub async fn register_user(
        &self,
        payload: RegisterRequest,
    ) -> Result<RegisterResponse, AuthError> {
        let username = payload.username.trim().to_string();
        let email = payload.email.trim().to_lowercase();
        let password = payload.password.clone();

        if username.is_empty() || password.is_empty() || email.is_empty() {
            return Err(AuthError::Validation(
                "Username, email, and password are required".into(),
            ));
        }

        if username.len() < 3 || username.len() > 50 {
            return Err(AuthError::Validation(
                "Username must be between 3 and 50 characters".into(),
            ));
        }

        if password.len() < 8 {
            return Err(AuthError::Validation(
                "Password must be at least 8 characters".into(),
            ));
        }

        if !email.contains('@') || !email.contains('.') {
            return Err(AuthError::Validation("Invalid email format".into()));
        }

        let existing_user: Option<(String,)> = sqlx::query_as(
            "SELECT username FROM users WHERE username = $1 OR email = $2",
        )
        .bind(&username)
        .bind(&email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some((existing_username,)) = existing_user {
            if existing_username == username {
                return Err(AuthError::AlreadyExists("Username already exists".into()));
            } else {
                return Err(AuthError::AlreadyExists("Email already in use".into()));
            }
        }

        let password_hash = hash(&password, DEFAULT_COST)
            .map_err(|e| AuthError::Validation(e.to_string()))?;
        let confirmation_token = Uuid::new_v4().to_string();
        let user_id = Uuid::new_v4();

        sqlx::query(
            r#"
            INSERT INTO users (id, username, email, password_hash, confirmed, confirmation_token)
            VALUES ($1, $2, $3, $4, false, $5)
            "#,
        )
        .bind(user_id)
        .bind(&username)
        .bind(&email)
        .bind(&password_hash)
        .bind(&confirmation_token)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let email_result = self
            .email_service
            .send_confirmation_email(&email, &username, &confirmation_token)
            .await;

        if email_result.is_err() {
            tracing::warn!("Confirmation email failed - auto-confirming user for demo");
            sqlx::query("UPDATE users SET confirmed = true, confirmation_token = NULL WHERE id = $1")
                .bind(user_id)
                .execute(&self.pool)
                .await
                .ok();
        }

        Ok(RegisterResponse {
            success: true,
            message: if email_result.is_ok() {
                "Account created. Check your email to confirm.".into()
            } else {
                "Account created and auto-confirmed (email not available).".into()
            },
            user_id: Some(user_id),
        })
    }

    pub async fn authenticate(
        &self,
        login: LoginRequest,
    ) -> Result<LoginResponse, AuthError> {
        let username = login.username.trim().to_string();
        let password = login.password.clone();

        let row = sqlx::query(
            "SELECT id, username, email, password_hash, confirmed FROM users WHERE username = $1",
        )
        .bind(&username)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .ok_or(AuthError::InvalidCredentials)?;

        let user_id: Uuid = row.get("id");
        let stored_username: String = row.get("username");
        let email: String = row.get("email");
        let password_hash: String = row.get("password_hash");
        let confirmed: bool = row.get("confirmed");

        if !confirmed {
            return Err(AuthError::Unconfirmed);
        }

        if !verify(&password, &password_hash)
            .map_err(|e| AuthError::Validation(e.to_string()))?
        {
            return Err(AuthError::InvalidCredentials);
        }

        let session_token = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO sessions (token, username) VALUES ($1, $2)")
            .bind(&session_token)
            .bind(&stored_username)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        Ok(LoginResponse {
            success: true,
            username: stored_username,
            user_id,
            email,
            access_token: session_token.clone(),
            refresh_token: session_token,
            expires_in: Duration::hours(24).num_seconds(),
        })
    }

    pub async fn confirm_user(
        &self,
        token: &str,
    ) -> Result<ConfirmationResponse, AuthError> {
        let row = sqlx::query(
            "SELECT username, email, confirmed FROM users WHERE confirmation_token = $1",
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .ok_or(AuthError::NotFound)?;

        let username: String = row.get("username");
        let email: String = row.get("email");
        let confirmed: bool = row.get("confirmed");

        if confirmed {
            return Ok(ConfirmationResponse {
                success: true,
                message: "Account already confirmed. You can login.".into(),
            });
        }

        sqlx::query("UPDATE users SET confirmed = true, confirmation_token = NULL WHERE username = $1")
            .bind(&username)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Err(err) = self
            .email_service
            .send_welcome_email(&email, &username)
            .await
        {
            tracing::warn!("welcome email failed: {}", err);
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
        let session_row = sqlx::query("SELECT username FROM sessions WHERE token = $1")
            .bind(token)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?
            .ok_or(AuthError::InvalidCredentials)?;

        let username: String = session_row.get("username");

        let user_row = sqlx::query("SELECT username, email, confirmed FROM users WHERE username = $1")
            .bind(&username)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?
            .ok_or(AuthError::InvalidCredentials)?;

        Ok(CurrentUserResponse {
            username: user_row.get("username"),
            email: user_row.get("email"),
            confirmed: user_row.get("confirmed"),
        })
    }

    pub async fn logout(&self, token: &str) -> Result<(), AuthError> {
        sqlx::query("DELETE FROM sessions WHERE token = $1")
            .bind(token)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn validate_token(&self, token: &str) -> bool {
        sqlx::query("SELECT token FROM sessions WHERE token = $1")
            .bind(token)
            .fetch_optional(&self.pool)
            .await
            .map(|r| r.is_some())
            .unwrap_or(false)
    }
}
