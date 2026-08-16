use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::Serialize;

#[derive(Clone)]
pub struct BotUserSyncService {
    client: Client,
    base_url: String,
    shared_secret: String,
}

#[derive(Serialize)]
struct SubscriptionTierSyncRequest<'a> {
    email: &'a str,
    tier: i32,
}

#[derive(Serialize)]
struct MirrorUserSyncRequest<'a> {
    username: &'a str,
    email: &'a str,
    tier: i32,
    roles: &'a [String],
    is_active: bool,
    email_verified: bool,
    two_factor_enabled: bool,
    last_login_at: Option<DateTime<Utc>>,
    last_login_ip: Option<&'a str>,
    last_machine_fingerprint: Option<&'a str>,
    terms_accepted: bool,
    privacy_accepted: bool,
    risk_acknowledged: bool,
    terms_version: Option<&'a str>,
    privacy_version: Option<&'a str>,
    consent_language: Option<&'a str>,
    consented_at: Option<DateTime<Utc>>,
    consent_ip: Option<&'a str>,
    consent_user_agent: Option<&'a str>,
}

impl BotUserSyncService {
    pub async fn new_from_env() -> Result<Self> {
        let base_url = std::env::var("EPOCHALQUANT_BACKEND_URL")
            .map_err(|_| anyhow!("EPOCHALQUANT_BACKEND_URL is required"))?;
        let shared_secret = std::env::var("INTERNAL_SYNC_SECRET")
            .map_err(|_| anyhow!("INTERNAL_SYNC_SECRET is required"))?;
        if shared_secret.trim().is_empty() {
            return Err(anyhow!("INTERNAL_SYNC_SECRET must not be empty"));
        }
        Ok(Self {
            client: Client::new(),
            base_url,
            shared_secret,
        })
    }

    pub async fn set_subscription_tier_by_email(&self, email: &str, tier: i32) -> Result<bool> {
        let normalized = email.trim().to_lowercase();
        if normalized.is_empty() {
            return Ok(false);
        }

        let response = self
            .client
            .post(format!(
                "{}/api/internal/users/subscription-tier",
                self.base_url.trim_end_matches('/')
            ))
            .header("x-internal-sync-secret", &self.shared_secret)
            .json(&SubscriptionTierSyncRequest {
                email: &normalized,
                tier,
            })
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "bot sync failed with status {}",
                response.status().as_u16()
            ));
        }

        let body: serde_json::Value = response.json().await?;
        Ok(body
            .get("updated")
            .and_then(|value| value.as_bool())
            .unwrap_or(false))
    }

    pub async fn upsert_user_mirror(
        &self,
        username: &str,
        email: &str,
        tier: i32,
        roles: &[String],
        is_active: bool,
        email_verified: bool,
        two_factor_enabled: bool,
        last_login_at: Option<DateTime<Utc>>,
        last_login_ip: Option<&str>,
        last_machine_fingerprint: Option<&str>,
        terms_accepted: bool,
        privacy_accepted: bool,
        risk_acknowledged: bool,
        terms_version: Option<&str>,
        privacy_version: Option<&str>,
        consent_language: Option<&str>,
        consented_at: Option<DateTime<Utc>>,
        consent_ip: Option<&str>,
        consent_user_agent: Option<&str>,
    ) -> Result<bool> {
        let normalized_username = username.trim();
        let normalized_email = email.trim().to_lowercase();
        if normalized_username.is_empty() || normalized_email.is_empty() {
            return Ok(false);
        }

        let response = self
            .client
            .post(format!(
                "{}/api/internal/users/mirror",
                self.base_url.trim_end_matches('/')
            ))
            .header("x-internal-sync-secret", &self.shared_secret)
            .json(&MirrorUserSyncRequest {
                username: normalized_username,
                email: &normalized_email,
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
                consent_user_agent,
            })
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "bot user mirror sync failed with status {}",
                response.status().as_u16()
            ));
        }

        let body: serde_json::Value = response.json().await?;
        Ok(body
            .get("success")
            .and_then(|value| value.as_bool())
            .unwrap_or(false))
    }
}
