use chrono::{DateTime, Utc};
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
pub struct AffiliateAttribution {
    pub id: Uuid,
    pub affiliate_address: String,
    pub username: String,
    pub email: String,
    pub source: String,
    pub noted_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AffiliatePayout {
    pub id: Uuid,
    pub affiliate_address: String,
    pub user_email: Option<String>,
    pub amount_cents: i64,
    pub currency: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
    pub subscription_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AffiliateRegisterRequest {
    pub affiliate_address: String,
    pub username: String,
    pub email: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AffiliateLinkRequest {
    pub affiliate_address: String,
    pub parent_affiliate_address: String,
}

#[derive(Clone)]
pub struct AffiliateService {
    session: Arc<Session>,
}

impl AffiliateService {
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

    pub async fn record_attribution(
        &self,
        payload: AffiliateRegisterRequest,
    ) -> Result<AffiliateAttribution, String> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let source = payload
            .source
            .unwrap_or_else(|| "onchain_register".to_string());
        let email = payload.email.trim().to_lowercase();

        let mut query = Statement::new(
            "INSERT INTO affiliate_attributions \
             (email, id, affiliate_address, username, source, noted_at, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?) IF NOT EXISTS",
        );
        query.set_consistency(Consistency::Quorum);
        let result = self
            .session
            .query_unpaged(
                query,
                (
                    &email,
                    id,
                    &payload.affiliate_address,
                    &payload.username,
                    &source,
                    now,
                    now,
                ),
            )
            .await
            .map_err(|e| format!("Failed to record attribution: {e}"))?;

        if lwt_was_applied(result)? {
            let _ = self
                .record_affiliate_seller(&payload.affiliate_address, &email, &payload.username, now)
                .await;
            return Ok(AffiliateAttribution {
                id,
                affiliate_address: payload.affiliate_address,
                username: payload.username,
                email,
                source,
                noted_at: now,
            });
        }

        Err("Affiliate attribution already exists".to_string())
    }

    pub async fn find_affiliate_for_email(&self, email: &str) -> Option<AffiliateAttribution> {
        let email = email.trim().to_lowercase();
        let mut query = Statement::new(
            "SELECT id, affiliate_address, username, email, source, noted_at \
             FROM affiliate_attributions WHERE email = ?",
        );
        query.set_consistency(Consistency::Quorum);

        let result = self
            .session
            .query_unpaged(query, (email,))
            .await
            .ok()?;
        let rows_result = result.into_rows_result().ok()?;
        let mut rows = rows_result
            .rows::<(Uuid, String, String, String, String, chrono::DateTime<Utc>)>()
            .ok()?;
        let (id, affiliate_address, username, email, source, noted_at) =
            rows.next().transpose().ok()??;

        Some(AffiliateAttribution {
            id,
            affiliate_address,
            username,
            email,
            source,
            noted_at,
        })
    }

    pub async fn record_payout(
        &self,
        affiliate_address: &str,
        amount_cents: i64,
        reason: &str,
        user_email: Option<String>,
        subscription_id: Option<String>,
    ) -> Result<AffiliatePayout, String> {
        let id = Uuid::new_v4();
        let now = Utc::now();

        let mut query = Statement::new(
            "INSERT INTO affiliate_payouts \
             (affiliate_address, created_at, id, user_email, amount_cents, currency, reason, subscription_id) \
             VALUES (?, ?, ?, ?, ?, 'usd', ?, ?)",
        );
        query.set_consistency(Consistency::Quorum);
        self.session
            .query_unpaged(
                query,
                (
                    affiliate_address,
                    now,
                    id,
                    &user_email,
                    amount_cents,
                    reason,
                    &subscription_id,
                ),
            )
            .await
            .map_err(|e| format!("Failed to record payout: {e}"))?;

        Ok(AffiliatePayout {
            id,
            affiliate_address: affiliate_address.to_string(),
            user_email,
            amount_cents,
            currency: "usd".to_string(),
            reason: reason.to_string(),
            created_at: now,
            subscription_id,
        })
    }

    pub async fn record_affiliate_parent(
        &self,
        affiliate_address: &str,
        parent_affiliate_address: &str,
    ) -> Result<(), String> {
        self.validate_affiliate_link(affiliate_address, parent_affiliate_address)
            .await?;
        let now = Utc::now();
        let mut query = Statement::new(
            "INSERT INTO affiliate_referrals \
             (affiliate_address, parent_affiliate_address, noted_at) \
             VALUES (?, ?, ?)",
        );
        query.set_consistency(Consistency::Quorum);
        self.session
            .query_unpaged(query, (affiliate_address, parent_affiliate_address, now))
            .await
            .map_err(|e| format!("Failed to record affiliate parent: {e}"))?;
        Ok(())
    }

    pub async fn get_affiliate_parent(&self, affiliate_address: &str) -> Option<String> {
        let mut query = Statement::new(
            "SELECT parent_affiliate_address FROM affiliate_referrals WHERE affiliate_address = ?",
        );
        query.set_consistency(Consistency::Quorum);
        let result = self
            .session
            .query_unpaged(query, (affiliate_address,))
            .await
            .ok()?;
        let rows_result = result.into_rows_result().ok()?;
        let mut rows = rows_result.rows::<(Option<String>,)>().ok()?;
        let (parent,) = rows.next().transpose().ok()??;
        parent
    }

    pub async fn is_approved_seller(&self, affiliate_address: &str) -> bool {
        let mut query = Statement::new(
            "SELECT affiliate_address FROM affiliate_sellers WHERE affiliate_address = ?",
        );
        query.set_consistency(Consistency::Quorum);
        let result = match self
            .session
            .query_unpaged(query, (affiliate_address,))
            .await
        {
            Ok(result) => result,
            Err(_) => return false,
        };
        let rows_result = match result.into_rows_result() {
            Ok(rows_result) => rows_result,
            Err(_) => return false,
        };
        let mut rows = match rows_result.rows::<(String,)>() {
            Ok(rows) => rows,
            Err(_) => return false,
        };
        rows.next().transpose().ok().flatten().is_some()
    }

    async fn validate_affiliate_link(
        &self,
        affiliate_address: &str,
        parent_affiliate_address: &str,
    ) -> Result<(), String> {
        if affiliate_address == parent_affiliate_address {
            return Err("Affiliate cannot refer themselves".to_string());
        }

        if !self.is_approved_seller(parent_affiliate_address).await {
            return Err("Referrer is not an approved seller".to_string());
        }

        let mut path: Vec<String> = Vec::new();
        let mut current = Some(parent_affiliate_address.to_string());
        let max_depth = 3usize;

        while let Some(address) = current {
            if path.len() >= max_depth {
                break;
            }
            if address == affiliate_address {
                return Err("Circular referral detected".to_string());
            }
            if path.contains(&address) {
                return Err("Circular referral detected".to_string());
            }
            path.push(address.clone());
            current = self.get_affiliate_parent(&address).await;
        }

        Ok(())
    }

    async fn record_affiliate_seller(
        &self,
        affiliate_address: &str,
        email: &str,
        username: &str,
        now: DateTime<Utc>,
    ) -> Result<(), String> {
        let mut query = Statement::new(
            "INSERT INTO affiliate_sellers \
             (affiliate_address, email, username, created_at) \
             VALUES (?, ?, ?, ?) IF NOT EXISTS",
        );
        query.set_consistency(Consistency::Quorum);
        let _ = self
            .session
            .query_unpaged(query, (affiliate_address, email, username, now))
            .await
            .map_err(|e| format!("Failed to record affiliate seller: {e}"))?;
        Ok(())
    }

    pub async fn resolve_affiliate_chain(
        &self,
        affiliate_address: &str,
        max_depth: usize,
    ) -> Vec<String> {
        if max_depth == 0 {
            return Vec::new();
        }

        let mut chain = Vec::new();
        let mut current = Some(affiliate_address.to_string());

        while let Some(address) = current {
            if chain.len() >= max_depth || chain.contains(&address) {
                break;
            }
            chain.push(address.clone());
            current = self.get_affiliate_parent(&address).await;
        }

        chain
    }

    pub async fn get_payouts_for_affiliate(&self, affiliate_address: &str) -> Vec<AffiliatePayout> {
        let mut query = Statement::new(
            "SELECT id, affiliate_address, user_email, amount_cents, currency, reason, subscription_id, created_at \
             FROM affiliate_payouts WHERE affiliate_address = ?",
        );
        query.set_consistency(Consistency::Quorum);

        let result = match self
            .session
            .query_unpaged(query, (affiliate_address,))
            .await
        {
            Ok(result) => result,
            Err(_) => return Vec::new(),
        };
        let rows_result = match result.into_rows_result() {
            Ok(rows_result) => rows_result,
            Err(_) => return Vec::new(),
        };

        let mut payouts = Vec::new();
        let mut rows = match rows_result
            .rows::<(Uuid, String, Option<String>, i64, String, String, Option<String>, chrono::DateTime<Utc>)>()
        {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };

        while let Some(row) = rows.next().transpose().ok().flatten() {
            let (id, affiliate_address, user_email, amount_cents, currency, reason, subscription_id, created_at) =
                row;
            payouts.push(AffiliatePayout {
                id,
                affiliate_address,
                user_email,
                amount_cents,
                currency,
                reason,
                subscription_id,
                created_at,
            });
        }

        payouts
    }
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
            CREATE TABLE IF NOT EXISTS affiliate_attributions (
                email text PRIMARY KEY,
                id uuid,
                affiliate_address text,
                username text,
                source text,
                noted_at timestamp,
                created_at timestamp
            )
            "#,
            (),
        )
        .await;

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS affiliate_payouts (
                affiliate_address text,
                created_at timestamp,
                id uuid,
                user_email text,
                amount_cents bigint,
                currency text,
                reason text,
                subscription_id text,
                PRIMARY KEY (affiliate_address, created_at, id)
            ) WITH CLUSTERING ORDER BY (created_at DESC, id ASC)
            "#,
            (),
        )
        .await;

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS affiliate_referrals (
                affiliate_address text PRIMARY KEY,
                parent_affiliate_address text,
                noted_at timestamp
            )
            "#,
            (),
        )
        .await;

    let _ = session
        .query_unpaged(
            r#"
            CREATE TABLE IF NOT EXISTS affiliate_sellers (
                affiliate_address text PRIMARY KEY,
                email text,
                username text,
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
