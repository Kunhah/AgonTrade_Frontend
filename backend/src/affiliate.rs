use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::shared::postgres;

/// Minimum gap between commission reversals for the same customer scope. A
/// refund/chargeback webhook that fires repeatedly (provider retries, or a bug)
/// must not claw back the same earnings over and over — within this window a
/// second reversal for the same email/subscription is skipped and logged.
const COMMISSION_REVERSAL_COOLDOWN_SECS: i64 = 3600;
/// Commissions for one payment are written as a tier-1/2/3 burst within the
/// same request (milliseconds apart). When reversing, we treat everything
/// created within this window of the latest un-reversed commission as one batch.
const COMMISSION_REVERSAL_BATCH_WINDOW_SECS: i64 = 10;

/// Coin assumed for an affiliate that hasn't pinned a payout coin yet, used by
/// the per-coin "amount owed" treasury view. Override with
/// `AFFILIATE_DEFAULT_PAYOUT_COIN`.
fn default_payout_coin() -> String {
    std::env::var("AFFILIATE_DEFAULT_PAYOUT_COIN")
        .ok()
        .map(|v| v.trim().to_uppercase())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "USDT".to_string())
}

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
    /// Coin this affiliate is paid in (e.g. "USDT", "USDC", "BTC"). Drives the
    /// per-coin "amount owed" treasury view; falls back to
    /// [`default_payout_coin`] when unset.
    pub payout_coin: Option<String>,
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
    /// Optional coin the affiliate is paid in (normalized to uppercase).
    #[serde(default)]
    pub payout_coin: Option<String>,
    pub email_verified: bool,
    pub wallet_verified: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct AffiliateOwedByCoin {
    /// Coin we owe in (uppercase). Affiliates without a pinned coin are bucketed
    /// under [`default_payout_coin`].
    pub coin: String,
    /// How many affiliates have a positive balance payable in this coin.
    pub affiliates: i64,
    /// Total still owed (available, un-withdrawn balance) in this coin, in USD
    /// cents. This is the treasury float we must hold to pay everyone out.
    pub owed_cents: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AffiliateAnalyticsTotals {
    pub signups: i64,
    pub conversions: i64,
    pub active_subscriptions: i64,
    pub conversion_rate: f64,
    pub revenue_cents: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AffiliateAnalyticsMonthlyPoint {
    pub month: String,
    pub signups: i64,
    pub conversions: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AffiliateAnalyticsTierBreakdown {
    pub tier: i32,
    pub label: String,
    pub customers: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AffiliateAnalytics {
    pub totals: AffiliateAnalyticsTotals,
    pub monthly: Vec<AffiliateAnalyticsMonthlyPoint>,
    pub tier_breakdown: Vec<AffiliateAnalyticsTierBreakdown>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AdminAffiliateTotals {
    pub total_affiliates: i64,
    pub active_affiliates: i64,
    pub signups: i64,
    pub conversions: i64,
    pub active_subscriptions: i64,
    pub conversion_rate: f64,
    pub revenue_cents: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AffiliateLeaderRow {
    pub affiliate: String,
    pub label: Option<String>,
    pub signups: i64,
    pub conversions: i64,
    pub revenue_cents: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AdminAffiliateAnalytics {
    pub totals: AdminAffiliateTotals,
    pub monthly: Vec<AffiliateAnalyticsMonthlyPoint>,
    pub tier_breakdown: Vec<AffiliateAnalyticsTierBreakdown>,
    pub leaderboard: Vec<AffiliateLeaderRow>,
}

/// Canonical monthly list price (cents) per paid tier. Mirrors
/// `analytics::monthly_price_cents` so the affiliate revenue estimate matches the
/// admin analytics MRR figures.
fn affiliate_tier_monthly_price_cents(tier: i32) -> i64 {
    match tier {
        1 => 1470,
        2 => 3470,
        3 => 6970,
        4 => 9970,
        5 => 16970,
        _ => 0,
    }
}

fn tier_label(tier: i32) -> &'static str {
    match tier {
        0 => "Free",
        1 => "Basic",
        2 => "Pro",
        3 => "Advanced",
        4 => "VIP",
        5 => "Fund",
        6 => "Enterprise",
        _ => "Unknown",
    }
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
    pub async fn get_downline(&self, affiliate_address: &str) -> AffiliateDownlineResponse {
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
            SELECT email, crypto_wallet, payout_coin, email_verified, wallet_verified, created_at, updated_at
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
                payout_coin: row.try_get("payout_coin").ok(),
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
            SELECT email, crypto_wallet, payout_coin, email_verified, wallet_verified, created_at, updated_at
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
                payout_coin: row.try_get("payout_coin").ok(),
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
        let payout_coin = normalize_optional_coin(request.payout_coin);
        let now = Utc::now();
        sqlx::query(
            r#"
            INSERT INTO affiliate_whitelist (
                email, crypto_wallet, payout_coin, email_verified, wallet_verified, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (email)
            DO UPDATE SET
                crypto_wallet = EXCLUDED.crypto_wallet,
                payout_coin = EXCLUDED.payout_coin,
                email_verified = EXCLUDED.email_verified,
                wallet_verified = EXCLUDED.wallet_verified,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(&email)
        .bind(crypto_wallet.clone())
        .bind(payout_coin.clone())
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
            payout_coin,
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

    /// Reverse affiliate commissions previously recorded for a customer's
    /// payment when that payment is later refunded or charged back, so the
    /// referring affiliate(s) "lose their part". Inserts compensating NEGATIVE
    /// `affiliate_payouts` rows that offset the original commission — these flow
    /// straight into the affiliate's lifetime/available balance (which is just a
    /// `SUM(amount_cents)`), dropping what we owe and what they can withdraw.
    ///
    /// Safety rails:
    /// * **Idempotent** — each original commission row is reversed at most once,
    ///   enforced by a UNIQUE on `affiliate_commission_reversals.original_payout_id`,
    ///   so a replayed/duplicated webhook can never double-claw.
    /// * **1-hour cooldown** — if a reversal for the same customer scope ran
    ///   within [`COMMISSION_REVERSAL_COOLDOWN_SECS`], this is skipped. Guards
    ///   against a bug or webhook storm clawing back repeatedly.
    /// * **Logged** — every reversal, skip and no-op is emitted via tracing.
    ///
    /// `event_kind` is `"chargeback"` or `"refund"`. Returns the total cents
    /// reversed (0 if nothing matched or the cooldown was active).
    pub async fn reverse_commissions_for_payment(
        &self,
        user_email: Option<&str>,
        subscription_id: Option<&str>,
        event_kind: &str,
    ) -> Result<i64, String> {
        let email = user_email
            .map(|e| e.trim().to_lowercase())
            .filter(|e| !e.is_empty());
        let subscription_id = subscription_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        if email.is_none() && subscription_id.is_none() {
            tracing::warn!(
                "affiliate commission reversal ({event_kind}): no email or subscription_id to scope; skipping"
            );
            return Ok(0);
        }

        // Cooldown: skip if we already reversed for this customer scope within
        // the window. A buggy provider that re-delivers the same refund/dispute
        // must not keep clawing back.
        let cutoff = Utc::now() - chrono::Duration::seconds(COMMISSION_REVERSAL_COOLDOWN_SECS);
        let last_reversal: Option<DateTime<Utc>> = sqlx::query_scalar(
            r#"
            SELECT MAX(created_at)
            FROM affiliate_commission_reversals
            WHERE ($1::TEXT IS NULL OR user_email = $1)
              AND ($2::TEXT IS NULL OR subscription_id = $2)
            "#,
        )
        .bind(email.as_deref())
        .bind(subscription_id.as_deref())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| format!("Failed to read reversal cooldown: {e}"))?;
        if let Some(last) = last_reversal {
            if last > cutoff {
                tracing::warn!(
                    "affiliate commission reversal ({event_kind}) skipped: cooldown active (last reversal at {last}) for email={email:?} subscription_id={subscription_id:?}"
                );
                return Ok(0);
            }
        }

        // Un-reversed positive commissions for this customer, newest first.
        let candidates = sqlx::query(
            r#"
            SELECT p.id, p.affiliate_address, p.amount_cents, p.created_at
            FROM affiliate_payouts p
            WHERE p.amount_cents > 0
              AND p.reason LIKE 'subscription%tier%'
              AND ($1::TEXT IS NULL OR p.user_email = $1)
              AND ($2::TEXT IS NULL OR p.subscription_id = $2)
              AND NOT EXISTS (
                  SELECT 1 FROM affiliate_commission_reversals r
                  WHERE r.original_payout_id = p.id
              )
            ORDER BY p.created_at DESC
            "#,
        )
        .bind(email.as_deref())
        .bind(subscription_id.as_deref())
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to read commissions to reverse: {e}"))?;

        let rows: Vec<(Uuid, String, i64, DateTime<Utc>)> = candidates
            .into_iter()
            .filter_map(|row| {
                Some((
                    row.try_get::<Uuid, _>("id").ok()?,
                    row.try_get::<String, _>("affiliate_address").ok()?,
                    row.try_get::<i64, _>("amount_cents").ok()?,
                    row.try_get::<DateTime<Utc>, _>("created_at").ok()?,
                ))
            })
            .collect();

        let Some(latest) = rows.first().map(|r| r.3) else {
            tracing::info!(
                "affiliate commission reversal ({event_kind}): nothing to reverse for email={email:?} subscription_id={subscription_id:?}"
            );
            return Ok(0);
        };
        // Only reverse the most recent commission batch (one payment), not the
        // affiliate's entire un-reversed history for this customer.
        let batch_cutoff =
            latest - chrono::Duration::seconds(COMMISSION_REVERSAL_BATCH_WINDOW_SECS);

        let now = Utc::now();
        let mut total_reversed = 0i64;
        for (original_id, affiliate_address, amount_cents, created_at) in rows {
            if created_at < batch_cutoff || amount_cents <= 0 {
                continue;
            }
            let reversal_id = Uuid::new_v4();
            let reversal_payout_id = Uuid::new_v4();
            let reason = format!("{event_kind}_reversal");

            let mut tx = self
                .pool
                .begin()
                .await
                .map_err(|e| format!("Failed to begin reversal tx: {e}"))?;

            // Claim the original payout (UNIQUE original_payout_id). If another
            // path already reversed it, this is a no-op and we skip.
            let claimed = sqlx::query(
                r#"
                INSERT INTO affiliate_commission_reversals (
                    id, original_payout_id, reversal_payout_id, affiliate_address,
                    user_email, subscription_id, event_kind, amount_cents, created_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                ON CONFLICT (original_payout_id) DO NOTHING
                "#,
            )
            .bind(reversal_id)
            .bind(original_id)
            .bind(reversal_payout_id)
            .bind(&affiliate_address)
            .bind(email.as_deref())
            .bind(subscription_id.as_deref())
            .bind(event_kind)
            .bind(amount_cents)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to record reversal guard: {e}"))?;

            if claimed.rows_affected() == 0 {
                tx.rollback().await.ok();
                continue;
            }

            // Compensating negative payout. Its reason ("*_reversal") is not a
            // "subscription...tier..." row, so it is never itself a candidate.
            sqlx::query(
                r#"
                INSERT INTO affiliate_payouts (
                    id, affiliate_address, user_email, amount_cents, currency, reason, subscription_id, created_at
                )
                VALUES ($1, $2, $3, $4, 'usd', $5, $6, $7)
                "#,
            )
            .bind(reversal_payout_id)
            .bind(&affiliate_address)
            .bind(email.as_deref())
            .bind(-amount_cents)
            .bind(&reason)
            .bind(subscription_id.as_deref())
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to record reversal payout: {e}"))?;

            tx.commit()
                .await
                .map_err(|e| format!("Failed to commit reversal: {e}"))?;

            total_reversed += amount_cents;
            tracing::info!(
                "affiliate commission reversal ({event_kind}): clawed back {amount_cents} cents from {affiliate_address} (original payout {original_id}) email={email:?} subscription_id={subscription_id:?}"
            );
        }

        tracing::info!(
            "affiliate commission reversal ({event_kind}) complete: {total_reversed} cents reversed for email={email:?} subscription_id={subscription_id:?}"
        );
        Ok(total_reversed)
    }

    /// Total still owed to affiliates, grouped by the coin they're paid in, so
    /// the treasury knows how much of each coin to hold. "Owed" is each
    /// affiliate's available balance: lifetime commissions (already net of any
    /// chargeback/refund reversals) minus everything committed to a withdrawal
    /// (pending/approved/processing/paid). Affiliates with no pinned coin bucket
    /// under [`default_payout_coin`].
    pub async fn owed_by_coin(&self) -> Vec<AffiliateOwedByCoin> {
        let default_coin = default_payout_coin();
        sqlx::query(
            r#"
            WITH earned AS (
                SELECT affiliate_address, COALESCE(SUM(amount_cents), 0)::BIGINT AS lifetime
                FROM affiliate_payouts
                GROUP BY affiliate_address
            ),
            committed AS (
                SELECT principal_id AS affiliate_address,
                       COALESCE(SUM(CASE WHEN status IN ('pending','approved','processing','paid')
                                         THEN amount_cents ELSE 0 END), 0)::BIGINT AS committed
                FROM payout_requests
                WHERE principal_type = 'affiliate'
                GROUP BY principal_id
            ),
            balances AS (
                SELECT e.affiliate_address,
                       GREATEST(e.lifetime - COALESCE(c.committed, 0), 0)::BIGINT AS available
                FROM earned e
                LEFT JOIN committed c ON c.affiliate_address = e.affiliate_address
            )
            SELECT COALESCE(NULLIF(UPPER(TRIM(w.payout_coin)), ''), $1) AS coin,
                   COUNT(*)::BIGINT AS affiliates,
                   COALESCE(SUM(b.available), 0)::BIGINT AS owed_cents
            FROM balances b
            LEFT JOIN affiliate_sellers s ON s.affiliate_address = b.affiliate_address
            LEFT JOIN affiliate_whitelist w ON w.email = s.email
            WHERE b.available > 0
            GROUP BY 1
            ORDER BY owed_cents DESC
            "#,
        )
        .bind(&default_coin)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| {
            Some(AffiliateOwedByCoin {
                coin: row.try_get("coin").ok()?,
                affiliates: row.try_get("affiliates").unwrap_or(0),
                owed_cents: row.try_get("owed_cents").unwrap_or(0),
            })
        })
        .collect()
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

    /// Self-service performance analytics for a single affiliate, graphable on the
    /// affiliate earnings page. Derived from this affiliate's `affiliate_attributions`
    /// joined to `users.tier` (case-insensitive email match). "Paying"/conversion uses
    /// the same definition as admin analytics: `tier > 0 AND is_active = TRUE`.
    pub async fn get_analytics(&self, affiliate_address: &str) -> AffiliateAnalytics {
        // Totals: signups = attributed users; conversions/active = attributed users
        // currently paying. We LEFT JOIN users so attributions without a matching
        // (or deleted) user still count as a signup.
        let totals_row = sqlx::query(
            r#"
            SELECT
                COUNT(*)::BIGINT AS signups,
                COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT AS conversions
            FROM affiliate_attributions a
            LEFT JOIN users u ON LOWER(u.email) = a.email
            WHERE a.affiliate_address = $1
            "#,
        )
        .bind(affiliate_address)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let signups: i64 = totals_row
            .as_ref()
            .and_then(|r| r.try_get("signups").ok())
            .unwrap_or(0);
        let conversions: i64 = totals_row
            .as_ref()
            .and_then(|r| r.try_get("conversions").ok())
            .unwrap_or(0);
        let conversion_rate = if signups > 0 {
            conversions as f64 / signups as f64
        } else {
            0.0
        };

        // Tier distribution of currently-paying referred users (drives tier_breakdown
        // and the revenue estimate). No clean per-affiliate subscription-revenue source
        // exists for affiliate referrals, so revenue_cents is ESTIMATED via the tier
        // monthly list price summed over active paying referred users.
        let tier_rows = sqlx::query(
            r#"
            SELECT u.tier AS tier, COUNT(*)::BIGINT AS customers
            FROM affiliate_attributions a
            JOIN users u ON LOWER(u.email) = a.email
            WHERE a.affiliate_address = $1 AND u.tier > 0 AND u.is_active = TRUE
            GROUP BY u.tier
            ORDER BY u.tier
            "#,
        )
        .bind(affiliate_address)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut tier_breakdown = Vec::with_capacity(tier_rows.len());
        let mut revenue_cents: i64 = 0;
        for row in &tier_rows {
            let tier: i32 = row.try_get("tier").unwrap_or(0);
            let customers: i64 = row.try_get("customers").unwrap_or(0);
            revenue_cents =
                revenue_cents.saturating_add(customers * affiliate_tier_monthly_price_cents(tier));
            tier_breakdown.push(AffiliateAnalyticsTierBreakdown {
                tier,
                label: tier_label(tier).to_string(),
                customers,
            });
        }

        let totals = AffiliateAnalyticsTotals {
            signups,
            conversions,
            active_subscriptions: conversions,
            conversion_rate,
            revenue_cents,
        };

        // Monthly series keyed on the attribution timestamp (no per-referral
        // subscription timestamp exists, so conversions are bucketed by the
        // referred user's attribution month — best-effort, per spec).
        let monthly_rows = sqlx::query(
            r#"
            SELECT
                to_char(a.noted_at, 'YYYY-MM') AS m,
                COUNT(*)::BIGINT AS signups,
                COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT AS conversions
            FROM affiliate_attributions a
            LEFT JOIN users u ON LOWER(u.email) = a.email
            WHERE a.affiliate_address = $1
            GROUP BY m
            "#,
        )
        .bind(affiliate_address)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut by_month: std::collections::HashMap<String, (i64, i64)> =
            std::collections::HashMap::new();
        for row in monthly_rows {
            let m: String = row.try_get("m").unwrap_or_default();
            let s: i64 = row.try_get("signups").unwrap_or(0);
            let c: i64 = row.try_get("conversions").unwrap_or(0);
            by_month.insert(m, (s, c));
        }
        let monthly = zero_filled_months(12)
            .into_iter()
            .map(|month| {
                let (signups, conversions) = by_month.get(&month).copied().unwrap_or((0, 0));
                AffiliateAnalyticsMonthlyPoint {
                    month,
                    signups,
                    conversions,
                }
            })
            .collect();

        AffiliateAnalytics {
            totals,
            monthly,
            tier_breakdown,
        }
    }

    /// Program-wide affiliate analytics for the admin Vault. Aggregates across ALL
    /// affiliates (not one) and adds a leaderboard. Same "paying" definition
    /// (`tier > 0 AND is_active = TRUE`) and revenue estimate (tier list price) as
    /// the per-affiliate `get_analytics`, so the figures reconcile.
    pub async fn get_admin_analytics(&self) -> AdminAffiliateAnalytics {
        // Program totals. total_affiliates = distinct affiliate addresses that have
        // attributed at least one signup; active_affiliates = those with >=1 paying
        // referred user.
        let totals_row = sqlx::query(
            r#"
            SELECT
                COUNT(*)::BIGINT AS signups,
                COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT AS conversions,
                COUNT(DISTINCT a.affiliate_address)::BIGINT AS total_affiliates,
                COUNT(DISTINCT a.affiliate_address) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT AS active_affiliates
            FROM affiliate_attributions a
            LEFT JOIN users u ON LOWER(u.email) = a.email
            "#,
        )
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let signups: i64 = totals_row
            .as_ref()
            .and_then(|r| r.try_get("signups").ok())
            .unwrap_or(0);
        let conversions: i64 = totals_row
            .as_ref()
            .and_then(|r| r.try_get("conversions").ok())
            .unwrap_or(0);
        let total_affiliates: i64 = totals_row
            .as_ref()
            .and_then(|r| r.try_get("total_affiliates").ok())
            .unwrap_or(0);
        let active_affiliates: i64 = totals_row
            .as_ref()
            .and_then(|r| r.try_get("active_affiliates").ok())
            .unwrap_or(0);
        let conversion_rate = if signups > 0 {
            conversions as f64 / signups as f64
        } else {
            0.0
        };

        // Tier distribution of all currently-paying referred users (drives
        // tier_breakdown and the program revenue estimate).
        let tier_rows = sqlx::query(
            r#"
            SELECT u.tier AS tier, COUNT(*)::BIGINT AS customers
            FROM affiliate_attributions a
            JOIN users u ON LOWER(u.email) = a.email
            WHERE u.tier > 0 AND u.is_active = TRUE
            GROUP BY u.tier
            ORDER BY u.tier
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut tier_breakdown = Vec::with_capacity(tier_rows.len());
        let mut revenue_cents: i64 = 0;
        for row in &tier_rows {
            let tier: i32 = row.try_get("tier").unwrap_or(0);
            let customers: i64 = row.try_get("customers").unwrap_or(0);
            revenue_cents =
                revenue_cents.saturating_add(customers * affiliate_tier_monthly_price_cents(tier));
            tier_breakdown.push(AffiliateAnalyticsTierBreakdown {
                tier,
                label: tier_label(tier).to_string(),
                customers,
            });
        }

        let totals = AdminAffiliateTotals {
            total_affiliates,
            active_affiliates,
            signups,
            conversions,
            active_subscriptions: conversions,
            conversion_rate,
            revenue_cents,
        };

        // Program-wide monthly series, bucketed by attribution month.
        let monthly_rows = sqlx::query(
            r#"
            SELECT
                to_char(a.noted_at, 'YYYY-MM') AS m,
                COUNT(*)::BIGINT AS signups,
                COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT AS conversions
            FROM affiliate_attributions a
            LEFT JOIN users u ON LOWER(u.email) = a.email
            GROUP BY m
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut by_month: std::collections::HashMap<String, (i64, i64)> =
            std::collections::HashMap::new();
        for row in monthly_rows {
            let m: String = row.try_get("m").unwrap_or_default();
            let s: i64 = row.try_get("signups").unwrap_or(0);
            let c: i64 = row.try_get("conversions").unwrap_or(0);
            by_month.insert(m, (s, c));
        }
        let monthly = zero_filled_months(12)
            .into_iter()
            .map(|month| {
                let (signups, conversions) = by_month.get(&month).copied().unwrap_or((0, 0));
                AffiliateAnalyticsMonthlyPoint {
                    month,
                    signups,
                    conversions,
                }
            })
            .collect();

        // Leaderboard: top 20 affiliates by paying conversions, then revenue. We compute
        // per-affiliate signups/conversions and a tier-weighted revenue estimate in one
        // pass, then sort in Rust. `username` (if recorded on the attribution) is offered
        // as a human label, falling back to the affiliate address.
        let leader_rows = sqlx::query(
            r#"
            SELECT
                a.affiliate_address AS affiliate,
                MAX(a.username) AS label,
                COUNT(*)::BIGINT AS signups,
                COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT AS conversions,
                COALESCE(SUM(
                    CASE
                        WHEN u.tier > 0 AND u.is_active = TRUE THEN
                            CASE u.tier
                                WHEN 1 THEN 1470 WHEN 2 THEN 3470 WHEN 3 THEN 6970
                                WHEN 4 THEN 9970 WHEN 5 THEN 16970 ELSE 0
                            END
                        ELSE 0
                    END
                ), 0)::BIGINT AS revenue_cents
            FROM affiliate_attributions a
            LEFT JOIN users u ON LOWER(u.email) = a.email
            GROUP BY a.affiliate_address
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut leaderboard: Vec<AffiliateLeaderRow> = leader_rows
            .into_iter()
            .map(|row| {
                let affiliate: String = row.try_get("affiliate").unwrap_or_default();
                let label: Option<String> = row
                    .try_get::<Option<String>, _>("label")
                    .ok()
                    .flatten()
                    .filter(|s| !s.trim().is_empty());
                AffiliateLeaderRow {
                    affiliate,
                    label,
                    signups: row.try_get("signups").unwrap_or(0),
                    conversions: row.try_get("conversions").unwrap_or(0),
                    revenue_cents: row.try_get("revenue_cents").unwrap_or(0),
                }
            })
            .collect();
        leaderboard.sort_by(|a, b| {
            b.conversions
                .cmp(&a.conversions)
                .then(b.revenue_cents.cmp(&a.revenue_cents))
                .then(b.signups.cmp(&a.signups))
        });
        leaderboard.truncate(20);

        AdminAffiliateAnalytics {
            totals,
            monthly,
            tier_breakdown,
            leaderboard,
        }
    }
}

/// Last `n` calendar months as `YYYY-MM`, ascending, ending with the current month.
fn zero_filled_months(n: usize) -> Vec<String> {
    let now = Utc::now();
    let mut year = now.format("%Y").to_string().parse::<i32>().unwrap_or(1970);
    let mut month = now.format("%m").to_string().parse::<i32>().unwrap_or(1);
    let mut out: Vec<String> = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(format!("{year:04}-{month:02}"));
        month -= 1;
        if month == 0 {
            month = 12;
            year -= 1;
        }
    }
    out.reverse();
    out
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

    // Coin each affiliate is paid in, added for the per-coin "amount owed"
    // treasury view. IF NOT EXISTS keeps this safe on pre-existing DBs.
    let _ =
        sqlx::query("ALTER TABLE affiliate_whitelist ADD COLUMN IF NOT EXISTS payout_coin TEXT")
            .execute(pool)
            .await;

    // Idempotency/abuse ledger for commission reversals on refund/chargeback.
    // The UNIQUE on original_payout_id guarantees a single commission row is
    // clawed back at most once, no matter how many times a webhook re-fires.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS affiliate_commission_reversals (
            id UUID PRIMARY KEY,
            original_payout_id UUID NOT NULL UNIQUE,
            reversal_payout_id UUID NOT NULL,
            affiliate_address TEXT NOT NULL,
            user_email TEXT,
            subscription_id TEXT,
            event_kind TEXT NOT NULL,
            amount_cents BIGINT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create affiliate_commission_reversals: {e}"))?;

    // The cooldown lookup filters by customer scope and takes MAX(created_at).
    sqlx::query("CREATE INDEX IF NOT EXISTS affiliate_commission_reversals_scope_idx ON affiliate_commission_reversals(user_email, subscription_id, created_at DESC)")
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to create affiliate_commission_reversals scope index: {e}"))?;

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

/// Normalize a payout-coin ticker: trim, uppercase, drop empties, cap length.
fn normalize_optional_coin(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_uppercase())
        .filter(|v| !v.is_empty())
        .map(|v| v.chars().take(16).collect())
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
