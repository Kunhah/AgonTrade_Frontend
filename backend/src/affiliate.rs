use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::shared::postgres;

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AffiliateLeaderboardEntry {
    pub rank: i64,
    pub affiliate_address: String,
    pub username: Option<String>,
    pub referral_count: i64,
    pub total_payout_cents: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AffiliateLeaderboardSort {
    Referrals,
    Earnings,
}

impl AffiliateLeaderboardSort {
    pub fn parse(value: &str) -> Self {
        match value {
            "earnings" => AffiliateLeaderboardSort::Earnings,
            _ => AffiliateLeaderboardSort::Referrals,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AffiliateWhitelistEntry {
    pub email: String,
    pub crypto_wallet: Option<String>,
    pub email_verified: bool,
    pub wallet_verified: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AffiliateRegisterRequest {
    pub affiliate_address: String,
    pub username: String,
    pub email: String,
    pub source: Option<String>,
    /// Optional parent referrer. If set and valid, the chain is recorded immediately
    /// so first-tier commissions split correctly on the next subscription.
    pub parent_affiliate_address: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AffiliateDownlineNode {
    pub affiliate_address: String,
    pub username: Option<String>,
    pub depth: i32,
    pub referral_count: i64,
    pub total_payout_cents: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AffiliateDownlineResponse {
    pub root: String,
    pub nodes: Vec<AffiliateDownlineNode>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AffiliateLinkRequest {
    pub affiliate_address: String,
    pub parent_affiliate_address: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AffiliateWhitelistUpsertRequest {
    pub email: String,
    pub crypto_wallet: Option<String>,
    pub email_verified: bool,
    pub wallet_verified: bool,
}

#[derive(Clone)]
pub struct AffiliateService {
    pool: PgPool,
}

impl AffiliateService {
    pub async fn new_from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env()
            .map_err(|_| "POSTGRES_DATABASE_URL is required".to_string())?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| format!("Failed to connect to Postgres: {e}"))?;
        initialize_schema(&pool).await?;
        Ok(Self { pool })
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
        let whitelist_entry = self.get_whitelist_entry(&email).await;
        let approved = whitelist_entry
            .as_ref()
            .map(|entry| {
                entry.email_verified
                    || entry.wallet_verified
                    || entry
                        .crypto_wallet
                        .as_ref()
                        .map(|wallet| wallet.eq_ignore_ascii_case(payload.affiliate_address.trim()))
                        .unwrap_or(false)
            })
            .unwrap_or(false);

        let inserted = sqlx::query(
            r#"
            INSERT INTO affiliate_attributions (email, id, affiliate_address, username, source, noted_at, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (email) DO NOTHING
            "#,
        )
        .bind(&email)
        .bind(id)
        .bind(&payload.affiliate_address)
        .bind(&payload.username)
        .bind(&source)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to record attribution: {e}"))?
        .rows_affected();

        if inserted == 0 {
            return Err("Affiliate attribution already exists".to_string());
        }

        if approved {
            let _ = self
                .record_affiliate_seller(&payload.affiliate_address, &email, &payload.username, now)
                .await;
        }

        if let Some(parent) = payload
            .parent_affiliate_address
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            // Best-effort: a bad parent code shouldn't fail the registration.
            if let Err(err) = self
                .record_affiliate_parent(&payload.affiliate_address, parent)
                .await
            {
                tracing::warn!(
                    "Could not record affiliate parent {} -> {}: {}",
                    payload.affiliate_address,
                    parent,
                    err
                );
            }
        }

        Ok(AffiliateAttribution {
            id,
            affiliate_address: payload.affiliate_address,
            username: payload.username,
            email,
            source,
            noted_at: now,
        })
    }

    /// Returns the 3-level downline rooted at `affiliate_address` (children, grandchildren,
    /// great-grandchildren). Each node carries its own referral count and lifetime payouts.
    pub async fn get_downline(
        &self,
        affiliate_address: &str,
    ) -> AffiliateDownlineResponse {
        let rows = sqlx::query(
            r#"
            WITH RECURSIVE downline AS (
                SELECT r.affiliate_address, r.parent_affiliate_address, 1 AS depth
                FROM affiliate_referrals r
                WHERE r.parent_affiliate_address = $1
                UNION ALL
                SELECT r.affiliate_address, r.parent_affiliate_address, d.depth + 1
                FROM affiliate_referrals r
                JOIN downline d ON r.parent_affiliate_address = d.affiliate_address
                WHERE d.depth < 3
            ),
            counts AS (
                SELECT a.affiliate_address, COUNT(*)::BIGINT AS referral_count
                FROM affiliate_attributions a
                GROUP BY a.affiliate_address
            ),
            pays AS (
                SELECT affiliate_address, COALESCE(SUM(amount_cents), 0)::BIGINT AS total_cents
                FROM affiliate_payouts
                GROUP BY affiliate_address
            )
            SELECT d.affiliate_address,
                   sel.username AS affiliate_username,
                   d.depth,
                   COALESCE(c.referral_count, 0)::BIGINT AS referral_count,
                   COALESCE(p.total_cents, 0)::BIGINT AS total_payout_cents
            FROM downline d
            LEFT JOIN affiliate_sellers sel ON sel.affiliate_address = d.affiliate_address
            LEFT JOIN counts c ON c.affiliate_address = d.affiliate_address
            LEFT JOIN pays p ON p.affiliate_address = d.affiliate_address
            ORDER BY d.depth ASC, total_payout_cents DESC, d.affiliate_address ASC
            "#,
        )
        .bind(affiliate_address)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        let nodes = rows
            .into_iter()
            .map(|row| AffiliateDownlineNode {
                affiliate_address: row.try_get("affiliate_address").unwrap_or_default(),
                username: row.try_get("affiliate_username").ok().flatten(),
                depth: row.try_get("depth").unwrap_or(0),
                referral_count: row.try_get("referral_count").unwrap_or(0),
                total_payout_cents: row.try_get("total_payout_cents").unwrap_or(0),
            })
            .collect();

        AffiliateDownlineResponse {
            root: affiliate_address.to_string(),
            nodes,
        }
    }

    pub async fn list_whitelist(&self) -> Vec<AffiliateWhitelistEntry> {
        sqlx::query(
            r#"
            SELECT email, crypto_wallet, email_verified, wallet_verified, created_at, updated_at
            FROM affiliate_whitelist
            ORDER BY updated_at DESC, email ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| {
            Some(AffiliateWhitelistEntry {
                email: row.try_get("email").ok()?,
                crypto_wallet: row.try_get("crypto_wallet").ok(),
                email_verified: row.try_get("email_verified").unwrap_or(false),
                wallet_verified: row.try_get("wallet_verified").unwrap_or(false),
                created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
                updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
            })
        })
        .collect()
    }

    pub async fn get_whitelist_entry(&self, email: &str) -> Option<AffiliateWhitelistEntry> {
        let normalized = email.trim().to_lowercase();
        sqlx::query(
            r#"
            SELECT email, crypto_wallet, email_verified, wallet_verified, created_at, updated_at
            FROM affiliate_whitelist
            WHERE email = $1
            "#,
        )
        .bind(normalized)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .and_then(|row| {
            Some(AffiliateWhitelistEntry {
                email: row.try_get("email").ok()?,
                crypto_wallet: row.try_get("crypto_wallet").ok(),
                email_verified: row.try_get("email_verified").unwrap_or(false),
                wallet_verified: row.try_get("wallet_verified").unwrap_or(false),
                created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
                updated_at: row.try_get("updated_at").unwrap_or_else(|_| Utc::now()),
            })
        })
    }

    pub async fn upsert_whitelist(
        &self,
        request: AffiliateWhitelistUpsertRequest,
    ) -> Result<AffiliateWhitelistEntry, String> {
        let email = request.email.trim().to_lowercase();
        if !is_valid_email(&email) {
            return Err("Invalid email format".to_string());
        }
        let crypto_wallet = normalize_optional_wallet(request.crypto_wallet);
        let now = Utc::now();
        sqlx::query(
            r#"
            INSERT INTO affiliate_whitelist (
                email, crypto_wallet, email_verified, wallet_verified, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (email)
            DO UPDATE SET
                crypto_wallet = EXCLUDED.crypto_wallet,
                email_verified = EXCLUDED.email_verified,
                wallet_verified = EXCLUDED.wallet_verified,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(&email)
        .bind(crypto_wallet.clone())
        .bind(request.email_verified)
        .bind(request.wallet_verified)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to upsert affiliate whitelist entry: {e}"))?;
        Ok(AffiliateWhitelistEntry {
            email,
            crypto_wallet,
            email_verified: request.email_verified,
            wallet_verified: request.wallet_verified,
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn delete_whitelist(&self, email: &str) -> Result<(), String> {
        let normalized = email.trim().to_lowercase();
        let deleted = sqlx::query("DELETE FROM affiliate_whitelist WHERE email = $1")
            .bind(normalized)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete affiliate whitelist entry: {e}"))?;
        if deleted.rows_affected() == 0 {
            return Err("Affiliate whitelist entry not found".to_string());
        }
        Ok(())
    }

    pub async fn find_affiliate_for_email(&self, email: &str) -> Option<AffiliateAttribution> {
        sqlx::query(
            r#"
            SELECT id, affiliate_address, username, email, source, noted_at
            FROM affiliate_attributions
            WHERE email = $1
            "#,
        )
        .bind(email.trim().to_lowercase())
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .map(affiliate_attribution_from_row)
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
        sqlx::query(
            r#"
            INSERT INTO affiliate_payouts (
                id, affiliate_address, user_email, amount_cents, currency, reason, subscription_id, created_at
            )
            VALUES ($1, $2, $3, $4, 'usd', $5, $6, $7)
            "#,
        )
        .bind(id)
        .bind(affiliate_address)
        .bind(user_email.clone())
        .bind(amount_cents)
        .bind(reason)
        .bind(subscription_id.clone())
        .bind(now)
        .execute(&self.pool)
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
        sqlx::query(
            r#"
            INSERT INTO affiliate_referrals (affiliate_address, parent_affiliate_address, noted_at)
            VALUES ($1, $2, $3)
            ON CONFLICT (affiliate_address)
            DO UPDATE SET parent_affiliate_address = EXCLUDED.parent_affiliate_address, noted_at = EXCLUDED.noted_at
            "#,
        )
        .bind(affiliate_address)
        .bind(parent_affiliate_address)
        .bind(Utc::now())
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to record affiliate parent: {e}"))?;
        Ok(())
    }

    pub async fn get_affiliate_parent(&self, affiliate_address: &str) -> Option<String> {
        sqlx::query_scalar::<_, Option<String>>(
            "SELECT parent_affiliate_address FROM affiliate_referrals WHERE affiliate_address = $1",
        )
        .bind(affiliate_address)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .flatten()
    }

    pub async fn is_approved_seller(&self, affiliate_address: &str) -> bool {
        sqlx::query_scalar::<_, String>(
            "SELECT affiliate_address FROM affiliate_sellers WHERE affiliate_address = $1",
        )
        .bind(affiliate_address)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .is_some()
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
        let mut path = Vec::new();
        let mut current = Some(parent_affiliate_address.to_string());
        let max_depth = 3usize;
        while let Some(address) = current {
            if path.len() >= max_depth {
                break;
            }
            if address == affiliate_address || path.contains(&address) {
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
        sqlx::query(
            r#"
            INSERT INTO affiliate_sellers (affiliate_address, email, username, created_at)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (affiliate_address) DO NOTHING
            "#,
        )
        .bind(affiliate_address)
        .bind(email)
        .bind(username)
        .bind(now)
        .execute(&self.pool)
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

    pub async fn get_leaderboard(
        &self,
        limit: i64,
        sort_by: AffiliateLeaderboardSort,
        since_days: Option<i64>,
    ) -> Vec<AffiliateLeaderboardEntry> {
        let limit = limit.clamp(1, 100);
        let since_clause = since_days
            .filter(|d| *d > 0)
            .map(|d| {
                format!(
                    "AND created_at >= NOW() - INTERVAL '{} days'",
                    d.clamp(1, 3650)
                )
            })
            .unwrap_or_default();
        let attr_since_clause = since_days
            .filter(|d| *d > 0)
            .map(|d| {
                format!(
                    "WHERE noted_at >= NOW() - INTERVAL '{} days'",
                    d.clamp(1, 3650)
                )
            })
            .unwrap_or_default();
        let order_by = match sort_by {
            AffiliateLeaderboardSort::Referrals => {
                "ORDER BY r.referral_count DESC, total_payout_cents DESC, r.affiliate_address ASC"
            }
            AffiliateLeaderboardSort::Earnings => {
                "ORDER BY total_payout_cents DESC, r.referral_count DESC, r.affiliate_address ASC"
            }
        };
        let sql = format!(
            r#"
            WITH refs AS (
                SELECT a.affiliate_address,
                       COUNT(*) FILTER (
                           WHERE s.email IS NULL OR a.email <> s.email
                       ) AS referral_count
                FROM affiliate_attributions a
                LEFT JOIN affiliate_sellers s ON s.affiliate_address = a.affiliate_address
                {attr_since_clause}
                GROUP BY a.affiliate_address
            ),
            pays AS (
                SELECT affiliate_address, COALESCE(SUM(amount_cents), 0)::BIGINT AS total_cents
                FROM affiliate_payouts
                WHERE 1=1 {since_clause}
                GROUP BY affiliate_address
            )
            SELECT r.affiliate_address,
                   sel.username AS affiliate_username,
                   r.referral_count::BIGINT AS referral_count,
                   COALESCE(p.total_cents, 0)::BIGINT AS total_payout_cents
            FROM refs r
            LEFT JOIN affiliate_sellers sel ON sel.affiliate_address = r.affiliate_address
            LEFT JOIN pays p ON p.affiliate_address = r.affiliate_address
            WHERE r.referral_count > 0 OR COALESCE(p.total_cents, 0) > 0
            {order_by}
            LIMIT $1
            "#
        );
        let rows = sqlx::query(&sql)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();

        rows.into_iter()
            .enumerate()
            .map(|(idx, row)| AffiliateLeaderboardEntry {
                rank: (idx as i64) + 1,
                affiliate_address: row.try_get("affiliate_address").unwrap_or_default(),
                username: row.try_get("affiliate_username").ok().flatten(),
                referral_count: row.try_get("referral_count").unwrap_or_default(),
                total_payout_cents: row.try_get("total_payout_cents").unwrap_or_default(),
            })
            .collect()
    }

    pub async fn get_payouts_for_affiliate(&self, affiliate_address: &str) -> Vec<AffiliatePayout> {
        sqlx::query(
            r#"
            SELECT id, affiliate_address, user_email, amount_cents, currency, reason, created_at, subscription_id
            FROM affiliate_payouts
            WHERE affiliate_address = $1
            ORDER BY created_at DESC, id ASC
            "#,
        )
        .bind(affiliate_address)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(affiliate_payout_from_row)
        .collect()
    }
}

fn affiliate_attribution_from_row(row: sqlx::postgres::PgRow) -> AffiliateAttribution {
    AffiliateAttribution {
        id: row.try_get("id").unwrap_or_else(|_| Uuid::nil()),
        affiliate_address: row.try_get("affiliate_address").unwrap_or_default(),
        username: row.try_get("username").unwrap_or_default(),
        email: row.try_get("email").unwrap_or_default(),
        source: row.try_get("source").unwrap_or_default(),
        noted_at: row.try_get("noted_at").unwrap_or_else(|_| Utc::now()),
    }
}

fn affiliate_payout_from_row(row: sqlx::postgres::PgRow) -> AffiliatePayout {
    AffiliatePayout {
        id: row.try_get("id").unwrap_or_else(|_| Uuid::nil()),
        affiliate_address: row.try_get("affiliate_address").unwrap_or_default(),
        user_email: row.try_get("user_email").unwrap_or(None),
        amount_cents: row.try_get("amount_cents").unwrap_or_default(),
        currency: row
            .try_get("currency")
            .unwrap_or_else(|_| "usd".to_string()),
        reason: row.try_get("reason").unwrap_or_default(),
        created_at: row.try_get("created_at").unwrap_or_else(|_| Utc::now()),
        subscription_id: row.try_get("subscription_id").unwrap_or(None),
    }
}

async fn initialize_schema(pool: &PgPool) -> Result<(), String> {
    let _ = postgres::try_enable_pg_stat_statements(pool).await;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS affiliate_attributions (
            email TEXT PRIMARY KEY,
            id UUID NOT NULL,
            affiliate_address TEXT NOT NULL,
            username TEXT NOT NULL,
            source TEXT NOT NULL,
            noted_at TIMESTAMPTZ NOT NULL,
            created_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create affiliate_attributions: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS affiliate_payouts (
            id UUID PRIMARY KEY,
            affiliate_address TEXT NOT NULL,
            user_email TEXT,
            amount_cents BIGINT NOT NULL,
            currency TEXT NOT NULL,
            reason TEXT NOT NULL,
            subscription_id TEXT,
            created_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create affiliate_payouts: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS affiliate_referrals (
            affiliate_address TEXT PRIMARY KEY,
            parent_affiliate_address TEXT,
            noted_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create affiliate_referrals: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS affiliate_sellers (
            affiliate_address TEXT PRIMARY KEY,
            email TEXT NOT NULL,
            username TEXT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create affiliate_sellers: {e}"))?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS affiliate_whitelist (
            email TEXT PRIMARY KEY,
            crypto_wallet TEXT,
            email_verified BOOLEAN NOT NULL DEFAULT FALSE,
            wallet_verified BOOLEAN NOT NULL DEFAULT FALSE,
            created_at TIMESTAMPTZ NOT NULL,
            updated_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create affiliate_whitelist: {e}"))?;

    sqlx::query("CREATE INDEX IF NOT EXISTS affiliate_payouts_affiliate_created_idx ON affiliate_payouts(affiliate_address, created_at DESC)")
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to create affiliate payouts index: {e}"))?;

    // The downline recursive CTE walks `parent_affiliate_address` (WHERE on the
    // anchor term + the self-join in the recursive term). It's only indexed by
    // the PK on `affiliate_address`, so without this each of the up-to-3
    // recursion levels full-scans the table.
    sqlx::query("CREATE INDEX IF NOT EXISTS affiliate_referrals_parent_idx ON affiliate_referrals(parent_affiliate_address)")
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to create affiliate referrals parent index: {e}"))?;

    // Attribution lookups/aggregation are keyed on `affiliate_address` (GROUP BY
    // for downline counts, JOIN to affiliate_sellers, per-affiliate stats) but
    // the table's PK is `email`, leaving those scans unindexed.
    sqlx::query("CREATE INDEX IF NOT EXISTS affiliate_attributions_address_idx ON affiliate_attributions(affiliate_address)")
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to create affiliate attributions address index: {e}"))?;
    Ok(())
}

fn normalize_optional_wallet(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn is_valid_email(email: &str) -> bool {
    let email = email.trim();
    if email.len() > 254 {
        return false;
    }
    let mut parts = email.split('@');
    let local = match parts.next() {
        Some(part) if !part.is_empty() && part.len() <= 64 => part,
        _ => return false,
    };
    let domain = match parts.next() {
        Some(part) if !part.is_empty() => part,
        _ => return false,
    };
    if parts.next().is_some() {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    !email.chars().any(|c| c.is_whitespace())
}
