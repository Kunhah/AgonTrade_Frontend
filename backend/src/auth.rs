use std::{env, sync::Arc};

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::{DateTime, Duration, Utc};
use dotenvy::dotenv;
use hmac::{Hmac, Mac};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::{Rng, RngCore};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use thiserror::Error;
use uuid::Uuid;

use crate::email_service::{EmailService, TrialEmailDay};
use crate::passwords::{hash_password, verify_password, PasswordError, PasswordVerification};
use crate::shared::postgres;

const ROLE_USER_CODE: &str = "10001";
const ROLE_ADMIN_CODE: &str = "941732879";
const ROLE_ADMIN_ALIASES: &[&str] = &["warden-7f9c42"];
const TERMS_VERSION: &str = "2026-02-ai-draft-v1";
const PRIVACY_VERSION: &str = "2026-02-ai-draft-v1";
const DUMMY_PASSWORD_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$5v2YvH6vJ9l6A5PoZQ3j2Q$7fJ5FhV2QZ/2qk6ju5M2s8hN0Xngf3QmAqS0QY1i4V0";
const TOTP_PERIOD_SECONDS: i64 = 30;
const TOTP_DIGITS: u32 = 6;
const TOTP_SECRET_BYTES: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    pub otp_code: Option<String>,
    pub email_otp_code: Option<String>,
    pub totp_code: Option<String>,
    pub machine_fingerprint: Option<String>,
    /// Cloudflare Turnstile token, sent by the frontend once the captcha widget
    /// is shown (after repeated login failures). Verified server-side when
    /// present; see [`crate::turnstile`].
    #[serde(default)]
    pub cf_turnstile_token: Option<String>,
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
    /// Cloudflare Turnstile token from the registration captcha. Verified
    /// server-side; see [`crate::turnstile`].
    #[serde(default)]
    pub cf_turnstile_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub success: bool,
    pub username: String,
    pub user_id: Uuid,
    pub email: String,
    pub tier: i32,
    pub is_admin: bool,
    pub post_login_path: String,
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
pub struct PasswordResetRequest {
    pub email: String,
    /// Cloudflare Turnstile token from the password-reset captcha. Verified
    /// server-side; see [`crate::turnstile`].
    #[serde(default)]
    pub cf_turnstile_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetConfirmRequest {
    pub token: String,
    pub password: String,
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
pub struct PasswordResetResponse {
    pub success: bool,
    pub message: String,
}

/// Result of redeeming the BloFin promo. `granted: false` is a success, not a
/// failure — it means the month was banked because the user already had an
/// entitlement we must not overwrite. The UI has to say so explicitly.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlofinPromoOutcome {
    /// True when the month is live now; false when banked for later.
    pub granted: bool,
    pub tier: i32,
    pub days: i64,
    /// New expiry when `granted`; `None` when banked (it has no date yet).
    pub expires_at: Option<DateTime<Utc>>,
    /// False when the referral check was skipped because it isn't configured.
    pub referral_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlofinPromoStatus {
    pub redeemed: bool,
    /// Redeemed but not yet live — waiting on the current plan to lapse.
    pub banked: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentUserResponse {
    pub username: String,
    pub email: String,
    pub confirmed: bool,
    pub email_verified: bool,
    pub two_factor_enabled: bool,
    pub email_two_factor_enabled: bool,
    pub totp_enabled: bool,
    pub totp_setup_pending: bool,
    pub tier: i32,
    pub is_admin: bool,
    pub admin_mfa_required: bool,
    pub post_login_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentUserUpdateRequest {
    pub two_factor_enabled: Option<bool>,
    pub email_two_factor_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotpSetupResponse {
    pub secret: String,
    pub otpauth_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotpVerifyRequest {
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotpStatusResponse {
    pub success: bool,
    pub totp_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserIdentity {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub tier: i32,
    pub is_admin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PgQueryStat {
    pub query: String,
    pub calls: i64,
    pub total_exec_time_ms: f64,
    pub mean_exec_time_ms: f64,
    pub rows: i64,
    pub shared_blks_hit: i64,
    pub shared_blks_read: i64,
    pub temp_blks_written: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PgQueryStatsReport {
    pub enabled: bool,
    pub reason: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub rows: Vec<PgQueryStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Claims {
    sub: String,
    username: String,
    tier: UserTier,
    token_use: TokenUse,
    exp: i64,
    nbf: i64,
    iat: i64,
    jti: String,
    iss: String,
    aud: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum TokenUse {
    Access,
    Refresh,
}

/// Subscription tiers, numbered to match the canonical scheme in the bot
/// backend (`EpochalQuant_Bot/src/security/auth.rs::UserTier`) and the tier
/// integers the payment writers persist to `users.tier`
/// (`stripe_payment::get_tier_price`, `crypto_payment::tier_number_from_key`).
///
/// This enum is serialized into the `tier` JWT claim that the bot backend
/// validates and gates entitlements on, so the two MUST agree: a mismatch here
/// silently grants or revokes paid features. Fund is 5 and Enterprise is 6 —
/// do not renumber to close a gap, or existing `users.tier` rows change meaning.
#[derive(Debug, Clone, Serialize, Deserialize)]
enum UserTier {
    Free,
    Basic,
    Pro,
    Advanced,
    VIP,
    Fund,
    Enterprise,
}

impl UserTier {
    fn from_i32(tier: i32) -> Self {
        match tier {
            0 => UserTier::Free,
            1 => UserTier::Basic,
            2 => UserTier::Pro,
            3 => UserTier::Advanced,
            4 => UserTier::VIP,
            5 => UserTier::Fund,
            6 => UserTier::Enterprise,
            _ => UserTier::Free,
        }
    }

    fn from_str(value: &str) -> Self {
        match value.trim().to_lowercase().as_str() {
            "starter" | "free" => UserTier::Free,
            "basic" => UserTier::Basic,
            "pro" => UserTier::Pro,
            "advanced" => UserTier::Advanced,
            "vip" => UserTier::VIP,
            "fund" => UserTier::Fund,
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
            UserTier::Fund => 5,
            UserTier::Enterprise => 6,
        }
    }
}

#[cfg(test)]
mod tier_tests {
    use super::UserTier;

    /// The tier integers persisted by the payment writers must survive a
    /// round trip through the JWT-claim enum unchanged. Before this was
    /// enforced, `users.tier = 5` (Fund) minted an `Enterprise` claim and
    /// `tier = 6` (Enterprise) fell through to `Free`, locking paying
    /// Enterprise customers out of the bot backend entirely.
    #[test]
    fn tier_ints_round_trip() {
        for tier in 0..=6 {
            assert_eq!(
                UserTier::from_i32(tier).as_i32(),
                tier,
                "tier {tier} did not round trip"
            );
        }
    }

    #[test]
    fn fund_and_enterprise_are_distinct_and_canonical() {
        assert_eq!(UserTier::from_i32(5).as_i32(), 5);
        assert_eq!(UserTier::from_i32(6).as_i32(), 6);
        assert_eq!(UserTier::from_str("fund").as_i32(), 5);
        assert_eq!(UserTier::from_str("enterprise").as_i32(), 6);
    }

    #[test]
    fn unknown_tiers_fall_back_to_free_not_a_paid_tier() {
        assert_eq!(UserTier::from_i32(7).as_i32(), 0);
        assert_eq!(UserTier::from_i32(-1).as_i32(), 0);
        assert_eq!(UserTier::from_str("nonsense").as_i32(), 0);
    }
}

fn default_role_code() -> String {
    ROLE_USER_CODE.to_string()
}

fn admin_role_code() -> String {
    ROLE_ADMIN_CODE.to_string()
}

fn admin_role_aliases() -> Vec<String> {
    ROLE_ADMIN_ALIASES
        .iter()
        .map(|value| value.to_string())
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

fn post_login_path_for_user(user: &UserRecord) -> String {
    if is_admin_user(user) {
        "/vault-9f3c7b".to_string()
    } else {
        "/dashboard".to_string()
    }
}

fn is_admin_identity(_username: &str, _email: &str, roles: &[String]) -> bool {
    let admin_code = admin_role_code();
    roles.iter().any(|role| role == &admin_code)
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
    TwoFactorRequired {
        email_required: bool,
        totp_required: bool,
    },
    #[error("invalid two-factor authentication code")]
    TwoFactorInvalid {
        email_required: bool,
        totp_required: bool,
    },
    #[error("admin login blocked pending approval by another admin")]
    AdminApprovalRequired,
    #[error("admin accounts cannot sign in via OAuth")]
    AdminOauthBlocked,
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
    is_active: bool,
    confirmed: bool,
    confirmation_token: Option<String>,
    password_reset_token_hash: Option<String>,
    password_reset_sent_at: Option<DateTime<Utc>>,
    password_reset_expires_at: Option<DateTime<Utc>>,
    access_tokens_invalid_before: Option<DateTime<Utc>>,
    two_factor_enabled: bool,
    email_two_factor_enabled: bool,
    totp_enabled: bool,
    two_factor_secret: Option<String>,
    last_login_ip: Option<String>,
    last_machine_fingerprint: Option<String>,
    terms_accepted: bool,
    privacy_accepted: bool,
    risk_acknowledged: bool,
    terms_version: Option<String>,
    privacy_version: Option<String>,
    consent_language: Option<String>,
    consent_ip: Option<String>,
    consent_user_agent: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AdminUserSyncPatch {
    pub username: Option<String>,
    pub email: Option<String>,
    pub tier: Option<i32>,
    pub roles: Option<Vec<String>>,
    pub is_active: Option<bool>,
    pub email_verified: Option<bool>,
    pub two_factor_enabled: Option<bool>,
    pub terms_accepted: Option<bool>,
    pub privacy_accepted: Option<bool>,
    pub risk_acknowledged: Option<bool>,
    pub terms_version: Option<String>,
    pub privacy_version: Option<String>,
    pub consent_language: Option<String>,
    pub consent_ip: Option<String>,
    pub consent_user_agent: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UserMirrorRecord {
    pub username: String,
    pub email: String,
    pub tier: i32,
    pub roles: Vec<String>,
    pub is_active: bool,
    pub email_verified: bool,
    pub two_factor_enabled: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub last_login_ip: Option<String>,
    pub last_machine_fingerprint: Option<String>,
    pub terms_accepted: bool,
    pub privacy_accepted: bool,
    pub risk_acknowledged: bool,
    pub terms_version: Option<String>,
    pub privacy_version: Option<String>,
    pub consent_language: Option<String>,
    pub consented_at: Option<DateTime<Utc>>,
    pub consent_ip: Option<String>,
    pub consent_user_agent: Option<String>,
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
    pool: PgPool,
    email_service: Arc<EmailService>,
}

impl AuthService {
    /// Shared Postgres pool, exposed so the compliance audit writer
    /// (`crate::audit`) can persist append-only audit records from HTTP
    /// handlers that already hold an `Arc<AuthService>`.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn new_from_env(email_service: Arc<EmailService>) -> Result<Self, AuthError> {
        dotenv().ok();
        let database_url = postgres::database_url_from_env().map_err(|_| {
            AuthError::Configuration(
                "POSTGRES_DATABASE_URL or DATABASE_URL must be set".to_string(),
            )
        })?;
        let pool = postgres::connect(&database_url, 1, 10)
            .await
            .map_err(|e| AuthError::Database(format!("failed Postgres auth init: {e}")))?;
        initialize_auth_schema(&pool).await?;
        Ok(Self {
            pool,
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
        if username.is_empty() || payload.password.trim().is_empty() || email.is_empty() {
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

        // Reject throwaway inboxes before an account exists. This is the primary
        // guard against trial farming (register → trial → lapse → new temp inbox →
        // repeat): confirmation alone can't stop it because disposable providers
        // deliver the click. See `disposable_email`.
        if crate::disposable_email::blocking_enabled()
            && crate::disposable_email::is_disposable_email(&email)
        {
            return Err(AuthError::Validation(
                "Please sign up with a permanent email address — disposable/temporary email providers aren't allowed.".into(),
            ));
        }

        if self.fetch_user(&username).await?.is_some() {
            return Err(AuthError::AlreadyExists("Username already exists".into()));
        }
        if self.email_exists(&email).await? {
            return Err(AuthError::AlreadyExists("Email already in use".into()));
        }

        let password_hash = hash_password(&payload.password).map_err(map_password_error)?;
        let confirmation_token = Uuid::new_v4().to_string();
        let user_id = Uuid::new_v4();
        let created_at = Utc::now();
        let roles = vec![default_role_code()];

        let result = sqlx::query(
            r#"
            INSERT INTO users (
                id, username, email, password_hash, tier, roles, is_active, email_verified,
                confirmation_token, two_factor_enabled, created_at, updated_at,
                terms_accepted, privacy_accepted, risk_acknowledged, terms_version,
                privacy_version, consent_language, consented_at, consent_ip, consent_user_agent
            ) VALUES (
                $1, $2, $3, $4, $5, $6, TRUE, FALSE,
                $7, FALSE, $8, $8,
                $9, $10, $11, $12,
                $13, $14, $8, $15, $16
            )
            "#,
        )
        .bind(user_id)
        .bind(&username)
        .bind(&email)
        .bind(password_hash)
        .bind(0_i32)
        .bind(&roles)
        .bind(&confirmation_token)
        .bind(created_at)
        .bind(payload.terms_accepted)
        .bind(payload.privacy_accepted)
        .bind(payload.risk_acknowledged)
        .bind(TERMS_VERSION)
        .bind(PRIVACY_VERSION)
        .bind(&consent_language)
        .bind(consent_ip)
        .bind(consent_user_agent)
        .execute(&self.pool)
        .await;

        match result {
            Ok(_) => {}
            Err(err) if is_unique_violation(&err) => {
                return Err(AuthError::AlreadyExists(
                    "Username or email already exists".into(),
                ));
            }
            Err(err) => return Err(AuthError::Database(err.to_string())),
        }

        if let Err(err) = self
            .send_confirmation_email(&email, &username, &confirmation_token)
            .await
        {
            if let Err(cleanup_err) = self.delete_user_by_id(user_id).await {
                tracing::error!(
                    user_id = %user_id,
                    email = %email,
                    username = %username,
                    email_error = %err,
                    cleanup_error = %cleanup_err,
                    "failed to remove user after confirmation email send error"
                );
            }
            return Err(err);
        }

        self.record_subscription_event(user_id, &email, 0, 0, "signup", "signup", None)
            .await;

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
            let _ = verify_password(&password, DUMMY_PASSWORD_HASH);
            None
        })
        .ok_or(AuthError::InvalidCredentials)?;

        let verification =
            verify_password(&password, &user.password_hash).map_err(map_password_error)?;
        match verification {
            PasswordVerification::Invalid => return Err(AuthError::InvalidCredentials),
            PasswordVerification::Valid => {}
        }

        if !user.is_active {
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

        let requires_email_2fa = admin_user
            || user.email_two_factor_enabled
            || legacy_email_mfa_enabled(&user)
            || (ip_changed && fp_changed);
        let requires_totp_2fa = user.totp_enabled;
        let provided_email_code = login
            .email_otp_code
            .as_deref()
            .or(login.otp_code.as_deref())
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let provided_totp_code = login
            .totp_code
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());

        let email_factor_valid = if requires_email_2fa {
            match provided_email_code {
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
            true
        };
        let totp_factor_valid = if requires_totp_2fa {
            match provided_totp_code {
                Some(code) => self.verify_totp_code(&user, code)?,
                None => false,
            }
        } else {
            true
        };

        if (requires_email_2fa && provided_email_code.is_some() && !email_factor_valid)
            || (requires_totp_2fa && provided_totp_code.is_some() && !totp_factor_valid)
        {
            return Err(AuthError::TwoFactorInvalid {
                email_required: requires_email_2fa,
                totp_required: requires_totp_2fa,
            });
        }

        if !email_factor_valid || !totp_factor_valid {
            if requires_email_2fa && !email_factor_valid {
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
            }
            return Err(AuthError::TwoFactorRequired {
                email_required: requires_email_2fa,
                totp_required: requires_totp_2fa,
            });
        }

        let now = Utc::now();
        sqlx::query(
            "UPDATE users SET last_login_at = $1, last_login_ip = $2, last_machine_fingerprint = $3, updated_at = $1 WHERE id = $4",
        )
        .bind(now)
        .bind(normalized_ip.clone())
        .bind(normalized_fp.clone())
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Some(request_id) = approved_admin_request_id {
            self.consume_admin_login_approval_request(request_id)
                .await?;
        }

        let (access_token, refresh_token, expires_in) = generate_jwt_tokens(
            user.id,
            &user.username,
            user.tier.as_i32(),
        )
        .map_err(|err| {
            tracing::error!(user_id = %user.id, %err, "post-2FA token issuance failed; check JWT env vars");
            AuthError::Configuration(
                "Authentication service is misconfigured: token issuance failed.".to_string(),
            )
        })?;
        self.persist_refresh_session(&user, &refresh_token, None)
            .await
            .map_err(|err| match err {
                AuthError::InvalidCredentials => {
                    tracing::error!(
                        user_id = %user.id,
                        "post-2FA refresh-token validation rejected the freshly issued token; this is a server configuration problem (likely JWT_PUBLIC_SECRET does not match JWT_ACCESS_SECRET)"
                    );
                    AuthError::Configuration(
                        "Authentication service is misconfigured: token validation failed."
                            .to_string(),
                    )
                }
                other => other,
            })?;
        let is_admin = is_admin_user(&user);
        let post_login_path = post_login_path_for_user(&user);

        Ok(LoginResponse {
            success: true,
            username: user.username,
            user_id: user.id,
            email: user.email,
            tier: user.tier.as_i32(),
            is_admin,
            post_login_path,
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
            return Err(AuthError::Validation(
                "Email and username are required".into(),
            ));
        }

        let user = match self.fetch_user_by_email(&email).await? {
            Some(user) => user,
            None => {
                if self.fetch_user(&username).await?.is_some() {
                    return Err(AuthError::AlreadyExists("Username already exists".into()));
                }
                let user_id = Uuid::new_v4();
                let password_hash =
                    hash_password(&Uuid::new_v4().to_string()).map_err(map_password_error)?;
                let created_at = Utc::now();
                let roles = vec![default_role_code()];
                let result = sqlx::query(
                    r#"
                    INSERT INTO users (
                        id, username, email, password_hash, tier, roles, is_active, email_verified,
                        confirmation_token, two_factor_enabled, created_at, updated_at
                    ) VALUES (
                        $1, $2, $3, $4, 0, $5, TRUE, TRUE,
                        NULL, FALSE, $6, $6
                    )
                    "#,
                )
                .bind(user_id)
                .bind(&username)
                .bind(&email)
                .bind(password_hash)
                .bind(&roles)
                .bind(created_at)
                .execute(&self.pool)
                .await;
                match result {
                    Ok(_) => {}
                    Err(err) if is_unique_violation(&err) => {
                        return self.authenticate_oauth_existing(&email, &username).await;
                    }
                    Err(err) => return Err(AuthError::Database(err.to_string())),
                }
                self.fetch_user_by_email(&email)
                    .await?
                    .ok_or(AuthError::InvalidCredentials)?
            }
        };

        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }
        if !user.confirmed {
            return Err(AuthError::Unconfirmed);
        }
        if is_admin_user(&user) {
            return Err(AuthError::AdminOauthBlocked);
        }

        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;
        self.persist_refresh_session(&user, &refresh_token, None)
            .await?;
        let is_admin = is_admin_user(&user);
        let post_login_path = post_login_path_for_user(&user);

        Ok(LoginResponse {
            success: true,
            username: user.username,
            user_id: user.id,
            email: user.email,
            tier: user.tier.as_i32(),
            is_admin,
            post_login_path,
            access_token,
            refresh_token,
            expires_in,
        })
    }

    async fn authenticate_oauth_existing(
        &self,
        email: &str,
        _username: &str,
    ) -> Result<LoginResponse, AuthError> {
        let user = self
            .fetch_user_by_email(email)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        if is_admin_user(&user) {
            return Err(AuthError::AdminOauthBlocked);
        }
        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;
        self.persist_refresh_session(&user, &refresh_token, None)
            .await?;
        let is_admin = is_admin_user(&user);
        let post_login_path = post_login_path_for_user(&user);
        Ok(LoginResponse {
            success: true,
            username: user.username,
            user_id: user.id,
            email: user.email,
            tier: user.tier.as_i32(),
            is_admin,
            post_login_path,
            access_token,
            refresh_token,
            expires_in,
        })
    }

    pub async fn confirm_user(
        &self,
        token: &str,
        client_ip: Option<String>,
    ) -> Result<ConfirmationResponse, AuthError> {
        let row = sqlx::query(
            "SELECT id, username, email_verified, email FROM users WHERE confirmation_token = $1",
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let Some(row) = row else {
            return Err(AuthError::NotFound);
        };
        let user_id: Uuid = row.get("id");
        let username: String = row.get("username");
        let confirmed: bool = row.try_get("email_verified").unwrap_or(false);
        let email: Option<String> = row.try_get("email").ok();

        if confirmed {
            return Ok(ConfirmationResponse {
                success: true,
                message: "Account already confirmed. You can login.".into(),
            });
        }

        sqlx::query(
            "UPDATE users SET email_verified = TRUE, confirmation_token = NULL, updated_at = NOW() WHERE id = $1",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        if let Err(err) = self
            .email_service
            .send_welcome_email(email.as_deref().unwrap_or_default(), &username)
            .await
        {
            tracing::warn!("welcome email failed: {}", err);
        }

        // Confirming the email is the proof-of-inbox the trial waits for, so start
        // it now. Best-effort: a user who is already on a paid tier, has trialed
        // before, or trips the per-IP cap just gets a plain confirmation — the
        // click must still verify their account. The IP here is the confirmation
        // click's, which is the real person redeeming the trial.
        let mut message = "Email confirmed. You can now login.".to_string();
        if let Some(email) = email.as_deref() {
            match self.fetch_user_by_email(email).await {
                Ok(Some(user)) => {
                    match self.grant_trial(&user, email, client_ip.as_deref()).await {
                        Ok(resp) => {
                            let days = trial_duration_days();
                            let tier = resp.trial_tier.as_deref().unwrap_or("Pro");
                            message = format!(
                            "Email confirmed — your {days}-day {tier} trial is now active. You can log in."
                        );
                        }
                        Err(err) => {
                            tracing::info!(user_id = %user_id, "trial not granted at confirmation: {err}");
                        }
                    }
                }
                Ok(None) => {}
                Err(err) => {
                    tracing::warn!(user_id = %user_id, "trial lookup at confirmation failed: {err}")
                }
            }
        }

        Ok(ConfirmationResponse {
            success: true,
            message,
        })
    }

    /// Explicit trial-activation endpoint (`POST /api/trial/activate`). Requires a
    /// **confirmed** email — the trial is meant to start when the user proves the
    /// inbox by clicking the confirmation link (see [`confirm_user`], which grants
    /// it automatically). This path stays for retries/idempotency and surfaces
    /// every eligibility failure to the caller.
    pub async fn activate_free_trial(
        &self,
        payload: TrialActivateRequest,
        client_ip: Option<String>,
    ) -> Result<TrialActivateResponse, AuthError> {
        let email = payload.email.trim().to_lowercase();
        if email.is_empty() || !is_email(&email) {
            return Err(AuthError::Validation("Valid email is required".into()));
        }

        let user = self
            .fetch_user_by_email(&email)
            .await?
            .ok_or(AuthError::NotFound)?;

        self.grant_trial(&user, &email, client_ip.as_deref()).await
    }

    /// Number of trials started from `ip_hash` within the rolling window. Only the
    /// count matters, so the raw IP is never stored — just its salted hash.
    async fn trials_from_ip(&self, ip_hash: &str) -> Result<i64, AuthError> {
        let window_days = trial_ip_window_days();
        let cutoff = Utc::now() - Duration::days(window_days);
        let row: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM user_trials WHERE signup_ip_hash = $1 AND started_at > $2",
        )
        .bind(ip_hash)
        .bind(cutoff)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(row.0)
    }

    /// Grant the free trial to an already-fetched user, running every eligibility
    /// gate first. Shared by the explicit endpoint and confirmation-time auto-grant
    /// so both enforce identical rules. Idempotent: the `user_trials` PK makes a
    /// double-grant a clean "already used", never two trials.
    ///
    /// Gates, cheapest first:
    /// 1. already on a paid tier — nothing to grant;
    /// 2. **email not confirmed** — the trial requires a proven inbox;
    /// 3. trial already used (one per account, ever);
    /// 4. disposable/throwaway domain (belt-and-suspenders vs. the registration block);
    /// 5. per-IP cap — bulk-farming backstop, fails open when the IP is unknown.
    async fn grant_trial(
        &self,
        user: &UserRecord,
        email: &str,
        client_ip: Option<&str>,
    ) -> Result<TrialActivateResponse, AuthError> {
        if user.tier.as_i32() > 0 {
            return Err(AuthError::AlreadyExists(
                "User already has an active subscription".into(),
            ));
        }
        if !user.confirmed {
            return Err(AuthError::Validation(
                "Please confirm your email to start your free trial. Check your inbox for the confirmation link.".into(),
            ));
        }
        if self.trial_exists(user.id).await? {
            return Err(AuthError::AlreadyExists("Free trial already used".into()));
        }
        if crate::disposable_email::blocking_enabled()
            && crate::disposable_email::is_disposable_email(email)
        {
            return Err(AuthError::Validation(
                "Disposable/temporary email addresses aren't eligible for the free trial.".into(),
            ));
        }

        // Per-IP cap. Fail OPEN: if we can't hash the IP (unknown/blank) or the cap
        // is disabled, don't block a legitimate user — the disposable + confirmation
        // gates still apply.
        let ip_hash = client_ip.and_then(hash_client_ip);
        let cap = trial_max_per_ip();
        if let (Some(hash), true) = (ip_hash.as_deref(), cap > 0) {
            if self.trials_from_ip(hash).await? >= cap {
                tracing::warn!(
                    user_id = %user.id,
                    "trial blocked: per-IP cap ({}) reached in {}-day window",
                    cap,
                    trial_ip_window_days(),
                );
                return Err(AuthError::Validation(
                    "This network has reached its free-trial limit. Please subscribe to continue."
                        .into(),
                ));
            }
        }

        let trial_tier = normalize_tier(&trial_tier_from_env());
        let trial_days = trial_duration_days();
        let started_at = Utc::now();
        let ends_at = started_at + Duration::days(trial_days);
        let trial_tier_i32 = UserTier::from_str(&trial_tier).as_i32();

        let result = sqlx::query(
            r#"
            INSERT INTO user_trials (user_id, email, trial_tier, started_at, ends_at, created_at, signup_ip_hash)
            VALUES ($1, $2, $3, $4, $5, $4, $6)
            "#,
        )
        .bind(user.id)
        .bind(email)
        .bind(&trial_tier)
        .bind(started_at)
        .bind(ends_at)
        .bind(ip_hash.as_deref())
        .execute(&self.pool)
        .await;
        match result {
            Ok(_) => {}
            Err(err) if is_unique_violation(&err) => {
                return Err(AuthError::AlreadyExists("Free trial already used".into()));
            }
            Err(err) => return Err(AuthError::Database(err.to_string())),
        }

        // Stamp the grant like any other manual-renewal rail. This is what makes the
        // trial actually end: `expire_stale_crypto_tiers` sweeps on
        // (`subscription_source`, `subscription_expires_at`), so a trial that set only
        // `tier` would keep the trial tier forever. Converting to paid overwrites both
        // via `set_subscription_tier_by_email`, which clears the expiry for card MoRs —
        // so a converting user is never swept.
        sqlx::query(
            "UPDATE users SET tier = $1, subscription_source = $2, subscription_expires_at = $3, updated_at = $4 WHERE id = $5",
        )
            .bind(trial_tier_i32)
            .bind(TRIAL_SUBSCRIPTION_SOURCE)
            .bind(ends_at)
            .bind(started_at)
            .bind(user.id)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        self.record_subscription_event(
            user.id,
            email,
            user.tier.as_i32(),
            trial_tier_i32,
            "trial_start",
            "trial",
            None,
        )
        .await;

        if let Err(err) = self
            .email_service
            .send_trial_sequence_email(email, &user.username, TrialEmailDay::Day0)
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

    pub async fn request_password_reset(
        &self,
        payload: PasswordResetRequest,
    ) -> Result<PasswordResetResponse, AuthError> {
        let email = payload.email.trim().to_lowercase();
        if email.is_empty() || !is_email(&email) {
            return Err(AuthError::Validation("Valid email is required".into()));
        }

        let generic_response = PasswordResetResponse {
            success: true,
            message: "If the email exists, a password reset link has been sent.".into(),
        };

        let Some(user) = self.fetch_user_by_email(&email).await? else {
            return Ok(generic_response);
        };
        if !user.is_active {
            return Ok(generic_response);
        }

        let token = Uuid::new_v4().to_string();
        let token_hash = hash_one_time_token(&token);
        let now = Utc::now();
        let expires_at = now + Duration::minutes(30);

        sqlx::query(
            r#"
            UPDATE users
            SET password_reset_token_hash = $1,
                password_reset_sent_at = $2,
                password_reset_expires_at = $3,
                updated_at = $2
            WHERE id = $4
            "#,
        )
        .bind(&token_hash)
        .bind(now)
        .bind(expires_at)
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        self.email_service
            .send_password_reset_email(&user.email, &user.username, &token)
            .await
            .map_err(|e| AuthError::Email(e.to_string()))?;

        Ok(generic_response)
    }

    pub async fn reset_password(
        &self,
        payload: PasswordResetConfirmRequest,
    ) -> Result<PasswordResetResponse, AuthError> {
        let token = payload.token.trim();
        let password = payload.password.trim();
        if token.is_empty() {
            return Err(AuthError::Validation("Reset token is required".into()));
        }
        if password.chars().count() < 8 {
            return Err(AuthError::Validation(
                "Password must have at least 8 characters".into(),
            ));
        }

        let token_hash = hash_one_time_token(token);
        let row = sqlx::query(
            r#"
            SELECT id, password_reset_expires_at
            FROM users
            WHERE password_reset_token_hash = $1
            "#,
        )
        .bind(&token_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let Some(row) = row else {
            return Err(AuthError::Validation(
                "This password reset link is invalid or has expired".into(),
            ));
        };

        let user_id: Uuid = row.get("id");
        let expires_at: Option<DateTime<Utc>> = row.try_get("password_reset_expires_at").ok();
        if expires_at.map(|value| value <= Utc::now()).unwrap_or(true) {
            sqlx::query(
                r#"
                UPDATE users
                SET password_reset_token_hash = NULL,
                    password_reset_sent_at = NULL,
                    password_reset_expires_at = NULL,
                    updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
            return Err(AuthError::Validation(
                "This password reset link is invalid or has expired".into(),
            ));
        }

        let next_hash = hash_password(password).map_err(map_password_error)?;
        let now = Utc::now();
        sqlx::query(
            r#"
            UPDATE users
            SET password_hash = $1,
                password_reset_token_hash = NULL,
                password_reset_sent_at = NULL,
                password_reset_expires_at = NULL,
                access_tokens_invalid_before = $2,
                updated_at = $2
            WHERE id = $3
            "#,
        )
        .bind(next_hash)
        .bind(now)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        sqlx::query(
            "UPDATE auth_sessions SET revoked_at = NOW() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        Ok(PasswordResetResponse {
            success: true,
            message: "Password updated successfully. You can now log in.".into(),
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
        let now = Utc::now();
        let updated = sqlx::query(
            "UPDATE user_trials SET converted_at = $1 WHERE user_id = $2 AND converted_at IS NULL",
        )
        .bind(now)
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(updated.rows_affected() > 0)
    }

    pub async fn get_current_user(&self, token: &str) -> Result<CurrentUserResponse, AuthError> {
        let claims = validate_access_token(token)?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        self.assert_access_token_active(&claims, &user)?;
        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }
        let is_admin = is_admin_user(&user);
        let two_factor_enabled = effective_two_factor_enabled(&user);
        let email_two_factor_enabled =
            user.email_two_factor_enabled || legacy_email_mfa_enabled(&user);
        let totp_setup_pending = user.two_factor_secret.is_some() && !user.totp_enabled;
        let post_login_path = post_login_path_for_user(&user);
        Ok(CurrentUserResponse {
            username: user.username,
            email: user.email,
            confirmed: user.confirmed,
            email_verified: user.confirmed,
            two_factor_enabled,
            email_two_factor_enabled,
            totp_enabled: user.totp_enabled,
            totp_setup_pending,
            tier: user.tier.as_i32(),
            is_admin,
            admin_mfa_required: is_admin,
            post_login_path,
        })
    }

    pub async fn update_current_user(
        &self,
        token: &str,
        patch: CurrentUserUpdateRequest,
    ) -> Result<CurrentUserResponse, AuthError> {
        let claims = validate_access_token(token)?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        self.assert_access_token_active(&claims, &user)?;
        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }

        let requested_email_2fa = patch
            .email_two_factor_enabled
            .or(patch.two_factor_enabled)
            .unwrap_or(user.email_two_factor_enabled || legacy_email_mfa_enabled(&user));
        let is_admin = is_admin_user(&user);
        let next_email_two_factor_enabled = if is_admin { true } else { requested_email_2fa };
        sqlx::query(
            r#"
            UPDATE users
            SET email_two_factor_enabled = $1,
                two_factor_enabled = $2,
                updated_at = NOW()
            WHERE id = $3
            "#,
        )
        .bind(next_email_two_factor_enabled)
        .bind(next_email_two_factor_enabled || user.totp_enabled)
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        self.get_current_user(token).await
    }

    pub async fn begin_totp_setup(&self, token: &str) -> Result<TotpSetupResponse, AuthError> {
        let claims = validate_access_token(token)?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        self.assert_access_token_active(&claims, &user)?;
        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }

        let secret = generate_totp_secret();
        sqlx::query(
            r#"
            UPDATE users
            SET two_factor_secret = $1,
                totp_enabled = FALSE,
                two_factor_enabled = email_two_factor_enabled,
                updated_at = NOW()
            WHERE id = $2
            "#,
        )
        .bind(&secret)
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        Ok(TotpSetupResponse {
            secret: secret.clone(),
            otpauth_url: build_totp_otpauth_url(&user.email, &user.username, &secret),
        })
    }

    pub async fn verify_totp_setup(
        &self,
        token: &str,
        payload: TotpVerifyRequest,
    ) -> Result<CurrentUserResponse, AuthError> {
        let claims = validate_access_token(token)?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        self.assert_access_token_active(&claims, &user)?;
        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }
        let code = payload.code.trim();
        if !verify_totp_secret(user.two_factor_secret.as_deref(), code)? {
            return Err(AuthError::TwoFactorInvalid {
                email_required: false,
                totp_required: true,
            });
        }
        sqlx::query(
            r#"
            UPDATE users
            SET totp_enabled = TRUE,
                two_factor_enabled = TRUE,
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        self.get_current_user(token).await
    }

    pub async fn disable_totp(&self, token: &str) -> Result<CurrentUserResponse, AuthError> {
        let claims = validate_access_token(token)?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        self.assert_access_token_active(&claims, &user)?;
        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }
        if is_admin_user(&user) {
            return Err(AuthError::Validation(
                "Admin accounts cannot disable authenticator-app MFA.".to_string(),
            ));
        }
        sqlx::query(
            r#"
            UPDATE users
            SET totp_enabled = FALSE,
                two_factor_secret = NULL,
                two_factor_enabled = email_two_factor_enabled,
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        self.get_current_user(token).await
    }

    pub async fn get_user_identity(&self, token: &str) -> Result<UserIdentity, AuthError> {
        let claims = validate_access_token(token)?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        self.assert_access_token_active(&claims, &user)?;
        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }
        let is_admin = is_admin_user(&user);
        Ok(UserIdentity {
            user_id: user.id,
            username: user.username,
            email: user.email,
            tier: user.tier.as_i32(),
            is_admin,
        })
    }

    /// Like [`Self::get_user_identity`], but additionally binds admin sessions to
    /// the device they logged in from. If the caller is an admin and BOTH the
    /// request IP and the machine fingerprint differ from the values captured at
    /// the admin's last login, the token is treated as invalid — a stolen admin
    /// JWT replayed from another machine on another network is rejected.
    ///
    /// The `ip_changed && fp_changed` rule mirrors the device-change gate already
    /// enforced during `login()`, and uses the same fail-open-on-missing
    /// semantics: if either stored value is absent (e.g. a legacy admin that
    /// never recorded a fingerprint) or the request omits the fingerprint header,
    /// that half is treated as "unchanged" so we never lock out a legitimate
    /// admin over missing data. Non-admins are unaffected.
    pub async fn get_admin_identity_device_bound(
        &self,
        token: &str,
        request_ip: Option<&str>,
        machine_fingerprint: Option<&str>,
    ) -> Result<UserIdentity, AuthError> {
        let claims = validate_access_token(token)?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        self.assert_access_token_active(&claims, &user)?;
        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }
        let is_admin = is_admin_user(&user);
        if is_admin {
            let normalized_ip = normalize_ip(request_ip.map(str::to_string));
            let normalized_fp = normalize_fingerprint(machine_fingerprint.map(str::to_string));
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
            if ip_changed && fp_changed {
                tracing::warn!(
                    user_id = %user.id,
                    "admin token rejected: request IP and machine fingerprint both changed since last login"
                );
                return Err(AuthError::InvalidCredentials);
            }
        }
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

    pub async fn refresh_session(&self, refresh_token: &str) -> Result<LoginResponse, AuthError> {
        let claims = validate_refresh_token(refresh_token)?;
        self.assert_refresh_session_active(&claims, refresh_token)
            .await?;
        let user = self
            .fetch_user(&claims.username)
            .await?
            .ok_or(AuthError::InvalidCredentials)?;
        if !user.is_active {
            return Err(AuthError::InvalidCredentials);
        }
        if !user.confirmed {
            return Err(AuthError::Unconfirmed);
        }

        let old_jti = claims.jti.clone();
        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;
        self.persist_refresh_session(&user, &refresh_token, Some(&old_jti))
            .await?;
        self.revoke_refresh_session_by_jti(&old_jti).await?;
        let is_admin = is_admin_user(&user);
        let post_login_path = post_login_path_for_user(&user);

        Ok(LoginResponse {
            success: true,
            username: user.username,
            user_id: user.id,
            email: user.email,
            tier: user.tier.as_i32(),
            is_admin,
            post_login_path,
            access_token,
            refresh_token,
            expires_in,
        })
    }

    pub async fn logout_session(
        &self,
        refresh_token: Option<&str>,
        access_token: Option<&str>,
    ) -> Result<(), AuthError> {
        if let Some(access_token) = access_token
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            self.invalidate_access_tokens_for_token(access_token)
                .await?;
        }

        let Some(refresh_token) = refresh_token
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return Ok(());
        };
        self.revoke_refresh_session_by_token(refresh_token).await
    }

    pub async fn clear_login_device_records(&self, user_id: Uuid) -> Result<(), AuthError> {
        let now = Utc::now();
        sqlx::query(
            "UPDATE users SET last_login_ip = NULL, last_machine_fingerprint = NULL, updated_at = $1 WHERE id = $2",
        )
        .bind(now)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn list_pg_query_stats(&self, limit: i64) -> Result<PgQueryStatsReport, AuthError> {
        let extension_installed = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_stat_statements')",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        if !extension_installed {
            return Ok(PgQueryStatsReport {
                enabled: false,
                reason: Some(
                    "pg_stat_statements extension is not installed in this database".to_string(),
                ),
                generated_at: Utc::now(),
                rows: Vec::new(),
            });
        }

        let rows = match sqlx::query(
            r#"
            SELECT
                query,
                calls,
                total_exec_time,
                mean_exec_time,
                rows,
                shared_blks_hit,
                shared_blks_read,
                temp_blks_written
            FROM pg_stat_statements
            WHERE dbid = (SELECT oid FROM pg_database WHERE datname = current_database())
            ORDER BY total_exec_time DESC
            LIMIT $1
            "#,
        )
        .bind(limit.max(1))
        .fetch_all(&self.pool)
        .await
        {
            Ok(rows) => rows,
            Err(err) => {
                return Ok(PgQueryStatsReport {
                    enabled: false,
                    reason: Some(err.to_string()),
                    generated_at: Utc::now(),
                    rows: Vec::new(),
                });
            }
        };

        let rows = rows
            .into_iter()
            .map(|row| PgQueryStat {
                query: row.try_get("query").unwrap_or_default(),
                calls: row.try_get("calls").unwrap_or(0),
                total_exec_time_ms: row.try_get("total_exec_time").unwrap_or(0.0),
                mean_exec_time_ms: row.try_get("mean_exec_time").unwrap_or(0.0),
                rows: row.try_get("rows").unwrap_or(0),
                shared_blks_hit: row.try_get("shared_blks_hit").unwrap_or(0),
                shared_blks_read: row.try_get("shared_blks_read").unwrap_or(0),
                temp_blks_written: row.try_get("temp_blks_written").unwrap_or(0),
            })
            .collect();

        Ok(PgQueryStatsReport {
            enabled: true,
            reason: None,
            generated_at: Utc::now(),
            rows,
        })
    }

    pub async fn admin_sync_user(
        &self,
        current_email: Option<&str>,
        current_username: Option<&str>,
        patch: AdminUserSyncPatch,
    ) -> Result<(), AuthError> {
        let user = self
            .fetch_user_for_admin(current_email, current_username)
            .await?
            .ok_or(AuthError::NotFound)?;
        // Admins are allowed to edit other admins (and themselves). The only
        // hard guard: never let an admin lose the admin role, so a stray
        // roles-array edit can't lock the platform out. Tier, email,
        // verification flags, etc. are all fair game.
        if is_admin_user(&user) {
            if let Some(new_roles) = patch.roles.as_ref() {
                let admin_code = admin_role_code();
                let aliases = admin_role_aliases();
                let would_remove_admin = !new_roles
                    .iter()
                    .any(|role| role == &admin_code || aliases.contains(role));
                if would_remove_admin {
                    return Err(AuthError::Validation(
                        "Cannot remove admin role from an admin user".into(),
                    ));
                }
            }
        }

        let next_username = patch
            .username
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(user.username.as_str())
            .to_string();
        let next_email = patch
            .email
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.to_lowercase())
            .unwrap_or_else(|| user.email.clone());
        let next_tier = patch.tier.unwrap_or(user.tier.as_i32());
        let next_roles = patch.roles.unwrap_or_else(|| user.roles.clone());
        let next_is_active = patch.is_active.unwrap_or(user.is_active);
        let next_email_verified = patch.email_verified.unwrap_or(user.confirmed);
        let next_two_factor_enabled = patch.two_factor_enabled.unwrap_or(user.two_factor_enabled);
        let next_terms_accepted = patch.terms_accepted.unwrap_or(user.terms_accepted);
        let next_privacy_accepted = patch.privacy_accepted.unwrap_or(user.privacy_accepted);
        let next_risk_acknowledged = patch.risk_acknowledged.unwrap_or(user.risk_acknowledged);
        let next_terms_version = patch.terms_version.or(user.terms_version.clone());
        let next_privacy_version = patch.privacy_version.or(user.privacy_version.clone());
        let next_consent_language = patch.consent_language.or(user.consent_language.clone());
        let next_consent_ip = patch.consent_ip.or(user.consent_ip.clone());
        let next_consent_user_agent = patch.consent_user_agent.or(user.consent_user_agent.clone());
        let now = Utc::now();

        let result = sqlx::query(
            r#"
            UPDATE users
            SET username = $1,
                email = $2,
                tier = $3,
                roles = $4,
                is_active = $5,
                email_verified = $6,
                two_factor_enabled = $7,
                terms_accepted = $8,
                privacy_accepted = $9,
                risk_acknowledged = $10,
                terms_version = $11,
                privacy_version = $12,
                consent_language = $13,
                consent_ip = $14,
                consent_user_agent = $15,
                updated_at = $16
            WHERE id = $17
            "#,
        )
        .bind(&next_username)
        .bind(&next_email)
        .bind(next_tier)
        .bind(&next_roles)
        .bind(next_is_active)
        .bind(next_email_verified)
        .bind(next_two_factor_enabled)
        .bind(next_terms_accepted)
        .bind(next_privacy_accepted)
        .bind(next_risk_acknowledged)
        .bind(next_terms_version)
        .bind(next_privacy_version)
        .bind(next_consent_language)
        .bind(next_consent_ip)
        .bind(next_consent_user_agent)
        .bind(now)
        .bind(user.id)
        .execute(&self.pool)
        .await;

        match result {
            Ok(_) => {
                let from_tier = user.tier.as_i32();
                if next_tier != from_tier {
                    let event_type = classify_tier_transition(from_tier, next_tier);
                    self.record_subscription_event(
                        user.id,
                        &next_email,
                        from_tier,
                        next_tier,
                        event_type,
                        "admin",
                        None,
                    )
                    .await;
                }
                Ok(())
            }
            Err(err) if is_unique_violation(&err) => Err(AuthError::AlreadyExists(
                "Username or email already exists".into(),
            )),
            Err(err) => Err(AuthError::Database(err.to_string())),
        }
    }

    pub async fn admin_delete_user(
        &self,
        current_email: Option<&str>,
        current_username: Option<&str>,
    ) -> Result<(), AuthError> {
        let user = self
            .fetch_user_for_admin(current_email, current_username)
            .await?
            .ok_or(AuthError::NotFound)?;
        if is_admin_user(&user) {
            return Err(AuthError::Validation(
                "Admin users cannot be deleted here".into(),
            ));
        }
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user.id)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn delete_current_user(&self, user_id: Uuid) -> Result<(), AuthError> {
        self.delete_user_by_id(user_id).await
    }

    /// GDPR right-to-erasure via pseudonymisation. Scrubs every piece of personal
    /// data from the user's row but KEEPS the row (marked `anonymized_at`) so the
    /// append-only AML audit trail (`audit_log`, `subscription_events`) that
    /// references this `user_id` stays resolvable — erase the person, preserve the
    /// legally-required record. Also revokes all sessions and disables the
    /// account. Idempotent.
    pub async fn anonymize_current_user(&self, user_id: Uuid) -> Result<(), AuthError> {
        let placeholder_username = format!("deleted-{user_id}");
        let placeholder_email = format!("deleted-{user_id}@deleted.invalid");
        sqlx::query(
            "UPDATE users SET \
                username = $2, \
                email = $3, \
                password_hash = '!', \
                two_factor_secret = NULL, \
                totp_enabled = FALSE, \
                two_factor_enabled = FALSE, \
                email_two_factor_enabled = FALSE, \
                confirmation_token = NULL, \
                password_reset_token_hash = NULL, \
                password_reset_expires_at = NULL, \
                last_login_ip = NULL, \
                last_machine_fingerprint = NULL, \
                consent_ip = NULL, \
                consent_user_agent = NULL, \
                is_active = FALSE, \
                access_tokens_invalid_before = NOW(), \
                anonymized_at = COALESCE(anonymized_at, NOW()), \
                updated_at = NOW() \
             WHERE id = $1",
        )
        .bind(user_id)
        .bind(&placeholder_username)
        .bind(&placeholder_email)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    /// Record the user's optional marketing-communications consent (grant or
    /// withdraw). Required terms/privacy/risk consent is unaffected — withdrawing
    /// those means closing the account, not toggling a flag.
    pub async fn set_marketing_consent(
        &self,
        user_id: Uuid,
        granted: bool,
    ) -> Result<(), AuthError> {
        sqlx::query(
            "UPDATE users SET marketing_consent = $2, marketing_consent_at = NOW(), \
             updated_at = NOW() WHERE id = $1",
        )
        .bind(user_id)
        .bind(granted)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    /// Gather the compliance-relevant records this auth DB owns for a user, for a
    /// GDPR subject-access export: tier-change history, crypto payment records,
    /// and every audit-log entry where the user is the actor or the target.
    /// Best-effort per source — a missing cross-service table yields an empty
    /// array rather than failing the whole export.
    pub async fn export_user_records(&self, user_id: Uuid) -> serde_json::Value {
        let fetch_json = |sql: String| async move {
            sqlx::query_scalar::<_, serde_json::Value>(&sql)
                .bind(user_id)
                .fetch_one(&self.pool)
                .await
                .unwrap_or_else(|_| serde_json::json!([]))
        };

        let subscription_events = fetch_json(
            "SELECT COALESCE(jsonb_agg(to_jsonb(se) ORDER BY se.occurred_at), '[]'::jsonb) \
             FROM subscription_events se WHERE se.user_id = $1"
                .to_string(),
        )
        .await;

        // crypto_payments is created by another service; tolerate its absence.
        let crypto_payments = if self.table_exists("crypto_payments").await {
            fetch_json(
                "SELECT COALESCE(jsonb_agg(to_jsonb(cp) ORDER BY cp.created_at), '[]'::jsonb) \
                 FROM crypto_payments cp WHERE cp.user_id = $1"
                    .to_string(),
            )
            .await
        } else {
            serde_json::json!([])
        };

        let audit_events = fetch_json(
            "SELECT COALESCE(jsonb_agg(to_jsonb(al) ORDER BY al.occurred_at), '[]'::jsonb) \
             FROM audit_log al WHERE al.actor_user_id = $1 OR al.target_user_id = $1"
                .to_string(),
        )
        .await;

        serde_json::json!({
            "subscription_events": subscription_events,
            "crypto_payments": crypto_payments,
            "audit_events": audit_events,
        })
    }

    async fn table_exists(&self, name: &str) -> bool {
        let reg: Result<Option<String>, _> = sqlx::query_scalar("SELECT to_regclass($1)::text")
            .bind(format!("public.{name}"))
            .fetch_one(&self.pool)
            .await;
        matches!(reg, Ok(Some(_)))
    }

    /// Append a row to `subscription_events`. Best-effort: a failure here is
    /// logged but never fails the tier change itself, since these events feed
    /// analytics, not billing.
    async fn record_subscription_event(
        &self,
        user_id: Uuid,
        email: &str,
        from_tier: i32,
        to_tier: i32,
        event_type: &str,
        source: &str,
        billing_period: Option<&str>,
    ) {
        let result = sqlx::query(
            "INSERT INTO subscription_events \
                (user_id, user_email, event_type, from_tier, to_tier, billing_period, source, occurred_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())",
        )
        .bind(user_id)
        .bind(email)
        .bind(event_type)
        .bind(from_tier)
        .bind(to_tier)
        .bind(billing_period)
        .bind(source)
        .execute(&self.pool)
        .await;
        if let Err(err) = result {
            tracing::warn!(
                event_type,
                source,
                "failed to record subscription_event: {}",
                err
            );
        }

        // Mirror into the compliance audit log. The actor here is the system /
        // payment provider (no HTTP user), so the affected user is the target.
        // This gives AML/payments review a single place to see tier movements
        // alongside admin/auth/credential events.
        let event = crate::audit::AuditEvent::new(
            crate::audit::Actor::default(),
            crate::audit::category::SUBSCRIPTION,
            format!("subscription_{event_type}"),
        )
        .target_user(user_id)
        .target("user", user_id.to_string(), Some(email.to_string()))
        .metadata(serde_json::json!({
            "from_tier": from_tier,
            "to_tier": to_tier,
            "source": source,
            "billing_period": billing_period,
        }));
        crate::audit::record(&self.pool, event).await;
    }

    /// Record a subscription audit event that doesn't change the tier (e.g.
    /// `payment_failed`), looking the user up by email. Best-effort.
    pub async fn record_subscription_event_public(
        &self,
        email: &str,
        event_type: &str,
        source: &str,
    ) {
        if let Ok(Some(user)) = self.fetch_user_by_email(email).await {
            let tier = user.tier.as_i32();
            self.record_subscription_event(user.id, email, tier, tier, event_type, source, None)
                .await;
        }
    }

    pub async fn set_subscription_tier_by_email(
        &self,
        email: &str,
        tier: i32,
        source: &str,
        billing_period: Option<&str>,
    ) -> Result<bool, AuthError> {
        let user = match self.fetch_user_by_email(email).await? {
            Some(user) => user,
            None => return Ok(false),
        };
        if is_admin_user(&user) {
            return Err(AuthError::Validation(
                "Admin users cannot be repriced via subscriptions".into(),
            ));
        }
        let from_tier = user.tier.as_i32();
        let now = Utc::now();
        // Only manual-renewal grants (crypto on-chain, Asaas PIX/boleto) get a
        // local expiry. Recurring card MoRs (Stripe/Paddle) keep the subscription
        // alive via webhooks and would be wrongly downgraded if we stamped a hard
        // expiry on them; downgrades to free clear any prior expiry/source.
        let expires_at: Option<DateTime<Utc>> = if tier > 0 && is_expiring_source(source) {
            Some(now + crypto_tier_duration(billing_period))
        } else {
            None
        };
        let stored_source: Option<&str> = if tier > 0 { Some(source) } else { None };
        sqlx::query(
            "UPDATE users SET tier = $1, is_active = TRUE, subscription_source = $2, subscription_expires_at = $3, updated_at = $4 WHERE id = $5",
        )
            .bind(tier)
            .bind(stored_source)
            .bind(expires_at)
            .bind(now)
            .bind(user.id)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if !(from_tier == 0 && tier == 0) {
            let event_type = classify_tier_transition(from_tier, tier);
            self.record_subscription_event(
                user.id,
                email,
                from_tier,
                tier,
                event_type,
                source,
                billing_period,
            )
            .await;
        }
        Ok(true)
    }

    /// Redeem the BloFin sponsorship promo: one month of Pro, once per BloFin
    /// account. The caller has already verified the key against BloFin and
    /// resolved `blofin_uid`; this method owns the entitlement arithmetic.
    ///
    /// The rule, and why each branch exists:
    ///
    /// - **tier 0** (free / lapsed): grant Pro for 30 days starting now.
    /// - **tier == Pro on an expiring source** (the free trial, or a manual
    ///   crypto month): *extend* — `existing_expiry + 30d`. This is the case the
    ///   promo has to "add to the free trial": a 14-day trial redeemed on day 1
    ///   becomes 44 days, not 30. Note every other grant path in this file
    ///   resets expiry from `now`, which would silently *shorten* a fresh trial.
    /// - **anything else** (card autopay, or a tier above Pro): **bank it**.
    ///   Card MoRs own their own renewal — we hold no subscription id and cannot
    ///   push out their billing date — and someone on Advanced would be
    ///   *downgraded* by being handed Pro. The month is stored unapplied and
    ///   granted by [`Self::apply_pending_blofin_credits`] when they lapse.
    ///
    /// Uniqueness is enforced by the table (`user_id` PK, `blofin_uid` UNIQUE);
    /// a race on either collapses to `AlreadyExists` rather than a double grant.
    pub async fn redeem_blofin_promo(
        &self,
        token: &str,
        blofin_uid: &str,
        referral_verified: bool,
    ) -> Result<BlofinPromoOutcome, AuthError> {
        let current = self.get_current_user(token).await?;
        let email = current.email.clone();
        let user = self
            .fetch_user_by_email(&email)
            .await?
            .ok_or(AuthError::NotFound)?;
        if is_admin_user(&user) {
            return Err(AuthError::Validation(
                "Admin accounts cannot redeem promos".into(),
            ));
        }

        let blofin_uid = blofin_uid.trim();
        if blofin_uid.is_empty() {
            return Err(AuthError::Validation("BloFin account id missing".into()));
        }

        // Read the live entitlement rather than trusting the token's tier claim.
        let (tier, source, expires_at) = self.subscription_state(user.id).await?;

        let now = Utc::now();
        let extends_now = tier == 0
            || (tier == BLOFIN_PROMO_TIER
                && source.as_deref().map(is_expiring_source).unwrap_or(false));

        let new_expiry = if extends_now {
            // Never let the promo shorten an entitlement: start from whichever
            // is later, the existing expiry or now.
            let base = expires_at.filter(|at| *at > now).unwrap_or(now);
            Some(base + Duration::days(BLOFIN_PROMO_DAYS))
        } else {
            None
        };

        let insert = sqlx::query(
            r#"
            INSERT INTO blofin_promo_redemptions
                (user_id, email, blofin_uid, referral_verified, credit_days, credit_tier, applied_at, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(user.id)
        .bind(&email)
        .bind(blofin_uid)
        .bind(referral_verified)
        .bind(BLOFIN_PROMO_DAYS as i32)
        .bind(BLOFIN_PROMO_TIER)
        .bind(new_expiry.map(|_| now))
        .bind(now)
        .execute(&self.pool)
        .await;
        match insert {
            Ok(_) => {}
            Err(err) if is_unique_violation(&err) => {
                // Either this user already redeemed, or this BloFin account was
                // already used by someone else. Don't leak which.
                return Err(AuthError::AlreadyExists(
                    "This BloFin account has already been used for the free month".into(),
                ));
            }
            Err(err) => return Err(AuthError::Database(err.to_string())),
        }

        let Some(new_expiry) = new_expiry else {
            tracing::info!(
                user_id = %user.id,
                tier,
                source = source.as_deref().unwrap_or("none"),
                "blofin promo: banked a month of Pro; applies when the current plan lapses"
            );
            return Ok(BlofinPromoOutcome {
                granted: false,
                tier: BLOFIN_PROMO_TIER,
                days: BLOFIN_PROMO_DAYS,
                expires_at: None,
                referral_verified,
            });
        };

        sqlx::query(
            "UPDATE users SET tier = $1, is_active = TRUE, subscription_source = $2, subscription_expires_at = $3, updated_at = $4 WHERE id = $5",
        )
        .bind(BLOFIN_PROMO_TIER)
        .bind(BLOFIN_PROMO_SUBSCRIPTION_SOURCE)
        .bind(new_expiry)
        .bind(now)
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        self.record_subscription_event(
            user.id,
            &email,
            tier,
            BLOFIN_PROMO_TIER,
            if tier == 0 { "upgrade" } else { "extend" },
            BLOFIN_PROMO_SUBSCRIPTION_SOURCE,
            None,
        )
        .await;

        Ok(BlofinPromoOutcome {
            granted: true,
            tier: BLOFIN_PROMO_TIER,
            days: BLOFIN_PROMO_DAYS,
            expires_at: Some(new_expiry),
            referral_verified,
        })
    }

    /// Current entitlement as stored, independent of any cached token claim.
    async fn subscription_state(
        &self,
        user_id: Uuid,
    ) -> Result<(i32, Option<String>, Option<DateTime<Utc>>), AuthError> {
        sqlx::query_as::<_, (i32, Option<String>, Option<DateTime<Utc>>)>(
            "SELECT tier, subscription_source, subscription_expires_at FROM users WHERE id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .ok_or(AuthError::NotFound)
    }

    /// Read a user's promo state for the UI.
    pub async fn blofin_promo_status(&self, token: &str) -> Result<BlofinPromoStatus, AuthError> {
        let current = self.get_current_user(token).await?;
        let row = sqlx::query_as::<_, (bool, Option<DateTime<Utc>>)>(
            r#"
            SELECT (r.applied_at IS NOT NULL) AS applied, u.subscription_expires_at
            FROM blofin_promo_redemptions r
            JOIN users u ON u.id = r.user_id
            WHERE lower(r.email) = lower($1)
            "#,
        )
        .bind(&current.email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        Ok(match row {
            None => BlofinPromoStatus {
                redeemed: false,
                banked: false,
                expires_at: None,
            },
            Some((applied, expires_at)) => BlofinPromoStatus {
                redeemed: true,
                banked: !applied,
                expires_at: if applied { expires_at } else { None },
            },
        })
    }

    /// Grant any BANKED BloFin month to users who have since lapsed to free.
    ///
    /// This is the single hook that makes "bank it and apply when their plan
    /// ends" work across *every* downgrade path — the expiry sweep, a Paddle
    /// cancellation webhook, dunning — without touching any of them: they all
    /// converge on `tier = 0`, and this pass picks up from there. Refunds and
    /// chargebacks land on tier 0 too, which is intended: a user who charged
    /// back still keeps the sponsored month they legitimately earned.
    ///
    /// Idempotent: `applied_at` is stamped in the same statement that grants the
    /// tier, and the `WHERE applied_at IS NULL` guard means a second pass is a
    /// no-op. Returns `(email, tier)` so the caller can mirror to the bot.
    pub async fn apply_pending_blofin_credits(&self) -> Result<Vec<(String, i32)>, AuthError> {
        let now = Utc::now();
        let expires_at = now + Duration::days(BLOFIN_PROMO_DAYS);
        let admin_code = admin_role_code();

        let rows = sqlx::query_as::<_, (Uuid, Option<String>, i32)>(
            r#"
            WITH claimable AS (
                SELECT r.user_id, u.email, u.tier AS prev_tier
                FROM blofin_promo_redemptions r
                JOIN users u ON u.id = r.user_id
                WHERE r.applied_at IS NULL
                  AND u.tier = 0
                  AND NOT (u.roles @> ARRAY[$4]::TEXT[])
            ), granted AS (
                UPDATE users u
                SET tier = $1,
                    is_active = TRUE,
                    subscription_source = $2,
                    subscription_expires_at = $3,
                    updated_at = $5
                FROM claimable
                WHERE u.id = claimable.user_id
                RETURNING u.id, claimable.email, claimable.prev_tier
            )
            UPDATE blofin_promo_redemptions r
            SET applied_at = $5
            FROM granted
            WHERE r.user_id = granted.id
            RETURNING granted.id, granted.email, granted.prev_tier
            "#,
        )
        .bind(BLOFIN_PROMO_TIER)
        .bind(BLOFIN_PROMO_SUBSCRIPTION_SOURCE)
        .bind(expires_at)
        .bind(&admin_code)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let mut granted = Vec::with_capacity(rows.len());
        for (user_id, email, prev_tier) in rows {
            if let Some(email) = email.as_deref() {
                self.record_subscription_event(
                    user_id,
                    email,
                    prev_tier,
                    BLOFIN_PROMO_TIER,
                    "upgrade",
                    BLOFIN_PROMO_SUBSCRIPTION_SOURCE,
                    None,
                )
                .await;
                granted.push((email.to_string(), BLOFIN_PROMO_TIER));
            }
        }
        if !granted.is_empty() {
            tracing::info!(
                count = granted.len(),
                "blofin promo: released {} banked month(s) of Pro to lapsed accounts",
                granted.len()
            );
        }
        Ok(granted)
    }

    /// Downgrade to free any users whose expiring tier has lapsed past its
    /// expiry: the manual-renewal rails (none auto-charge) and the no-card free
    /// trial. See [`EXPIRING_SUBSCRIPTION_SOURCES`] for the exact set.
    /// Returns the affected `(email, previous_tier)` pairs so the caller can
    /// mirror the downgrade to the bot service. Idempotent and safe to run on a
    /// schedule: each row's source/expiry is cleared as it's downgraded, so it
    /// won't be picked up again. Admins are never repriced. The whole sweep
    /// runs in one statement; the `RETURNING old.tier` captures the prior tier
    /// for the subscription-event log.
    pub async fn expire_stale_crypto_tiers(&self) -> Result<Vec<(String, i32)>, AuthError> {
        let now = Utc::now();
        let admin_code = admin_role_code();
        // CTE snapshots the prior tier + source so RETURNING can expose them
        // (plain UPDATE...RETURNING would only see the post-update tier of 0).
        let rows = sqlx::query_as::<_, (Uuid, Option<String>, i32, Option<String>)>(
            r#"
            WITH lapsed AS (
                SELECT id, email, tier AS prev_tier, subscription_source AS prev_source
                FROM users
                WHERE subscription_source = ANY($3)
                  AND subscription_expires_at IS NOT NULL
                  AND subscription_expires_at < $1
                  AND tier > 0
                  AND NOT (roles @> ARRAY[$2]::TEXT[])
            )
            UPDATE users u
            SET tier = 0,
                subscription_source = NULL,
                subscription_expires_at = NULL,
                updated_at = $1
            FROM lapsed
            WHERE u.id = lapsed.id
            RETURNING u.id, lapsed.email, lapsed.prev_tier, lapsed.prev_source
            "#,
        )
        .bind(now)
        .bind(&admin_code)
        .bind(&EXPIRING_SUBSCRIPTION_SOURCES[..])
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let mut downgraded = Vec::with_capacity(rows.len());
        for (user_id, email, prev_tier, prev_source) in rows {
            if let Some(email) = email.as_deref() {
                // Preserve provenance in the event source: "crypto_expiry",
                // "asaas_expiry", "trial_expiry", ...
                let expiry_source =
                    format!("{}_expiry", prev_source.as_deref().unwrap_or("crypto"));
                self.record_subscription_event(
                    user_id,
                    email,
                    prev_tier,
                    0,
                    "cancel",
                    &expiry_source,
                    None,
                )
                .await;
                downgraded.push((email.to_string(), prev_tier));
            }
        }
        if !downgraded.is_empty() {
            tracing::info!(
                count = downgraded.len(),
                "manual-renewal tier expiry: downgraded {} lapsed subscription(s) to free",
                downgraded.len()
            );
        }
        Ok(downgraded)
    }

    /// One-time backfill: stamp `subscription_source='crypto'` and an expiry on
    /// paid accounts created BEFORE crypto expiry existed (tier > 0 but no
    /// source yet). The expiry is derived from each account's most recent
    /// confirmed crypto payment (`confirmed_at` + 30d/365d by billing period),
    /// so an account whose paid month already lapsed will be downgraded on the
    /// next sweep — which is the whole point. Admins are skipped. Idempotent:
    /// only touches rows with a NULL source, so re-running is safe. Returns the
    /// number of accounts stamped.
    pub async fn backfill_crypto_expiry(&self) -> Result<u64, AuthError> {
        let admin_code = admin_role_code();
        let result = sqlx::query(
            r#"
            WITH latest_crypto AS (
                SELECT DISTINCT ON (lower(user_email))
                    lower(user_email) AS email_lc,
                    billing_period,
                    confirmed_at
                FROM crypto_payments
                WHERE confirmed_at IS NOT NULL
                  AND user_email IS NOT NULL
                  AND user_email <> ''
                ORDER BY lower(user_email), confirmed_at DESC
            )
            UPDATE users u
            SET subscription_source = 'crypto',
                subscription_expires_at = lc.confirmed_at + (
                    CASE
                        WHEN lower(coalesce(lc.billing_period, '')) IN
                            ('annual', 'annual_installments', 'yearly', 'year')
                        THEN INTERVAL '365 days'
                        ELSE INTERVAL '30 days'
                    END
                ),
                updated_at = NOW()
            FROM latest_crypto lc
            WHERE lower(u.email) = lc.email_lc
              AND u.tier > 0
              AND u.subscription_source IS NULL
              AND NOT (u.roles @> ARRAY[$1]::TEXT[])
            "#,
        )
        .bind(&admin_code)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(result.rows_affected())
    }

    /// Mark a subscriber's account past-due with a grace window of `grace_days`.
    /// Access is NOT revoked yet — the dunning worker downgrades only after the
    /// deadline passes, giving Stripe's own retries time to recover the payment.
    /// Only sets the deadline if one isn't already pending (so repeated failed
    /// attempts don't keep pushing the deadline out). No-op for free/admin.
    pub async fn mark_subscription_past_due(
        &self,
        email: &str,
        grace_days: i64,
    ) -> Result<bool, AuthError> {
        let deadline = Utc::now() + Duration::days(grace_days.max(0));
        let result = sqlx::query(
            r#"
            UPDATE users
            SET dunning_deadline = $1, updated_at = NOW()
            WHERE email = $2
              AND tier > 0
              AND dunning_deadline IS NULL
              AND NOT (roles @> ARRAY[$3]::TEXT[])
            "#,
        )
        .bind(deadline)
        .bind(email)
        .bind(admin_role_code())
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }

    /// Clear a pending dunning state — called when a recurring payment succeeds.
    pub async fn clear_subscription_past_due(&self, email: &str) -> Result<(), AuthError> {
        sqlx::query("UPDATE users SET dunning_deadline = NULL, updated_at = NOW() WHERE email = $1 AND dunning_deadline IS NOT NULL")
            .bind(email)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    /// Downgrade to free any past-due account whose grace window has elapsed.
    /// Returns the affected `(email, previous_tier)` pairs for bot mirroring.
    /// Mirrors [`expire_stale_crypto_tiers`]; clears the deadline as it goes so
    /// rows aren't reprocessed. Admins are never repriced.
    pub async fn expire_past_due_subscriptions(&self) -> Result<Vec<(String, i32)>, AuthError> {
        let now = Utc::now();
        let admin_code = admin_role_code();
        let rows = sqlx::query_as::<_, (Uuid, Option<String>, i32)>(
            r#"
            WITH lapsed AS (
                SELECT id, email, tier AS prev_tier
                FROM users
                WHERE dunning_deadline IS NOT NULL
                  AND dunning_deadline < $1
                  AND tier > 0
                  AND NOT (roles @> ARRAY[$2]::TEXT[])
            )
            UPDATE users u
            SET tier = 0,
                dunning_deadline = NULL,
                subscription_source = NULL,
                subscription_expires_at = NULL,
                updated_at = $1
            FROM lapsed
            WHERE u.id = lapsed.id
            RETURNING u.id, lapsed.email, lapsed.prev_tier
            "#,
        )
        .bind(now)
        .bind(&admin_code)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let mut downgraded = Vec::with_capacity(rows.len());
        for (user_id, email, prev_tier) in rows {
            if let Some(email) = email.as_deref() {
                self.record_subscription_event(
                    user_id,
                    email,
                    prev_tier,
                    0,
                    "cancel",
                    "dunning_lapsed",
                    None,
                )
                .await;
                downgraded.push((email.to_string(), prev_tier));
            }
        }
        if !downgraded.is_empty() {
            tracing::info!(
                count = downgraded.len(),
                "dunning: downgraded {} past-due subscription(s) to free after grace window",
                downgraded.len()
            );
        }
        Ok(downgraded)
    }

    /// Revoke access (tier 0) while preserving the prior paid tier in
    /// `restore_tier`, so it can be reinstated if a chargeback is later won.
    /// Only stashes a positive prior tier, and never overwrites an existing
    /// pending stash (safe under repeat/duplicate dispute events). Admins are
    /// never repriced. Returns false if the user doesn't exist or is an admin.
    pub async fn revoke_tier_preserving_restore(&self, email: &str) -> Result<bool, AuthError> {
        let user = match self.fetch_user_by_email(email).await? {
            Some(user) => user,
            None => return Ok(false),
        };
        if is_admin_user(&user) {
            return Ok(false);
        }
        let from_tier = user.tier.as_i32();
        let now = Utc::now();
        sqlx::query(
            "UPDATE users SET \
                restore_tier = CASE WHEN tier > 0 AND restore_tier IS NULL THEN tier ELSE restore_tier END, \
                tier = 0, is_active = TRUE, updated_at = $1 \
             WHERE id = $2",
        )
        .bind(now)
        .bind(user.id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        if from_tier > 0 {
            self.record_subscription_event(user.id, email, from_tier, 0, "cancel", "dispute", None)
                .await;
        }
        Ok(true)
    }

    /// Reinstate the tier stashed by `revoke_tier_preserving_restore` (e.g. on
    /// a won chargeback) and clear the stash. Returns the restored tier, or
    /// None if nothing was pending.
    pub async fn restore_tier_after_dispute(&self, email: &str) -> Result<Option<i32>, AuthError> {
        let user = match self.fetch_user_by_email(email).await? {
            Some(user) => user,
            None => return Ok(None),
        };
        if is_admin_user(&user) {
            return Ok(None);
        }
        let now = Utc::now();
        let row = sqlx::query(
            "UPDATE users SET tier = restore_tier, restore_tier = NULL, is_active = TRUE, updated_at = $1 \
             WHERE id = $2 AND restore_tier IS NOT NULL RETURNING tier",
        )
        .bind(now)
        .bind(user.id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        let restored = row.map(|r| r.get::<i32, _>("tier"));
        if let Some(tier) = restored {
            self.record_subscription_event(user.id, email, 0, tier, "reactivate", "dispute", None)
                .await;
        }
        Ok(restored)
    }

    pub async fn list_users_for_mirror(&self) -> Result<Vec<UserMirrorRecord>, AuthError> {
        let rows = sqlx::query(
            r#"
            SELECT
                username,
                email,
                tier,
                roles,
                is_active,
                email_verified,
                two_factor_enabled,
                last_login_at,
                last_login_ip,
                last_machine_fingerprint,
                terms_accepted,
                privacy_accepted,
                risk_acknowledged,
                terms_version,
                privacy_version,
                consent_language,
                consented_at,
                consent_ip,
                consent_user_agent
            FROM users
            ORDER BY created_at DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let mut users = Vec::new();
        for row in rows {
            let username: String = row.get("username");
            let email: Option<String> = row.try_get("email").ok();
            let email = email.unwrap_or_default().trim().to_lowercase();
            if email.is_empty() {
                continue;
            }
            users.push(UserMirrorRecord {
                username,
                email,
                tier: row.try_get::<i32, _>("tier").unwrap_or_default(),
                roles: normalize_roles(row.try_get::<Vec<String>, _>("roles").ok()),
                is_active: row.try_get::<bool, _>("is_active").unwrap_or(true),
                email_verified: row.try_get::<bool, _>("email_verified").unwrap_or(false),
                two_factor_enabled: row
                    .try_get::<bool, _>("two_factor_enabled")
                    .unwrap_or(false),
                last_login_at: row.try_get("last_login_at").ok(),
                last_login_ip: row.try_get("last_login_ip").ok(),
                last_machine_fingerprint: row.try_get("last_machine_fingerprint").ok(),
                terms_accepted: row.try_get("terms_accepted").unwrap_or(false),
                privacy_accepted: row.try_get("privacy_accepted").unwrap_or(false),
                risk_acknowledged: row.try_get("risk_acknowledged").unwrap_or(false),
                terms_version: row.try_get("terms_version").ok(),
                privacy_version: row.try_get("privacy_version").ok(),
                consent_language: row.try_get("consent_language").ok(),
                consented_at: row.try_get("consented_at").ok(),
                consent_ip: row.try_get("consent_ip").ok(),
                consent_user_agent: row.try_get("consent_user_agent").ok(),
            });
        }
        Ok(users)
    }

    pub async fn list_pending_admin_login_approvals(
        &self,
    ) -> Result<Vec<AdminLoginApproval>, AuthError> {
        let rows = sqlx::query(
            r#"
            SELECT request_id, target_admin_id, target_username, target_email, ip,
                   machine_fingerprint, status, created_at, expires_at, approved_by, approved_at
            FROM admin_login_approval_requests
            WHERE status = 'pending' AND expires_at > NOW()
            ORDER BY created_at DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let mut approvals = Vec::new();
        for row in rows {
            approvals.push(AdminLoginApproval {
                request_id: row.get("request_id"),
                target_admin_id: row.get("target_admin_id"),
                target_username: row.try_get("target_username").unwrap_or_default(),
                target_email: row.try_get("target_email").unwrap_or_default(),
                ip: row.try_get("ip").ok(),
                machine_fingerprint: row.try_get("machine_fingerprint").ok(),
                status: row
                    .try_get("status")
                    .unwrap_or_else(|_| "pending".to_string()),
                created_at: row.get("created_at"),
                expires_at: row.get("expires_at"),
                approved_by: row.try_get("approved_by").ok(),
                approved_at: row.try_get("approved_at").ok(),
            });
        }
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
        let updated = sqlx::query(
            "UPDATE admin_login_approval_requests SET status = 'approved', approved_by = $1, approved_at = $2 WHERE request_id = $3",
        )
        .bind(approver_admin_id)
        .bind(approved_at)
        .bind(request_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        if updated.rows_affected() == 0 {
            return Err(AuthError::NotFound);
        }
        Ok(())
    }

    async fn fetch_user(&self, username: &str) -> Result<Option<UserRecord>, AuthError> {
        let username = username.trim();
        if username.is_empty() {
            return Ok(None);
        }
        let row = sqlx::query(
            r#"
            SELECT id, username, email, password_hash, tier, roles, is_active, email_verified,
                   confirmation_token, password_reset_token_hash, password_reset_sent_at,
                   password_reset_expires_at, access_tokens_invalid_before, two_factor_enabled,
                   email_two_factor_enabled, totp_enabled, two_factor_secret, last_login_ip, last_machine_fingerprint,
                   terms_accepted, privacy_accepted, risk_acknowledged, terms_version,
                   privacy_version, consent_language, consent_ip, consent_user_agent
            FROM users
            WHERE username = $1
            "#,
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(row.map(user_record_from_row))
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
        sqlx::query(
            r#"
            INSERT INTO auth_sessions (
                token, username, user_id, token_hash, expires_at, revoked_at,
                rotated_from_jti, created_at, last_seen_at
            ) VALUES ($1, $2, $3, $4, $5, NULL, $6, $7, $7)
            ON CONFLICT (token) DO UPDATE
            SET username = EXCLUDED.username,
                user_id = EXCLUDED.user_id,
                token_hash = EXCLUDED.token_hash,
                expires_at = EXCLUDED.expires_at,
                revoked_at = NULL,
                rotated_from_jti = EXCLUDED.rotated_from_jti,
                created_at = EXCLUDED.created_at,
                last_seen_at = EXCLUDED.last_seen_at
            "#,
        )
        .bind(&claims.jti)
        .bind(&user.username)
        .bind(user.id)
        .bind(token_hash)
        .bind(expires_at)
        .bind(rotated_from_jti.map(|value| value.to_string()))
        .bind(now)
        .execute(&self.pool)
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
        let parsed_user_id =
            Uuid::parse_str(&claims.sub).map_err(|_| AuthError::InvalidCredentials)?;
        let row = sqlx::query(
            "SELECT username, user_id, token_hash, expires_at, revoked_at FROM auth_sessions WHERE token = $1",
        )
        .bind(&claims.jti)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .ok_or(AuthError::InvalidCredentials)?;

        let username: String = row.get("username");
        let user_id: Uuid = row.get("user_id");
        let stored_hash: String = row.get("token_hash");
        let expires_at: DateTime<Utc> = row.get("expires_at");
        let revoked_at: Option<DateTime<Utc>> = row.try_get("revoked_at").ok();

        if revoked_at.is_some()
            || expires_at <= Utc::now()
            || username != claims.username
            || user_id != parsed_user_id
            || stored_hash != token_hash
        {
            return Err(AuthError::InvalidCredentials);
        }

        sqlx::query("UPDATE auth_sessions SET last_seen_at = $1 WHERE token = $2")
            .bind(Utc::now())
            .bind(&claims.jti)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    fn assert_access_token_active(
        &self,
        claims: &Claims,
        user: &UserRecord,
    ) -> Result<(), AuthError> {
        if let Some(invalidated_before) = user.access_tokens_invalid_before {
            let issued_at =
                DateTime::from_timestamp(claims.iat, 0).ok_or(AuthError::InvalidCredentials)?;
            if issued_at <= invalidated_before {
                return Err(AuthError::InvalidCredentials);
            }
        }
        Ok(())
    }

    async fn revoke_refresh_session_by_jti(&self, token_id: &str) -> Result<(), AuthError> {
        let now = Utc::now();
        sqlx::query("UPDATE auth_sessions SET revoked_at = $1, last_seen_at = $1 WHERE token = $2")
            .bind(now)
            .bind(token_id)
            .execute(&self.pool)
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

    async fn invalidate_access_tokens_for_token(
        &self,
        access_token: &str,
    ) -> Result<(), AuthError> {
        let claims = match validate_access_token(access_token) {
            Ok(claims) => claims,
            Err(_) => return Ok(()),
        };
        let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AuthError::InvalidCredentials)?;
        let now = Utc::now();
        sqlx::query(
            "UPDATE users SET access_tokens_invalid_before = $1, updated_at = $1 WHERE id = $2",
        )
        .bind(now)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    async fn fetch_user_by_email(&self, email: &str) -> Result<Option<UserRecord>, AuthError> {
        let email = email.trim().to_lowercase();
        if email.is_empty() {
            return Ok(None);
        }
        let row = sqlx::query(
            r#"
            SELECT id, username, email, password_hash, tier, roles, is_active, email_verified,
                   confirmation_token, password_reset_token_hash, password_reset_sent_at,
                   password_reset_expires_at, access_tokens_invalid_before, two_factor_enabled,
                   email_two_factor_enabled, totp_enabled, two_factor_secret, last_login_ip, last_machine_fingerprint,
                   terms_accepted, privacy_accepted, risk_acknowledged, terms_version,
                   privacy_version, consent_language, consent_ip, consent_user_agent
            FROM users
            WHERE email = $1
            "#,
        )
        .bind(&email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(row.map(user_record_from_row))
    }

    async fn fetch_user_for_admin(
        &self,
        current_email: Option<&str>,
        current_username: Option<&str>,
    ) -> Result<Option<UserRecord>, AuthError> {
        if let Some(email) = current_email
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            if let Some(user) = self.fetch_user_by_email(email).await? {
                return Ok(Some(user));
            }
        }
        if let Some(username) = current_username
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            return self.fetch_user(username).await;
        }
        Ok(None)
    }

    async fn email_exists(&self, email: &str) -> Result<bool, AuthError> {
        let row = sqlx::query("SELECT 1 FROM users WHERE email = $1")
            .bind(email)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(row.is_some())
    }

    async fn trial_exists(&self, user_id: Uuid) -> Result<bool, AuthError> {
        let row = sqlx::query("SELECT 1 FROM user_trials WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(row.is_some())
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
        let code_hash =
            hash(code.clone(), DEFAULT_COST).map_err(|e| AuthError::Validation(e.to_string()))?;
        let now = Utc::now();
        let expires_at = now + Duration::minutes(10);

        tracing::warn!(
            user_id = %user.id,
            username = %user.username,
            email = %user.email,
            challenge_id = %challenge_id,
            reason = %reason,
            ip = ?client_ip,
            machine_fingerprint = ?machine_fingerprint,
            otp_code = %code,
            expires_at = %expires_at,
            "issuing email 2FA challenge"
        );

        sqlx::query(
            r#"
            INSERT INTO user_2fa_challenges (
                user_id, challenge_id, code_hash, expires_at, consumed, ip,
                machine_fingerprint, reason, created_at
            ) VALUES ($1, $2, $3, $4, FALSE, $5, $6, $7, $8)
            "#,
        )
        .bind(user.id)
        .bind(challenge_id)
        .bind(code_hash)
        .bind(expires_at)
        .bind(client_ip.map(|v| v.to_string()))
        .bind(machine_fingerprint.map(|v| v.to_string()))
        .bind(reason)
        .bind(now)
        .execute(&self.pool)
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
        let rows = sqlx::query(
            r#"
            SELECT challenge_id, code_hash, expires_at, consumed, ip, machine_fingerprint
            FROM user_2fa_challenges
            WHERE user_id = $1
              AND consumed = FALSE
              AND expires_at > $2
            ORDER BY created_at DESC
            LIMIT 10
            "#,
        )
        .bind(user_id)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        tracing::warn!(
            user_id = %user_id,
            provided_otp = %otp_code,
            ip = ?client_ip,
            machine_fingerprint = ?machine_fingerprint,
            candidate_count = rows.len(),
            "verifying email 2FA challenge"
        );

        for row in rows {
            let challenge_id: Uuid = row.get("challenge_id");
            let code_hash: String = row.get("code_hash");
            let expires_at: DateTime<Utc> = row.get("expires_at");
            let consumed: bool = row.try_get("consumed").unwrap_or(false);
            let stored_ip: Option<String> = row.try_get("ip").ok();
            let stored_fp: Option<String> = row.try_get("machine_fingerprint").ok();

            if consumed || expires_at < now {
                tracing::warn!(
                    user_id = %user_id,
                    challenge_id = %challenge_id,
                    consumed = consumed,
                    expires_at = %expires_at,
                    "skipping expired or consumed 2FA challenge"
                );
                continue;
            }
            if let Some(ip) = client_ip {
                if let Some(stored) = stored_ip.as_deref() {
                    if stored != ip {
                        tracing::warn!(
                            user_id = %user_id,
                            challenge_id = %challenge_id,
                            provided_ip = %ip,
                            stored_ip = %stored,
                            "skipping 2FA challenge due to IP mismatch"
                        );
                        continue;
                    }
                }
            }
            if let Some(fp) = machine_fingerprint {
                if let Some(stored) = stored_fp.as_deref() {
                    if stored != fp {
                        tracing::warn!(
                            user_id = %user_id,
                            challenge_id = %challenge_id,
                            provided_machine_fingerprint = %fp,
                            stored_machine_fingerprint = %stored,
                            "skipping 2FA challenge due to machine fingerprint mismatch"
                        );
                        continue;
                    }
                }
            }
            let matches =
                verify(otp_code, &code_hash).map_err(|e| AuthError::Validation(e.to_string()))?;
            tracing::warn!(
                user_id = %user_id,
                challenge_id = %challenge_id,
                matches = matches,
                expires_at = %expires_at,
                stored_ip = ?stored_ip,
                stored_machine_fingerprint = ?stored_fp,
                "checked 2FA challenge candidate"
            );
            if matches {
                sqlx::query(
                    "UPDATE user_2fa_challenges SET consumed = TRUE WHERE user_id = $1 AND challenge_id = $2",
                )
                .bind(user_id)
                .bind(challenge_id)
                .execute(&self.pool)
                .await
                .map_err(|e| AuthError::Database(e.to_string()))?;
                tracing::warn!(
                    user_id = %user_id,
                    challenge_id = %challenge_id,
                    "2FA challenge accepted and consumed"
                );
                return Ok(true);
            }
        }
        tracing::warn!(
            user_id = %user_id,
            provided_otp = %otp_code,
            ip = ?client_ip,
            machine_fingerprint = ?machine_fingerprint,
            "2FA verification failed for all challenge candidates"
        );
        Ok(false)
    }

    fn verify_totp_code(&self, user: &UserRecord, code: &str) -> Result<bool, AuthError> {
        verify_totp_secret(user.two_factor_secret.as_deref(), code)
    }

    async fn enforce_admin_login_approval(
        &self,
        user: &UserRecord,
        client_ip: Option<&str>,
        machine_fingerprint: Option<&str>,
    ) -> Result<Option<Uuid>, AuthError> {
        let now = Utc::now();
        let rows = sqlx::query(
            r#"
            SELECT request_id, ip, machine_fingerprint, status, expires_at
            FROM admin_login_approval_requests
            WHERE target_admin_id = $1
              AND status IN ('pending', 'approved')
              AND expires_at > $2
            ORDER BY created_at DESC
            LIMIT 10
            "#,
        )
        .bind(user.id)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let ip = client_ip.map(|value| value.to_string());
        let fp = machine_fingerprint.map(|value| value.to_string());
        let mut has_pending = false;

        for row in rows {
            let request_id: Uuid = row.get("request_id");
            let stored_ip: Option<String> = row.try_get("ip").ok();
            let stored_fp: Option<String> = row.try_get("machine_fingerprint").ok();
            let status: String = row
                .try_get("status")
                .unwrap_or_else(|_| "pending".to_string());
            let expires_at: DateTime<Utc> = row.get("expires_at");
            if stored_ip != ip || stored_fp != fp || expires_at <= now {
                continue;
            }
            match status.as_str() {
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

        sqlx::query(
            r#"
            INSERT INTO admin_login_approval_requests (
                request_id, target_admin_id, target_username, target_email, ip,
                machine_fingerprint, status, created_at, expires_at, approved_by,
                approved_at, notified_at
            ) VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9, NULL,
                NULL, $8
            )
            "#,
        )
        .bind(request_id)
        .bind(user.id)
        .bind(&user.username)
        .bind(&user.email)
        .bind(ip.clone())
        .bind(machine_fingerprint.clone())
        .bind(&status)
        .bind(now)
        .bind(expires_at)
        .execute(&self.pool)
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
        let rows = sqlx::query("SELECT email FROM users WHERE id <> $1 AND $2 = ANY(roles)")
            .bind(blocked_admin_id)
            .bind(admin_role_code())
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;

        let mut emails = Vec::new();
        for row in rows {
            let email: Option<String> = row.try_get("email").ok();
            let normalized_email = email.unwrap_or_default().trim().to_lowercase();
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
        let row = sqlx::query(
            r#"
            SELECT target_admin_id, target_username, target_email, ip, machine_fingerprint,
                   status, created_at, expires_at, approved_by, approved_at
            FROM admin_login_approval_requests
            WHERE request_id = $1
            "#,
        )
        .bind(request_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(AdminLoginApprovalRecord {
            request_id,
            target_admin_id: row.get("target_admin_id"),
            target_username: row.try_get("target_username").unwrap_or_default(),
            target_email: row.try_get("target_email").unwrap_or_default(),
            ip: row.try_get("ip").ok(),
            machine_fingerprint: row.try_get("machine_fingerprint").ok(),
            status: row
                .try_get("status")
                .unwrap_or_else(|_| "pending".to_string()),
            created_at: row.get("created_at"),
            expires_at: row.get("expires_at"),
            approved_by: row.try_get("approved_by").ok(),
            approved_at: row.try_get("approved_at").ok(),
        }))
    }

    async fn consume_admin_login_approval_request(
        &self,
        request_id: Uuid,
    ) -> Result<(), AuthError> {
        let updated = sqlx::query(
            "UPDATE admin_login_approval_requests SET status = 'consumed' WHERE request_id = $1",
        )
        .bind(request_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        if updated.rows_affected() == 0 {
            return Err(AuthError::NotFound);
        }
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

    async fn delete_user_by_id(&self, user_id: Uuid) -> Result<(), AuthError> {
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }
}

fn user_record_from_row(row: sqlx::postgres::PgRow) -> UserRecord {
    UserRecord {
        username: row.get("username"),
        id: row.get("id"),
        email: row.try_get("email").unwrap_or_default(),
        password_hash: row.get("password_hash"),
        tier: UserTier::from_i32(row.try_get::<i32, _>("tier").unwrap_or_default()),
        roles: normalize_roles(row.try_get::<Vec<String>, _>("roles").ok()),
        is_active: row.try_get("is_active").unwrap_or(true),
        confirmed: row.try_get("email_verified").unwrap_or(false),
        confirmation_token: row.try_get("confirmation_token").ok(),
        password_reset_token_hash: row.try_get("password_reset_token_hash").ok(),
        password_reset_sent_at: row.try_get("password_reset_sent_at").ok(),
        password_reset_expires_at: row.try_get("password_reset_expires_at").ok(),
        access_tokens_invalid_before: row.try_get("access_tokens_invalid_before").ok(),
        two_factor_enabled: row.try_get("two_factor_enabled").unwrap_or(false),
        email_two_factor_enabled: row.try_get("email_two_factor_enabled").unwrap_or(false),
        totp_enabled: row.try_get("totp_enabled").unwrap_or(false),
        two_factor_secret: row.try_get("two_factor_secret").ok(),
        last_login_ip: row.try_get("last_login_ip").ok(),
        last_machine_fingerprint: row.try_get("last_machine_fingerprint").ok(),
        terms_accepted: row.try_get("terms_accepted").unwrap_or(false),
        privacy_accepted: row.try_get("privacy_accepted").unwrap_or(false),
        risk_acknowledged: row.try_get("risk_acknowledged").unwrap_or(false),
        terms_version: row.try_get("terms_version").ok(),
        privacy_version: row.try_get("privacy_version").ok(),
        consent_language: row.try_get("consent_language").ok(),
        consent_ip: row.try_get("consent_ip").ok(),
        consent_user_agent: row.try_get("consent_user_agent").ok(),
    }
}

fn legacy_email_mfa_enabled(user: &UserRecord) -> bool {
    user.two_factor_enabled && !user.email_two_factor_enabled && !user.totp_enabled
}

fn effective_two_factor_enabled(user: &UserRecord) -> bool {
    user.email_two_factor_enabled || user.totp_enabled || legacy_email_mfa_enabled(user)
}

fn generate_totp_secret() -> String {
    let mut bytes = [0_u8; TOTP_SECRET_BYTES];
    rand::thread_rng().fill_bytes(&mut bytes);
    base32_encode(&bytes)
}

fn build_totp_otpauth_url(email: &str, username: &str, secret: &str) -> String {
    let issuer = "EpochalQuant";
    let account = if email.trim().is_empty() {
        username.trim()
    } else {
        email.trim()
    };
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits={}&period={}",
        urlencoding::encode(issuer),
        urlencoding::encode(account),
        secret,
        urlencoding::encode(issuer),
        TOTP_DIGITS,
        TOTP_PERIOD_SECONDS
    )
}

fn verify_totp_secret(secret: Option<&str>, code: &str) -> Result<bool, AuthError> {
    let secret = secret
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AuthError::Validation("Authenticator app is not configured.".to_string()))?;
    let normalized_code: String = code.chars().filter(|ch| ch.is_ascii_digit()).collect();
    if normalized_code.len() != TOTP_DIGITS as usize {
        return Ok(false);
    }
    let secret_bytes = base32_decode(secret)
        .ok_or_else(|| AuthError::Configuration("Stored TOTP secret is invalid.".to_string()))?;
    let step = Utc::now().timestamp().div_euclid(TOTP_PERIOD_SECONDS);
    for offset in [-1_i64, 0, 1] {
        if totp_at_step(&secret_bytes, step + offset)? == normalized_code {
            return Ok(true);
        }
    }
    Ok(false)
}

fn totp_at_step(secret: &[u8], step: i64) -> Result<String, AuthError> {
    let counter = step.max(0) as u64;
    let mut mac = Hmac::<Sha1>::new_from_slice(secret)
        .map_err(|e| AuthError::Configuration(format!("Invalid TOTP secret: {e}")))?;
    mac.update(&counter.to_be_bytes());
    let result = mac.finalize().into_bytes();
    let offset = (result[19] & 0x0f) as usize;
    let binary = ((u32::from(result[offset]) & 0x7f) << 24)
        | (u32::from(result[offset + 1]) << 16)
        | (u32::from(result[offset + 2]) << 8)
        | u32::from(result[offset + 3]);
    let otp = binary % 10_u32.pow(TOTP_DIGITS);
    Ok(format!("{otp:0width$}", width = TOTP_DIGITS as usize))
}

fn base32_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut output = String::new();
    let mut buffer = 0_u16;
    let mut bits_left = 0_u8;
    for &byte in bytes {
        buffer = (buffer << 8) | u16::from(byte);
        bits_left += 8;
        while bits_left >= 5 {
            let index = ((buffer >> (bits_left - 5)) & 0x1f) as usize;
            output.push(ALPHABET[index] as char);
            bits_left -= 5;
        }
    }
    if bits_left > 0 {
        let index = ((buffer << (5 - bits_left)) & 0x1f) as usize;
        output.push(ALPHABET[index] as char);
    }
    output
}

fn base32_decode(value: &str) -> Option<Vec<u8>> {
    let mut buffer = 0_u32;
    let mut bits_left = 0_u8;
    let mut output = Vec::new();
    for ch in value.chars() {
        if ch == '=' || ch.is_whitespace() {
            continue;
        }
        let upper = ch.to_ascii_uppercase();
        let digit = match upper {
            'A'..='Z' => upper as u8 - b'A',
            '2'..='7' => upper as u8 - b'2' + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | u32::from(digit);
        bits_left += 5;
        if bits_left >= 8 {
            output.push(((buffer >> (bits_left - 8)) & 0xff) as u8);
            bits_left -= 8;
        }
    }
    Some(output)
}

async fn initialize_auth_schema(pool: &PgPool) -> Result<(), AuthError> {
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pgcrypto")
        .execute(pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
    let _ = postgres::try_enable_pg_stat_statements(pool).await;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            username VARCHAR(255) UNIQUE NOT NULL,
            password_hash TEXT NOT NULL,
            email VARCHAR(255),
            tier INTEGER NOT NULL DEFAULT 0,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    for statement in [
        "ALTER TABLE users ALTER COLUMN password_hash TYPE TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS roles TEXT[] NOT NULL DEFAULT ARRAY['10001']::TEXT[]",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS is_active BOOLEAN NOT NULL DEFAULT TRUE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS email_verified BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS confirmation_token TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS password_reset_token_hash TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS password_reset_sent_at TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS password_reset_expires_at TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS access_tokens_invalid_before TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS two_factor_enabled BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS email_two_factor_enabled BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS totp_enabled BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS two_factor_secret TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS last_login_at TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS last_login_ip TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS last_machine_fingerprint TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS terms_accepted BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS privacy_accepted BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS risk_acknowledged BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS terms_version TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS privacy_version TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS consent_language TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS consented_at TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS consent_ip TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS consent_user_agent TEXT",
        // Tier to restore if a chargeback is later won. Set when a dispute
        // revokes access; cleared on restore. NULL when nothing is pending.
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS restore_tier INTEGER",
        // Payment source backing the current paid tier ("stripe", "paddle",
        // "crypto", "admin", ...). Used to decide lifecycle: recurring
        // providers manage their own expiry via webhooks; one-time crypto
        // payments expire locally via `subscription_expires_at`.
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_source TEXT",
        // When a one-time (crypto) paid tier lapses. NULL for recurring
        // providers and free users — only set for crypto grants. The crypto
        // tier-expiry worker downgrades rows past this instant.
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_expires_at TIMESTAMPTZ",
        // Dunning: when set, a recurring (Stripe) payment has failed and the
        // account is in its grace window. The dunning worker downgrades to free
        // once this instant passes; a successful payment clears it. NULL = the
        // subscription is in good standing.
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS dunning_deadline TIMESTAMPTZ",
        // GDPR: optional marketing-communications consent, separate from the
        // required terms/privacy/risk acknowledgements. NULL = never asked.
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS marketing_consent BOOLEAN",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS marketing_consent_at TIMESTAMPTZ",
        // GDPR right-to-erasure tombstone: set when a self-serve account deletion
        // anonymises the row. The row is kept (pseudonymised) so the immutable
        // AML audit trail that references this user_id stays resolvable.
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS anonymized_at TIMESTAMPTZ",
    ] {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
    }

    for statement in [
        "CREATE UNIQUE INDEX IF NOT EXISTS auth_users_email_unique ON users(email) WHERE email IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS auth_users_confirmation_token_unique ON users(confirmation_token) WHERE confirmation_token IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS auth_users_password_reset_token_hash_unique ON users(password_reset_token_hash) WHERE password_reset_token_hash IS NOT NULL",
        "CREATE INDEX IF NOT EXISTS auth_users_roles_idx ON users USING GIN (roles)",
        // Lets the tier-expiry worker scan only lapsing grants. Deliberately not
        // predicated on a source list: the worker sweeps every source in
        // EXPIRING_SUBSCRIPTION_SOURCES (crypto, Asaas, MercadoPago, dLocal,
        // NOWPayments, trial), and a source-specific partial index silently stops
        // covering the sweep the moment that list grows.
        "CREATE INDEX IF NOT EXISTS auth_users_subscription_expiry_idx ON users(subscription_expires_at) WHERE subscription_expires_at IS NOT NULL",
        // Superseded by auth_users_subscription_expiry_idx above, which covers a
        // strict superset of its rows.
        "DROP INDEX IF EXISTS auth_users_crypto_expiry_idx",
        // Lets the dunning worker scan only accounts in a grace window.
        "CREATE INDEX IF NOT EXISTS auth_users_dunning_idx ON users(dunning_deadline) WHERE dunning_deadline IS NOT NULL",
    ] {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
    }

    sqlx::query(
        r#"
        UPDATE users
        SET email_two_factor_enabled = TRUE
        WHERE two_factor_enabled = TRUE
          AND email_two_factor_enabled = FALSE
          AND totp_enabled = FALSE
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;
    sqlx::query(
        r#"
        UPDATE users
        SET two_factor_enabled = (email_two_factor_enabled OR totp_enabled)
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS auth_sessions (
            token TEXT PRIMARY KEY,
            username TEXT NOT NULL,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            token_hash TEXT NOT NULL,
            expires_at TIMESTAMPTZ NOT NULL,
            revoked_at TIMESTAMPTZ,
            rotated_from_jti TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;
    sqlx::query("CREATE INDEX IF NOT EXISTS auth_sessions_user_idx ON auth_sessions(user_id, created_at DESC)")
        .execute(pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS auth_sessions_active_user_idx ON auth_sessions(user_id, expires_at DESC) WHERE revoked_at IS NULL",
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS user_trials (
            user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            email TEXT NOT NULL,
            trial_tier TEXT NOT NULL,
            started_at TIMESTAMPTZ NOT NULL,
            ends_at TIMESTAMPTZ NOT NULL,
            created_at TIMESTAMPTZ NOT NULL,
            converted_at TIMESTAMPTZ,
            -- Salted SHA-256 of the client IP at trial-start. Used only to cap how
            -- many trials one network can farm; never the raw IP (GDPR minimization).
            -- NULL when the IP was unknown at grant time (older rows, or fail-open).
            signup_ip_hash TEXT
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    // Back-fill for databases created before signup_ip_hash existed.
    sqlx::query("ALTER TABLE user_trials ADD COLUMN IF NOT EXISTS signup_ip_hash TEXT")
        .execute(pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

    // Powers the per-IP trial cap: COUNT(*) WHERE signup_ip_hash = $1 AND
    // started_at > cutoff. Partial (skips the NULL/unknown-IP rows the cap ignores).
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS user_trials_ip_hash_idx ON user_trials(signup_ip_hash, started_at) WHERE signup_ip_hash IS NOT NULL",
    )
        .execute(pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

    // BloFin sponsorship promo: one free month of Pro per BloFin account.
    //
    // `blofin_uid` is UNIQUE — the dedupe key is the BloFin ACCOUNT, not our
    // user. Keying only on user_id would let one BloFin key mint a free month
    // from every throwaway signup. `user_id` is the PK, so one redemption per
    // EpochalQuant account too.
    //
    // `applied_at` NULL = the month is BANKED, not yet granted: the user already
    // had an entitlement we can't extend (card autopay owns its own renewal, or
    // they're above Pro already). `apply_pending_blofin_credits` grants it the
    // moment they lapse to free.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS blofin_promo_redemptions (
            user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            email TEXT NOT NULL,
            blofin_uid TEXT NOT NULL UNIQUE,
            referral_verified BOOLEAN NOT NULL DEFAULT FALSE,
            credit_days INTEGER NOT NULL,
            credit_tier INTEGER NOT NULL,
            applied_at TIMESTAMPTZ,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    // The credit sweep looks up unapplied credits; keep it off a seq scan.
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS blofin_promo_unapplied_idx ON blofin_promo_redemptions (user_id) WHERE applied_at IS NULL",
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS user_2fa_challenges (
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            challenge_id UUID NOT NULL,
            code_hash TEXT NOT NULL,
            expires_at TIMESTAMPTZ NOT NULL,
            consumed BOOLEAN NOT NULL DEFAULT FALSE,
            ip TEXT,
            machine_fingerprint TEXT,
            reason TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (user_id, challenge_id)
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS user_2fa_challenges_lookup_idx ON user_2fa_challenges(user_id, created_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS user_2fa_challenges_active_idx ON user_2fa_challenges(user_id, expires_at DESC, created_at DESC) WHERE consumed = FALSE",
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS admin_login_approval_requests (
            request_id UUID PRIMARY KEY,
            target_admin_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            target_username TEXT NOT NULL,
            target_email TEXT NOT NULL,
            ip TEXT,
            machine_fingerprint TEXT,
            status TEXT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL,
            expires_at TIMESTAMPTZ NOT NULL,
            approved_by UUID,
            approved_at TIMESTAMPTZ,
            notified_at TIMESTAMPTZ
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;
    for statement in [
        "CREATE INDEX IF NOT EXISTS admin_login_approval_target_idx ON admin_login_approval_requests(target_admin_id, created_at DESC)",
        "CREATE INDEX IF NOT EXISTS admin_login_approval_pending_idx ON admin_login_approval_requests(status, expires_at DESC)",
        "CREATE INDEX IF NOT EXISTS admin_login_approval_active_target_idx ON admin_login_approval_requests(target_admin_id, expires_at DESC, created_at DESC) WHERE status IN ('pending', 'approved')",
    ] {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
    }

    // Append-only log of every subscription/tier transition. This is the
    // source of truth for admin analytics (churn, new clients, lifetime,
    // retention) which cannot be reconstructed from the users table alone.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS subscription_events (
            id BIGSERIAL PRIMARY KEY,
            user_id UUID,
            user_email TEXT,
            event_type TEXT NOT NULL,
            from_tier INTEGER,
            to_tier INTEGER NOT NULL,
            billing_period TEXT,
            source TEXT NOT NULL,
            occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;
    for statement in [
        "CREATE INDEX IF NOT EXISTS subscription_events_user_idx ON subscription_events(user_id)",
        "CREATE INDEX IF NOT EXISTS subscription_events_occurred_idx ON subscription_events(occurred_at)",
        "CREATE INDEX IF NOT EXISTS subscription_events_to_tier_idx ON subscription_events(to_tier)",
        // Analytics counts churn/new-client events as
        // `WHERE event_type = '<kind>' AND occurred_at > <window>`; the bare
        // occurred_at index can't pre-filter event_type, so this composite
        // serves those windowed-by-type aggregates directly.
        "CREATE INDEX IF NOT EXISTS subscription_events_type_occurred_idx ON subscription_events(event_type, occurred_at DESC)",
    ] {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
    }

    backfill_subscription_events(pool).await?;

    // Append-only compliance audit log (auth/admin/payment/gdpr/credential
    // events). Kept deliberately separate from `subscription_events` so a single
    // table can answer "who did what, from where, when" for AML / GDPR / admin
    // security reviews. See COMPLIANCE_AUDIT_LOG_PLAN.md.
    crate::audit::initialize_audit_schema(pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;

    Ok(())
}

/// Seed `subscription_events` from existing data the first time the table is
/// created, so the analytics dashboard is not empty on day one. Runs only when
/// the log is empty. Cancels that happened *before* this log existed cannot be
/// reconstructed, so pre-launch churn/lifetime are approximate; everything
/// after go-live is exact.
async fn backfill_subscription_events(pool: &PgPool) -> Result<(), AuthError> {
    let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM subscription_events")
        .fetch_one(pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
    if existing > 0 {
        return Ok(());
    }

    // A signup event per existing user.
    sqlx::query(
        "INSERT INTO subscription_events (user_id, user_email, event_type, from_tier, to_tier, source, occurred_at) \
         SELECT id, email, 'signup', 0, 0, 'backfill', created_at FROM users",
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    // Real paid transitions from confirmed crypto payments (if that table
    // exists yet — it is created by a different service).
    let crypto_exists: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.crypto_payments')::text")
            .fetch_one(pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
    if crypto_exists.is_some() {
        sqlx::query(
            "INSERT INTO subscription_events (user_id, user_email, event_type, from_tier, to_tier, billing_period, source, occurred_at) \
             SELECT DISTINCT ON (user_id) user_id, user_email, 'subscribe', 0, \
                    CASE lower(tier_name) \
                        WHEN 'basic' THEN 1 WHEN 'pro' THEN 2 WHEN 'advanced' THEN 3 \
                        WHEN 'vip' THEN 4 WHEN 'fund' THEN 5 WHEN 'enterprise' THEN 6 ELSE 0 END, \
                    billing_period, 'crypto', COALESCE(confirmed_at, created_at) \
             FROM crypto_payments \
             WHERE status = 'Confirmed' AND user_id IS NOT NULL \
             ORDER BY user_id, COALESCE(confirmed_at, created_at) ASC",
        )
        .execute(pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
    }

    // Synthetic paid event for any currently-paying user not already covered
    // above, so the live active-payer count reconciles exactly.
    sqlx::query(
        "INSERT INTO subscription_events (user_id, user_email, event_type, from_tier, to_tier, source, occurred_at) \
         SELECT u.id, u.email, 'subscribe', 0, u.tier, 'backfill', u.updated_at \
         FROM users u \
         WHERE u.tier > 0 \
           AND NOT EXISTS (SELECT 1 FROM subscription_events se WHERE se.user_id = u.id AND se.to_tier > 0)",
    )
    .execute(pool)
    .await
    .map_err(|e| AuthError::Database(e.to_string()))?;

    Ok(())
}

/// Classify a tier change for the subscription event log. A 0→N move is always
/// recorded as `subscribe`; the analytics layer distinguishes first-time
/// subscribers from reactivations by whether the user had an earlier paid event.
/// How long a one-time crypto payment keeps a paid tier alive, by billing
/// period. Annual variants get a year; everything else (monthly, or an
/// unrecognized/absent period) defaults to a month.
fn crypto_tier_duration(billing_period: Option<&str>) -> Duration {
    match billing_period
        .map(|p| p.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("annual") | Some("annual_installments") | Some("yearly") | Some("year") => {
            Duration::days(365)
        }
        _ => Duration::days(30),
    }
}

/// Billing sources that grant a tier with a hard local expiry which lapses on
/// non-payment: manual-renewal rails that do NOT auto-charge, plus the no-card
/// free trial. Recurring card MoRs (`stripe`, `paddle`, `fastspring`) are absent
/// on purpose — they are kept alive by webhooks and would be wrongly downgraded
/// if we stamped a hard expiry on them.
///
/// This is the single list behind both the expiry stamp in
/// [`AuthService::set_subscription_tier_by_email`] and the sweep in
/// [`AuthService::expire_stale_crypto_tiers`]. They must agree: a source that is
/// stamped but not swept grants a paid tier permanently.
pub const EXPIRING_SUBSCRIPTION_SOURCES: [&str; 7] = [
    "crypto",
    "asaas",
    "mercadopago",
    "dlocal",
    "nowpayments",
    TRIAL_SUBSCRIPTION_SOURCE,
    BLOFIN_PROMO_SUBSCRIPTION_SOURCE,
];

/// Whether a billing source grants a tier with a hard local expiry that lapses
/// on non-payment. See [`EXPIRING_SUBSCRIPTION_SOURCES`].
fn is_expiring_source(source: &str) -> bool {
    let source = source.to_ascii_lowercase();
    EXPIRING_SUBSCRIPTION_SOURCES.contains(&source.as_str())
}

fn classify_tier_transition(from: i32, to: i32) -> &'static str {
    match (from, to) {
        (f, 0) if f > 0 => "cancel",
        (0, t) if t > 0 => "subscribe",
        (f, t) if t > f => "upgrade",
        (f, t) if t < f => "downgrade",
        _ => "renewal",
    }
}

fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23505"))
}

fn generate_jwt_tokens(
    user_id: Uuid,
    username: &str,
    tier: i32,
) -> Result<(String, String, i64), AuthError> {
    let access_key = read_access_private_key()?;
    let jwt_issuer = read_jwt_issuer()?;
    let jwt_audience = read_jwt_audience()?;
    let tier = UserTier::from_i32(tier);

    let now = Utc::now();
    let access_exp = now + Duration::minutes(15);
    let refresh_exp = now + Duration::days(30);
    let issued_at = now.timestamp();

    let access_claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        tier: tier.clone(),
        token_use: TokenUse::Access,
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
        token_use: TokenUse::Refresh,
        exp: refresh_exp.timestamp(),
        nbf: issued_at,
        iat: issued_at,
        jti: Uuid::new_v4().to_string(),
        iss: jwt_issuer,
        aud: jwt_audience,
    };

    let header = Header::new(Algorithm::EdDSA);
    let refresh_key = read_access_private_key()?;

    let access_token = encode(&header, &access_claims, &access_key)
        .map_err(|e| AuthError::Configuration(e.to_string()))?;
    let refresh_token = encode(&header, &refresh_claims, &refresh_key)
        .map_err(|e| AuthError::Configuration(e.to_string()))?;

    Ok((
        access_token,
        refresh_token,
        Duration::minutes(15).num_seconds(),
    ))
}

pub fn validate_jwt_token(token: &str) -> Result<Claims, AuthError> {
    let key = read_public_key()?;
    let jwt_issuer = read_jwt_issuer()?;
    let jwt_audience = read_jwt_audience()?;
    let mut validation = Validation::new(Algorithm::EdDSA);
    validation.set_issuer(&[jwt_issuer]);
    validation.set_audience(&[jwt_audience]);
    validation.leeway = 30;
    validation.validate_nbf = true;

    let token_data = decode::<Claims>(token, &key, &validation).map_err(|e| {
        tracing::error!(
            error = %e,
            "JWT decode failed; check JWT_ACCESS_SECRET / JWT_PUBLIC_SECRET / JWT_ISSUER / JWT_AUDIENCE env vars"
        );
        AuthError::InvalidCredentials
    })?;
    let now = Utc::now().timestamp();
    if token_data.claims.iat > now + 30 {
        tracing::error!(
            iat = token_data.claims.iat,
            now = now,
            "JWT iat is in the future beyond leeway; clock skew or generation bug"
        );
        return Err(AuthError::InvalidCredentials);
    }
    Ok(token_data.claims)
}

fn validate_refresh_token(token: &str) -> Result<Claims, AuthError> {
    let claims = validate_jwt_token(token)?;
    if claims.token_use != TokenUse::Refresh {
        return Err(AuthError::InvalidCredentials);
    }
    Ok(claims)
}

pub(crate) fn validate_access_token(token: &str) -> Result<Claims, AuthError> {
    let claims = validate_jwt_token(token)?;
    if claims.token_use != TokenUse::Access {
        return Err(AuthError::InvalidCredentials);
    }
    Ok(claims)
}

pub fn generate_public_token(
    user_id: Uuid,
    username: &str,
    tier: i32,
) -> Result<(String, i64), AuthError> {
    let key = read_access_private_key()?;
    let jwt_issuer = read_jwt_issuer()?;
    let jwt_audience = read_jwt_audience()?;
    let tier = UserTier::from_i32(tier);

    let now = Utc::now();
    let access_exp = now + Duration::minutes(15);
    let issued_at = now.timestamp();

    let claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        tier,
        token_use: TokenUse::Access,
        exp: access_exp.timestamp(),
        nbf: issued_at,
        iat: issued_at,
        jti: Uuid::new_v4().to_string(),
        iss: jwt_issuer,
        aud: jwt_audience,
    };

    let header = Header::new(Algorithm::EdDSA);
    let token =
        encode(&header, &claims, &key).map_err(|e| AuthError::Configuration(e.to_string()))?;
    Ok((token, Duration::minutes(15).num_seconds()))
}

fn read_access_private_key() -> Result<EncodingKey, AuthError> {
    let value = read_pem_env("JWT_ACCESS_SECRET").map_err(|_| {
        AuthError::Configuration("JWT_ACCESS_SECRET must be set as an Ed25519 private key".into())
    })?;

    if value.contains("BEGIN PRIVATE KEY") {
        return EncodingKey::from_ed_pem(value.as_bytes())
            .map_err(|e| AuthError::Configuration(format!("invalid JWT_ACCESS_SECRET PEM: {e}")));
    }
    if let Ok(der) = BASE64_STANDARD.decode(value.as_bytes()) {
        return Ok(EncodingKey::from_ed_der(&der));
    }
    Err(AuthError::Configuration(
        "JWT_ACCESS_SECRET must be a PEM private key or base64-encoded DER private key".into(),
    ))
}

fn read_public_key() -> Result<DecodingKey, AuthError> {
    let value = read_pem_env("JWT_PUBLIC_SECRET").map_err(|_| {
        AuthError::Configuration("JWT_PUBLIC_SECRET must be set as an Ed25519 public key".into())
    })?;

    if value.contains("BEGIN PUBLIC KEY") {
        return DecodingKey::from_ed_pem(value.as_bytes())
            .map_err(|e| AuthError::Configuration(format!("invalid JWT_PUBLIC_SECRET PEM: {e}")));
    }
    if let Ok(der) = BASE64_STANDARD.decode(value.as_bytes()) {
        return Ok(DecodingKey::from_ed_der(&der));
    }
    Err(AuthError::Configuration(
        "JWT_PUBLIC_SECRET must be a PEM public key or base64-encoded DER public key".into(),
    ))
}

fn read_pem_env(key: &str) -> Result<String, env::VarError> {
    let raw = env::var(key)?;
    Ok(raw.replace("\\n", "\n").trim().to_string())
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
    hash_one_time_token(token)
}

fn hash_one_time_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

fn map_password_error(err: PasswordError) -> AuthError {
    match err {
        PasswordError::MissingPepper => AuthError::Configuration(err.to_string()),
        PasswordError::Hash(_) => AuthError::Validation(err.to_string()),
    }
}

fn is_email(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.len() > 254 {
        return false;
    }
    let parts: Vec<&str> = value.splitn(2, '@').collect();
    if parts.len() != 2 {
        return false;
    }
    let local = parts[0];
    let domain = parts[1];
    if local.is_empty() || local.len() > 64 {
        return false;
    }
    if domain.is_empty()
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return false;
    }
    let valid_local = local
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+/=?^_`{|}~.-".contains(&b));
    let valid_domain = domain
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    valid_local && valid_domain
}

fn normalize_ip(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn normalize_fingerprint(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.chars().take(255).collect())
        }
    })
}

/// `users.subscription_source` value for a no-card free trial. Listed in
/// [`is_expiring_source`] and swept by [`AuthService::expire_stale_crypto_tiers`]
/// so the trial lapses to free on its own.
pub const TRIAL_SUBSCRIPTION_SOURCE: &str = "trial";

/// `users.subscription_source` value for a month of Pro granted by the BloFin
/// sponsorship promo. Listed in [`EXPIRING_SUBSCRIPTION_SOURCES`] so the granted
/// month lapses on its own — without that, the promo would grant Pro forever.
pub const BLOFIN_PROMO_SUBSCRIPTION_SOURCE: &str = "blofin_promo";

/// Tier the BloFin promo grants. 2 = Pro (see the tier ladder in [`UserTier`]).
pub const BLOFIN_PROMO_TIER: i32 = 2;

/// Length of the granted month.
pub const BLOFIN_PROMO_DAYS: i64 = 30;

fn trial_tier_from_env() -> String {
    env::var("TRIAL_TIER").unwrap_or_else(|_| "pro".to_string())
}

fn trial_duration_days() -> i64 {
    env::var("TRIAL_DAYS")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(14)
}

/// Max trials that may start from one IP within [`trial_ip_window_days`].
/// Generous by design: real people share IPs (offices, universities, mobile
/// CGNAT), so this only has to stop bulk farming from a single machine, not
/// enforce one-per-person. `TRIAL_MAX_PER_IP`, default 5. `0` disables the cap.
fn trial_max_per_ip() -> i64 {
    env::var("TRIAL_MAX_PER_IP")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value >= 0)
        .unwrap_or(5)
}

/// Rolling window for the per-IP cap. `TRIAL_IP_WINDOW_DAYS`, default 30.
fn trial_ip_window_days() -> i64 {
    env::var("TRIAL_IP_WINDOW_DAYS")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(30)
}

/// Salted SHA-256 of a client IP, for the per-IP trial cap. Salted because raw
/// IPs are low-entropy and enumerable — an unsalted hash is trivially reversed.
/// The salt need not be secret-grade (this gates trials, not auth); we reuse
/// `INTERNAL_SYNC_SECRET` when present so no new secret is required, with a
/// stable fallback so the cap still functions if it's unset. Returns `None` for
/// a blank IP so callers fail open.
fn hash_client_ip(ip: &str) -> Option<String> {
    let ip = ip.trim();
    if ip.is_empty() {
        return None;
    }
    let salt = env::var("TRIAL_IP_HASH_SALT")
        .or_else(|_| env::var("INTERNAL_SYNC_SECRET"))
        .unwrap_or_else(|_| "epochalquant-trial-ip-salt".to_string());
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b"|");
    hasher.update(ip.as_bytes());
    Some(hex::encode(hasher.finalize()))
}

fn normalize_tier(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return "Pro".to_string();
    }
    let mut chars = trimmed.chars();
    let first = chars.next().unwrap_or('P');
    format!(
        "{}{}",
        first.to_ascii_uppercase(),
        chars.as_str().to_ascii_lowercase()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source that gets an expiry stamped but never swept grants a paid tier
    /// forever — the exact defect that let free trials run permanently. Both
    /// sides now read `EXPIRING_SUBSCRIPTION_SOURCES`, so this pins the contract.
    #[test]
    fn every_expiring_source_is_recognized_by_the_stamp() {
        for source in EXPIRING_SUBSCRIPTION_SOURCES {
            assert!(
                is_expiring_source(source),
                "{source} is swept for expiry but would never be stamped with one"
            );
        }
    }

    /// Recurring card MoRs are kept alive by webhooks. Stamping a hard expiry on
    /// them would downgrade paying customers mid-subscription.
    #[test]
    fn recurring_card_mors_never_expire_locally() {
        for source in ["stripe", "paddle", "fastspring"] {
            assert!(
                !is_expiring_source(source),
                "{source} must not expire locally"
            );
        }
    }

    #[test]
    fn free_trial_expires_locally_and_is_case_insensitive() {
        assert!(is_expiring_source(TRIAL_SUBSCRIPTION_SOURCE));
        assert!(is_expiring_source("TRIAL"));
    }
}
