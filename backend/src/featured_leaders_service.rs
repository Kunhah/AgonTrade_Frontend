//! Featured leaders dashboard service.
//!
//! Reads the `featured_leader_metrics` Cassandra table populated by
//! EpochalQuant_Bot's `featured_leaders_recompute` worker, with a Valkey
//! cache layer (default 1h TTL) so the dashboard endpoint doesn't hit
//! Cassandra on every request.
//!
//! Both ends agree on `SNAPSHOT_KEY = "v1"` — bumping this is a coordinated
//! change across the bot worker and this service.

use std::env;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::statement::{Consistency, Statement};
use serde::{Deserialize, Serialize};

const SNAPSHOT_KEY: &str = "v1";
// Independent of SNAPSHOT_KEY (which is the Cassandra partition).
// Bump this when shipping a fix that needs to invalidate any stale
// cache entries written by older Frontend code — e.g. the empty-response
// caching bug fixed alongside this bump (v1 → v2).
const CACHE_KEY: &str = "featured_leaders:v2";
const DEFAULT_CACHE_TTL_SECS: u64 = 3600;
const READ_CONSISTENCY: Consistency = Consistency::One;

#[derive(Debug, thiserror::Error)]
pub enum FeaturedLeadersError {
    #[error("featured leaders service unavailable")]
    Unavailable,
    #[error("database error: {0}")]
    Database(String),
    #[error("serialization error: {0}")]
    Serialization(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeaturedLeaderEntry {
    pub id: String,
    pub name: String,
    pub symbol_label: String,
    pub style: String,
    pub risk_tier: String,
    pub status: String,
    pub error_message: Option<String>,
    pub metrics: Option<FeaturedLeaderMetrics>,
    /// Monte Carlo projection summary, present when the bot worker ran
    /// MC alongside the historical backtest. Always None when status !=
    /// "ok", and None for strategies that don't run MC (e.g. live-HTTP
    /// Phase 2 strategies, multi-asset paths).
    pub monte_carlo: Option<FeaturedLeaderMonteCarlo>,
    pub computed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeaturedLeaderMetrics {
    pub monthly_return_pct: f64,
    pub max_drawdown_pct: f64,
    pub win_rate_pct: f64,
    pub sharpe_ratio: Option<f64>,
    pub total_trades: i32,
    pub backtest_window_start: Option<DateTime<Utc>>,
    pub backtest_window_end: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeaturedLeaderMonteCarlo {
    pub iterations: i32,
    pub expected_monthly_return_pct: f64,
    pub max_drawdown_pct: f64,
    pub win_rate_pct: f64,
    pub sharpe_ratio: Option<f64>,
    pub final_balance_p05: f64,
    pub final_balance_p50: f64,
    pub final_balance_p95: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeaturedLeadersResponse {
    pub snapshot_computed_at: Option<DateTime<Utc>>,
    pub leaders: Vec<FeaturedLeaderEntry>,
}

pub struct FeaturedLeadersService {
    session: Option<Arc<Session>>,
    redis: Option<redis::Client>,
    cache_ttl_secs: u64,
}

impl FeaturedLeadersService {
    pub async fn new_from_env() -> Self {
        let contact_points =
            env::var("CASSANDRA_CONTACT_POINTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        // Featured-leaders data is written by the bot worker and lives in
        // the bot's Cassandra keyspace (default: epochalquant). The general
        // CASSANDRA_KEYSPACE env on the Frontend may be set to a different
        // auth-scoped keyspace (e.g. epochalquant_auth) used by wallet /
        // email / business-leads services — reading from that keyspace
        // gives us an empty auto-created table and the dashboard shows
        // "Coming soon" forever. Use FEATURED_LEADERS_KEYSPACE to override
        // independently; default to the bot's keyspace.
        let keyspace =
            env::var("FEATURED_LEADERS_KEYSPACE").unwrap_or_else(|_| "epochalquant".to_string());
        tracing::info!(
            "FeaturedLeadersService: using keyspace = {keyspace} (override with FEATURED_LEADERS_KEYSPACE)"
        );
        let cache_ttl_secs = env::var("FEATURED_LEADERS_CACHE_TTL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(DEFAULT_CACHE_TTL_SECS);

        let session = match build_session(&contact_points, &keyspace).await {
            Ok(s) => {
                tracing::info!("📦 FeaturedLeadersService initialized with Cassandra");
                Some(Arc::new(s))
            }
            Err(e) => {
                tracing::warn!(
                    "⚠️  FeaturedLeadersService: Cassandra unavailable ({}); endpoint will return 503",
                    e
                );
                None
            }
        };

        let redis = match env::var("VALKEY_URL")
            .ok()
            .or_else(|| Some("redis://127.0.0.1:6379".to_string()))
            .and_then(|url| redis::Client::open(url).ok())
        {
            Some(client) => {
                tracing::info!(
                    "📦 FeaturedLeadersService cache enabled (TTL = {}s)",
                    cache_ttl_secs
                );
                Some(client)
            }
            None => {
                tracing::warn!("⚠️  FeaturedLeadersService: Valkey unavailable; cache disabled");
                None
            }
        };

        Self {
            session,
            redis,
            cache_ttl_secs,
        }
    }

    pub async fn list(&self) -> Result<FeaturedLeadersResponse, FeaturedLeadersError> {
        self.list_inner(false).await
    }

    /// `nocache=true` bypasses the Valkey read AND skips writing back, so
    /// diagnostics can see what's actually in Cassandra without the cache
    /// in the way. Used by the `?nocache=1` query param on the endpoint.
    pub async fn list_nocache(&self) -> Result<FeaturedLeadersResponse, FeaturedLeadersError> {
        self.list_inner(true).await
    }

    async fn list_inner(
        &self,
        bypass_cache: bool,
    ) -> Result<FeaturedLeadersResponse, FeaturedLeadersError> {
        if !bypass_cache {
            if let Some(cached) = self.get_cached().await {
                tracing::debug!(
                    "featured_leaders: cache hit ({} rows)",
                    cached.leaders.len()
                );
                return Ok(cached);
            }
        }
        let session = self
            .session
            .as_ref()
            .ok_or(FeaturedLeadersError::Unavailable)?;
        let response = read_from_cassandra(session).await?;
        tracing::info!(
            "featured_leaders: read {} rows from Cassandra (bypass_cache={})",
            response.leaders.len(),
            bypass_cache,
        );
        // Skip caching empty responses — otherwise the first hit before
        // the bot worker has populated Cassandra would lock in an empty
        // response for the full 1h TTL.
        if !bypass_cache && !response.leaders.is_empty() {
            self.set_cached(&response).await;
        }
        Ok(response)
    }

    async fn get_cached(&self) -> Option<FeaturedLeadersResponse> {
        let client = self.redis.as_ref()?;
        let mut conn = client.get_multiplexed_async_connection().await.ok()?;
        let raw: Option<String> = redis::cmd("GET")
            .arg(CACHE_KEY)
            .query_async(&mut conn)
            .await
            .ok()?;
        let raw = raw?;
        serde_json::from_str(&raw).ok()
    }

    async fn set_cached(&self, response: &FeaturedLeadersResponse) {
        let Some(client) = self.redis.as_ref() else {
            return;
        };
        let payload = match serde_json::to_string(response) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("FeaturedLeadersService: cache serialize failed: {e:?}");
                return;
            }
        };
        let mut conn = match client.get_multiplexed_async_connection().await {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("FeaturedLeadersService: cache connect failed: {e:?}");
                return;
            }
        };
        let _: Result<(), _> = redis::cmd("SETEX")
            .arg(CACHE_KEY)
            .arg(self.cache_ttl_secs)
            .arg(payload)
            .query_async(&mut conn)
            .await;
    }
}

/// One row of `featured_leader_metrics` as read back from Cassandra.
/// Cassandra-side row shape. Uses derive(DeserializeRow) because the
/// 24-column footprint exceeds scylla's tuple DeserializeRow impl arity
/// (16). Field names must match the SELECT column list exactly.
#[derive(scylla::DeserializeRow)]
struct CassandraRow {
    leader_id: String,
    name: String,
    symbol_label: String,
    style: String,
    risk_tier: String,
    monthly_return_pct: Option<f64>,
    max_drawdown_pct: Option<f64>,
    win_rate_pct: Option<f64>,
    sharpe_ratio: Option<f64>,
    total_trades: Option<i32>,
    backtest_window_start: Option<DateTime<Utc>>,
    backtest_window_end: Option<DateTime<Utc>>,
    status: String,
    error_message: Option<String>,
    computed_at: DateTime<Utc>,
    mc_iterations: Option<i32>,
    mc_expected_monthly_return_pct: Option<f64>,
    mc_max_drawdown_pct: Option<f64>,
    mc_win_rate_pct: Option<f64>,
    mc_sharpe_ratio: Option<f64>,
    mc_final_balance_p05: Option<f64>,
    mc_final_balance_p50: Option<f64>,
    mc_final_balance_p95: Option<f64>,
}

async fn read_from_cassandra(
    session: &Session,
) -> Result<FeaturedLeadersResponse, FeaturedLeadersError> {
    let mut stmt = Statement::new(
        "SELECT leader_id, name, symbol_label, style, risk_tier, \
         monthly_return_pct, max_drawdown_pct, win_rate_pct, sharpe_ratio, \
         total_trades, backtest_window_start, backtest_window_end, \
         status, error_message, computed_at, \
         mc_iterations, mc_expected_monthly_return_pct, mc_max_drawdown_pct, \
         mc_win_rate_pct, mc_sharpe_ratio, \
         mc_final_balance_p05, mc_final_balance_p50, mc_final_balance_p95 \
         FROM featured_leader_metrics WHERE snapshot = ?"
            .to_string(),
    );
    stmt.set_consistency(READ_CONSISTENCY);

    let result = session
        .query_unpaged(stmt, (SNAPSHOT_KEY,))
        .await
        .map_err(|e| FeaturedLeadersError::Database(e.to_string()))?;

    let rows = result
        .into_rows_result()
        .map_err(|e| FeaturedLeadersError::Database(e.to_string()))?;
    let iter = rows
        .rows::<CassandraRow>()
        .map_err(|e| FeaturedLeadersError::Database(e.to_string()))?;

    let mut leaders = Vec::new();
    let mut latest: Option<DateTime<Utc>> = None;
    for row in iter {
        let row = row.map_err(|e| FeaturedLeadersError::Database(e.to_string()))?;
        let computed_at = row.computed_at;
        leaders.push(row_to_entry(&row));
        latest = Some(latest.map_or(computed_at, |prev| prev.max(computed_at)));
    }

    Ok(FeaturedLeadersResponse {
        snapshot_computed_at: latest,
        leaders,
    })
}

fn row_to_entry(row: &CassandraRow) -> FeaturedLeaderEntry {
    let metrics = if row.status == "ok" {
        match (
            row.monthly_return_pct,
            row.max_drawdown_pct,
            row.win_rate_pct,
            row.total_trades,
        ) {
            (Some(mret), Some(dd), Some(wr), Some(n)) => Some(FeaturedLeaderMetrics {
                monthly_return_pct: mret,
                max_drawdown_pct: dd,
                win_rate_pct: wr,
                sharpe_ratio: row.sharpe_ratio,
                total_trades: n,
                backtest_window_start: row.backtest_window_start,
                backtest_window_end: row.backtest_window_end,
            }),
            _ => None,
        }
    } else {
        None
    };

    // MC summary present only when all required MC columns are populated.
    // Strategies that don't run MC (multi-asset, HTTP-only) write None for
    // these columns, and we surface that as a None on the entry.
    let monte_carlo = match (
        row.mc_iterations,
        row.mc_expected_monthly_return_pct,
        row.mc_max_drawdown_pct,
        row.mc_win_rate_pct,
        row.mc_final_balance_p05,
        row.mc_final_balance_p50,
        row.mc_final_balance_p95,
    ) {
        (Some(it), Some(em), Some(dd), Some(wr), Some(p05), Some(p50), Some(p95)) => {
            Some(FeaturedLeaderMonteCarlo {
                iterations: it,
                expected_monthly_return_pct: em,
                max_drawdown_pct: dd,
                win_rate_pct: wr,
                sharpe_ratio: row.mc_sharpe_ratio,
                final_balance_p05: p05,
                final_balance_p50: p50,
                final_balance_p95: p95,
            })
        }
        _ => None,
    };

    FeaturedLeaderEntry {
        id: row.leader_id.clone(),
        name: row.name.clone(),
        symbol_label: row.symbol_label.clone(),
        style: row.style.clone(),
        risk_tier: row.risk_tier.clone(),
        status: row.status.clone(),
        error_message: row.error_message.clone(),
        metrics,
        monte_carlo,
        computed_at: Some(row.computed_at),
    }
}

async fn build_session(
    contact_points: &str,
    keyspace: &str,
) -> Result<Session, scylla::errors::NewSessionError> {
    let mut builder = SessionBuilder::new().connection_timeout(Duration::from_secs(5));
    for point in contact_points
        .split(',')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
    {
        builder = builder.known_node(point);
    }
    let session = builder.build().await?;
    let _ = session.use_keyspace(keyspace, true).await;
    // Create the table here in addition to the bot side: the dashboard
    // endpoint needs to work even if the bot worker hasn't started yet
    // (it'll just return an empty leaders array until the worker writes
    // the first snapshot). Schema mirrors the canonical definition in
    // EpochalQuant_Bot::database::cassandra. CREATE IF NOT EXISTS so
    // the bot's identical statement is a no-op when both run.
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS featured_leader_metrics (\
                snapshot text, \
                leader_id text, \
                name text, \
                symbol_label text, \
                style text, \
                risk_tier text, \
                monthly_return_pct double, \
                max_drawdown_pct double, \
                win_rate_pct double, \
                sharpe_ratio double, \
                total_trades int, \
                backtest_window_start timestamp, \
                backtest_window_end timestamp, \
                status text, \
                error_message text, \
                computed_at timestamp, \
                mc_iterations int, \
                mc_expected_monthly_return_pct double, \
                mc_max_drawdown_pct double, \
                mc_win_rate_pct double, \
                mc_sharpe_ratio double, \
                mc_final_balance_p05 double, \
                mc_final_balance_p50 double, \
                mc_final_balance_p95 double, \
                PRIMARY KEY (snapshot, leader_id)\
            ) WITH CLUSTERING ORDER BY (leader_id ASC)",
            &[],
        )
        .await;
    // Idempotent ALTER ADD COLUMN for deployments where the table predates
    // Monte Carlo support (the bot also runs these; whoever wins, the other
    // gets a harmless "already exists" error which we swallow).
    for (column, ty) in [
        ("mc_iterations", "int"),
        ("mc_expected_monthly_return_pct", "double"),
        ("mc_max_drawdown_pct", "double"),
        ("mc_win_rate_pct", "double"),
        ("mc_sharpe_ratio", "double"),
        ("mc_final_balance_p05", "double"),
        ("mc_final_balance_p50", "double"),
        ("mc_final_balance_p95", "double"),
    ] {
        let alter = format!("ALTER TABLE featured_leader_metrics ADD {column} {ty}");
        let _ = session.query_unpaged(alter, &[]).await;
    }
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_row(status: &str, has_metrics: bool) -> CassandraRow {
        CassandraRow {
            leader_id: "btc_trend_follower".into(),
            name: "BTC Trend Follower".into(),
            symbol_label: "BTCUSDT spot".into(),
            style: "1h EMA crossover with ATR stop".into(),
            risk_tier: "medium".into(),
            monthly_return_pct: if has_metrics { Some(6.5) } else { None },
            max_drawdown_pct: if has_metrics { Some(11.0) } else { None },
            win_rate_pct: if has_metrics { Some(51.0) } else { None },
            sharpe_ratio: if has_metrics { Some(1.7) } else { None },
            total_trades: if has_metrics { Some(420) } else { None },
            backtest_window_start: None,
            backtest_window_end: None,
            status: status.into(),
            error_message: None,
            computed_at: Utc::now(),
            mc_iterations: None,
            mc_expected_monthly_return_pct: None,
            mc_max_drawdown_pct: None,
            mc_win_rate_pct: None,
            mc_sharpe_ratio: None,
            mc_final_balance_p05: None,
            mc_final_balance_p50: None,
            mc_final_balance_p95: None,
        }
    }

    #[test]
    fn ok_rows_with_complete_metrics_produce_metrics_object() {
        let entry = row_to_entry(&sample_row("ok", true));
        assert_eq!(entry.status, "ok");
        let m = entry.metrics.expect("ok+complete must yield metrics");
        assert!((m.monthly_return_pct - 6.5).abs() < 1e-9);
        assert_eq!(m.total_trades, 420);
    }

    #[test]
    fn not_yet_implemented_rows_have_no_metrics() {
        let entry = row_to_entry(&sample_row("not_yet_implemented", false));
        assert_eq!(entry.status, "not_yet_implemented");
        assert!(entry.metrics.is_none());
    }

    #[test]
    fn ok_rows_with_partial_metrics_drop_to_none() {
        let mut row = sample_row("ok", true);
        row.monthly_return_pct = None;
        let entry = row_to_entry(&row);
        assert!(entry.metrics.is_none());
    }

    #[test]
    fn mc_summary_present_when_all_required_fields_populated() {
        let mut row = sample_row("ok", true);
        row.mc_iterations = Some(500);
        row.mc_expected_monthly_return_pct = Some(2.3);
        row.mc_max_drawdown_pct = Some(15.0);
        row.mc_win_rate_pct = Some(58.0);
        row.mc_sharpe_ratio = Some(0.9);
        row.mc_final_balance_p05 = Some(8_500.0);
        row.mc_final_balance_p50 = Some(11_200.0);
        row.mc_final_balance_p95 = Some(14_800.0);
        let entry = row_to_entry(&row);
        let mc = entry.monte_carlo.expect("MC present");
        assert_eq!(mc.iterations, 500);
        assert!((mc.expected_monthly_return_pct - 2.3).abs() < 1e-9);
    }

    #[test]
    fn mc_summary_none_when_any_required_mc_field_missing() {
        let mut row = sample_row("ok", true);
        row.mc_iterations = Some(500);
        // missing expected_monthly_return_pct
        row.mc_max_drawdown_pct = Some(15.0);
        row.mc_win_rate_pct = Some(58.0);
        row.mc_final_balance_p05 = Some(8_500.0);
        row.mc_final_balance_p50 = Some(11_200.0);
        row.mc_final_balance_p95 = Some(14_800.0);
        let entry = row_to_entry(&row);
        assert!(entry.monte_carlo.is_none());
    }

    #[test]
    fn snapshot_key_matches_bot_worker_constant() {
        // EpochalQuant_Bot::workers::featured_leaders_recompute::SNAPSHOT_KEY
        // must equal this value. Test pins both sides; if either drifts,
        // recompute writes one partition while the endpoint reads another.
        assert_eq!(SNAPSHOT_KEY, "v1");
    }

    #[test]
    fn cache_key_starts_with_featured_leaders_prefix() {
        // Cache key carries its own version (CACHE_KEY) independent of
        // SNAPSHOT_KEY so we can invalidate Frontend-side cache without
        // forcing the bot to write to a new Cassandra partition.
        assert!(CACHE_KEY.starts_with("featured_leaders:"));
    }
}
