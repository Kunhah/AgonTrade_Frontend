//! One sign-up path for every way of proving who you are.
//!
//! Google, X, Discord and a crypto wallet used to create (or log into) an
//! account straight from the provider callback, skipping the plan, terms and
//! captcha steps the email form requires. Now a provider only *proves an
//! identity*; when that identity has no account yet we park it as a pending
//! sign-up and send the visitor to `/register`, which finishes the same form
//! everyone else fills in. A session exists only once that form is complete.
//!
//! Identities live in `user_auth_identities` keyed by `(provider, subject)`:
//! the provider's stable user id for OAuth, the lower-cased address for a
//! wallet. Matching by subject (not by email) is what lets an X account, whose
//! provider gives no email, sign in again after the user typed a real one.
//!
//! Wallet sign-in is a plain EIP-191 `personal_sign` over a one-time message
//! we issue (see [`AuthService::wallet_challenge`]); nothing is sent on-chain.
//!
//! This is a child module of `auth` so it can reuse the private session,
//! trial and user-record helpers without widening their visibility.

use std::str::FromStr;

use chrono::{Duration, Utc};
use ethers::types::{Address, Signature};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use super::{
    generate_jwt_tokens, is_admin_user, is_unique_violation, post_login_path_for_user, AuthError,
    AuthService, LoginResponse, UserRecord,
};

/// Cookie that carries a pending sign-up between the provider callback and
/// the `/register` form. HttpOnly; the form reads it through
/// `GET /api/auth/signup-intent`.
pub const SIGNUP_COOKIE: &str = "eq_signup";
pub const SIGNUP_TTL_MINUTES: i64 = 30;
const WALLET_CHALLENGE_TTL_MINUTES: i64 = 10;
/// A wallet approval for a sensitive account operation must be fresh.  This is
/// deliberately much shorter than a sign-in challenge and cannot be replayed
/// as a login or as a different operation.
const WALLET_ACTION_CHALLENGE_TTL_MINUTES: i64 = 5;

/// Provider key for EVM wallet identities.
pub const WALLET_EVM_PROVIDER: &str = "wallet_evm";

/// What an OAuth provider told us about the person, normalized.
#[derive(Debug, Clone)]
pub struct ProviderIdentity {
    pub provider: String,
    /// The provider's stable user id (Google `sub`, X id, Discord id).
    pub subject: String,
    /// A real, deliverable email when the provider gave one.
    pub email: Option<String>,
    /// True only when the provider vouches the email is the user's.
    pub email_verified: bool,
    pub suggested_username: String,
    /// The synthetic `<id>@x.oauth`-style address older accounts were created
    /// with, so those accounts keep signing in.
    pub legacy_email: Option<String>,
}

pub enum SignInOutcome {
    LoggedIn(LoginResponse),
    /// No account yet; the token goes into [`SIGNUP_COOKIE`].
    SignupRequired(Uuid),
}

