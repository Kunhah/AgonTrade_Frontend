use chrono::{DateTime, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::response::query_result::QueryResult;
use scylla::statement::{Consistency, Statement};
use scylla::value::{CqlValue, Row};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerAccount {
    pub reseller_id: String,
    pub username: String,
    pub email: String,
    pub approved: bool,
    pub created_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerCredits {
    pub reseller_id: String,
    pub available_licenses: i32,
    pub used_licenses: i32,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerLink {
    pub reseller_id: String,
    pub link_id: Uuid,
    pub token: String,
    pub url: String,
    pub price_cents: i64,
    pub tier: String,
    pub billing_period: String,
    pub max_uses: i32,
    pub uses: i32,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResellerSale {
    pub id: Uuid,
    pub reseller_id: String,
    pub link_id: Option<Uuid>,
    pub user_email: Option<String>,
    pub amount_cents: i64,
    pub currency: String,
    pub sale_type: String,
    pub payout_percent: i32,
    pub payout_cents: i64,
    pub subscription_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResellerRegisterRequest {
    pub reseller_id: String,
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResellerLinkRequest {
    pub price_cents: i64,
    pub tier: String,
    pub billing_period: String,
    pub max_uses: Option<i32>,
    pub expires_days: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResellerLinkResponse {
    pub reseller_id: String,
    pub link_id: String,
    pub token: String,
    pub url: String,
    pub price_cents: i64,
    pub tier: String,
    pub billing_period: String,
    pub max_uses: i32,
    pub uses: i32,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResellerLinkClaims {
    pub sub: String,
    pub link_id: String,
    pub price_cents: i64,
    pub tier: String,
    pub billing_period: String,
    pub max_uses: i32,
    pub iss: String,
    pub iat: usize,
    pub exp: usize,
}

#[derive(Clone)]
pub struct ResellerService {
    session: Arc<Session>,
}

impl ResellerService {
    pub async fn new_from_env() -> Result<Self, String> {
        let contact_points = std::env::var("CASSANDRA_CONTACT_POINTS")
            .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace = std::env::var("CASSANDRA_KEYSPACE")
            .unwrap_or_else(|_| "epochalquant_auth".to_string());
        validate_keyspace(&keyspace)?;

        let session = Arc::new(
            build_session(&contact_points, &keyspace)
                .await
                .map_err(|e| format!("Failed to connect to Cassandra: {e}"))?,
        );

        Ok(Self { session })
    }

    pub async fn register_reseller(
        &self,
        payload: ResellerRegisterRequest,
    ) -> Result<ResellerAccount, String> {
        let reseller_id = payload.reseller_id.trim().to_string();
        let username = payload.username.trim().to_string();
        let email = payload.email.trim().to_lowercase();
        let now = Utc::now();

        let mut query = Statement::new(
            "INSERT INTO reseller_accounts \
             (reseller_id, email, username, approved, created_at, approved_at, notes) \
             VALUES (?, ?, ?, false, ?, ?, ?) IF NOT EXISTS",
        );
        query.set_consistency(Consistency::Quorum);
        let result = self
            .session
            .query_unpaged(
                query,
                (
                    &reseller_id,
                    &email,
                    &username,
                    now,
                    Option::<DateTime<Utc>>::None,
                    Option::<String>::None,
                ),
            )
            .await
            .map_err(|e| format!("Failed to register reseller: {e}"))?;

        if lwt_was_applied(result)? {
            let mut email_query = Statement::new(
                "INSERT INTO reseller_accounts_by_email (email, reseller_id) VALUES (?, ?) IF NOT EXISTS",
            );
            email_query.set_consistency(Consistency::Quorum);
            let _ = self
                .session
                .query_unpaged(email_query, (&email, &reseller_id))
                .await;

            let mut credits_query = Statement::new(
                "INSERT INTO reseller_credits (reseller_id, available_licenses, used_licenses, updated_at) \
                 VALUES (?, 0, 0, ?) IF NOT EXISTS",
            );
            credits_query.set_consistency(Consistency::Quorum);
            let _ = self
                .session
                .query_unpaged(credits_query, (&reseller_id, now))
                .await;

            return Ok(ResellerAccount {
                reseller_id,
                username,
                email,
                approved: false,
                created_at: now,
                approved_at: None,
                notes: None,
            });
        }

        Err("Reseller already exists".to_string())
    }

    pub async fn get_reseller_by_id(&self, reseller_id: &str) -> Option<ResellerAccount> {
        let mut query = Statement::new(
            "SELECT reseller_id, email, username, approved, created_at, approved_at, notes \
             FROM reseller_accounts WHERE reseller_id = ?",
        );
        query.set_consistency(Consistency::Quorum);
        let result = self
            .session
            .query_unpaged(query, (reseller_id,))
            .await
            .ok()?;
        let rows_result = result.into_rows_result().ok()?;
        let mut rows = rows_result
            .rows::<(String, String, String, bool, DateTime<Utc>, Option<DateTime<Utc>>, Option<String>)>()
            .ok()?;
        let (reseller_id, email, username, approved, created_at, approved_at, notes) =
            rows.next().transpose().ok()??;

        Some(ResellerAccount {
            reseller_id,
            username,
            email,
            approved,
            created_at,
            approved_at,
            notes,
        })
    }

    pub async fn get_reseller_by_email(&self, email: &str) -> Option<ResellerAccount> {
        let email = email.trim().to_lowercase();
        let mut query = Statement::new(
            "SELECT reseller_id FROM reseller_accounts_by_email WHERE email = ?",
        );
        query.set_consistency(Consistency::Quorum);
        let result = self
            .session
            .query_unpaged(query, (email,))
            .await
            .ok()?;
        let rows_result = result.into_rows_result().ok()?;
        let mut rows = rows_result.rows::<(String,)>().ok()?;
        let (reseller_id,) = rows.next().transpose().ok()??;
        self.get_reseller_by_id(&reseller_id).await
    }

    pub async fn get_credits(&self, reseller_id: &str) -> Option<ResellerCredits> {
        let mut query = Statement::new(
            "SELECT reseller_id, available_licenses, used_licenses, updated_at \
             FROM reseller_credits WHERE reseller_id = ?",
        );
        query.set_consistency(Consistency::Quorum);
        let result = self
            .session
            .query_unpaged(query, (reseller_id,))
            .await
            .ok()?;
        let rows_result = result.into_rows_result().ok()?;
        let mut rows = rows_result
            .rows::<(String, i32, i32, DateTime<Utc>)>()
            .ok()?;
        let (reseller_id, available_licenses, used_licenses, updated_at) =
            rows.next().transpose().ok()??;
        Some(ResellerCredits {
            reseller_id,
            available_licenses,
            used_licenses,
            updated_at,
        })
    }

    pub async fn set_approved(
        &self,
        reseller_id: &str,
        approved: bool,
        notes: Option<String>,
    ) -> Result<(), String> {
        let now = Utc::now();
        let mut query = Statement::new(
            "UPDATE reseller_accounts SET approved = ?, approved_at = ?, notes = ? WHERE reseller_id = ?",
        );
        query.set_consistency(Consistency::Quorum);
        self.session
            .query_unpaged(query, (approved, Some(now), notes, reseller_id))
            .await
            .map_err(|e| format!("Failed to update reseller approval: {e}"))?;
        Ok(())
    }

    pub async fn set_credits(
        &self,
        reseller_id: &str,
        available_licenses: i32,
    ) -> Result<(), String> {
        let now = Utc::now();
        let mut query = Statement::new(
            "UPDATE reseller_credits SET available_licenses = ?, updated_at = ? WHERE reseller_id = ?",
        );
        query.set_consistency(Consistency::Quorum);
        self.session
            .query_unpaged(query, (available_licenses, now, reseller_id))
            .await
            .map_err(|e| format!("Failed to update reseller credits: {e}"))?;
        Ok(())
    }

    pub async fn get_link(&self, reseller_id: &str) -> Option<ResellerLink> {
        let mut query = Statement::new(
            "SELECT reseller_id, link_id, token, url, price_cents, tier, billing_period, max_uses, uses, created_at, expires_at \
             FROM reseller_links WHERE reseller_id = ?",
        );
        query.set_consistency(Consistency::Quorum);
        let result = self
            .session
            .query_unpaged(query, (reseller_id,))
            .await
            .ok()?;
        let rows_result = result.into_rows_result().ok()?;
        let mut rows = rows_result
            .rows::<(String, Uuid, Option<String>, Option<String>, i64, String, String, i32, i32, DateTime<Utc>, Option<DateTime<Utc>>,)>()
            .ok()?;
        let (reseller_id, link_id, token, url, price_cents, tier, billing_period, max_uses, uses, created_at, expires_at) =
            rows.next().transpose().ok()??;
        Some(ResellerLink {
            reseller_id,
            link_id,
            token: token.unwrap_or_default(),
            url: url.unwrap_or_default(),
            price_cents,
            tier,
            billing_period,
            max_uses,
            uses,
            created_at,
            expires_at,
        })
    }

    pub async fn create_link(
        &self,
        reseller_id: &str,
        request: ResellerLinkRequest,
        base_url: &str,
    ) -> Result<ResellerLinkResponse, String> {
        let account = self
            .get_reseller_by_id(reseller_id)
            .await
            .ok_or_else(|| "Reseller not found".to_string())?;
        if !account.approved {
            return Err("Reseller not approved".to_string());
        }
        let credits = self
            .get_credits(reseller_id)
            .await
            .ok_or_else(|| "Reseller credits missing".to_string())?;
        if credits.available_licenses <= 0 {
            return Err("No reseller licenses available".to_string());
        }

        let max_uses = request
            .max_uses
            .unwrap_or(credits.available_licenses)
            .clamp(1, credits.available_licenses);

        if request.price_cents <= 0 {
            return Err("Invalid reseller price".to_string());
        }

        let link_id = Uuid::new_v4();
        let now = Utc::now();
        let expires_at = request
            .expires_days
            .filter(|days| *days > 0)
            .map(|days| now + chrono::Duration::days(days));

        let token = sign_link_token(ResellerLinkClaims {
            sub: reseller_id.to_string(),
            link_id: link_id.to_string(),
            price_cents: request.price_cents,
            tier: request.tier.clone(),
            billing_period: request.billing_period.clone(),
            max_uses,
            iss: link_issuer(),
            iat: now.timestamp() as usize,
            exp: (expires_at.unwrap_or_else(|| now + chrono::Duration::days(365))).timestamp() as usize,
        })?;

        let lang_path = std::env::var("DEFAULT_LANG_PATH").unwrap_or_else(|_| "en-us".to_string());
        let url = format!(
            "{}/{}/?r={}",
            base_url.trim_end_matches('/'),
            lang_path.trim_matches('/'),
            token
        );

        let mut query = Statement::new(
            "INSERT INTO reseller_links \
             (reseller_id, link_id, token, url, price_cents, tier, billing_period, max_uses, uses, created_at, expires_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?)",
        );
        query.set_consistency(Consistency::Quorum);
        self.session
            .query_unpaged(
                query,
                (
                    reseller_id,
                    link_id,
                    token.clone(),
                    url.clone(),
                    request.price_cents,
                    request.tier.clone(),
                    request.billing_period.clone(),
                    max_uses,
                    now,
                    expires_at,
                ),
            )
            .await
            .map_err(|e| format!("Failed to create reseller link: {e}"))?;

        Ok(ResellerLinkResponse {
            reseller_id: reseller_id.to_string(),
            link_id: link_id.to_string(),
            token,
            url,
            price_cents: request.price_cents,
            tier: request.tier,
            billing_period: request.billing_period,
            max_uses,
            uses: 0,
            expires_at,
        })
    }

    pub async fn validate_link_token(
        &self,
        token: &str,
    ) -> Result<ResellerLinkClaims, String> {
        let claims = decode_link_token(token)?;
        let account = self
            .get_reseller_by_id(&claims.sub)
            .await
            .ok_or_else(|| "Reseller not found".to_string())?;
        if !account.approved {
            return Err("Reseller not approved".to_string());
        }
        let link = self
            .get_link(&claims.sub)
            .await
            .ok_or_else(|| "Reseller link not found".to_string())?;
        if link.link_id.to_string() != claims.link_id {
            return Err("Reseller link mismatch".to_string());
        }
        if link.uses >= link.max_uses {
            return Err("Reseller link has no remaining uses".to_string());
        }
        if let Some(expires_at) = link.expires_at {
            if Utc::now() > expires_at {
                return Err("Reseller link expired".to_string());
            }
        }
        let credits = self
            .get_credits(&claims.sub)
            .await
            .ok_or_else(|| "Reseller credits missing".to_string())?;
        if credits.available_licenses <= 0 {
            return Err("No reseller licenses available".to_string());
        }
        Ok(claims)
    }

    pub async fn list_sales(&self, reseller_id: &str) -> Vec<ResellerSale> {
        let mut query = Statement::new(
            "SELECT id, reseller_id, link_id, user_email, amount_cents, currency, sale_type, payout_percent, payout_cents, subscription_id, created_at \
             FROM reseller_sales WHERE reseller_id = ?",
        );
        query.set_consistency(Consistency::Quorum);
        let result = match self
            .session
            .query_unpaged(query, (reseller_id,))
            .await
        {
            Ok(result) => result,
            Err(_) => return Vec::new(),
        };
        let rows_result = match result.into_rows_result() {
            Ok(rows_result) => rows_result,
            Err(_) => return Vec::new(),
        };
        let mut rows = match rows_result.rows::<(Uuid, String, Option<Uuid>, Option<String>, i64, String, String, i32, i64, Option<String>, DateTime<Utc>)>() {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        let mut sales = Vec::new();
        while let Some(row) = rows.next().transpose().ok().flatten() {
            let (id, reseller_id, link_id, user_email, amount_cents, currency, sale_type, payout_percent, payout_cents, subscription_id, created_at) = row;
            sales.push(ResellerSale {
                id,
                reseller_id,
                link_id,
                user_email,
                amount_cents,
                currency,
                sale_type,
                payout_percent,
                payout_cents,
                subscription_id,
                created_at,
            });
        }
        sales
    }

    pub async fn record_subscription_payment(
        &self,
        reseller_id: &str,
        link_id: Option<Uuid>,
        amount_cents: i64,
        user_email: Option<String>,
        subscription_id: Option<String>,
    ) -> Result<(), String> {
        let is_initial = if let Some(sub_id) = subscription_id.as_deref() {
            self.mark_subscription_if_new(sub_id, reseller_id).await?
        } else {
            true
        };

        if is_initial {
            self.consume_credit(reseller_id, link_id).await?;
            self.record_sale(
                reseller_id,
                link_id,
                amount_cents,
                user_email,
                subscription_id,
                "initial",
                100,
            )
            .await?;
        } else {
            let percent = renewal_percent();
            let payout = amount_cents.saturating_mul(percent as i64) / 100;
            self.record_sale(
                reseller_id,
                link_id,
                amount_cents,
                user_email,
                subscription_id,
                "renewal",
                percent,
            )
            .await?;
        }

        Ok(())
    }

    pub async fn record_one_time_payment(
        &self,
        reseller_id: &str,
        link_id: Option<Uuid>,
        amount_cents: i64,
        user_email: Option<String>,
        reference_id: &str,
    ) -> Result<(), String> {
        let inserted = self
            .mark_subscription_if_new(reference_id, reseller_id)
            .await?;
        if !inserted {
            return Ok(());
        }
        self.consume_credit(reseller_id, link_id).await?;
        self.record_sale(
            reseller_id,
            link_id,
            amount_cents,
            user_email,
            Some(reference_id.to_string()),
            "initial",
            100,
        )
        .await?;
        Ok(())
    }

    async fn record_sale(
        &self,
        reseller_id: &str,
        link_id: Option<Uuid>,
        amount_cents: i64,
        user_email: Option<String>,
        subscription_id: Option<String>,
        sale_type: &str,
        payout_percent: i32,
    ) -> Result<(), String> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let payout_cents = amount_cents.saturating_mul(payout_percent as i64) / 100;
        let mut query = Statement::new(
            "INSERT INTO reseller_sales \
             (reseller_id, created_at, id, link_id, user_email, amount_cents, currency, sale_type, payout_percent, payout_cents, subscription_id) \
             VALUES (?, ?, ?, ?, ?, ?, 'usd', ?, ?, ?, ?)",
        );
        query.set_consistency(Consistency::Quorum);
        self.session
            .query_unpaged(
                query,
                (
                    reseller_id,
                    now,
                    id,
                    link_id,
                    user_email,
                    amount_cents,
                    sale_type,
                    payout_percent,
                    payout_cents,
                    subscription_id,
                ),
            )
            .await
            .map_err(|e| format!("Failed to record reseller sale: {e}"))?;
        Ok(())
    }

    async fn consume_credit(&self, reseller_id: &str, link_id: Option<Uuid>) -> Result<(), String> {
        let credits = self
            .get_credits(reseller_id)
            .await
            .ok_or_else(|| "Reseller credits missing".to_string())?;
        if credits.available_licenses <= 0 {
            return Err("No reseller licenses available".to_string());
        }
        let now = Utc::now();
        let new_available = credits.available_licenses - 1;
        let new_used = credits.used_licenses + 1;

        let mut credit_query = Statement::new(
            "UPDATE reseller_credits SET available_licenses = ?, used_licenses = ?, updated_at = ? WHERE reseller_id = ?",
        );
        credit_query.set_consistency(Consistency::Quorum);
        self.session
            .query_unpaged(credit_query, (new_available, new_used, now, reseller_id))
            .await
            .map_err(|e| format!("Failed to update reseller credits: {e}"))?;

        if let Some(link_id) = link_id {
            let link = self
                .get_link(reseller_id)
                .await
                .ok_or_else(|| "Reseller link not found".to_string())?;
            if link.uses >= link.max_uses {
                return Err("Reseller link has no remaining uses".to_string());
            }
            let new_uses = link.uses + 1;
            let mut link_query = Statement::new(
                "UPDATE reseller_links SET uses = ? WHERE reseller_id = ?",
            );
            link_query.set_consistency(Consistency::Quorum);
            self.session
                .query_unpaged(link_query, (new_uses, reseller_id))
                .await
                .map_err(|e| format!("Failed to update reseller link usage: {e}"))?;
        }

        Ok(())
    }

    async fn mark_subscription_if_new(
        &self,
        subscription_id: &str,
        reseller_id: &str,
    ) -> Result<bool, String> {
        let mut query = Statement::new(
            "INSERT INTO reseller_subscriptions (subscription_id, reseller_id, created_at) \
             VALUES (?, ?, ?) IF NOT EXISTS",
        );
        query.set_consistency(Consistency::Quorum);
        let result = self
            .session
            .query_unpaged(query, (subscription_id, reseller_id, Utc::now()))
            .await
            .map_err(|e| format!("Failed to record reseller subscription: {e}"))?;
        lwt_was_applied(result)
    }
}

fn sign_link_token(claims: ResellerLinkClaims) -> Result<String, String> {
    let secret = read_reseller_secret()?;
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_ref()),
    )
    .map_err(|e| format!("Failed to sign reseller token: {e}"))
}

fn decode_link_token(token: &str) -> Result<ResellerLinkClaims, String> {
    let secret = read_reseller_secret()?;
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[link_issuer()]);
    let data = decode::<ResellerLinkClaims>(
        token,
        &DecodingKey::from_secret(secret.as_ref()),
        &validation,
    )
    .map_err(|_| "Invalid reseller token".to_string())?;
    Ok(data.claims)
}

fn read_reseller_secret() -> Result<String, String> {
    let value = std::env::var("RESELLER_LINK_SECRET")
        .map_err(|_| "RESELLER_LINK_SECRET must be set".to_string())?;
    if value.len() < 32 {
        return Err("RESELLER_LINK_SECRET must be at least 32 characters".to_string());
    }
    Ok(value)
}

fn link_issuer() -> String {
    std::env::var("RESELLER_LINK_ISSUER").unwrap_or_else(|_| "epochalquant".to_string())
}

fn renewal_percent() -> i32 {
    std::env::var("RESELLER_RENEWAL_PERCENT")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .filter(|v| *v > 0 && *v <= 100)
        .unwrap_or(60)
}

fn lwt_was_applied(result: QueryResult) -> Result<bool, String> {
    let rows_result = result
        .into_rows_result()
        .map_err(|e| format!("LWT response missing rows: {e}"))?;
    let applied_idx = rows_result
        .column_specs()
        .get_by_name("[applied]")
        .map(|(idx, _)| idx)
        .ok_or_else(|| "LWT result missing [applied] column".to_string())?;
    let row = rows_result
        .maybe_first_row::<Row>()
        .map_err(|e| format!("LWT response decode failed: {e}"))?
        .ok_or_else(|| "LWT result missing row".to_string())?;
    match row.columns.get(applied_idx).and_then(|value| value.as_ref()) {
        Some(CqlValue::Boolean(applied)) => Ok(*applied),
        Some(other) => Err(format!(
            "LWT result returned unexpected [applied] value: {other}"
        )),
        None => Ok(false),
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
    let replication_factor = std::env::var("CASSANDRA_REPLICATION_FACTOR")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1);
    let create_keyspace = format!(
        "CREATE KEYSPACE IF NOT EXISTS {} WITH replication = {{'class': 'SimpleStrategy', 'replication_factor': {}}}",
        keyspace, replication_factor
    );
    let _ = session.query_unpaged(create_keyspace, ()).await;
    session.use_keyspace(keyspace, false).await.ok();

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS reseller_accounts (
                reseller_id text PRIMARY KEY,
                email text,
                username text,
                approved boolean,
                created_at timestamp,
                approved_at timestamp,
                notes text
            )
            "#,
            (),
        )
        .await;

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS reseller_accounts_by_email (
                email text PRIMARY KEY,
                reseller_id text
            )
            "#,
            (),
        )
        .await;

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS reseller_credits (
                reseller_id text PRIMARY KEY,
                available_licenses int,
                used_licenses int,
                updated_at timestamp
            )
            "#,
            (),
        )
        .await;

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS reseller_links (
                reseller_id text PRIMARY KEY,
                link_id uuid,
                token text,
                url text,
                price_cents bigint,
                tier text,
                billing_period text,
                max_uses int,
                uses int,
                created_at timestamp,
                expires_at timestamp
            )
            "#,
            (),
        )
        .await;

    let _ = session
        .query_unpaged("ALTER TABLE reseller_links ADD token text", ())
        .await;
    let _ = session
        .query_unpaged("ALTER TABLE reseller_links ADD url text", ())
        .await;

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS reseller_sales (
                reseller_id text,
                created_at timestamp,
                id uuid,
                link_id uuid,
                user_email text,
                amount_cents bigint,
                currency text,
                sale_type text,
                payout_percent int,
                payout_cents bigint,
                subscription_id text,
                PRIMARY KEY (reseller_id, created_at, id)
            ) WITH CLUSTERING ORDER BY (created_at DESC, id ASC)
            "#,
            (),
        )
        .await;

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS reseller_subscriptions (
                subscription_id text PRIMARY KEY,
                reseller_id text,
                created_at timestamp
            )
            "#,
            (),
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
