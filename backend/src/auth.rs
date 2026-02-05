use std::{env, sync::Arc};

use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::{DateTime, Duration, Utc};
use dotenvy::dotenv;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::response::query_result::QueryResult;
use scylla::value::{CqlValue, Row};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::email_service::{EmailService, TrialEmailDay};

const DUMMY_PASSWORD_HASH: &str = "$2b$12$KIX0Vb9/b7F6el4nh9v/GOC5ARc5M2wI2oV/lraIwDvlJg6z8PIi2";
const ROLE_USER_CODE: &str = "10001";
const ROLE_ADMIN_CODE: &str = "941732879";
const ROLE_ADMIN_ALIASES: &[&str] = &["warden-7f9c42"];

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
    pub tier: i32,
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
pub struct TrialActivateRequest {
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialActivateResponse {
    pub success: bool,
    pub message: String,
    pub trial_tier: Option<String>,
    pub trial_ends_at: Option<DateTime<Utc>>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserIdentity {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub tier: i32,
    pub is_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Claims {
    sub: String,
    username: String,
    tier: UserTier,
    exp: i64,
    nbf: i64,
    iat: i64,
    jti: String,
    iss: String,
    aud: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum UserTier {
    Free,
    Basic,
    Pro,
    Advanced,
    VIP,
    Enterprise,
}

impl UserTier {
    fn from_i32(tier: i32) -> Self {
        match tier {
            1 => UserTier::Basic,
            2 => UserTier::Pro,
            3 => UserTier::Advanced,
            4 => UserTier::VIP,
            5 => UserTier::Enterprise,
            _ => UserTier::Free,
        }
    }

    fn from_str(value: &str) -> Self {
        match value.trim().to_lowercase().as_str() {
            "basic" => UserTier::Basic,
            "pro" => UserTier::Pro,
            "advanced" => UserTier::Advanced,
            "vip" => UserTier::VIP,
            "enterprise" => UserTier::Enterprise,
            _ => UserTier::Free,
        }
    }

    fn as_i32(&self) -> i32 {
        match self {
            UserTier::Free => 0,
            UserTier::Basic => 1,
            UserTier::Pro => 2,
            UserTier::Advanced => 3,
            UserTier::VIP => 4,
            UserTier::Enterprise => 5,
        }
    }
}

fn default_role_code() -> String {
    ROLE_USER_CODE.to_string()
}

fn admin_role_code() -> String {
    ROLE_ADMIN_CODE.to_string()
}

fn admin_role_aliases() -> Vec<String> {
    ROLE_ADMIN_ALIASES.iter().map(|value| value.to_string()).collect()
}

fn admin_allowlist() -> Vec<String> {
    env::var("ADMIN_USERS")
        .unwrap_or_default()
        .split(',')
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
        .collect()
}

fn normalize_roles(roles: Option<Vec<String>>) -> Vec<String> {
    let admin_code = admin_role_code();
    let aliases = admin_role_aliases();
    let mut cleaned: Vec<String> = roles
        .unwrap_or_default()
        .into_iter()
        .filter_map(|value| {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return None;
            }
            if trimmed.chars().all(|ch| ch.is_ascii_digit()) {
                return Some(trimmed.to_string());
            }
            let lowered = trimmed.to_lowercase();
            if aliases.iter().any(|alias| alias == &lowered) {
                return Some(admin_code.clone());
            }
            None
        })
        .collect();
    if cleaned.is_empty() {
        cleaned.push(default_role_code());
    }
    cleaned.sort();
    cleaned.dedup();
    cleaned
}

fn is_admin_user(user: &UserRecord) -> bool {
    let admin_code = admin_role_code();
    if user.roles.iter().any(|role| role == &admin_code) {
        return true;
    }
    let allowlist = admin_allowlist();
    if allowlist.is_empty() {
        return false;
    }
    let username = user.username.trim().to_lowercase();
    let email = user.email.trim().to_lowercase();
    allowlist.contains(&username) || allowlist.contains(&email)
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
    tier: UserTier,
    roles: Vec<String>,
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
            .unwrap_or_else(|_| "epochalquant".to_string());
            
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
        let tier = "Free".to_string();
        let roles = vec![default_role_code()];

        let email_result = self
            .session
            .query_unpaged(
                "INSERT INTO users_by_email (email, user_id) VALUES (?, ?) IF NOT EXISTS",
                (email.clone(), user_id),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if !lwt_was_applied(email_result)? {
            return Err(AuthError::AlreadyExists("Email already in use".into()));
        }

        let user_result = self.session
            .query_unpaged(
                "INSERT INTO users (user_id, username, email, password_hash, tier, roles, is_active, email_verified, confirmation_token, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, true, false, ?, ?, ?) IF NOT EXISTS",
                (
                    user_id,
                    username.clone(),
                    email.clone(),
                    password_hash,
                    tier.clone(),
                    roles.clone(),
                    confirmation_token.clone(),
                    created_at,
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

        let username_result = self
            .session
            .query_unpaged(
                "INSERT INTO users_by_username (username, user_id) VALUES (?, ?) IF NOT EXISTS",
                (username.clone(), user_id),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if !lwt_was_applied(username_result)? {
            let _ = self
                .session
                .query_unpaged(
                    "DELETE FROM users_by_email WHERE email = ?",
                    (email.clone(),),
                )
                .await;
            let _ = self
                .session
                .query_unpaged(
                    "DELETE FROM users WHERE user_id = ?",
                    (user_id,),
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
    let password = login.password.clone();
    let login_id = login.username.trim();
    let user = if is_email(login_id) {
        self.fetch_user_by_email(login_id).await?
    } else {
        self.fetch_user(login_id).await?
    }
    .or_else(|| {
        let _ = verify(&password, DUMMY_PASSWORD_HASH);
        None
    })
    .ok_or(AuthError::InvalidCredentials)?;

    if !verify(&password, &user.password_hash)
        .map_err(|e| AuthError::Validation(e.to_string()))?
    {
        return Err(AuthError::InvalidCredentials);
    }

    if !user.confirmed {
        return Err(AuthError::Unconfirmed);
    }

        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;

        Ok(LoginResponse {
            success: true,
            username: user.username,
            user_id: user.id,
            email: user.email,
            tier: user.tier.as_i32(),
            access_token,
            refresh_token,
            expires_in,
        })
    }

    pub async fn authenticate_oauth(
        &self,
        email: String,
        username: String,
    ) -> Result<LoginResponse, AuthError> {
        let email = email.trim().to_lowercase();
        let username = username.trim().to_string();
        if email.is_empty() || username.is_empty() {
            return Err(AuthError::Validation("Email and username are required".into()));
        }

        let mut user = self.fetch_user_by_email(&email).await?;
        if user.is_none() {
            if self.fetch_user(&username).await?.is_some() {
                return Err(AuthError::AlreadyExists("Username already exists".into()));
            }

            let user_id = Uuid::new_v4();
            let password_hash = hash(Uuid::new_v4().to_string(), DEFAULT_COST)
                .map_err(|e| AuthError::Validation(e.to_string()))?;
            let created_at = chrono::Utc::now();
            let tier = "Free".to_string();
            let roles = vec![default_role_code()];

            let email_result = self
                .session
                .query_unpaged(
                    "INSERT INTO users_by_email (email, user_id) VALUES (?, ?) IF NOT EXISTS",
                    (email.clone(), user_id),
                )
                .await
                .map_err(|e| AuthError::Database(e.to_string()))?;
            if !lwt_was_applied(email_result)? {
                user = self.fetch_user_by_email(&email).await?;
            } else {
                let user_result = self
                    .session
                    .query_unpaged(
                        "INSERT INTO users (user_id, username, email, password_hash, tier, roles, is_active, email_verified, confirmation_token, created_at, updated_at) \
                         VALUES (?, ?, ?, ?, ?, ?, true, true, null, ?, ?) IF NOT EXISTS",
                        (
                            user_id,
                            username.clone(),
                            email.clone(),
                            password_hash.clone(),
                            tier.clone(),
                            roles.clone(),
                            created_at,
                            created_at,
                        ),
                    )
                    .await
                    .map_err(|e| AuthError::Database(e.to_string()))?;
                if !lwt_was_applied(user_result)? {
                    let _ = self
                        .session
                        .query_unpaged("DELETE FROM users_by_email WHERE email = ?", (email.clone(),))
                        .await;
                    return Err(AuthError::AlreadyExists("Username already exists".into()));
                }

                let username_result = self
                    .session
                    .query_unpaged(
                        "INSERT INTO users_by_username (username, user_id) VALUES (?, ?) IF NOT EXISTS",
                        (username.clone(), user_id),
                    )
                    .await
                    .map_err(|e| AuthError::Database(e.to_string()))?;
                if !lwt_was_applied(username_result)? {
                    let _ = self
                        .session
                        .query_unpaged("DELETE FROM users_by_email WHERE email = ?", (email.clone(),))
                        .await;
                    let _ = self
                        .session
                        .query_unpaged("DELETE FROM users WHERE user_id = ?", (user_id,))
                        .await;
                    return Err(AuthError::AlreadyExists("Username already exists".into()));
                }

                user = Some(UserRecord {
                    username: username.clone(),
                    id: user_id,
                    email: email.clone(),
                    password_hash,
                    tier: UserTier::from_str("free"),
                    roles,
                    confirmed: true,
                    confirmation_token: None,
                });
            }
        }

        let user = user.ok_or(AuthError::InvalidCredentials)?;
        if !user.confirmed {
            let _ = self
                .session
                .query_unpaged(
                    "UPDATE users SET email_verified = true, confirmation_token = null WHERE user_id = ?",
                    (user.id,),
                )
                .await;
        }

        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;

        Ok(LoginResponse {
            success: true,
            username: user.username,
            user_id: user.id,
            email: user.email,
            tier: user.tier.as_i32(),
            access_token,
            refresh_token,
            expires_in,
        })
    }

    pub async fn confirm_user(
        &self,
        token: &str,
    ) -> Result<ConfirmationResponse, AuthError> {
        let result = self
            .session
            .query_unpaged(
                "SELECT user_id, username, email_verified, email FROM users WHERE confirmation_token = ? ALLOW FILTERING",
                (token,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(Uuid, String, Option<bool>, Option<String>)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (user_id, username, confirmed, email) =
                row.map_err(|e| AuthError::Database(e.to_string()))?;

            if confirmed.unwrap_or(false) {
                return Ok(ConfirmationResponse {
                    success: true,
                    message: "Account already confirmed. You can login.".into(),
                });
            }

            self.session
                .query_unpaged(
                    "UPDATE users SET email_verified = true, confirmation_token = null WHERE user_id = ?",
                    (user_id,),
                )
                .await
                .map_err(|e| AuthError::Database(e.to_string()))?;

            if let Err(err) = self
                .email_service
                .send_welcome_email(&email.unwrap_or_default(), &username)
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

    pub async fn activate_free_trial(
        &self,
        payload: TrialActivateRequest,
    ) -> Result<TrialActivateResponse, AuthError> {
        let email = payload.email.trim().to_lowercase();
        if email.is_empty() || !is_email(&email) {
            return Err(AuthError::Validation("Valid email is required".into()));
        }

        let user = self
            .fetch_user_by_email(&email)
            .await?
            .ok_or(AuthError::NotFound)?;

        if user.tier.as_i32() > 0 {
            return Err(AuthError::AlreadyExists(
                "User already has an active subscription".into(),
            ));
        }

        if self.trial_exists(user.id).await? {
            return Err(AuthError::AlreadyExists(
                "Free trial already used".into(),
            ));
        }

        let trial_tier = normalize_tier(&trial_tier_from_env());
        let trial_days = trial_duration_days();
        let started_at = Utc::now();
        let ends_at = started_at + Duration::days(trial_days);

        let insert_result = self
            .session
            .query_unpaged(
                "INSERT INTO user_trials (user_id, email, trial_tier, started_at, ends_at, created_at) VALUES (?, ?, ?, ?, ?, ?) IF NOT EXISTS",
                (user.id, email.clone(), trial_tier.clone(), started_at, ends_at, started_at),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if !lwt_was_applied(insert_result)? {
            return Err(AuthError::AlreadyExists(
                "Free trial already used".into(),
            ));
        }

        self.session
            .query_unpaged(
                "UPDATE users SET tier = ?, updated_at = ? WHERE user_id = ?",
                (trial_tier.clone(), started_at, user.id),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Err(err) = self
            .email_service
            .send_trial_sequence_email(&email, &user.username, TrialEmailDay::Day0)
            .await
        {
            tracing::warn!("trial welcome email failed: {}", err);
        }

        Ok(TrialActivateResponse {
            success: true,
            message: "Free trial activated.".into(),
            trial_tier: Some(trial_tier),
            trial_ends_at: Some(ends_at),
        })
    }

    pub async fn mark_trial_converted_by_email(&self, email: &str) -> Result<bool, AuthError> {
        let normalized = email.trim().to_lowercase();
        if normalized.is_empty() || !is_email(&normalized) {
            return Err(AuthError::Validation("Valid email is required".into()));
        }
        let user = match self.fetch_user_by_email(&normalized).await? {
            Some(user) => user,
            None => return Ok(false),
        };
        if !self.trial_exists(user.id).await? {
            return Ok(false);
        }
        let now = Utc::now();
        let result = self
            .session
            .query_unpaged(
                "UPDATE user_trials SET converted_at = ? WHERE user_id = ? IF converted_at = null",
                (now, user.id),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        lwt_was_applied(result)
    }

    pub async fn get_current_user(
        &self,
        token: &str,
    ) -> Result<CurrentUserResponse, AuthError> {
        let claims = validate_jwt_token(token)?;
        let username = claims.username;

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

    pub async fn get_user_identity(
        &self,
        token: &str,
    ) -> Result<UserIdentity, AuthError> {
        let claims = validate_jwt_token(token)?;
    let username = claims.username;
    let user = self
        .fetch_user(&username)
        .await?
        .ok_or(AuthError::InvalidCredentials)?;
    let is_admin = is_admin_user(&user);
        Ok(UserIdentity {
            user_id: user.id,
            username: user.username,
            email: user.email,
            tier: user.tier.as_i32(),
            is_admin,
        })
    }

    pub async fn refresh_session(
        &self,
        refresh_token: &str,
    ) -> Result<LoginResponse, AuthError> {
        let claims = validate_refresh_token(refresh_token)?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;

        if !user.confirmed {
            return Err(AuthError::Unconfirmed);
        }

        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;

        Ok(LoginResponse {
            success: true,
            username: user.username,
            user_id: user.id,
            email: user.email,
            tier: user.tier.as_i32(),
            access_token,
            refresh_token,
            expires_in,
        })
    }

    async fn fetch_user(
        &self,
        username: &str,
    ) -> Result<Option<UserRecord>, AuthError> {
        let username = username.trim().to_string();
        let id_result = self
            .session
            .query_unpaged(
                "SELECT user_id FROM users_by_username WHERE username = ?",
                (username.clone(),),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let id_rows = id_result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut id_iter = id_rows
            .rows::<(Uuid,)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let (user_id,) = match id_iter.next() {
            Some(row) => row.map_err(|e| AuthError::Database(e.to_string()))?,
            None => return Ok(None),
        };

        let result = self
            .session
            .query_unpaged(
                "SELECT username, user_id, email, password_hash, tier, roles, email_verified, confirmation_token FROM users WHERE user_id = ?",
                (user_id,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(String, Uuid, Option<String>, String, Option<String>, Option<Vec<String>>, Option<bool>, Option<String>)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (username, id, email, password_hash, tier, roles, confirmed, confirmation_token) =
                row.map_err(|e| AuthError::Database(e.to_string()))?;
            return Ok(Some(UserRecord {
                username,
                id,
                email: email.unwrap_or_default(),
                password_hash,
                tier: UserTier::from_str(tier.as_deref().unwrap_or("free")),
                roles: normalize_roles(roles),
                confirmed: confirmed.unwrap_or(false),
                confirmation_token,
            }));
        }

        Ok(None)
    }

    async fn fetch_user_by_email(
        &self,
        email: &str,
    ) -> Result<Option<UserRecord>, AuthError> {
        let email = email.trim().to_lowercase();
        let result = self
            .session
            .query_unpaged(
                "SELECT user_id FROM users_by_email WHERE email = ?",
                (email,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(Uuid,)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (user_id,) = row.map_err(|e| AuthError::Database(e.to_string()))?;
            let result = self
                .session
                .query_unpaged(
                "SELECT username, user_id, email, password_hash, tier, roles, email_verified, confirmation_token FROM users WHERE user_id = ?",
                (user_id,),
            )
                .await
                .map_err(|e| AuthError::Database(e.to_string()))?;

            let rows_result = result
                .into_rows_result()
                .map_err(|e| AuthError::Database(e.to_string()))?;
            let mut rows = rows_result
            .rows::<(String, Uuid, Option<String>, String, Option<String>, Option<Vec<String>>, Option<bool>, Option<String>)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (username, id, email, password_hash, tier, roles, confirmed, confirmation_token) =
                row.map_err(|e| AuthError::Database(e.to_string()))?;
            return Ok(Some(UserRecord {
                username,
                id,
                email: email.unwrap_or_default(),
                password_hash,
                tier: UserTier::from_str(tier.as_deref().unwrap_or("free")),
                roles: normalize_roles(roles),
                confirmed: confirmed.unwrap_or(false),
                confirmation_token,
            }));
        }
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

    async fn trial_exists(&self, user_id: Uuid) -> Result<bool, AuthError> {
        let result = self
            .session
            .query_unpaged(
                "SELECT user_id FROM user_trials WHERE user_id = ?",
                (user_id,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let rows = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(rows
            .maybe_first_row::<Row>()
            .map_err(|e| AuthError::Database(e.to_string()))?
            .is_some())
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

fn generate_jwt_tokens(user_id: Uuid, username: &str, tier: i32) -> Result<(String, String, i64), AuthError> {
    let access_secret = read_access_secret()?;
    let refresh_secret = read_refresh_secret()?;
    let jwt_issuer = read_jwt_issuer()?;
    let jwt_audience = read_jwt_audience()?;
    let tier = UserTier::from_i32(tier);

    let now = chrono::Utc::now();
    let access_exp = now + Duration::minutes(15);
    let refresh_exp = now + Duration::days(30);
    let issued_at = now.timestamp();

    let access_claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        tier: tier.clone(),
        exp: access_exp.timestamp(),
        nbf: issued_at,
        iat: issued_at,
        jti: Uuid::new_v4().to_string(),
        iss: jwt_issuer.clone(),
        aud: jwt_audience.clone(),
    };

    let refresh_claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        tier,
        exp: refresh_exp.timestamp(),
        nbf: issued_at,
        iat: issued_at,
        jti: Uuid::new_v4().to_string(),
        iss: jwt_issuer,
        aud: jwt_audience,
    };

    let header = Header::new(Algorithm::HS256);
    let access_key = EncodingKey::from_secret(access_secret.as_ref());
    let refresh_key = EncodingKey::from_secret(refresh_secret.as_ref());

    let access_token = encode(&header, &access_claims, &access_key)
        .map_err(|e| AuthError::Configuration(e.to_string()))?;
    let refresh_token = encode(&header, &refresh_claims, &refresh_key)
        .map_err(|e| AuthError::Configuration(e.to_string()))?;

    Ok((access_token, refresh_token, Duration::minutes(15).num_seconds()))
}

pub fn validate_jwt_token(token: &str) -> Result<Claims, AuthError> {
    let jwt_secret = read_access_secret()?;
    let jwt_issuer = read_jwt_issuer()?;
    let jwt_audience = read_jwt_audience()?;
    let key = DecodingKey::from_secret(jwt_secret.as_ref());
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[jwt_issuer]);
    validation.set_audience(&[jwt_audience]);
    validation.leeway = 30;
    validation.validate_nbf = true;

    let token_data = decode::<Claims>(token, &key, &validation)
        .map_err(|_| AuthError::InvalidCredentials)?;

    let now = chrono::Utc::now().timestamp();
    if token_data.claims.iat > now + 30 {
        return Err(AuthError::InvalidCredentials);
    }

    Ok(token_data.claims)
}

fn validate_refresh_token(token: &str) -> Result<Claims, AuthError> {
    let jwt_secret = read_refresh_secret()?;
    let jwt_issuer = read_jwt_issuer()?;
    let jwt_audience = read_jwt_audience()?;
    let key = DecodingKey::from_secret(jwt_secret.as_ref());
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[jwt_issuer]);
    validation.set_audience(&[jwt_audience]);
    validation.leeway = 30;
    validation.validate_nbf = true;

    let token_data = decode::<Claims>(token, &key, &validation)
        .map_err(|_| AuthError::InvalidCredentials)?;

    let now = chrono::Utc::now().timestamp();
    if token_data.claims.iat > now + 30 {
        return Err(AuthError::InvalidCredentials);
    }

    Ok(token_data.claims)
}

pub fn generate_public_token(user_id: Uuid, username: &str, tier: i32) -> Result<(String, i64), AuthError> {
    let public_secret = read_public_secret()?;
    let jwt_issuer = read_jwt_issuer()?;
    let jwt_audience = read_jwt_audience()?;
    let tier = UserTier::from_i32(tier);

    let now = chrono::Utc::now();
    let access_exp = now + Duration::minutes(15);
    let issued_at = now.timestamp();

    let claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        tier,
        exp: access_exp.timestamp(),
        nbf: issued_at,
        iat: issued_at,
        jti: Uuid::new_v4().to_string(),
        iss: jwt_issuer,
        aud: jwt_audience,
    };

    let header = Header::new(Algorithm::HS256);
    let key = EncodingKey::from_secret(public_secret.as_ref());
    let token = encode(&header, &claims, &key)
        .map_err(|e| AuthError::Configuration(e.to_string()))?;
    Ok((token, Duration::minutes(15).num_seconds()))
}

fn read_access_secret() -> Result<String, AuthError> {
    let value = env::var("JWT_ACCESS_SECRET")
        .or_else(|_| env::var("JWT_SECRET"))
        .map_err(|_| AuthError::Configuration("JWT_ACCESS_SECRET must be set".into()))?;
    if value.trim().len() < 32 {
        return Err(AuthError::Configuration(
            "JWT_SECRET must be at least 32 characters".into(),
        ));
    }
    Ok(value)
}

fn read_refresh_secret() -> Result<String, AuthError> {
    let value = env::var("JWT_REFRESH_SECRET")
        .or_else(|_| env::var("JWT_SECRET"))
        .map_err(|_| AuthError::Configuration("JWT_REFRESH_SECRET must be set".into()))?;
    if value.trim().len() < 32 {
        return Err(AuthError::Configuration(
            "JWT_REFRESH_SECRET must be at least 32 characters".into(),
        ));
    }
    Ok(value)
}

fn read_public_secret() -> Result<String, AuthError> {
    let value = env::var("JWT_PUBLIC_SECRET")
        .or_else(|_| env::var("JWT_SECRET"))
        .map_err(|_| AuthError::Configuration("JWT_PUBLIC_SECRET must be set".into()))?;
    if value.trim().len() < 16 {
        return Err(AuthError::Configuration(
            "JWT_PUBLIC_SECRET must be at least 16 characters".into(),
        ));
    }
    Ok(value)
}

fn read_jwt_issuer() -> Result<String, AuthError> {
    let value = env::var("JWT_ISSUER")
        .map_err(|_| AuthError::Configuration("JWT_ISSUER must be set".into()))?;
    if value.trim().is_empty() {
        return Err(AuthError::Configuration("JWT_ISSUER must be set".into()));
    }
    Ok(value)
}

fn read_jwt_audience() -> Result<String, AuthError> {
    let value = env::var("JWT_AUDIENCE")
        .map_err(|_| AuthError::Configuration("JWT_AUDIENCE must be set".into()))?;
    if value.trim().is_empty() {
        return Err(AuthError::Configuration("JWT_AUDIENCE must be set".into()));
    }
    Ok(value)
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
            "CREATE TABLE IF NOT EXISTS users (user_id uuid PRIMARY KEY, username text, email text, password_hash text, tier text, roles set<text>, is_active boolean, email_verified boolean, two_factor_enabled boolean, two_factor_secret text, created_at timestamp, updated_at timestamp, last_login_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "ALTER TABLE users ADD confirmation_token text",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "ALTER TABLE users ADD roles set<text>",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS users_by_email (email text PRIMARY KEY, user_id uuid)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS users_by_username (username text PRIMARY KEY, user_id uuid)",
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
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS user_trials (user_id uuid PRIMARY KEY, email text, trial_tier text, started_at timestamp, ends_at timestamp, created_at timestamp, converted_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE user_trials ADD converted_at timestamp", &[])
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

fn is_email(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value.contains('@')
}

fn trial_tier_from_env() -> String {
    env::var("TRIAL_TIER").unwrap_or_else(|_| "pro".to_string())
}

fn trial_duration_days() -> i64 {
    env::var("TRIAL_DAYS")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(30)
}

fn normalize_tier(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return "Pro".to_string();
    }
    let mut chars = trimmed.chars();
    let first = chars.next().unwrap();
    format!(
        "{}{}",
        first.to_ascii_uppercase(),
        chars.as_str().to_ascii_lowercase()
    )
}