/// Pending sign-up as the register form sees it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignupIntent {
    pub provider: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub suggested_username: Option<String>,
    pub wallet_address: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WalletChallenge {
    pub address: String,
    pub message: String,
    pub expires_in: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WalletActionChallenge {
    pub address: String,
    pub message: String,
    pub expires_in: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinkedIdentity {
    pub provider: String,
    pub subject: String,
    pub linked_at: chrono::DateTime<Utc>,
}

/// What `/register` needs to finish a pending sign-up.
pub struct SignupCompletion {
    pub user_id: Uuid,
    /// Set when the email is already verified, so the account is live and a
    /// session can start now instead of after the confirmation link.
    pub session: Option<LoginResponse>,
    pub wallet_address: Option<String>,
}

pub(super) async fn initialize_signup_schema(pool: &sqlx::PgPool) -> Result<(), AuthError> {
    let statements = [
        r#"
        CREATE TABLE IF NOT EXISTS user_auth_identities (
            provider TEXT NOT NULL,
            subject TEXT NOT NULL,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (provider, subject)
        )
        "#,
        "CREATE INDEX IF NOT EXISTS idx_user_auth_identities_user ON user_auth_identities(user_id)",
        r#"
        CREATE TABLE IF NOT EXISTS pending_signups (
            token UUID PRIMARY KEY,
            provider TEXT NOT NULL,
            subject TEXT NOT NULL,
            email TEXT,
            email_verified BOOLEAN NOT NULL DEFAULT FALSE,
            suggested_username TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            expires_at TIMESTAMPTZ NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS wallet_login_challenges (
            address TEXT PRIMARY KEY,
            message TEXT NOT NULL,
            expires_at TIMESTAMPTZ NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS wallet_action_challenges (
            id UUID PRIMARY KEY,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            address TEXT NOT NULL,
            action TEXT NOT NULL,
            message TEXT NOT NULL,
            expires_at TIMESTAMPTZ NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS wallet_action_proofs (
            token UUID PRIMARY KEY,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            action TEXT NOT NULL,
            expires_at TIMESTAMPTZ NOT NULL
        )
        "#,
        // The plan picked on the register form, replayed as checkout query
        // parameters once the confirmation link starts the session.
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS signup_plan TEXT",
    ];
    for statement in statements {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
    }
    Ok(())
}

/// `0x` + 40 hex chars, lower-cased; `None` when it is not an EVM address.
pub fn normalize_evm_address(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))?;
    if hex.len() != 40 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("0x{}", hex.to_ascii_lowercase()))
}

/// Keep only what a checkout query string can hold: `tier=pro&billing=annual`.
pub fn sanitize_signup_plan(raw: Option<&str>) -> Option<String> {
    let value = raw?.trim().trim_start_matches('?');
    if value.is_empty() || value.len() > 300 {
        return None;
    }
    let ok = value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '=' | '&' | '_' | '-' | '.'));
    ok.then(|| value.to_string())
}

fn username_from_suggestion(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .take(32)
        .collect()
}

fn wallet_message(address: &str, nonce: &str, issued_at: &str) -> String {
    format!(
        "Sign in to AgonTrade with your wallet.\n\n\
         Address: {address}\n\
         Nonce: {nonce}\n\
         Issued at: {issued_at}\n\n\
         This only proves you own this wallet. It is free and does not send a transaction."
    )
}

fn wallet_action_message(address: &str, action: &str, nonce: &str, issued_at: &str) -> String {
    format!(
        "Confirm sensitive AgonTrade action.\n\n\
         Action: {action}\n\
         Address: {address}\n\
         Nonce: {nonce}\n\
         Issued at: {issued_at}\n\n\
         This signature authorizes only this action. It is free and does not send a transaction."
    )
}

/// Recover the signer of an EIP-191 `personal_sign` message.
fn recover_personal_sign(message: &str, signature: &str) -> Result<String, AuthError> {
    let signature = Signature::from_str(signature.trim().trim_start_matches("0x"))
        .map_err(|_| AuthError::Validation("Invalid wallet signature.".into()))?;
    let address: Address = signature
        .recover(message)
        .map_err(|_| AuthError::InvalidCredentials)?;
    Ok(format!("{address:#x}"))
}

