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
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;
use rand::Rng;

use crate::email_service::{EmailService, TrialEmailDay};

const DUMMY_PASSWORD_HASH: &str = "$2b$12$KIX0Vb9/b7F6el4nh9v/GOC5ARc5M2wI2oV/lraIwDvlJg6z8PIi2";
const ROLE_USER_CODE: &str = "10001";
const ROLE_ADMIN_CODE: &str = "941732879";
const ROLE_ADMIN_ALIASES: &[&str] = &["warden-7f9c42"];
const TERMS_VERSION: &str = "2026-02-ai-draft-v1";
const PRIVACY_VERSION: &str = "2026-02-ai-draft-v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    pub otp_code: Option<String>,
    pub machine_fingerprint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
    pub affiliate_address: Option<String>,
    pub terms_accepted: bool,
    pub privacy_accepted: bool,
    pub risk_acknowledged: bool,
    pub consent_language: Option<String>,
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
    pub is_admin: bool,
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
    is_admin_identity(&user.username, &user.email, &user.roles)
}

fn is_admin_identity(username: &str, email: &str, roles: &[String]) -> bool {
    let admin_code = admin_role_code();
    if roles.iter().any(|role| role == &admin_code) {
        return true;
    }
    let allowlist = admin_allowlist();
    if allowlist.is_empty() {
        return false;
    }
    let normalized_username = username.trim().to_lowercase();
    let normalized_email = email.trim().to_lowercase();
    allowlist.contains(&normalized_username) || allowlist.contains(&normalized_email)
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
    #[error("two-factor authentication required")]
    TwoFactorRequired,
    #[error("invalid two-factor authentication code")]
    TwoFactorInvalid,
    #[error("admin login blocked pending approval by another admin")]
    AdminApprovalRequired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminLoginApproval {
    pub request_id: Uuid,
    pub target_admin_id: Uuid,
    pub target_username: String,
    pub target_email: String,
    pub ip: Option<String>,
    pub machine_fingerprint: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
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
    two_factor_enabled: bool,
    last_login_ip: Option<String>,
    last_machine_fingerprint: Option<String>,
}

#[derive(Debug, Clone)]
struct AdminLoginApprovalRecord {
    request_id: Uuid,
    target_admin_id: Uuid,
    target_username: String,
    target_email: String,
    ip: Option<String>,
    machine_fingerprint: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    approved_by: Option<Uuid>,
    approved_at: Option<DateTime<Utc>>,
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
            .or_else(|_| env::var("CASSANDRA_NODES"))
            .unwrap_or_else(|_| "cassandra:9042,127.0.0.1:9042".to_string());
        let keyspace = env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "epochalquant".to_string());
            
        validate_keyspace(&keyspace).map_err(AuthError::Configuration)?;

        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| {
                    AuthError::Database(format!(
                        "failed Cassandra session init (contact_points={contact_points}, keyspace={keyspace}): {e}"
                    ))
                })?,
        );

        Ok(Self {
            session,
            email_service,
        })
    }

    pub async fn register_user(
        &self,
        payload: RegisterRequest,
        consent_ip: Option<String>,
        consent_user_agent: Option<String>,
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
        if !payload.terms_accepted || !payload.privacy_accepted || !payload.risk_acknowledged {
            return Err(AuthError::Validation(
                "Terms of Service, Privacy Policy, and risk acknowledgment are required".into(),
            ));
        }
        let consent_language = payload
            .consent_language
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("en-us")
            .to_string();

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

        self.session
            .query_unpaged(
                "UPDATE users SET terms_accepted = ?, privacy_accepted = ?, risk_acknowledged = ?, terms_version = ?, privacy_version = ?, consent_language = ?, consented_at = ?, consent_ip = ?, consent_user_agent = ? WHERE user_id = ?",
                (
                    payload.terms_accepted,
                    payload.privacy_accepted,
                    payload.risk_acknowledged,
                    TERMS_VERSION.to_string(),
                    PRIVACY_VERSION.to_string(),
                    consent_language.clone(),
                    created_at,
                    consent_ip.clone(),
                    consent_user_agent.clone(),
                    user_id,
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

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
        client_ip: Option<String>,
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

        let normalized_ip = normalize_ip(client_ip);
        let normalized_fp = normalize_fingerprint(login.machine_fingerprint.clone());
        let ip_changed = user
            .last_login_ip
            .as_ref()
            .zip(normalized_ip.as_ref())
            .map(|(old, new)| old != new)
            .unwrap_or(false);
        let fp_changed = user
            .last_machine_fingerprint
            .as_ref()
            .zip(normalized_fp.as_ref())
            .map(|(old, new)| old != new)
            .unwrap_or(false);
        let admin_user = is_admin_user(&user);
        let mut approved_admin_request_id: Option<Uuid> = None;
        if admin_user && ip_changed && fp_changed {
            approved_admin_request_id = self
                .enforce_admin_login_approval(
                    &user,
                    normalized_ip.as_deref(),
                    normalized_fp.as_deref(),
                )
                .await?;
        }
        let requires_2fa = admin_user || user.two_factor_enabled || (ip_changed && fp_changed);
        let two_factor_verified = if requires_2fa {
            match login.otp_code.as_deref() {
                Some(code) => {
                    self.verify_two_factor_code(
                        user.id,
                        code,
                        normalized_ip.as_deref(),
                        normalized_fp.as_deref(),
                    )
                    .await?
                }
                None => false,
            }
        } else {
            false
        };

        if requires_2fa && !two_factor_verified {
            self.issue_two_factor_code(
                &user,
                normalized_ip.as_deref(),
                normalized_fp.as_deref(),
                if admin_user {
                    "admin_login"
                } else if ip_changed && fp_changed {
                    "device_change"
                } else {
                    "two_factor_enabled"
                },
            )
            .await?;
            return Err(AuthError::TwoFactorRequired);
        }

        let now = Utc::now();
        self.session
            .query_unpaged(
                "UPDATE users SET last_login_at = ?, last_login_ip = ?, last_machine_fingerprint = ?, updated_at = ? WHERE user_id = ?",
                (
                    now,
                    normalized_ip.clone(),
                    normalized_fp.clone(),
                    now,
                    user.id,
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if let Some(request_id) = approved_admin_request_id {
            self.consume_admin_login_approval_request(request_id).await?;
        }

        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;
        self.persist_refresh_session(&user, &refresh_token, None).await?;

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
                    two_factor_enabled: false,
                    last_login_ip: None,
                    last_machine_fingerprint: None,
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
        self.persist_refresh_session(&user, &refresh_token, None).await?;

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
        let is_admin = is_admin_user(&user);

        Ok(CurrentUserResponse {
            username: user.username,
            email: user.email,
            confirmed: user.confirmed,
            is_admin,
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

    pub async fn user_has_active_subscription_by_email(
        &self,
        email: &str,
    ) -> Result<bool, AuthError> {
        let normalized = email.trim().to_lowercase();
        if normalized.is_empty() {
            return Ok(false);
        }
        let user = self.fetch_user_by_email(&normalized).await?;
        Ok(user.map(|record| record.tier.as_i32() > 0).unwrap_or(false))
    }

    pub async fn refresh_session(
        &self,
        refresh_token: &str,
    ) -> Result<LoginResponse, AuthError> {
        let claims = validate_refresh_token(refresh_token)?;
        self.assert_refresh_session_active(&claims, refresh_token).await?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;

        if !user.confirmed {
            return Err(AuthError::Unconfirmed);
        }

        let old_jti = claims.jti.clone();
        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;
        self.persist_refresh_session(&user, &refresh_token, Some(&old_jti))
            .await?;
        self.revoke_refresh_session_by_jti(&old_jti).await?;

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

    pub async fn logout_session(&self, refresh_token: Option<&str>) -> Result<(), AuthError> {
        let Some(refresh_token) = refresh_token.map(str::trim).filter(|value| !value.is_empty()) else {
            return Ok(());
        };
        self.revoke_refresh_session_by_token(refresh_token).await
    }

    pub async fn clear_login_device_records(&self, user_id: Uuid) -> Result<(), AuthError> {
        let now = Utc::now();
        self.session
            .query_unpaged(
                "UPDATE users SET last_login_ip = ?, last_machine_fingerprint = ?, updated_at = ? WHERE user_id = ?",
                (Option::<String>::None, Option::<String>::None, now, user_id),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn list_pending_admin_login_approvals(
        &self,
    ) -> Result<Vec<AdminLoginApproval>, AuthError> {
        let now = Utc::now();
        let result = self
            .session
            .query_unpaged(
                "SELECT request_id, target_admin_id, target_username, target_email, ip, machine_fingerprint, status, created_at, expires_at, approved_by, approved_at FROM admin_login_approval_requests",
                &[],
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(
                Uuid,
                Uuid,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<DateTime<Utc>>,
                Option<DateTime<Utc>>,
                Option<Uuid>,
                Option<DateTime<Utc>>,
            )>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let mut approvals = Vec::new();
        while let Some(row) = rows.next() {
            let (
                request_id,
                target_admin_id,
                target_username,
                target_email,
                ip,
                machine_fingerprint,
                status,
                created_at,
                expires_at,
                approved_by,
                approved_at,
            ) = row.map_err(|e| AuthError::Database(e.to_string()))?;
            let created_at = match created_at {
                Some(value) => value,
                None => continue,
            };
            let expires_at = match expires_at {
                Some(value) => value,
                None => continue,
            };
            if status.as_deref().unwrap_or("pending") != "pending" {
                continue;
            }
            if expires_at <= now {
                continue;
            }
            approvals.push(AdminLoginApproval {
                request_id,
                target_admin_id,
                target_username: target_username.unwrap_or_default(),
                target_email: target_email.unwrap_or_default(),
                ip,
                machine_fingerprint,
                status: "pending".to_string(),
                created_at,
                expires_at,
                approved_by,
                approved_at,
            });
        }
        approvals.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(approvals)
    }

    pub async fn approve_admin_login_request(
        &self,
        request_id: Uuid,
        approver_admin_id: Uuid,
    ) -> Result<(), AuthError> {
        let request = self
            .fetch_admin_login_approval_request(request_id)
            .await?
            .ok_or(AuthError::NotFound)?;
        if request.target_admin_id == approver_admin_id {
            return Err(AuthError::Validation(
                "Only another admin can approve this login.".to_string(),
            ));
        }
        if request.status.as_str() != "pending" {
            return Err(AuthError::Validation(
                "Approval request is not pending.".to_string(),
            ));
        }
        if request.expires_at <= Utc::now() {
            return Err(AuthError::Validation(
                "Approval request has expired.".to_string(),
            ));
        }
        let approved_at = Utc::now();
        let status = "approved".to_string();
        self.session
            .query_unpaged(
                "UPDATE admin_login_approval_requests SET status = ?, approved_by = ?, approved_at = ? WHERE request_id = ?",
                (status.clone(), approver_admin_id, approved_at, request_id),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        self.session
            .query_unpaged(
                "UPDATE admin_login_approval_by_target SET status = ?, approved_by = ?, approved_at = ? WHERE target_admin_id = ? AND created_at = ? AND request_id = ?",
                (
                    status,
                    approver_admin_id,
                    approved_at,
                    request.target_admin_id,
                    request.created_at,
                    request_id,
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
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
                "SELECT username, user_id, email, password_hash, tier, roles, email_verified, confirmation_token, two_factor_enabled, last_login_ip, last_machine_fingerprint FROM users WHERE user_id = ?",
                (user_id,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(String, Uuid, Option<String>, String, Option<String>, Option<Vec<String>>, Option<bool>, Option<String>, Option<bool>, Option<String>, Option<String>)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (username, id, email, password_hash, tier, roles, confirmed, confirmation_token, two_factor_enabled, last_login_ip, last_machine_fingerprint) =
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
                two_factor_enabled: two_factor_enabled.unwrap_or(false),
                last_login_ip,
                last_machine_fingerprint,
            }));
        }

        Ok(None)
    }

    async fn persist_refresh_session(
        &self,
        user: &UserRecord,
        refresh_token: &str,
        rotated_from_jti: Option<&str>,
    ) -> Result<(), AuthError> {
        let claims = validate_refresh_token(refresh_token)?;
        if claims.username != user.username || claims.sub != user.id.to_string() {
            return Err(AuthError::InvalidCredentials);
        }
        let expires_at =
            DateTime::from_timestamp(claims.exp, 0).ok_or(AuthError::InvalidCredentials)?;
        let now = Utc::now();
        let token_hash = hash_refresh_token(refresh_token);
        self.session
            .query_unpaged(
                "INSERT INTO sessions (token, username, user_id, token_hash, expires_at, revoked_at, rotated_from_jti, created_at, last_seen_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                (
                    claims.jti,
                    user.username.clone(),
                    user.id,
                    token_hash,
                    expires_at,
                    Option::<DateTime<Utc>>::None,
                    rotated_from_jti.map(|value| value.to_string()),
                    now,
                    now,
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    async fn assert_refresh_session_active(
        &self,
        claims: &Claims,
        refresh_token: &str,
    ) -> Result<(), AuthError> {
        let token_hash = hash_refresh_token(refresh_token);
        let parsed_user_id = Uuid::parse_str(&claims.sub).map_err(|_| AuthError::InvalidCredentials)?;
        let result = self
            .session
            .query_unpaged(
                "SELECT username, user_id, token_hash, expires_at, revoked_at FROM sessions WHERE token = ?",
                (claims.jti.clone(),),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(
                Option<String>,
                Option<Uuid>,
                Option<String>,
                Option<DateTime<Utc>>,
                Option<DateTime<Utc>>,
            )>()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let row = rows
            .next()
            .ok_or(AuthError::InvalidCredentials)?
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let (username, user_id, stored_hash, expires_at, revoked_at) = row;

        if revoked_at.is_some() {
            return Err(AuthError::InvalidCredentials);
        }
        if expires_at.map(|value| value <= Utc::now()).unwrap_or(true) {
            return Err(AuthError::InvalidCredentials);
        }
        if username.as_deref() != Some(claims.username.as_str())
            || user_id != Some(parsed_user_id)
            || stored_hash.as_deref() != Some(token_hash.as_str())
        {
            return Err(AuthError::InvalidCredentials);
        }

        let now = Utc::now();
        self.session
            .query_unpaged(
                "UPDATE sessions SET last_seen_at = ? WHERE token = ?",
                (now, claims.jti.clone()),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    async fn revoke_refresh_session_by_jti(&self, token_id: &str) -> Result<(), AuthError> {
        let now = Utc::now();
        self.session
            .query_unpaged(
                "UPDATE sessions SET revoked_at = ?, last_seen_at = ? WHERE token = ?",
                (Some(now), now, token_id.to_string()),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    async fn revoke_refresh_session_by_token(&self, refresh_token: &str) -> Result<(), AuthError> {
        let claims = match validate_refresh_token(refresh_token) {
            Ok(claims) => claims,
            Err(_) => return Ok(()),
        };
        self.revoke_refresh_session_by_jti(&claims.jti).await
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
                "SELECT username, user_id, email, password_hash, tier, roles, email_verified, confirmation_token, two_factor_enabled, last_login_ip, last_machine_fingerprint FROM users WHERE user_id = ?",
                (user_id,),
            )
                .await
                .map_err(|e| AuthError::Database(e.to_string()))?;

            let rows_result = result
                .into_rows_result()
                .map_err(|e| AuthError::Database(e.to_string()))?;
            let mut rows = rows_result
            .rows::<(String, Uuid, Option<String>, String, Option<String>, Option<Vec<String>>, Option<bool>, Option<String>, Option<bool>, Option<String>, Option<String>)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(row) = rows.next() {
            let (username, id, email, password_hash, tier, roles, confirmed, confirmation_token, two_factor_enabled, last_login_ip, last_machine_fingerprint) =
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
                two_factor_enabled: two_factor_enabled.unwrap_or(false),
                last_login_ip,
                last_machine_fingerprint,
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

    async fn issue_two_factor_code(
        &self,
        user: &UserRecord,
        client_ip: Option<&str>,
        machine_fingerprint: Option<&str>,
        reason: &str,
    ) -> Result<(), AuthError> {
        let challenge_id = Uuid::new_v4();
        let code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
        let code_hash = hash(code.clone(), DEFAULT_COST)
            .map_err(|e| AuthError::Validation(e.to_string()))?;
        let now = Utc::now();
        let expires_at = now + Duration::minutes(10);

        self.session
            .query_unpaged(
                "INSERT INTO user_2fa_challenges (user_id, challenge_id, code_hash, expires_at, consumed, ip, machine_fingerprint, reason, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                (
                    user.id,
                    challenge_id,
                    code_hash,
                    expires_at,
                    false,
                    client_ip.map(|v| v.to_string()),
                    machine_fingerprint.map(|v| v.to_string()),
                    reason.to_string(),
                    now,
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        self.email_service
            .send_two_factor_code_email(&user.email, &user.username, &code, reason)
            .await
            .map_err(|e| AuthError::Email(e.to_string()))?;

        Ok(())
    }

    async fn verify_two_factor_code(
        &self,
        user_id: Uuid,
        otp_code: &str,
        client_ip: Option<&str>,
        machine_fingerprint: Option<&str>,
    ) -> Result<bool, AuthError> {
        let now = Utc::now();
        let result = self
            .session
            .query_unpaged(
                "SELECT challenge_id, code_hash, expires_at, consumed, ip, machine_fingerprint FROM user_2fa_challenges WHERE user_id = ?",
                (user_id,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(Uuid, String, Option<DateTime<Utc>>, Option<bool>, Option<String>, Option<String>)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        while let Some(row) = rows.next() {
            let (challenge_id, code_hash, expires_at, consumed, stored_ip, stored_fp) =
                row.map_err(|e| AuthError::Database(e.to_string()))?;
            if consumed.unwrap_or(false) {
                continue;
            }
            if expires_at.map(|ts| ts < now).unwrap_or(true) {
                continue;
            }
            if let Some(ip) = client_ip {
                if let Some(stored) = stored_ip.as_deref() {
                    if stored != ip {
                        continue;
                    }
                }
            }
            if let Some(fp) = machine_fingerprint {
                if let Some(stored) = stored_fp.as_deref() {
                    if stored != fp {
                        continue;
                    }
                }
            }
            if verify(otp_code, &code_hash)
                .map_err(|e| AuthError::Validation(e.to_string()))?
            {
                self.session
                    .query_unpaged(
                        "UPDATE user_2fa_challenges SET consumed = ? WHERE user_id = ? AND challenge_id = ?",
                        (true, user_id, challenge_id),
                    )
                    .await
                    .map_err(|e| AuthError::Database(e.to_string()))?;
                return Ok(true);
            }
        }
        Err(AuthError::TwoFactorInvalid)
    }

    async fn enforce_admin_login_approval(
        &self,
        user: &UserRecord,
        client_ip: Option<&str>,
        machine_fingerprint: Option<&str>,
    ) -> Result<Option<Uuid>, AuthError> {
        let now = Utc::now();
        let result = self
            .session
            .query_unpaged(
                "SELECT created_at, request_id, ip, machine_fingerprint, status, expires_at FROM admin_login_approval_by_target WHERE target_admin_id = ?",
                (user.id,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(
                Option<DateTime<Utc>>,
                Uuid,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<DateTime<Utc>>,
            )>()
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let ip = client_ip.map(|value| value.to_string());
        let fp = machine_fingerprint.map(|value| value.to_string());
        let mut has_pending = false;

        while let Some(row) = rows.next() {
            let (_, request_id, stored_ip, stored_fp, status, expires_at) =
                row.map_err(|e| AuthError::Database(e.to_string()))?;
            if stored_ip != ip || stored_fp != fp {
                continue;
            }
            if expires_at.map(|ts| ts <= now).unwrap_or(true) {
                continue;
            }
            match status.as_deref().unwrap_or("pending") {
                "approved" => return Ok(Some(request_id)),
                "pending" => has_pending = true,
                _ => {}
            }
        }

        if !has_pending {
            let request = self
                .create_admin_login_approval_request(user, client_ip, machine_fingerprint)
                .await?;
            let recipients = self.collect_other_admin_emails(user.id).await?;
            if !recipients.is_empty() {
                self.email_service
                    .send_admin_login_approval_alert(
                        &recipients,
                        &request.target_username,
                        &request.target_email,
                        request.request_id,
                        request.ip.as_deref(),
                        request.machine_fingerprint.as_deref(),
                    )
                    .await
                    .map_err(|e| AuthError::Email(e.to_string()))?;
            }
        }

        Err(AuthError::AdminApprovalRequired)
    }

    async fn create_admin_login_approval_request(
        &self,
        user: &UserRecord,
        client_ip: Option<&str>,
        machine_fingerprint: Option<&str>,
    ) -> Result<AdminLoginApprovalRecord, AuthError> {
        let request_id = Uuid::new_v4();
        let now = Utc::now();
        let expires_at = now + Duration::hours(24);
        let ip = client_ip.map(|value| value.to_string());
        let machine_fingerprint = machine_fingerprint.map(|value| value.to_string());
        let status = "pending".to_string();

        self.session
            .query_unpaged(
                "INSERT INTO admin_login_approval_requests (request_id, target_admin_id, target_username, target_email, ip, machine_fingerprint, status, created_at, expires_at, approved_by, approved_at, notified_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                (
                    request_id,
                    user.id,
                    user.username.clone(),
                    user.email.clone(),
                    ip.clone(),
                    machine_fingerprint.clone(),
                    status.clone(),
                    now,
                    expires_at,
                    Option::<Uuid>::None,
                    Option::<DateTime<Utc>>::None,
                    now,
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        self.session
            .query_unpaged(
                "INSERT INTO admin_login_approval_by_target (target_admin_id, created_at, request_id, ip, machine_fingerprint, status, expires_at, approved_by, approved_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                (
                    user.id,
                    now,
                    request_id,
                    ip.clone(),
                    machine_fingerprint.clone(),
                    status.clone(),
                    expires_at,
                    Option::<Uuid>::None,
                    Option::<DateTime<Utc>>::None,
                ),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        Ok(AdminLoginApprovalRecord {
            request_id,
            target_admin_id: user.id,
            target_username: user.username.clone(),
            target_email: user.email.clone(),
            ip,
            machine_fingerprint,
            status,
            created_at: now,
            expires_at,
            approved_by: None,
            approved_at: None,
        })
    }

    async fn collect_other_admin_emails(
        &self,
        blocked_admin_id: Uuid,
    ) -> Result<Vec<String>, AuthError> {
        let result = self
            .session
            .query_unpaged(
                "SELECT user_id, username, email, roles FROM users",
                &[],
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(Uuid, Option<String>, Option<String>, Option<Vec<String>>)>()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut emails = Vec::new();
        while let Some(row) = rows.next() {
            let (user_id, username, email, roles) =
                row.map_err(|e| AuthError::Database(e.to_string()))?;
            if user_id == blocked_admin_id {
                continue;
            }
            let username = username.unwrap_or_default();
            let email = email.unwrap_or_default();
            let roles = normalize_roles(roles);
            if !is_admin_identity(&username, &email, &roles) {
                continue;
            }
            let normalized_email = email.trim().to_lowercase();
            if !normalized_email.is_empty() {
                emails.push(normalized_email);
            }
        }
        emails.sort();
        emails.dedup();
        Ok(emails)
    }

    async fn fetch_admin_login_approval_request(
        &self,
        request_id: Uuid,
    ) -> Result<Option<AdminLoginApprovalRecord>, AuthError> {
        let result = self
            .session
            .query_unpaged(
                "SELECT target_admin_id, target_username, target_email, ip, machine_fingerprint, status, created_at, expires_at, approved_by, approved_at FROM admin_login_approval_requests WHERE request_id = ?",
                (request_id,),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let rows_result = result
            .into_rows_result()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let mut rows = rows_result
            .rows::<(
                Uuid,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<DateTime<Utc>>,
                Option<DateTime<Utc>>,
                Option<Uuid>,
                Option<DateTime<Utc>>,
            )>()
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if let Some(row) = rows.next() {
            let (
                target_admin_id,
                target_username,
                target_email,
                ip,
                machine_fingerprint,
                status,
                created_at,
                expires_at,
                approved_by,
                approved_at,
            ) = row.map_err(|e| AuthError::Database(e.to_string()))?;
            let created_at = created_at.unwrap_or_else(Utc::now);
            let expires_at = expires_at.unwrap_or(created_at);
            return Ok(Some(AdminLoginApprovalRecord {
                request_id,
                target_admin_id,
                target_username: target_username.unwrap_or_default(),
                target_email: target_email.unwrap_or_default(),
                ip,
                machine_fingerprint,
                status: status.unwrap_or_else(|| "pending".to_string()),
                created_at,
                expires_at,
                approved_by,
                approved_at,
            }));
        }
        Ok(None)
    }

    async fn consume_admin_login_approval_request(
        &self,
        request_id: Uuid,
    ) -> Result<(), AuthError> {
        let request = self
            .fetch_admin_login_approval_request(request_id)
            .await?
            .ok_or(AuthError::NotFound)?;
        let status = "consumed".to_string();
        self.session
            .query_unpaged(
                "UPDATE admin_login_approval_requests SET status = ? WHERE request_id = ?",
                (status.clone(), request_id),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        self.session
            .query_unpaged(
                "UPDATE admin_login_approval_by_target SET status = ? WHERE target_admin_id = ? AND created_at = ? AND request_id = ?",
                (status, request.target_admin_id, request.created_at, request_id),
            )
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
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

fn hash_refresh_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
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
            "CREATE TABLE IF NOT EXISTS users (user_id uuid PRIMARY KEY, username text, email text, password_hash text, tier text, roles set<text>, is_active boolean, email_verified boolean, two_factor_enabled boolean, two_factor_secret text, created_at timestamp, updated_at timestamp, last_login_at timestamp, terms_accepted boolean, privacy_accepted boolean, risk_acknowledged boolean, terms_version text, privacy_version text, consent_language text, consented_at timestamp, consent_ip text, consent_user_agent text)",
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
            "ALTER TABLE users ADD last_login_ip text",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "ALTER TABLE users ADD last_machine_fingerprint text",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD terms_accepted boolean", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD privacy_accepted boolean", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD risk_acknowledged boolean", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD terms_version text", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD privacy_version text", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD consent_language text", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD consented_at timestamp", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD consent_ip text", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE users ADD consent_user_agent text", &[])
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
        .query_unpaged("ALTER TABLE sessions ADD user_id uuid", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE sessions ADD token_hash text", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE sessions ADD expires_at timestamp", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE sessions ADD revoked_at timestamp", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE sessions ADD rotated_from_jti text", &[])
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE sessions ADD last_seen_at timestamp", &[])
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
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS user_2fa_challenges (user_id uuid, challenge_id uuid, code_hash text, expires_at timestamp, consumed boolean, ip text, machine_fingerprint text, reason text, created_at timestamp, PRIMARY KEY (user_id, challenge_id)) WITH CLUSTERING ORDER BY (challenge_id DESC)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS admin_login_approval_requests (request_id uuid PRIMARY KEY, target_admin_id uuid, target_username text, target_email text, ip text, machine_fingerprint text, status text, created_at timestamp, expires_at timestamp, approved_by uuid, approved_at timestamp, notified_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS admin_login_approval_by_target (target_admin_id uuid, created_at timestamp, request_id uuid, ip text, machine_fingerprint text, status text, expires_at timestamp, approved_by uuid, approved_at timestamp, PRIMARY KEY (target_admin_id, created_at, request_id)) WITH CLUSTERING ORDER BY (created_at DESC, request_id DESC)",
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

fn is_email(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value.contains('@')
}

fn normalize_ip(value: Option<String>) -> Option<String> {
    value
        .and_then(|v| {
            let trimmed = v.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        })
}

fn normalize_fingerprint(value: Option<String>) -> Option<String> {
    value
        .and_then(|v| {
            let trimmed = v.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.chars().take(255).collect())
            }
        })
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
