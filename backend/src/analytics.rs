//! Admin analytics: live-computed business metrics derived from the real
//! `users`, `subscription_events`, `crypto_payments`, `user_trials` and
//! `reseller_*` tables. Unlike `business_metrics` (manual / Stripe-webhook
//! monthly figures), everything here is recomputed from source data on each
//! request to the admin endpoint.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::{extract::Query, http::StatusCode, Extension, Json};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use thiserror::Error;

use crate::shared::postgres;

#[derive(Debug, Error)]
pub enum AnalyticsError {
    #[error("database error: {0}")]
    Database(String),
}

#[derive(Debug, Clone)]
pub struct AnalyticsService {
    pool: PgPool,
}

#[derive(Debug, Deserialize)]
pub struct AnalyticsParams {
    /// How many trailing months to include in the time series. Default 12.
    pub months: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalyticsOverview {
    pub generated_at: DateTime<Utc>,
    pub snapshot: Snapshot,
    pub monthly: Vec<MonthlyPoint>,
    pub lifetime: Lifetime,
    pub tier_breakdown: Vec<TierStat>,
    pub source_breakdown: Vec<SourceStat>,
    pub origin_breakdown: Vec<OriginStat>,
    /// Self-reported "How did you hear about us?" answers. Separate from
    /// `origin_breakdown` (tracked links / campaign parameters) by design.
    pub discovery: DiscoveryReport,
    pub reseller: ResellerStat,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub total_users: i64,
    pub active_paying: i64,
    pub free_users: i64,
    pub active_trials: i64,
    pub new_signups_30d: i64,
    pub new_customers_30d: i64,
    pub churned_30d: i64,
    pub mrr_cents: i64,
    pub arr_cents: i64,
    pub arpu_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonthlyPoint {
    pub month: String,
    pub new_customers: i64,
    pub reactivated: i64,
    pub churned: i64,
    pub upgrades: i64,
    pub downgrades: i64,
    pub active_end: i64,
    pub net_change: i64,
    pub churn_rate: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Lifetime {
    pub avg_lifetime_days_churned: Option<f64>,
    pub avg_tenure_days_active: Option<f64>,
    pub ltv_cents: Option<i64>,
    pub trials_started: i64,
    pub trials_converted: i64,
    pub trial_conversion_rate: Option<f64>,
    pub cohorts: Vec<CohortPoint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CohortPoint {
    pub cohort_month: String,
    pub customers: i64,
    pub retained: i64,
    pub retention_rate: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TierStat {
    pub tier: i32,
    pub name: String,
    pub customers: i64,
    pub mrr_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceStat {
    pub source: String,
    pub subscribe_events: i64,
    pub cancel_events: i64,
}

/// Customer acquisition origin. An origin comes from a tracked link or from a
/// direct campaign URL's `origin` / `utm_source` parameter at registration.
#[derive(Debug, Clone, Serialize)]
pub struct OriginStat {
    pub origin: String,
    pub signups: i64,
    pub active_subscriptions: i64,
    pub mrr_cents: i64,
}

/// One self-reported discovery answer and what those accounts became.
#[derive(Debug, Clone, Serialize)]
pub struct DiscoveryStat {
    pub source: String,
    pub signups: i64,
    pub active_subscriptions: i64,
    pub mrr_cents: i64,
}

/// Self-reported discovery with its denominators: `responses` answered out of
/// `eligible_signups` accounts created since the first answer was recorded
/// (the question did not exist before that, so older accounts are excluded).
#[derive(Debug, Clone, Serialize)]
pub struct DiscoveryReport {
    pub responses: i64,
    pub eligible_signups: i64,
    pub since: Option<DateTime<Utc>>,
    pub breakdown: Vec<DiscoveryStat>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResellerStat {
    pub total_sales: i64,
    pub revenue_cents: i64,
    pub active_subscriptions: i64,
}

/// Canonical monthly list price (cents) for a paid tier. Mirrors the monthly
/// prices in `stripe_payment::get_tier_price`; annual plans are normalised to
/// their monthly-equivalent list price for MRR purposes.
///
/// Shared with `marketing_links`, which values each link's attributed accounts
/// with the same ladder so per-link MRR matches the analytics dashboard.
pub(crate) fn monthly_price_cents(tier: i32) -> i64 {
    match tier {
        1 => 1470,
        2 => 3470,
        3 => 6970,
        4 => 9970,
        5 => 16970,
        _ => 0,
    }
}

fn tier_name(tier: i32) -> &'static str {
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

#[derive(Default, Clone)]
struct MonthAgg {
    subs: i64,
    reacts: i64,
    cancels: i64,
    ups: i64,
    downs: i64,
    new_customers: i64,
}

impl AnalyticsService {
    pub async fn new_from_env() -> Result<Self, AnalyticsError> {
        dotenvy::dotenv().ok();
        let database_url = postgres::database_url_from_env()
            .map_err(|_| AnalyticsError::Database("POSTGRES_DATABASE_URL is required".into()))?;
        let pool = postgres::connect(&database_url, 1, 5)
            .await
            .map_err(|e| AnalyticsError::Database(e.to_string()))?;
        Ok(Self { pool })
    }

    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn overview(&self, months: i64) -> Result<AnalyticsOverview, AnalyticsError> {
        let months = months.clamp(1, 60);

        let tier_breakdown = self.tier_breakdown().await?;
        let mrr_cents: i64 = tier_breakdown.iter().map(|t| t.mrr_cents).sum();
        let snapshot = self.snapshot(mrr_cents).await?;
        let monthly = self.monthly_series(months).await?;
        let lifetime = self.lifetime(snapshot.arpu_cents, months).await?;
        let source_breakdown = self.source_breakdown().await?;
        let origin_breakdown = self.origin_breakdown().await?;
        // Fail soft: a missing table must not take down the whole dashboard.
        let discovery = self.discovery_report().await.unwrap_or_else(|err| {
            tracing::warn!("discovery report unavailable: {err}");
            DiscoveryReport { responses: 0, eligible_signups: 0, since: None, breakdown: Vec::new() }
        });
        let reseller = self.reseller_stat().await?;

        Ok(AnalyticsOverview {
            generated_at: Utc::now(),
            snapshot,
            monthly,
            lifetime,
            tier_breakdown,
            source_breakdown,
            origin_breakdown,
            discovery,
            reseller,
            note: "Churn and lifetime are exact for events recorded after the \
                   subscription event log went live. Cancellations that occurred \
                   before then could not be reconstructed, so pre-launch history \
                   is approximate."
                .into(),
        })
    }

    async fn scalar_i64(&self, sql: &str) -> Result<i64, AnalyticsError> {
        sqlx::query_scalar::<_, i64>(sql)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| AnalyticsError::Database(e.to_string()))
    }

    async fn tier_breakdown(&self) -> Result<Vec<TierStat>, AnalyticsError> {
        let rows = sqlx::query(
            "SELECT tier, COUNT(*) AS customers FROM users \
             WHERE tier > 0 AND is_active = TRUE GROUP BY tier ORDER BY tier",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let tier: i32 = row.try_get("tier").unwrap_or_default();
                let customers: i64 = row.try_get("customers").unwrap_or_default();
                TierStat {
                    tier,
                    name: tier_name(tier).to_string(),
                    customers,
                    mrr_cents: customers * monthly_price_cents(tier),
                }
            })
            .collect())
    }

    async fn origin_breakdown(&self) -> Result<Vec<OriginStat>, AnalyticsError> {
        // One attribution per user is enforced in both tables. Link attribution
        // takes precedence over the generic query-parameter attribution, so a
        // user never contributes to two origins.
        let rows = sqlx::query(
            r#"
            WITH attributed AS (
                SELECT user_id, origin FROM marketing_link_attributions
                UNION ALL
                SELECT direct.user_id, direct.origin
                FROM marketing_origin_attributions direct
                WHERE NOT EXISTS (
                    SELECT 1 FROM marketing_link_attributions link
                    WHERE link.user_id = direct.user_id
                )
            )
            SELECT attributed.origin,
                   COUNT(*)::BIGINT AS signups,
                   COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT
                       AS active_subscriptions,
                   COALESCE(SUM(CASE WHEN u.tier > 0 AND u.is_active = TRUE THEN
                       CASE u.tier
                           WHEN 1 THEN 1470 WHEN 2 THEN 3470 WHEN 3 THEN 6970
                           WHEN 4 THEN 9970 WHEN 5 THEN 16970 ELSE 0
                       END
                   ELSE 0 END), 0)::BIGINT AS mrr_cents
            FROM attributed
            JOIN users u ON u.id = attributed.user_id
            GROUP BY attributed.origin
            ORDER BY mrr_cents DESC, active_subscriptions DESC, signups DESC, attributed.origin ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|row| OriginStat {
                origin: row.try_get("origin").unwrap_or_default(),
                signups: row.try_get("signups").unwrap_or_default(),
                active_subscriptions: row.try_get("active_subscriptions").unwrap_or_default(),
                mrr_cents: row.try_get("mrr_cents").unwrap_or_default(),
            })
            .collect())
    }

    async fn discovery_report(&self) -> Result<DiscoveryReport, AnalyticsError> {
        let since: Option<DateTime<Utc>> =
            sqlx::query_scalar("SELECT MIN(reported_at) FROM signup_discovery_reports")
                .fetch_one(&self.pool)
                .await
                .map_err(|e| AnalyticsError::Database(e.to_string()))?;
        let Some(since) = since else {
            return Ok(DiscoveryReport {
                responses: 0,
                eligible_signups: 0,
                since: None,
                breakdown: Vec::new(),
            });
        };
        let eligible_signups: i64 =
            sqlx::query_scalar("SELECT COUNT(*)::BIGINT FROM users WHERE created_at >= $1")
                .bind(since)
                .fetch_one(&self.pool)
                .await
                .map_err(|e| AnalyticsError::Database(e.to_string()))?;
        let rows = sqlx::query(
            r#"
            SELECT d.source,
                   COUNT(*)::BIGINT AS signups,
                   COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE)::BIGINT
                       AS active_subscriptions,
                   COALESCE(SUM(CASE WHEN u.tier > 0 AND u.is_active = TRUE THEN
                       CASE u.tier
                           WHEN 1 THEN 1470 WHEN 2 THEN 3470 WHEN 3 THEN 6970
                           WHEN 4 THEN 9970 WHEN 5 THEN 16970 ELSE 0
                       END
                   ELSE 0 END), 0)::BIGINT AS mrr_cents
            FROM signup_discovery_reports d
            JOIN users u ON u.id = d.user_id
            GROUP BY d.source
            ORDER BY signups DESC, d.source ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;
        let breakdown: Vec<DiscoveryStat> = rows
            .into_iter()
            .map(|row| DiscoveryStat {
                source: row.try_get("source").unwrap_or_default(),
                signups: row.try_get("signups").unwrap_or_default(),
                active_subscriptions: row.try_get("active_subscriptions").unwrap_or_default(),
                mrr_cents: row.try_get("mrr_cents").unwrap_or_default(),
            })
            .collect();
        Ok(DiscoveryReport {
            responses: breakdown.iter().map(|s| s.signups).sum(),
            eligible_signups,
            since: Some(since),
            breakdown,
        })
    }

    async fn snapshot(&self, mrr_cents: i64) -> Result<Snapshot, AnalyticsError> {
        let total_users = self.scalar_i64("SELECT COUNT(*) FROM users").await?;
        let active_paying = self
            .scalar_i64("SELECT COUNT(*) FROM users WHERE tier > 0 AND is_active = TRUE")
            .await?;
        let free_users = self
            .scalar_i64("SELECT COUNT(*) FROM users WHERE tier = 0")
            .await?;
        let active_trials = self
            .scalar_i64("SELECT COUNT(*) FROM user_trials WHERE ends_at > NOW()")
            .await
            .unwrap_or(0);
        let new_signups_30d = self
            .scalar_i64("SELECT COUNT(*) FROM users WHERE created_at > NOW() - INTERVAL '30 days'")
            .await?;
        let new_customers_30d = self
            .scalar_i64(
                "SELECT COUNT(*) FROM ( \
                    SELECT user_id, MIN(occurred_at) AS first_paid FROM subscription_events \
                    WHERE to_tier > 0 AND user_id IS NOT NULL GROUP BY user_id \
                 ) t WHERE first_paid > NOW() - INTERVAL '30 days'",
            )
            .await?;
        let churned_30d = self
            .scalar_i64(
                "SELECT COUNT(*) FROM subscription_events \
                 WHERE event_type = 'cancel' AND occurred_at > NOW() - INTERVAL '30 days'",
            )
            .await?;

        let arr_cents = mrr_cents * 12;
        let arpu_cents = if active_paying > 0 {
            mrr_cents / active_paying
        } else {
            0
        };

        Ok(Snapshot {
            total_users,
            active_paying,
            free_users,
            active_trials,
            new_signups_30d,
            new_customers_30d,
            churned_30d,
            mrr_cents,
            arr_cents,
            arpu_cents,
        })
    }

    async fn monthly_series(&self, months: i64) -> Result<Vec<MonthlyPoint>, AnalyticsError> {
        // Per-month transition counts across all history (we need the full
        // history to compute a correct running active count).
        let event_rows = sqlx::query(
            "SELECT to_char(occurred_at, 'YYYY-MM') AS m, \
                COUNT(*) FILTER (WHERE event_type = 'subscribe')  AS subs, \
                COUNT(*) FILTER (WHERE event_type = 'reactivate') AS reacts, \
                COUNT(*) FILTER (WHERE event_type = 'cancel')     AS cancels, \
                COUNT(*) FILTER (WHERE event_type = 'upgrade')    AS ups, \
                COUNT(*) FILTER (WHERE event_type = 'downgrade')  AS downs \
             FROM subscription_events GROUP BY m",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;

        let mut agg: BTreeMap<String, MonthAgg> = BTreeMap::new();
        for row in event_rows {
            let m: String = row.try_get("m").unwrap_or_default();
            let e = agg.entry(m).or_default();
            e.subs = row.try_get("subs").unwrap_or_default();
            e.reacts = row.try_get("reacts").unwrap_or_default();
            e.cancels = row.try_get("cancels").unwrap_or_default();
            e.ups = row.try_get("ups").unwrap_or_default();
            e.downs = row.try_get("downs").unwrap_or_default();
        }

        // First-paid month per user => new customers per month.
        let new_rows = sqlx::query(
            "SELECT to_char(first_paid, 'YYYY-MM') AS m, COUNT(*) AS c FROM ( \
                SELECT user_id, MIN(occurred_at) AS first_paid FROM subscription_events \
                WHERE to_tier > 0 AND user_id IS NOT NULL GROUP BY user_id \
             ) t GROUP BY m",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;
        for row in new_rows {
            let m: String = row.try_get("m").unwrap_or_default();
            let c: i64 = row.try_get("c").unwrap_or_default();
            agg.entry(m).or_default().new_customers = c;
        }

        // Walk months in order, maintaining a running active-payer count.
        let mut active = 0i64;
        let mut points: Vec<MonthlyPoint> = Vec::with_capacity(agg.len());
        for (month, a) in agg.iter() {
            let active_start = active;
            let net = a.subs + a.reacts - a.cancels;
            active += net;
            // Reactivations not already counted as brand-new customers.
            let reactivated = a.reacts + (a.subs - a.new_customers).max(0);
            let churn_rate = if active_start > 0 {
                (a.cancels as f64 / active_start as f64) * 100.0
            } else {
                0.0
            };
            points.push(MonthlyPoint {
                month: month.clone(),
                new_customers: a.new_customers,
                reactivated,
                churned: a.cancels,
                upgrades: a.ups,
                downgrades: a.downs,
                active_end: active,
                net_change: net,
                churn_rate,
            });
        }

        // Keep only the trailing `months`.
        let start = points.len().saturating_sub(months as usize);
        Ok(points.split_off(start))
    }

    async fn lifetime(&self, arpu_cents: i64, months: i64) -> Result<Lifetime, AnalyticsError> {
        // Average lifetime (days) of churned customers: last cancel - first paid,
        // restricted to users who are not currently paying.
        let avg_lifetime_days_churned: Option<f64> = sqlx::query_scalar(
            "SELECT AVG(EXTRACT(EPOCH FROM (c.last_cancel - p.first_paid)) / 86400.0) FROM \
                (SELECT user_id, MIN(occurred_at) AS first_paid FROM subscription_events \
                    WHERE to_tier > 0 AND user_id IS NOT NULL GROUP BY user_id) p \
                JOIN (SELECT user_id, MAX(occurred_at) AS last_cancel FROM subscription_events \
                    WHERE event_type = 'cancel' AND user_id IS NOT NULL GROUP BY user_id) c \
                    ON c.user_id = p.user_id \
                JOIN users u ON u.id = p.user_id \
             WHERE u.tier = 0 AND c.last_cancel > p.first_paid",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;

        // Average current tenure (days) of active payers.
        let avg_tenure_days_active: Option<f64> = sqlx::query_scalar(
            "SELECT AVG(EXTRACT(EPOCH FROM (NOW() - p.first_paid)) / 86400.0) FROM \
                (SELECT user_id, MIN(occurred_at) AS first_paid FROM subscription_events \
                    WHERE to_tier > 0 AND user_id IS NOT NULL GROUP BY user_id) p \
                JOIN users u ON u.id = p.user_id \
             WHERE u.tier > 0 AND u.is_active = TRUE",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;

        let ltv_cents = avg_lifetime_days_churned
            .filter(|d| *d > 0.0)
            .map(|days| (arpu_cents as f64 * (days / 30.0)).round() as i64);

        let trials_started = self
            .scalar_i64("SELECT COUNT(*) FROM user_trials")
            .await
            .unwrap_or(0);
        // Trials that later resulted in a real paid subscription.
        let trials_converted = self
            .scalar_i64(
                "SELECT COUNT(*) FROM user_trials t WHERE EXISTS ( \
                    SELECT 1 FROM subscription_events se \
                    WHERE se.user_id = t.user_id AND se.to_tier > 0 \
                      AND se.source IN ('stripe','crypto','admin') \
                      AND se.occurred_at >= t.started_at )",
            )
            .await
            .unwrap_or(0);
        let trial_conversion_rate = if trials_started > 0 {
            Some((trials_converted as f64 / trials_started as f64) * 100.0)
        } else {
            None
        };

        // Retention by first-paid cohort.
        let cohort_rows = sqlx::query(
            "SELECT to_char(p.first_paid, 'YYYY-MM') AS m, \
                COUNT(*) AS customers, \
                COUNT(*) FILTER (WHERE u.tier > 0 AND u.is_active = TRUE) AS retained \
             FROM (SELECT user_id, MIN(occurred_at) AS first_paid FROM subscription_events \
                    WHERE to_tier > 0 AND user_id IS NOT NULL GROUP BY user_id) p \
                JOIN users u ON u.id = p.user_id \
             GROUP BY m ORDER BY m",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;
        let mut cohorts: Vec<CohortPoint> = cohort_rows
            .into_iter()
            .map(|row| {
                let cohort_month: String = row.try_get("m").unwrap_or_default();
                let customers: i64 = row.try_get("customers").unwrap_or_default();
                let retained: i64 = row.try_get("retained").unwrap_or_default();
                let retention_rate = if customers > 0 {
                    (retained as f64 / customers as f64) * 100.0
                } else {
                    0.0
                };
                CohortPoint {
                    cohort_month,
                    customers,
                    retained,
                    retention_rate,
                }
            })
            .collect();
        let start = cohorts.len().saturating_sub(months as usize);
        let cohorts = cohorts.split_off(start);

        Ok(Lifetime {
            avg_lifetime_days_churned,
            avg_tenure_days_active,
            ltv_cents,
            trials_started,
            trials_converted,
            trial_conversion_rate,
            cohorts,
        })
    }

    async fn source_breakdown(&self) -> Result<Vec<SourceStat>, AnalyticsError> {
        let rows = sqlx::query(
            "SELECT source, \
                COUNT(*) FILTER (WHERE event_type = 'subscribe') AS subs, \
                COUNT(*) FILTER (WHERE event_type = 'cancel')    AS cancels \
             FROM subscription_events GROUP BY source ORDER BY source",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AnalyticsError::Database(e.to_string()))?;
        Ok(rows
            .into_iter()
            .map(|row| SourceStat {
                source: row.try_get("source").unwrap_or_default(),
                subscribe_events: row.try_get("subs").unwrap_or_default(),
                cancel_events: row.try_get("cancels").unwrap_or_default(),
            })
            .collect())
    }

    async fn reseller_stat(&self) -> Result<ResellerStat, AnalyticsError> {
        // Best-effort: reseller tables exist in the same database.
        let total_sales = self
            .scalar_i64("SELECT COUNT(*) FROM reseller_sales")
            .await
            .unwrap_or(0);
        let revenue_cents =
            sqlx::query_scalar::<_, Option<i64>>("SELECT SUM(amount_cents) FROM reseller_sales")
                .fetch_one(&self.pool)
                .await
                .ok()
                .flatten()
                .unwrap_or(0);
        let active_subscriptions = self
            .scalar_i64("SELECT COUNT(*) FROM reseller_subscriptions")
            .await
            .unwrap_or(0);
        Ok(ResellerStat {
            total_sales,
            revenue_cents,
            active_subscriptions,
        })
    }
}

pub async fn analytics_overview(
    Extension(service): Extension<Arc<AnalyticsService>>,
    Query(params): Query<AnalyticsParams>,
) -> Result<Json<AnalyticsOverview>, (StatusCode, String)> {
    let months = params.months.unwrap_or(12);
    service
        .overview(months)
        .await
        .map(Json)
        .map_err(|e| match e {
            AnalyticsError::Database(message) => (StatusCode::INTERNAL_SERVER_ERROR, message),
        })
}