impl AuthService {
    /// Issue a one-time, action-bound wallet challenge for a signed-in user.
    /// Unlike `wallet_challenge`, this cannot establish a session.
    pub async fn wallet_action_challenge(
        &self,
        user_id: Uuid,
        address: &str,
        action: &str,
    ) -> Result<WalletActionChallenge, AuthError> {
        let address = normalize_evm_address(address)
            .ok_or_else(|| AuthError::Validation("Enter a valid wallet address.".into()))?;
        if !matches!(action, "account_deletion" | "totp_disable") {
            return Err(AuthError::Validation("Unsupported sensitive action.".into()));
        }
        let linked = sqlx::query(
            "SELECT 1 FROM user_auth_identities WHERE provider = $1 AND subject = $2 AND user_id = $3",
        )
        .bind(WALLET_EVM_PROVIDER)
        .bind(&address)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .is_some();
        if !linked {
            return Err(AuthError::Validation("That wallet is not linked to this account.".into()));
        }

        let id = Uuid::new_v4();
        let nonce = Uuid::new_v4().simple().to_string();
        let issued_at = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let message = wallet_action_message(&address, action, &nonce, &issued_at);
        let expires_at = Utc::now() + Duration::minutes(WALLET_ACTION_CHALLENGE_TTL_MINUTES);
        sqlx::query(
            "INSERT INTO wallet_action_challenges (id, user_id, address, action, message, expires_at) VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(user_id)
        .bind(&address)
        .bind(action)
        .bind(&message)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(WalletActionChallenge {
            address,
            message,
            expires_in: WALLET_ACTION_CHALLENGE_TTL_MINUTES * 60,
        })
    }

    /// Verify and consume a sensitive-action challenge, returning a one-use
    /// proof to attach to the protected request.
    pub async fn verify_wallet_action(
        &self,
        user_id: Uuid,
        address: &str,
        action: &str,
        signature: &str,
    ) -> Result<Uuid, AuthError> {
        let address = normalize_evm_address(address)
            .ok_or_else(|| AuthError::Validation("Enter a valid wallet address.".into()))?;
        let row = sqlx::query(
            "SELECT id, message FROM wallet_action_challenges WHERE user_id = $1 AND address = $2 AND action = $3 AND expires_at > NOW() ORDER BY expires_at DESC LIMIT 1",
        )
        .bind(user_id)
        .bind(&address)
        .bind(action)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .ok_or_else(|| AuthError::Validation("The confirmation request expired. Please try again.".into()))?;
        let id: Uuid = row.get("id");
        let message: String = row.get("message");
        if recover_personal_sign(&message, signature)? != address {
            return Err(AuthError::InvalidCredentials);
        }
        // Delete before issuing the proof, so even concurrent requests can use
        // the signature only once.
        let deleted = sqlx::query("DELETE FROM wallet_action_challenges WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        if deleted.rows_affected() != 1 {
            return Err(AuthError::Validation("The confirmation request was already used.".into()));
        }
        let proof = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO wallet_action_proofs (token, user_id, action, expires_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(proof)
        .bind(user_id)
        .bind(action)
        .bind(Utc::now() + Duration::minutes(WALLET_ACTION_CHALLENGE_TTL_MINUTES))
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(proof)
    }

    /// Consume an action-specific proof.  It is intentionally one-use.
    pub async fn consume_wallet_action_proof(
        &self,
        user_id: Uuid,
        action: &str,
        proof: Uuid,
    ) -> Result<(), AuthError> {
        let deleted = sqlx::query(
            "DELETE FROM wallet_action_proofs WHERE token = $1 AND user_id = $2 AND action = $3 AND expires_at > NOW()",
        )
        .bind(proof)
        .bind(user_id)
        .bind(action)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        if deleted.rows_affected() != 1 {
            return Err(AuthError::Validation("A fresh wallet confirmation is required.".into()));
        }
        Ok(())
    }

    /// Whether this account can use wallet-based step-up authentication.
    pub async fn has_wallet_identity(&self, user_id: Uuid) -> Result<bool, AuthError> {
        Ok(sqlx::query(
            "SELECT 1 FROM user_auth_identities WHERE provider = $1 AND user_id = $2 LIMIT 1",
        )
        .bind(WALLET_EVM_PROVIDER)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .is_some())
    }
    /// Issue access + refresh tokens for an account that just proved itself.
    pub(super) async fn start_session(&self, user: &UserRecord) -> Result<LoginResponse, AuthError> {
        let (access_token, refresh_token, expires_in) =
            generate_jwt_tokens(user.id, &user.username, user.tier.as_i32())?;
        self.persist_refresh_session(user, &refresh_token, None)
            .await?;
        sqlx::query("UPDATE users SET last_login_at = NOW(), updated_at = NOW() WHERE id = $1")
            .bind(user.id)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(LoginResponse {
            success: true,
            username: user.username.clone(),
            user_id: user.id,
            email: user.email.clone(),
            tier: user.tier.as_i32(),
            is_admin: is_admin_user(user),
            post_login_path: post_login_path_for_user(user),
            access_token,
            refresh_token,
            expires_in,
        })
    }

    async fn fetch_user_by_id(&self, user_id: Uuid) -> Result<Option<UserRecord>, AuthError> {
        let row = sqlx::query("SELECT username FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        match row {
            Some(row) => {
                let username: String = row.get("username");
                self.fetch_user(&username).await
            }
            None => Ok(None),
        }
    }

    async fn user_for_identity(
        &self,
        provider: &str,
        subject: &str,
    ) -> Result<Option<UserRecord>, AuthError> {
        let row = sqlx::query(
            "SELECT user_id FROM user_auth_identities WHERE provider = $1 AND subject = $2",
        )
        .bind(provider)
        .bind(subject)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        match row {
            Some(row) => self.fetch_user_by_id(row.get("user_id")).await,
            None => Ok(None),
        }
    }

    async fn link_identity(
        &self,
        user_id: Uuid,
        provider: &str,
        subject: &str,
    ) -> Result<(), AuthError> {
        let result = sqlx::query(
            "INSERT INTO user_auth_identities (provider, subject, user_id) VALUES ($1, $2, $3)",
        )
        .bind(provider)
        .bind(subject)
        .bind(user_id)
        .execute(&self.pool)
        .await;
        match result {
            Ok(_) => Ok(()),
            Err(err) if is_unique_violation(&err) => Err(AuthError::AlreadyExists(
                "This sign-in method is already linked to an account.".into(),
            )),
            Err(err) => Err(AuthError::Database(err.to_string())),
        }
    }

    async fn create_pending_signup(
        &self,
        provider: &str,
        subject: &str,
        email: Option<&str>,
        email_verified: bool,
        suggested_username: &str,
    ) -> Result<Uuid, AuthError> {
        let token = Uuid::new_v4();
        let expires_at = Utc::now() + Duration::minutes(SIGNUP_TTL_MINUTES);
        sqlx::query("DELETE FROM pending_signups WHERE expires_at < NOW()")
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        sqlx::query(
            r#"
            INSERT INTO pending_signups
                (token, provider, subject, email, email_verified, suggested_username, expires_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(token)
        .bind(provider)
        .bind(subject)
        .bind(email)
        .bind(email_verified)
        .bind(username_from_suggestion(suggested_username))
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(token)
    }

    /// Sign in with an OAuth identity, or park it as a pending sign-up.
    pub async fn oauth_sign_in(
        &self,
        identity: ProviderIdentity,
    ) -> Result<SignInOutcome, AuthError> {
        let provider = identity.provider.as_str();
        let subject = identity.subject.trim();
        if subject.is_empty() {
            return Err(AuthError::Validation("Provider returned no user id.".into()));
        }

        // 1. Already linked.
        let mut user = self.user_for_identity(provider, subject).await?;

        // 2. Accounts that predate identity links: a verified provider email,
        //    or the synthetic `<id>@x.oauth` address the old flow stored.
        if user.is_none() {
            let mut candidates = Vec::new();
            if identity.email_verified {
                if let Some(email) = identity.email.as_deref() {
                    candidates.push(email.to_string());
                }
            }
            if let Some(legacy) = identity.legacy_email.as_deref() {
                candidates.push(legacy.to_string());
            }
            for email in candidates {
                if let Some(found) = self.fetch_user_by_email(&email).await? {
                    if !is_admin_user(&found) {
                        let _ = self.link_identity(found.id, provider, subject).await;
                    }
                    user = Some(found);
                    break;
                }
            }
        }

        match user {
            Some(user) => {
                if is_admin_user(&user) {
                    return Err(AuthError::AdminOauthBlocked);
                }
                if !user.is_active {
                    return Err(AuthError::InvalidCredentials);
                }
                if !user.confirmed {
                    return Err(AuthError::Unconfirmed);
                }
                Ok(SignInOutcome::LoggedIn(self.start_session(&user).await?))
            }
            None => {
                let token = self
                    .create_pending_signup(
                        provider,
                        subject,
                        identity.email.as_deref(),
                        identity.email_verified,
                        &identity.suggested_username,
                    )
                    .await?;
                Ok(SignInOutcome::SignupRequired(token))
            }
        }
    }

    /// One-time message for a wallet to sign. Replaces any earlier challenge
    /// for the same address.
    pub async fn wallet_challenge(&self, address: &str) -> Result<WalletChallenge, AuthError> {
        let address = normalize_evm_address(address)
            .ok_or_else(|| AuthError::Validation("Enter a valid wallet address.".into()))?;
        let nonce = Uuid::new_v4().simple().to_string();
        let issued_at = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let message = wallet_message(&address, &nonce, &issued_at);
        let expires_at = Utc::now() + Duration::minutes(WALLET_CHALLENGE_TTL_MINUTES);
        sqlx::query(
            r#"
            INSERT INTO wallet_login_challenges (address, message, expires_at)
            VALUES ($1, $2, $3)
            ON CONFLICT (address) DO UPDATE SET message = EXCLUDED.message, expires_at = EXCLUDED.expires_at
            "#,
        )
        .bind(&address)
        .bind(&message)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(WalletChallenge {
            address,
            message,
            expires_in: WALLET_CHALLENGE_TTL_MINUTES * 60,
        })
    }

    /// Check a signature against the outstanding challenge. Returns the
    /// verified, normalized address. The challenge stays valid until it is
    /// consumed, so a TOTP retry can reuse the same signature.
    async fn verify_wallet_signature(
        &self,
        address: &str,
        signature: &str,
    ) -> Result<String, AuthError> {
        let address = normalize_evm_address(address)
            .ok_or_else(|| AuthError::Validation("Enter a valid wallet address.".into()))?;
        let row = sqlx::query(
            "SELECT message FROM wallet_login_challenges WHERE address = $1 AND expires_at > NOW()",
        )
        .bind(&address)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .ok_or_else(|| {
            AuthError::Validation("The sign-in request expired. Please try again.".into())
        })?;
        let message: String = row.get("message");
        let signer = recover_personal_sign(&message, signature)?;
        if signer != address {
            return Err(AuthError::InvalidCredentials);
        }
        Ok(address)
    }

    async fn consume_wallet_challenge(&self, address: &str) {
        let _ = sqlx::query("DELETE FROM wallet_login_challenges WHERE address = $1")
            .bind(address)
            .execute(&self.pool)
            .await;
    }

    /// Sign in with a signed wallet challenge, or park the wallet as a
    /// pending sign-up. TOTP still applies when the account has it on.
    pub async fn wallet_sign_in(
        &self,
        address: &str,
        signature: &str,
        totp_code: Option<&str>,
    ) -> Result<SignInOutcome, AuthError> {
        let address = self.verify_wallet_signature(address, signature).await?;
        match self.user_for_identity(WALLET_EVM_PROVIDER, &address).await? {
            Some(user) => {
                if is_admin_user(&user) {
                    return Err(AuthError::AdminOauthBlocked);
                }
                if !user.is_active {
                    return Err(AuthError::InvalidCredentials);
                }
                if !user.confirmed {
                    return Err(AuthError::Unconfirmed);
                }
                if user.totp_enabled {
                    let code = totp_code.map(str::trim).filter(|c| !c.is_empty());
                    match code {
                        None => {
                            return Err(AuthError::TwoFactorRequired {
                                email_required: false,
                                totp_required: true,
                            })
                        }
                        Some(code) if !self.verify_totp_code(&user, code)? => {
                            return Err(AuthError::TwoFactorInvalid {
                                email_required: false,
                                totp_required: true,
                            })
                        }
                        Some(_) => {}
                    }
                }
                self.consume_wallet_challenge(&address).await;
                Ok(SignInOutcome::LoggedIn(self.start_session(&user).await?))
            }
            None => {
                self.consume_wallet_challenge(&address).await;
                let short = format!("wallet_{}", &address[2..8]);
                let token = self
                    .create_pending_signup(WALLET_EVM_PROVIDER, &address, None, false, &short)
                    .await?;
                Ok(SignInOutcome::SignupRequired(token))
            }
        }
    }

    /// Add a wallet as a sign-in method to the signed-in account.
    pub async fn link_wallet_identity(
        &self,
        user_id: Uuid,
        address: &str,
        signature: &str,
    ) -> Result<String, AuthError> {
        let address = self.verify_wallet_signature(address, signature).await?;
        self.consume_wallet_challenge(&address).await;
        self.link_identity(user_id, WALLET_EVM_PROVIDER, &address)
            .await?;
        Ok(address)
    }

    pub async fn list_identities(&self, user_id: Uuid) -> Result<Vec<LinkedIdentity>, AuthError> {
        let rows = sqlx::query(
            "SELECT provider, subject, created_at FROM user_auth_identities WHERE user_id = $1 ORDER BY created_at",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(rows
            .into_iter()
            .map(|row| LinkedIdentity {
                provider: row.get("provider"),
                subject: row.get("subject"),
                linked_at: row.get("created_at"),
            })
            .collect())
    }

    pub async fn unlink_identity(
        &self,
        user_id: Uuid,
        provider: &str,
        subject: &str,
    ) -> Result<(), AuthError> {
        sqlx::query(
            "DELETE FROM user_auth_identities WHERE user_id = $1 AND provider = $2 AND subject = $3",
        )
        .bind(user_id)
        .bind(provider)
        .bind(subject)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn signup_intent(&self, token: Uuid) -> Result<Option<SignupIntent>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT provider, subject, email, email_verified, suggested_username
            FROM pending_signups WHERE token = $1 AND expires_at > NOW()
            "#,
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?;
        Ok(row.map(|row| {
            let provider: String = row.get("provider");
            let subject: String = row.get("subject");
            let wallet_address = (provider == WALLET_EVM_PROVIDER).then(|| subject.clone());
            SignupIntent {
                provider,
                email: row.get("email"),
                email_verified: row.get("email_verified"),
                suggested_username: row.get("suggested_username"),
                wallet_address,
            }
        }))
    }

    pub async fn discard_signup_intent(&self, token: Uuid) {
        let _ = sqlx::query("DELETE FROM pending_signups WHERE token = $1")
            .bind(token)
            .execute(&self.pool)
            .await;
    }

    /// Called by `register_user` after the account row exists: link the
    /// pending identity and, when the provider already verified this exact
    /// email, activate the account and start the session right away.
    pub(super) async fn complete_pending_signup(
        &self,
        token: Uuid,
        user_id: Uuid,
        email: &str,
        client_ip: Option<&str>,
    ) -> Result<SignupCompletion, AuthError> {
        let row = sqlx::query(
            "SELECT provider, subject, email, email_verified FROM pending_signups WHERE token = $1 AND expires_at > NOW()",
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Database(e.to_string()))?
        .ok_or_else(|| {
            AuthError::Validation("Your sign-in expired. Please choose a sign-in method again.".into())
        })?;
        let provider: String = row.get("provider");
        let subject: String = row.get("subject");
        let provider_email: Option<String> = row.get("email");
        let provider_verified: bool = row.get("email_verified");

        self.link_identity(user_id, &provider, &subject).await?;
        self.discard_signup_intent(token).await;

        let email_matches = provider_email
            .as_deref()
            .map(|e| e.eq_ignore_ascii_case(email))
            .unwrap_or(false);
        let mut session = None;
        if provider_verified && email_matches {
            sqlx::query(
                "UPDATE users SET email_verified = TRUE, confirmation_token = NULL, updated_at = NOW() WHERE id = $1",
            )
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
            if let Some(user) = self.fetch_user_by_id(user_id).await? {
                if let Err(err) = self.grant_trial(&user, email, client_ip).await {
                    tracing::info!(user_id = %user_id, "trial not granted at sign-up: {err}");
                }
                // Re-read so the session carries the trial tier.
                let user = self.fetch_user_by_id(user_id).await?.unwrap_or(user);
                session = Some(self.start_session(&user).await?);
            }
        }
        let wallet_address = (provider == WALLET_EVM_PROVIDER).then_some(subject);
        Ok(SignupCompletion {
            user_id,
            session,
            wallet_address,
        })
    }

    /// The confirmation link: verify the email, then sign the user in.
    /// Returns the session, the account's language and the plan the user
    /// picked on the register form.
    pub async fn confirm_and_start_session(
        &self,
        token: &str,
        client_ip: Option<String>,
    ) -> Result<(LoginResponse, String, Option<String>), AuthError> {
        let row = sqlx::query("SELECT id FROM users WHERE confirmation_token = $1")
            .bind(token)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?
            .ok_or(AuthError::NotFound)?;
        let user_id: Uuid = row.get("id");
        self.confirm_user(token, client_ip).await?;
        let user = self
            .fetch_user_by_id(user_id)
            .await?
            .ok_or(AuthError::NotFound)?;
        if is_admin_user(&user) {
            // Admins always go through the full login with the email code.
            return Err(AuthError::AdminOauthBlocked);
        }
        let extra = sqlx::query("SELECT consent_language, signup_plan FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| AuthError::Database(e.to_string()))?;
        let language: Option<String> = extra.try_get("consent_language").ok().flatten();
        let plan: Option<String> = extra.try_get("signup_plan").ok().flatten();
        let session = self.start_session(&user).await?;
        Ok((session, language.unwrap_or_else(|| "en-us".into()), plan))
    }

    pub(super) async fn store_signup_plan(&self, user_id: Uuid, plan: Option<String>) {
        if plan.is_none() {
            return;
        }
        let _ = sqlx::query("UPDATE users SET signup_plan = $2 WHERE id = $1")
            .bind(user_id)
            .bind(plan)
            .execute(&self.pool)
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethers::signers::{LocalWallet, Signer};

    #[test]
    fn evm_address_normalization() {
        assert_eq!(
            normalize_evm_address("0xABCDEFabcdef0123456789abcdef0123456789AB").as_deref(),
            Some("0xabcdefabcdef0123456789abcdef0123456789ab")
        );
        assert!(normalize_evm_address("0x123").is_none());
        assert!(normalize_evm_address("abcdefabcdef0123456789abcdef0123456789ab").is_none());
    }

    #[test]
    fn plan_sanitizer_rejects_markup() {
        assert_eq!(
            sanitize_signup_plan(Some("?tier=pro&billing=annual")).as_deref(),
            Some("tier=pro&billing=annual")
        );
        assert!(sanitize_signup_plan(Some("tier=<script>")).is_none());
    }

    #[tokio::test]
    async fn personal_sign_round_trip() {
        let wallet: LocalWallet =
            "4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318"
                .parse()
                .unwrap();
        let address = format!("{:#x}", wallet.address());
        let message = wallet_message(&address, "abc", "2026-10-03T00:00:00Z");
        let signature = wallet.sign_message(&message).await.unwrap();
        let recovered = recover_personal_sign(&message, &signature.to_string()).unwrap();
        assert_eq!(recovered, address);
        assert!(recover_personal_sign("other message", &signature.to_string())
            .map(|r| r != address)
            .unwrap_or(true));
    }
}
