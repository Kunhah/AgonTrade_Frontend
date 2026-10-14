//! Trackable marketing links for admin campaigns.
//!
//! Sibling to the QR-code feature, but built for *links* rather than printed
//! codes, and with full funnel attribution. An admin creates a named link in
//! the Vault panel that points at a `target_path` and is tagged with an
//! `origin` (`google_ads`, `facebook_ads`, `twitter`, …) so links can be
//! grouped by acquisition channel. The generated tracking URL is
//! `{base}/l/{code}`. When a visitor opens it:
//!
//!   1. `GET /l/{code}` records a *click* — capturing the browser-sent
//!      parameters (User-Agent, Referer, Accept-Language, client IP, device
//!      class) together with any inbound `utm_*` query params — then 302s to
//!      the campaign target.
//!   2. An `agon_ref={code}` cookie is dropped so a later *signup* is attributed
//!      to the link (`attribute_signup`, called from the register handler).
//!   3. The destination carries `?eqref={code}`, and the SPA posts a *landing*
//!      beacon (`track_landing`) once it has actually rendered. A click is only
//!      a redirect being served; a landing is a human whose browser ran our
//!      JavaScript on the target page. The gap between the two is the traffic
//!      lost to bots, prefetchers and abandoned loads, so the two are counted
//!      separately and never conflated.
//!
//! Conversions and their tier are derived live by joining the per-link
//! attributions against `users.tier`, so the dashboard always reflects the
//! visitor's *current* subscription tier without a second write path. Per-link
//! MRR values those same accounts with `analytics::monthly_price_cents`, the
//! one price ladder the rest of the admin dashboard uses.
//!
//! Every link therefore reports one four-step funnel — clicks → landings →
//! signups → paid — with the drop-off between consecutive steps and the
//! end-to-end rate against the top of the funnel.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    extract::{ConnectInfo, Extension, Path, Query},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Json, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::shared::postgres;

const REF_COOKIE: &str = "agon_ref";
/// A first-party origin tag set by the registration page for campaigns that
/// arrive directly with `?origin=partner_name` or the standard `utm_source`.
/// Tracked-link (`agon_ref`) attribution remains the more specific source.
pub const ORIGIN_COOKIE: &str = "agon_origin";
/// 90 days — how long a click stays attributable to a later signup.
const REF_COOKIE_MAX_AGE_SECS: i64 = 60 * 60 * 24 * 90;

#[derive(Clone)]
pub struct MarketingLinkService {
    pool: PgPool,
}

impl MarketingLinkService {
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

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

// --------------------------------------------------------------------------
// Wire types
// --------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct CreateLinkRequest {
    pub name: String,
    /// Where visitors are sent — a site path (`/register`) or http(s) URL.
    pub target_path: String,
    /// Acquisition channel used to group links (`google_ads`, `facebook_ads`,
    /// `twitter`, `newsletter`, …). Free-form but normalized to a slug.
    pub origin: String,
    /// Optional finer-grained tags, surfaced as `utm_medium` / `utm_campaign`.
    pub medium: Option<String>,
    pub campaign: Option<String>,
    /// Optional custom slug; auto-generated when omitted.
    pub code: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TierCount {
    pub tier: i32,
    pub tier_name: String,
    pub count: i64,
}

/// One step of the acquisition funnel, for a single link, a channel or the
/// whole account. `step_rate` is the conversion against the *previous* step
/// (where visitors are lost); `overall_rate` is against the *first* step
/// (end-to-end yield).
#[derive(Debug, Serialize)]
pub struct FunnelStep {
    /// Stable key: `click` | `landing` | `signup` | `paid`.
    pub key: String,
    pub label: String,
    pub count: i64,
    pub step_rate: f64,
    pub overall_rate: f64,
}

/// Build the canonical four-step funnel. Steps are always emitted, including
/// zeroes, so the dashboard renders a stable shape for a brand-new link.
fn build_funnel(clicks: i64, landings: i64, signups: i64, paid: i64) -> Vec<FunnelStep> {
    let steps = [
        ("click", "Clicks", clicks),
        ("landing", "Reached page", landings),
        ("signup", "Signed up", signups),
        ("paid", "Paid", paid),
    ];
    let first = clicks;
    steps
        .iter()
        .enumerate()
        .map(|(i, (key, label, count))| FunnelStep {
            key: (*key).to_string(),
            label: (*label).to_string(),
            count: *count,
            step_rate: if i == 0 {
                if first > 0 {
                    1.0
                } else {
                    0.0
                }
            } else {
                ratio(*count, steps[i - 1].2)
            },
            overall_rate: ratio(*count, first),
        })
        .collect()
}

/// Monthly recurring revenue implied by a set of attributed accounts at their
/// *current* tier, using the same price ladder as the analytics dashboard.
fn mrr_from_tiers(tiers: &[TierCount]) -> i64 {
    tiers
        .iter()
        .map(|t| t.count * crate::analytics::monthly_price_cents(t.tier))
        .sum()
}

/// Per-link click engagement folded from `marketing_link_clicks`.
#[derive(Default)]
struct ClickStats {
    unique_visitors: i64,
    clicks_7d: i64,
    clicks_30d: i64,
    mobile_clicks: i64,
    desktop_clicks: i64,
    bot_clicks: i64,
    last_click_ms: Option<i64>,
}

/// Per-link page-arrival engagement folded from `marketing_link_landings` —
/// the visitors whose browser actually rendered the campaign target.
#[derive(Default)]
struct LandingStats {
    landing_count: i64,
    unique_landings: i64,
    landings_7d: i64,
    landings_30d: i64,
    last_landing_ms: Option<i64>,
}

/// Per-link signup momentum folded from `marketing_link_attributions`.
#[derive(Default)]
struct SignupStats {
    signups_7d: i64,
    signups_30d: i64,
    last_signup_ms: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct LinkSummary {
    pub id: String,
    pub code: String,
    pub name: String,
    pub target_path: String,
    pub origin: String,
    pub medium: Option<String>,
    pub campaign: Option<String>,
    pub is_active: bool,
    pub tracking_url: String,
    pub click_count: i64,
    /// Distinct visitors (unique client IPs) that opened the link.
    pub unique_visitors: i64,
    /// Clicks in the trailing 7 / 30 days — link momentum.
    pub clicks_7d: i64,
    pub clicks_30d: i64,
    /// Clicks split by device class (mobile+tablet / desktop / bot).
    pub mobile_clicks: i64,
    pub desktop_clicks: i64,
    pub bot_clicks: i64,
    /// The referrer that drove the most clicks (`direct` when none).
    pub top_referrer: Option<String>,
    /// Epoch-ms of the most recent click, if any.
    pub last_click_ms: Option<i64>,
    /// Page arrivals: clicks whose browser actually rendered the target and
    /// posted the landing beacon. Always <= `click_count` in practice.
    pub landing_count: i64,
    /// Distinct browsers (client-minted visitor id, else IP) that arrived.
    pub unique_landings: i64,
    /// Arrivals in the trailing 7 / 30 days.
    pub landings_7d: i64,
    pub landings_30d: i64,
    /// Epoch-ms of the most recent arrival, if any.
    pub last_landing_ms: Option<i64>,
    /// Registered accounts attributed to this link.
    pub signup_count: i64,
    /// Attributed signups in the trailing 7 / 30 days.
    pub signups_7d: i64,
    pub signups_30d: i64,
    /// Epoch-ms of the most recent attributed signup, if any.
    pub last_signup_ms: Option<i64>,
    /// Attributed accounts currently on a paid tier (tier > 0).
    pub subscription_count: i64,
    /// signups / clicks.
    pub signup_rate: f64,
    /// unique visitors / clicks — deduplicated engagement quality.
    pub unique_rate: f64,
    /// subscriptions / signups.
    pub conversion_rate: f64,
    /// landings / clicks — the share of clicks that became a real page view.
    pub landing_rate: f64,
    /// 1 - `landing_rate`: clicks that never rendered the page (bots,
    /// prefetches, abandoned loads). Zero while no landings are recorded at
    /// all, so a link predating the beacon does not read as 100% lost.
    pub drop_off_rate: f64,
    /// signups / landings — of the people who *reached the page*, how many
    /// registered. The headline page-level conversion rate.
    pub visitor_conversion_rate: f64,
    /// subscriptions / clicks — end-to-end yield of the ad spend.
    pub click_to_paid_rate: f64,
    /// Monthly / annual recurring revenue from this link's paid accounts.
    pub mrr_cents: i64,
    pub arr_cents: i64,
    /// MRR per click — the per-click value of this link's traffic.
    pub revenue_per_click_cents: i64,
    /// The four-step funnel with per-step drop-off.
    pub funnel: Vec<FunnelStep>,
    /// Per-tier breakdown of the attributed accounts.
    pub tier_breakdown: Vec<TierCount>,
    pub created_at_ms: i64,
}

#[derive(Debug, Serialize)]
pub struct OriginSummary {
    pub origin: String,
    pub link_count: i64,
    pub click_count: i64,
    pub landing_count: i64,
    pub signup_count: i64,
    pub subscription_count: i64,
    pub mrr_cents: i64,
    /// Funnel for the whole channel, same four steps as a single link.
    pub funnel: Vec<FunnelStep>,
}

/// A single acquisition source within a channel — one origin slug, one
/// affiliate address, or one reseller id.
#[derive(Debug, Serialize)]
pub struct ChannelEntry {
    pub key: String,
    pub label: String,
    pub signup_count: i64,
    pub subscription_count: i64,
    /// subscriptions / signups for this one source.
    pub conversion_rate: f64,
    pub mrr_cents: i64,
}

/// A broad acquisition channel: marketing links, affiliates, or resellers.
/// Unifies every funnel so the admin can compare paid ads against the
/// affiliate and reseller programs side by side, with tier breakdowns.
#[derive(Debug, Serialize)]
pub struct ChannelSummary {
    /// Stable key: `marketing_link` | `affiliate` | `reseller`.
    pub channel: String,
    pub label: String,
    pub signup_count: i64,
    pub subscription_count: i64,
    /// Traffic counts, only meaningful for the tracked-link channel — the
    /// affiliate and reseller programs have no click log, so these stay 0 and
    /// their funnel starts at the signup step.
    pub click_count: i64,
    pub landing_count: i64,
    pub mrr_cents: i64,
    /// subscriptions / signups.
    pub conversion_rate: f64,
    pub tier_breakdown: Vec<TierCount>,
    pub entries: Vec<ChannelEntry>,
}

/// Account-wide rollup across every tracked link — the numbers the admin
/// wants before drilling into an individual campaign.
#[derive(Debug, Serialize, Default)]
pub struct LinksTotals {
    pub link_count: i64,
    pub active_link_count: i64,
    pub click_count: i64,
    pub unique_visitors: i64,
    pub landing_count: i64,
    pub unique_landings: i64,
    pub signup_count: i64,
    pub subscription_count: i64,
    pub mrr_cents: i64,
    pub arr_cents: i64,
    pub landing_rate: f64,
    pub visitor_conversion_rate: f64,
    pub conversion_rate: f64,
    pub click_to_paid_rate: f64,
    pub funnel: Vec<FunnelStep>,
    pub tier_breakdown: Vec<TierCount>,
}

#[derive(Debug, Serialize)]
pub struct LinksOverview {
    pub links: Vec<LinkSummary>,
    pub origins: Vec<OriginSummary>,
    /// Cross-program rollup: marketing links + affiliates + resellers.
    pub channels: Vec<ChannelSummary>,
    /// Aggregate funnel over every link.
    pub totals: LinksTotals,
}

/// One calendar day of a link's funnel. Days with no activity are emitted as
/// zeroes so the trend chart has no gaps.
#[derive(Debug, Serialize)]
pub struct DailyPoint {
    /// `YYYY-MM-DD`, UTC.
    pub day: String,
    pub day_ms: i64,
    pub clicks: i64,
    pub unique_visitors: i64,
    pub landings: i64,
    pub signups: i64,
}

#[derive(Debug, Serialize)]
pub struct LinkTimeseries {
    pub code: String,
    pub name: String,
    pub days: i64,
    pub points: Vec<DailyPoint>,
}

#[derive(Debug, Deserialize)]
pub struct TimeseriesParams {
    /// Trailing window in days. Defaults to 30, clamped to 1..=180.
    pub days: Option<i64>,
}

/// Body of the public landing beacon posted by the SPA once the campaign
/// target has rendered.
#[derive(Debug, Deserialize)]
pub struct LandingRequest {
    pub code: String,
    /// The path the visitor actually landed on.
    pub path: Option<String>,
    /// Opaque per-browser id minted client-side. Counting unique arrivals by
    /// browser rather than by IP keeps carrier NAT and office networks from
    /// collapsing many real visitors into one.
    pub visitor: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct VisitorRow {
    pub email: Option<String>,
    pub username: Option<String>,
    pub tier: i32,
    pub tier_name: String,
    pub subscribed: bool,
    pub attributed_at_ms: i64,
}

// --------------------------------------------------------------------------
// Admin endpoints (mounted under ADMIN_API_PREFIX, behind admin auth)
// --------------------------------------------------------------------------

/// `GET /marketing-links` — every link with funnel metrics, plus an
/// origin-grouped rollup for the channel view.
pub async fn admin_list_links(
    Extension(svc): Extension<Arc<MarketingLinkService>>,
    headers: HeaderMap,
) -> Result<Json<LinksOverview>, (StatusCode, String)> {
    let base_url = public_base_url(&headers);
    let pool = svc.pool();

    let rows = sqlx::query(
        r#"
        SELECT id, code, name, target_path, origin, medium, campaign, is_active,
               click_count,
               (EXTRACT(EPOCH FROM created_at) * 1000)::BIGINT AS created_at_ms
        FROM marketing_links
        ORDER BY created_at DESC
        LIMIT 500
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(db_err)?;

    // Per-(link, current tier) attributed-account counts in one pass.
    let tier_rows = sqlx::query(
        r#"
        SELECT a.link_id AS link_id, COALESCE(u.tier, 0) AS tier, COUNT(*) AS cnt
        FROM marketing_link_attributions a
        LEFT JOIN users u ON u.id = a.user_id
        GROUP BY a.link_id, COALESCE(u.tier, 0)
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(db_err)?;

    // link_id -> (tier -> count)
    let mut by_link: HashMap<Uuid, HashMap<i32, i64>> = HashMap::new();
    for row in &tier_rows {
        let link_id: Uuid = row.get("link_id");
        let tier: i32 = row.get("tier");
        let cnt: i64 = row.get("cnt");
        *by_link.entry(link_id).or_default().entry(tier).or_default() += cnt;
    }

    // Per-link click engagement from the raw event log: unique visitors, recent
    // momentum, device split and recency. Best-effort — a missing/legacy table
    // must never break the dashboard, so we fall back to empty stats.
    let click_rows = sqlx::query(
        r#"
        SELECT link_id,
               COUNT(DISTINCT ip)                                                          AS unique_visitors,
               COUNT(*) FILTER (WHERE created_at > NOW() - INTERVAL '7 days')              AS clicks_7d,
               COUNT(*) FILTER (WHERE created_at > NOW() - INTERVAL '30 days')             AS clicks_30d,
               COUNT(*) FILTER (WHERE device IN ('mobile', 'tablet'))                      AS mobile_clicks,
               COUNT(*) FILTER (WHERE device = 'desktop')                                  AS desktop_clicks,
               COUNT(*) FILTER (WHERE device = 'bot')                                      AS bot_clicks,
               (EXTRACT(EPOCH FROM MAX(created_at)) * 1000)::BIGINT                         AS last_click_ms
        FROM marketing_link_clicks
        GROUP BY link_id
        "#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_else(|err| {
        tracing::warn!("marketing links: click stats rollup failed: {err}");
        Vec::new()
    });
    let mut click_stats: HashMap<Uuid, ClickStats> = HashMap::new();
    for row in &click_rows {
        click_stats.insert(
            row.get("link_id"),
            ClickStats {
                unique_visitors: row.get("unique_visitors"),
                clicks_7d: row.get("clicks_7d"),
                clicks_30d: row.get("clicks_30d"),
                mobile_clicks: row.get("mobile_clicks"),
                desktop_clicks: row.get("desktop_clicks"),
                bot_clicks: row.get("bot_clicks"),
                last_click_ms: row.try_get("last_click_ms").ok(),
            },
        );
    }

    // Per-link page arrivals. Unique arrivals prefer the client-minted visitor
    // id and fall back to IP for beacons that predate it. Best-effort: the
    // dashboard must still render if the landings table is missing.
    let landing_rows = sqlx::query(
        r#"
        SELECT link_id,
               COUNT(*)                                                                    AS landing_count,
               COUNT(DISTINCT COALESCE(NULLIF(visitor, ''), ip))                           AS unique_landings,
               COUNT(*) FILTER (WHERE created_at > NOW() - INTERVAL '7 days')              AS landings_7d,
               COUNT(*) FILTER (WHERE created_at > NOW() - INTERVAL '30 days')             AS landings_30d,
               (EXTRACT(EPOCH FROM MAX(created_at)) * 1000)::BIGINT                        AS last_landing_ms
        FROM marketing_link_landings
        GROUP BY link_id
        "#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_else(|err| {
        tracing::warn!("marketing links: landing stats rollup failed: {err}");
        Vec::new()
    });
    let mut landing_stats: HashMap<Uuid, LandingStats> = HashMap::new();
    for row in &landing_rows {
        landing_stats.insert(
            row.get("link_id"),
            LandingStats {
                landing_count: row.get("landing_count"),
                unique_landings: row.get("unique_landings"),
                landings_7d: row.get("landings_7d"),
                landings_30d: row.get("landings_30d"),
                last_landing_ms: row.try_get("last_landing_ms").ok(),
            },
        );
    }

    // Top referrer per link (most clicks; empty/NULL referrers count as `direct`).
    let referrer_rows = sqlx::query(
        r#"
        SELECT DISTINCT ON (link_id) link_id, ref
        FROM (
            SELECT link_id,
                   COALESCE(NULLIF(referrer, ''), 'direct') AS ref,
                   COUNT(*) AS cnt
            FROM marketing_link_clicks
            GROUP BY link_id, COALESCE(NULLIF(referrer, ''), 'direct')
        ) t
        ORDER BY link_id, cnt DESC
        "#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_else(|err| {
        tracing::warn!("marketing links: top-referrer rollup failed: {err}");
        Vec::new()
    });
    let mut top_referrer: HashMap<Uuid, String> = HashMap::new();
    for row in &referrer_rows {
        top_referrer.insert(row.get("link_id"), row.get("ref"));
    }

    // Time-windowed signup momentum and recency from the attribution log.
    let signup_time_rows = sqlx::query(
        r#"
        SELECT link_id,
               COUNT(*) FILTER (WHERE attributed_at > NOW() - INTERVAL '7 days')  AS signups_7d,
               COUNT(*) FILTER (WHERE attributed_at > NOW() - INTERVAL '30 days') AS signups_30d,
               (EXTRACT(EPOCH FROM MAX(attributed_at)) * 1000)::BIGINT             AS last_signup_ms
        FROM marketing_link_attributions
        GROUP BY link_id
        "#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_else(|err| {
        tracing::warn!("marketing links: signup-timing rollup failed: {err}");
        Vec::new()
    });
    let mut signup_stats: HashMap<Uuid, SignupStats> = HashMap::new();
    for row in &signup_time_rows {
        signup_stats.insert(
            row.get("link_id"),
            SignupStats {
                signups_7d: row.get("signups_7d"),
                signups_30d: row.get("signups_30d"),
                last_signup_ms: row.try_get("last_signup_ms").ok(),
            },
        );
    }

    let mut links = Vec::with_capacity(rows.len());
    let mut origins: HashMap<String, OriginSummary> = HashMap::new();
    // origin slug -> tier -> attributed-account count (for the channel rollup).
    let mut ml_by_origin: HashMap<String, HashMap<i32, i64>> = HashMap::new();
    let mut totals = LinksTotals::default();
    // Account-wide tier -> attributed-account count, folded into the totals.
    let mut totals_tiers: HashMap<i32, i64> = HashMap::new();

    for row in rows {
        let id: Uuid = row.get("id");
        let code: String = row.get("code");
        let origin: String = row.get("origin");
        let click_count: i64 = row.get("click_count");

        let tiers = by_link.remove(&id).unwrap_or_default();
        let signup_count: i64 = tiers.values().copied().sum();
        let subscription_count: i64 = tiers
            .iter()
            .filter(|(tier, _)| **tier > 0)
            .map(|(_, c)| *c)
            .sum();

        let mut tier_breakdown: Vec<TierCount> = tiers
            .into_iter()
            .map(|(tier, count)| TierCount {
                tier,
                tier_name: tier_name(tier).to_string(),
                count,
            })
            .collect();
        tier_breakdown.sort_by_key(|t| t.tier);

        let origin_tiers = ml_by_origin.entry(origin.clone()).or_default();
        for tc in &tier_breakdown {
            *origin_tiers.entry(tc.tier).or_default() += tc.count;
        }

        let clicks = click_stats.remove(&id).unwrap_or_default();
        let landings = landing_stats.remove(&id).unwrap_or_default();
        let signup_timing = signup_stats.remove(&id).unwrap_or_default();
        let signup_rate = ratio(signup_count, click_count);
        let unique_rate = ratio(clicks.unique_visitors, click_count);
        let conversion_rate = ratio(subscription_count, signup_count);
        let landing_rate = ratio(landings.landing_count, click_count);
        // A link created before the beacon shipped has clicks but no landings.
        // Reporting that as "100% lost" would be a lie about the traffic, so
        // drop-off is only meaningful once arrivals exist at all.
        let drop_off_rate = if landings.landing_count > 0 {
            (1.0 - landing_rate).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Prefer deduplicated arrivals as the denominator: the question is what
        // share of *people* who saw the page signed up, not what share of page
        // loads. Fall back to raw arrivals, then to clicks, so the rate stays
        // populated for links with only legacy data.
        let visitor_conversion_rate = if landings.unique_landings > 0 {
            ratio(signup_count, landings.unique_landings)
        } else if landings.landing_count > 0 {
            ratio(signup_count, landings.landing_count)
        } else {
            signup_rate
        };
        let click_to_paid_rate = ratio(subscription_count, click_count);
        let mrr_cents = mrr_from_tiers(&tier_breakdown);
        let funnel = build_funnel(
            click_count,
            landings.landing_count,
            signup_count,
            subscription_count,
        );

        let entry = origins
            .entry(origin.clone())
            .or_insert_with(|| OriginSummary {
                origin: origin.clone(),
                link_count: 0,
                click_count: 0,
                landing_count: 0,
                signup_count: 0,
                subscription_count: 0,
                mrr_cents: 0,
                funnel: Vec::new(),
            });
        entry.link_count += 1;
        entry.click_count += click_count;
        entry.landing_count += landings.landing_count;
        entry.signup_count += signup_count;
        entry.subscription_count += subscription_count;
        entry.mrr_cents += mrr_cents;

        totals.link_count += 1;
        if row.get::<bool, _>("is_active") {
            totals.active_link_count += 1;
        }
        totals.click_count += click_count;
        totals.unique_visitors += clicks.unique_visitors;
        totals.landing_count += landings.landing_count;
        totals.unique_landings += landings.unique_landings;
        totals.signup_count += signup_count;
        totals.subscription_count += subscription_count;
        totals.mrr_cents += mrr_cents;
        for tc in &tier_breakdown {
            *totals_tiers.entry(tc.tier).or_default() += tc.count;
        }

        links.push(LinkSummary {
            tracking_url: tracking_url(&base_url, &code),
            id: id.to_string(),
            code,
            name: row.get("name"),
            target_path: row.get("target_path"),
            origin,
            medium: row.get("medium"),
            campaign: row.get("campaign"),
            is_active: row.get("is_active"),
            click_count,
            unique_visitors: clicks.unique_visitors,
            clicks_7d: clicks.clicks_7d,
            clicks_30d: clicks.clicks_30d,
            mobile_clicks: clicks.mobile_clicks,
            desktop_clicks: clicks.desktop_clicks,
            bot_clicks: clicks.bot_clicks,
            top_referrer: top_referrer.remove(&id),
            last_click_ms: clicks.last_click_ms,
            landing_count: landings.landing_count,
            unique_landings: landings.unique_landings,
            landings_7d: landings.landings_7d,
            landings_30d: landings.landings_30d,
            last_landing_ms: landings.last_landing_ms,
            signup_count,
            signups_7d: signup_timing.signups_7d,
            signups_30d: signup_timing.signups_30d,
            last_signup_ms: signup_timing.last_signup_ms,
            subscription_count,
            signup_rate,
            unique_rate,
            conversion_rate,
            landing_rate,
            drop_off_rate,
            visitor_conversion_rate,
            click_to_paid_rate,
            mrr_cents,
            arr_cents: mrr_cents * 12,
            revenue_per_click_cents: if click_count > 0 {
                mrr_cents / click_count
            } else {
                0
            },
            funnel,
            tier_breakdown,
            created_at_ms: row.get("created_at_ms"),
        });
    }

    // Account-wide rollup, computed once the per-link pass has accumulated.
    totals.arr_cents = totals.mrr_cents * 12;
    totals.landing_rate = ratio(totals.landing_count, totals.click_count);
    totals.visitor_conversion_rate = if totals.unique_landings > 0 {
        ratio(totals.signup_count, totals.unique_landings)
    } else if totals.landing_count > 0 {
        ratio(totals.signup_count, totals.landing_count)
    } else {
        ratio(totals.signup_count, totals.click_count)
    };
    totals.conversion_rate = ratio(totals.subscription_count, totals.signup_count);
    totals.click_to_paid_rate = ratio(totals.subscription_count, totals.click_count);
    totals.funnel = build_funnel(
        totals.click_count,
        totals.landing_count,
        totals.signup_count,
        totals.subscription_count,
    );
    totals.tier_breakdown = {
        let mut breakdown: Vec<TierCount> = totals_tiers
            .into_iter()
            .map(|(tier, count)| TierCount {
                tier,
                tier_name: tier_name(tier).to_string(),
                count,
            })
            .collect();
        breakdown.sort_by_key(|t| t.tier);
        breakdown
    };

    let mut origins: Vec<OriginSummary> = origins.into_values().collect();
    for origin in &mut origins {
        origin.funnel = build_funnel(
            origin.click_count,
            origin.landing_count,
            origin.signup_count,
            origin.subscription_count,
        );
    }
    origins.sort_by(|a, b| b.subscription_count.cmp(&a.subscription_count));

    // ---- Cross-program channel rollup ------------------------------------
    let mut channels = Vec::new();

    // Marketing links, grouped by origin (channel entries = origins).
    let ml_rows: Vec<(String, i32, i64)> = ml_by_origin
        .into_iter()
        .flat_map(|(origin, tiers)| tiers.into_iter().map(move |(t, c)| (origin.clone(), t, c)))
        .collect();
    channels.push(build_channel(
        "marketing_link",
        "Marketing links",
        &ml_rows,
        totals.click_count,
        totals.landing_count,
    ));

    // Affiliates: one attribution row per signup, joined to the user's current
    // tier. Best-effort — a missing table must not break the dashboard.
    let affiliate_rows = sqlx::query(
        r#"
        SELECT a.affiliate_address AS key, COALESCE(u.tier, 0) AS tier, COUNT(*) AS cnt
        FROM affiliate_attributions a
        LEFT JOIN users u ON LOWER(u.email) = LOWER(a.email)
        GROUP BY a.affiliate_address, COALESCE(u.tier, 0)
        "#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_else(|err| {
        tracing::warn!("marketing channel: affiliate rollup failed: {err}");
        Vec::new()
    });
    let affiliate_rows = tier_rows_to_tuples(&affiliate_rows);
    channels.push(build_channel("affiliate", "Affiliates", &affiliate_rows, 0, 0));

    // Resellers: distinct buyers per reseller from the sales ledger, joined to
    // the user's current tier.
    let reseller_rows = sqlx::query(
        r#"
        SELECT s.reseller_id AS key, COALESCE(u.tier, 0) AS tier,
               COUNT(DISTINCT LOWER(s.user_email)) AS cnt
        FROM reseller_sales s
        LEFT JOIN users u ON LOWER(u.email) = LOWER(s.user_email)
        WHERE s.user_email IS NOT NULL
        GROUP BY s.reseller_id, COALESCE(u.tier, 0)
        "#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_else(|err| {
        tracing::warn!("marketing channel: reseller rollup failed: {err}");
        Vec::new()
    });
    let reseller_rows = tier_rows_to_tuples(&reseller_rows);
    channels.push(build_channel("reseller", "Resellers", &reseller_rows, 0, 0));

    Ok(Json(LinksOverview {
        links,
        origins,
        channels,
        totals,
    }))
}

/// Decode `(key TEXT, tier INT, cnt BIGINT)` rows into owned tuples.
fn tier_rows_to_tuples(rows: &[sqlx::postgres::PgRow]) -> Vec<(String, i32, i64)> {
    rows.iter()
        .map(|row| {
            (
                row.get::<String, _>("key"),
                row.get::<i32, _>("tier"),
                row.get::<i64, _>("cnt"),
            )
        })
        .collect()
}

/// Fold `(key, tier, count)` rows into a channel summary: a per-key entry list
/// plus the channel-wide totals and tier breakdown. `click_count` and
/// `landing_count` are only known for the tracked-link channel; the affiliate
/// and reseller programs pass 0 and their funnel therefore starts at signups.
fn build_channel(
    channel: &str,
    label: &str,
    rows: &[(String, i32, i64)],
    click_count: i64,
    landing_count: i64,
) -> ChannelSummary {
    let mut by_key: HashMap<String, HashMap<i32, i64>> = HashMap::new();
    let mut total: HashMap<i32, i64> = HashMap::new();
    for (key, tier, cnt) in rows {
        *by_key
            .entry(key.clone())
            .or_default()
            .entry(*tier)
            .or_default() += *cnt;
        *total.entry(*tier).or_default() += *cnt;
    }

    let mut entries: Vec<ChannelEntry> = by_key
        .into_iter()
        .map(|(key, tiers)| {
            let signup_count: i64 = tiers.values().copied().sum();
            let subscription_count: i64 =
                tiers.iter().filter(|(t, _)| **t > 0).map(|(_, c)| *c).sum();
            let mut entry_tiers: Vec<TierCount> = tiers
                .into_iter()
                .map(|(tier, count)| TierCount {
                    tier,
                    tier_name: tier_name(tier).to_string(),
                    count,
                })
                .collect();
            entry_tiers.sort_by_key(|t| t.tier);
            ChannelEntry {
                label: key.clone(),
                key,
                signup_count,
                subscription_count,
                conversion_rate: ratio(subscription_count, signup_count),
                mrr_cents: mrr_from_tiers(&entry_tiers),
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        b.subscription_count
            .cmp(&a.subscription_count)
            .then(b.signup_count.cmp(&a.signup_count))
    });

    let signup_count: i64 = total.values().copied().sum();
    let subscription_count: i64 = total.iter().filter(|(t, _)| **t > 0).map(|(_, c)| *c).sum();
    let mut tier_breakdown: Vec<TierCount> = total
        .into_iter()
        .map(|(tier, count)| TierCount {
            tier,
            tier_name: tier_name(tier).to_string(),
            count,
        })
        .collect();
    tier_breakdown.sort_by_key(|t| t.tier);

    ChannelSummary {
        channel: channel.to_string(),
        label: label.to_string(),
        signup_count,
        subscription_count,
        click_count,
        landing_count,
        mrr_cents: mrr_from_tiers(&tier_breakdown),
        conversion_rate: ratio(subscription_count, signup_count),
        tier_breakdown,
        entries,
    }
}

pub async fn admin_create_link(
    Extension(svc): Extension<Arc<MarketingLinkService>>,
    headers: HeaderMap,
    Json(request): Json<CreateLinkRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let name = request.name.trim().to_string();
    if name.is_empty() || name.len() > 120 {
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": "Name is required (max 120 chars)."
        })));
    }

    let Some(target_path) = normalize_target_path(&request.target_path) else {
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": "Target must be a site path starting with '/' or an http(s) URL."
        })));
    };

    let origin = normalize_slug(&request.origin, 60);
    if origin.is_empty() {
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": "Origin/channel is required (e.g. google_ads, facebook_ads, twitter)."
        })));
    }
    let medium = optional_slug(request.medium.as_deref(), 60);
    let campaign = optional_slug(request.campaign.as_deref(), 80);

    let code = match request
        .code
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(custom) => {
            if !is_valid_code(custom) {
                return Ok(Json(serde_json::json!({
                    "success": false,
                    "error": "Code must be 3-40 chars: letters, digits, '-' or '_'."
                })));
            }
            custom.to_string()
        }
        None => generate_code(),
    };

    let base_url = public_base_url(&headers);
    let inserted = sqlx::query(
        r#"
        INSERT INTO marketing_links (code, name, target_path, origin, medium, campaign)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (code) DO NOTHING
        RETURNING id, code, name, target_path, origin, medium, campaign, is_active, click_count,
                  (EXTRACT(EPOCH FROM created_at) * 1000)::BIGINT AS created_at_ms
        "#,
    )
    .bind(&code)
    .bind(&name)
    .bind(&target_path)
    .bind(&origin)
    .bind(&medium)
    .bind(&campaign)
    .fetch_optional(svc.pool())
    .await
    .map_err(db_err)?;

    let Some(row) = inserted else {
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": "That code is already in use. Choose another."
        })));
    };

    let id: Uuid = row.get("id");
    let code: String = row.get("code");
    let summary = LinkSummary {
        tracking_url: tracking_url(&base_url, &code),
        id: id.to_string(),
        code,
        name: row.get("name"),
        target_path: row.get("target_path"),
        origin: row.get("origin"),
        medium: row.get("medium"),
        campaign: row.get("campaign"),
        is_active: row.get("is_active"),
        click_count: row.get("click_count"),
        unique_visitors: 0,
        clicks_7d: 0,
        clicks_30d: 0,
        mobile_clicks: 0,
        desktop_clicks: 0,
        bot_clicks: 0,
        top_referrer: None,
        last_click_ms: None,
        landing_count: 0,
        unique_landings: 0,
        landings_7d: 0,
        landings_30d: 0,
        last_landing_ms: None,
        signup_count: 0,
        signups_7d: 0,
        signups_30d: 0,
        last_signup_ms: None,
        subscription_count: 0,
        signup_rate: 0.0,
        unique_rate: 0.0,
        conversion_rate: 0.0,
        landing_rate: 0.0,
        drop_off_rate: 0.0,
        visitor_conversion_rate: 0.0,
        click_to_paid_rate: 0.0,
        mrr_cents: 0,
        arr_cents: 0,
        revenue_per_click_cents: 0,
        funnel: build_funnel(0, 0, 0, 0),
        tier_breakdown: Vec::new(),
        created_at_ms: row.get("created_at_ms"),
    };

    Ok(Json(
        serde_json::json!({ "success": true, "link": summary }),
    ))
}

pub async fn admin_delete_link(
    Extension(svc): Extension<Arc<MarketingLinkService>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let link_id = Uuid::parse_str(id.trim())
        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid id".to_string()))?;

    let result = sqlx::query("DELETE FROM marketing_links WHERE id = $1")
        .bind(link_id)
        .execute(svc.pool())
        .await
        .map_err(db_err)?;

    if result.rows_affected() == 0 {
        return Err((StatusCode::NOT_FOUND, "Link not found".to_string()));
    }
    Ok(Json(serde_json::json!({ "success": true })))
}

/// `GET /marketing-links/{code}/visitors` — the attributed accounts behind a
/// link with their *current* tier, so an admin can see exactly who converted
/// and at what tier.
pub async fn admin_link_visitors(
    Extension(svc): Extension<Arc<MarketingLinkService>>,
    Path(code): Path<String>,
) -> Result<Json<Vec<VisitorRow>>, (StatusCode, String)> {
    if !is_valid_code(&code) {
        return Err((StatusCode::BAD_REQUEST, "Invalid code".to_string()));
    }

    let rows = sqlx::query(
        r#"
        SELECT u.email AS email, u.username AS username, COALESCE(u.tier, 0) AS tier,
               (EXTRACT(EPOCH FROM a.attributed_at) * 1000)::BIGINT AS attributed_at_ms
        FROM marketing_link_attributions a
        JOIN marketing_links l ON l.id = a.link_id
        LEFT JOIN users u ON u.id = a.user_id
        WHERE l.code = $1
        ORDER BY a.attributed_at DESC
        LIMIT 500
        "#,
    )
    .bind(&code)
    .fetch_all(svc.pool())
    .await
    .map_err(db_err)?;

    let visitors = rows
        .into_iter()
        .map(|row| {
            let tier: i32 = row.get("tier");
            VisitorRow {
                email: row.get("email"),
                username: row.get("username"),
                tier,
                tier_name: tier_name(tier).to_string(),
                subscribed: tier > 0,
                attributed_at_ms: row.get("attributed_at_ms"),
            }
        })
        .collect();

    Ok(Json(visitors))
}

/// `GET /marketing-links/{code}/timeseries?days=30` — one row per calendar day
/// with that day's clicks, unique visitors, page arrivals and attributed
/// signups, so the admin can see whether a campaign is building or decaying.
///
/// The day spine is generated in SQL and left-joined, so quiet days come back
/// as explicit zeroes rather than gaps the chart would have to interpolate.
pub async fn admin_link_timeseries(
    Extension(svc): Extension<Arc<MarketingLinkService>>,
    Path(code): Path<String>,
    Query(params): Query<TimeseriesParams>,
) -> Result<Json<LinkTimeseries>, (StatusCode, String)> {
    if !is_valid_code(&code) {
        return Err((StatusCode::BAD_REQUEST, "Invalid code".to_string()));
    }
    let days = params.days.unwrap_or(30).clamp(1, 180);
    let pool = svc.pool();

    let link = sqlx::query("SELECT id, name FROM marketing_links WHERE code = $1")
        .bind(&code)
        .fetch_optional(pool)
        .await
        .map_err(db_err)?
        .ok_or((StatusCode::NOT_FOUND, "Link not found".to_string()))?;
    let link_id: Uuid = link.get("id");
    let name: String = link.get("name");

    let rows = sqlx::query(
        r#"
        WITH spine AS (
            SELECT generate_series(
                DATE_TRUNC('day', NOW()) - MAKE_INTERVAL(days => ($2::INT - 1)),
                DATE_TRUNC('day', NOW()),
                INTERVAL '1 day'
            ) AS day
        ),
        clicks AS (
            SELECT DATE_TRUNC('day', created_at) AS day,
                   COUNT(*) AS clicks,
                   COUNT(DISTINCT ip) AS unique_visitors
            FROM marketing_link_clicks
            WHERE link_id = $1
            GROUP BY 1
        ),
        landings AS (
            SELECT DATE_TRUNC('day', created_at) AS day, COUNT(*) AS landings
            FROM marketing_link_landings
            WHERE link_id = $1
            GROUP BY 1
        ),
        signups AS (
            SELECT DATE_TRUNC('day', attributed_at) AS day, COUNT(*) AS signups
            FROM marketing_link_attributions
            WHERE link_id = $1
            GROUP BY 1
        )
        SELECT TO_CHAR(s.day, 'YYYY-MM-DD') AS day,
               (EXTRACT(EPOCH FROM s.day) * 1000)::BIGINT AS day_ms,
               COALESCE(c.clicks, 0)           AS clicks,
               COALESCE(c.unique_visitors, 0)  AS unique_visitors,
               COALESCE(l.landings, 0)         AS landings,
               COALESCE(g.signups, 0)          AS signups
        FROM spine s
        LEFT JOIN clicks   c ON c.day = s.day
        LEFT JOIN landings l ON l.day = s.day
        LEFT JOIN signups  g ON g.day = s.day
        ORDER BY s.day
        "#,
    )
    .bind(link_id)
    .bind(days as i32)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;

    let points = rows
        .into_iter()
        .map(|row| DailyPoint {
            day: row.get("day"),
            day_ms: row.get("day_ms"),
            clicks: row.get("clicks"),
            unique_visitors: row.get("unique_visitors"),
            landings: row.get("landings"),
            signups: row.get("signups"),
        })
        .collect();

    Ok(Json(LinkTimeseries {
        code,
        name,
        days,
        points,
    }))
}

// --------------------------------------------------------------------------
// Public redirect + click tracking
// --------------------------------------------------------------------------

/// `GET /l/{code}` — record a click (with browser params), drop the attribution
/// cookie, and 302 to the campaign target. Unknown/inactive codes redirect home.
pub async fn redirect_and_track(
    Extension(svc): Extension<Arc<MarketingLinkService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Path(code): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if !is_valid_code(&code) {
        return redirect_response("/", None);
    }
    let pool = svc.pool();

    let row = sqlx::query(
        r#"
        UPDATE marketing_links
        SET click_count = click_count + 1, updated_at = NOW()
        WHERE code = $1 AND is_active = TRUE
        RETURNING id, target_path, origin, medium, campaign
        "#,
    )
    .bind(&code)
    .fetch_optional(pool)
    .await;

    let (link_id, target_path, link_origin, link_medium, link_campaign) = match row {
        Ok(Some(r)) => (
            r.get::<Uuid, _>("id"),
            r.get::<String, _>("target_path"),
            r.get::<String, _>("origin"),
            r.get::<Option<String>, _>("medium"),
            r.get::<Option<String>, _>("campaign"),
        ),
        Ok(None) => return redirect_response("/", None),
        Err(err) => {
            tracing::warn!("marketing link click update failed for {code}: {err}");
            return redirect_response("/", None);
        }
    };

    // Browser-sent identifiers + any inbound utm_* overrides from the URL.
    let referrer = header_str(&headers, header::REFERER);
    let user_agent = header_str(&headers, header::USER_AGENT);
    let accept_language = header_str(&headers, header::ACCEPT_LANGUAGE);
    let ip = crate::resolve_client_ip(&headers, addr).to_string();
    let device = device_class(user_agent.as_deref());
    let utm_source = params.get("utm_source").cloned();
    let utm_medium = params.get("utm_medium").cloned();
    let utm_campaign = params.get("utm_campaign").cloned();

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO marketing_link_clicks
            (link_id, referrer, user_agent, ip, accept_language, device,
             utm_source, utm_medium, utm_campaign)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(link_id)
    .bind(&referrer)
    .bind(&user_agent)
    .bind(&ip)
    .bind(&accept_language)
    .bind(&device)
    .bind(&utm_source)
    .bind(&utm_medium)
    .bind(&utm_campaign)
    .execute(pool)
    .await
    {
        tracing::warn!("marketing link click insert failed for {code}: {err}");
    }

    // Carry the campaign tags onto the destination so client-side analytics
    // (GA/GTM) also sees the channel; inbound utm_* take precedence.
    let location = build_destination(
        &target_path,
        &code,
        utm_source.as_deref().unwrap_or(&link_origin),
        utm_medium.as_deref().or(link_medium.as_deref()),
        utm_campaign.as_deref().or(link_campaign.as_deref()),
    );
    redirect_response(&location, Some(&code))
}

/// `POST /api/public/marketing-links/landing` — record that a visitor's browser
/// actually rendered the campaign target. Posted by the SPA on first mount when
/// it sees `?eqref={code}` or the `agon_ref` cookie.
///
/// A click is a redirect we served; a landing is a page a human saw. Bots,
/// link prefetchers and loads abandoned mid-flight inflate the former and
/// never reach the latter, so recording arrivals separately is what makes the
/// "people who reached the page" number trustworthy.
///
/// Deliberately permissive and silent: it always answers `204`, even for an
/// unknown code or a failed insert. This is fire-and-forget telemetry on a
/// public endpoint — it must never surface an error to a visitor, and must
/// never confirm to a prober whether a given code exists.
pub async fn track_landing(
    Extension(svc): Extension<Arc<MarketingLinkService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(request): Json<LandingRequest>,
) -> StatusCode {
    let code = request.code.trim().to_string();
    if !is_valid_code(&code) {
        return StatusCode::NO_CONTENT;
    }

    let link_id: Option<Uuid> = match sqlx::query_scalar(
        "SELECT id FROM marketing_links WHERE code = $1 AND is_active = TRUE",
    )
    .bind(&code)
    .fetch_optional(svc.pool())
    .await
    {
        Ok(value) => value,
        Err(err) => {
            tracing::warn!("marketing link landing lookup failed for {code}: {err}");
            return StatusCode::NO_CONTENT;
        }
    };
    let Some(link_id) = link_id else {
        return StatusCode::NO_CONTENT;
    };

    // The path is visitor-controlled, so cap it and keep only the path part —
    // a query string can carry tokens we have no business storing.
    let path = request
        .path
        .as_deref()
        .map(|raw| raw.split(['?', '#']).next().unwrap_or("").trim().to_string())
        .filter(|value| !value.is_empty())
        .map(|value| value.chars().take(512).collect::<String>());
    // Visitor ids are client-minted, so treat them as an opaque token and
    // normalize to the same charset as a link code.
    let visitor = request
        .visitor
        .as_deref()
        .map(|raw| normalize_slug(raw, 64))
        .filter(|value| !value.is_empty());
    let user_agent = header_str(&headers, header::USER_AGENT);
    let device = device_class(user_agent.as_deref());
    let ip = crate::resolve_client_ip(&headers, addr).to_string();
    let referrer = header_str(&headers, header::REFERER);

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO marketing_link_landings
            (link_id, code, path, visitor, ip, referrer, user_agent, device)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(link_id)
    .bind(&code)
    .bind(&path)
    .bind(&visitor)
    .bind(&ip)
    .bind(&referrer)
    .bind(&user_agent)
    .bind(&device)
    .execute(svc.pool())
    .await
    {
        tracing::warn!("marketing link landing insert failed for {code}: {err}");
    }

    StatusCode::NO_CONTENT
}

/// Attribute a freshly-registered user to a marketing link via the `agon_ref`
/// cookie. Best-effort and idempotent (one attribution per user); failures are
/// swallowed so they never break registration.
pub async fn attribute_signup(pool: &PgPool, headers: &HeaderMap, user_id: Uuid, email: &str) {
    if let Some(code) = cookie_value(headers, REF_COOKIE).filter(|code| is_valid_code(code)) {
        let link: Option<(Uuid, String)> =
            match sqlx::query_as("SELECT id, origin FROM marketing_links WHERE code = $1")
                .bind(&code)
                .fetch_optional(pool)
                .await
            {
                Ok(value) => value,
                Err(err) => {
                    tracing::warn!("marketing link attribution lookup failed for {code}: {err}");
                    return;
                }
            };
        if let Some((link_id, origin)) = link {
            if let Err(err) = sqlx::query(
                r#"
                INSERT INTO marketing_link_attributions (user_id, link_id, code, origin, email, attributed_at)
                VALUES ($1, $2, $3, $4, $5, NOW())
                ON CONFLICT (user_id) DO NOTHING
                "#,
            )
            .bind(user_id)
            .bind(link_id)
            .bind(&code)
            .bind(&origin)
            .bind(email.trim().to_lowercase())
            .execute(pool)
            .await
            {
                tracing::warn!("marketing link attribution insert failed for {code}: {err}");
            }
            return;
        }
    }

    // Direct campaign URLs do not have a marketing-link code. Persist their
    // single origin parameter separately, with the same one-origin-per-user
    // rule, so subscription and revenue analytics remain attributable.
    let origin = cookie_value(headers, ORIGIN_COOKIE)
        .map(|value| normalize_slug(&value, 60))
        .filter(|value| !value.is_empty());
    let Some(origin) = origin else {
        return;
    };
    if let Err(err) = sqlx::query(
        "INSERT INTO marketing_origin_attributions (user_id, origin, email, attributed_at) \
         VALUES ($1, $2, $3, NOW()) ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(&origin)
    .bind(email.trim().to_lowercase())
    .execute(pool)
    .await
    {
        tracing::warn!("direct origin attribution insert failed for {origin}: {err}");
    }
}

// --------------------------------------------------------------------------
// Helpers
// --------------------------------------------------------------------------

fn db_err(e: sqlx::Error) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

fn ratio(numerator: i64, denominator: i64) -> f64 {
    if denominator > 0 {
        numerator as f64 / denominator as f64
    } else {
        0.0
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
        _ => "Free",
    }
}

fn is_valid_code(code: &str) -> bool {
    let len = code.len();
    (3..=40).contains(&len)
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn generate_code() -> String {
    Uuid::new_v4().simple().to_string()[..10].to_string()
}

/// Lowercase and reduce an arbitrary label to `[a-z0-9_-]`, collapsing other
/// characters to `_`. Used for the origin/medium/campaign tags.
fn normalize_slug(raw: &str, max_len: usize) -> String {
    let slug: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    slug.trim_matches('_').chars().take(max_len).collect()
}

fn optional_slug(raw: Option<&str>, max_len: usize) -> Option<String> {
    raw.map(|value| normalize_slug(value, max_len))
        .filter(|value| !value.is_empty())
}

fn normalize_target_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return None;
    }
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") || trimmed.starts_with('/')
    {
        return Some(trimmed.to_string());
    }
    None
}

fn tracking_url(base_url: &str, code: &str) -> String {
    format!("{}/l/{}", base_url.trim_end_matches('/'), code)
}

fn public_base_url(headers: &HeaderMap) -> String {
    for key in ["PUBLIC_BASE_URL", "APP_BASE_URL", "FRONTEND_BASE_URL"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim().trim_end_matches('/');
            if !value.is_empty() {
                return value.to_string();
            }
        }
    }
    if let Some(host) = header_str(headers, header::HOST) {
        if !host.is_empty() {
            let scheme = if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
                "http"
            } else {
                "https"
            };
            return format!("{scheme}://{host}");
        }
    }
    "https://agontrade.io".to_string()
}

/// Classify the visitor's device from the User-Agent for a quick channel split.
fn device_class(user_agent: Option<&str>) -> String {
    let ua = user_agent.unwrap_or("").to_lowercase();
    if ua.is_empty() {
        return "unknown".to_string();
    }
    if ua.contains("bot") || ua.contains("crawler") || ua.contains("spider") {
        "bot".to_string()
    } else if ua.contains("ipad") || ua.contains("tablet") {
        "tablet".to_string()
    } else if ua.contains("mobi") || ua.contains("android") || ua.contains("iphone") {
        "mobile".to_string()
    } else {
        "desktop".to_string()
    }
}

/// Append `eqref` + utm params to the campaign destination, preserving any
/// query string already present on the target.
fn build_destination(
    target: &str,
    code: &str,
    utm_source: &str,
    utm_medium: Option<&str>,
    utm_campaign: Option<&str>,
) -> String {
    let mut url = String::from(target);
    let mut push = |key: &str, value: &str| {
        if value.is_empty() {
            return;
        }
        let sep = if url.contains('?') { '&' } else { '?' };
        url.push(sep);
        url.push_str(key);
        url.push('=');
        url.push_str(&urlencode(value));
    };
    push("eqref", code);
    push("utm_source", utm_source);
    if let Some(medium) = utm_medium {
        push("utm_medium", medium);
    }
    if let Some(campaign) = utm_campaign {
        push("utm_campaign", campaign);
    }
    url
}

/// Minimal percent-encoding for the handful of characters that can appear in a
/// normalized slug ending up in a query value. Slugs are already `[a-z0-9_-]`,
/// so this only guards inbound utm_* values echoed back.
fn urlencode(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
                c.to_string()
            } else {
                format!("%{:02X}", c as u32 & 0xFF)
            }
        })
        .collect()
}

fn redirect_response(location: &str, agon_ref: Option<&str>) -> Response {
    let mut headers = HeaderMap::new();
    if let Ok(value) = location.parse() {
        headers.insert(header::LOCATION, value);
    }
    if let Some(code) = agon_ref {
        let cookie =
            format!("{REF_COOKIE}={code}; Path=/; Max-Age={REF_COOKIE_MAX_AGE_SECS}; SameSite=Lax");
        if let Ok(value) = cookie.parse() {
            headers.insert(header::SET_COOKIE, value);
        }
    }
    (StatusCode::FOUND, headers).into_response()
}

fn header_str(headers: &HeaderMap, key: header::HeaderName) -> Option<String> {
    headers
        .get(key)
        .and_then(|value| value.to_str().ok())
        .map(|s| s.to_string())
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let part = part.trim();
        if let Some((k, v)) = part.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

async fn initialize_schema(pool: &PgPool) -> Result<(), String> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketing_links (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            code TEXT UNIQUE NOT NULL,
            name TEXT NOT NULL,
            target_path TEXT NOT NULL,
            origin TEXT NOT NULL,
            medium TEXT,
            campaign TEXT,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            click_count BIGINT NOT NULL DEFAULT 0,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            CONSTRAINT marketing_links_code_format CHECK (code ~ '^[A-Za-z0-9_-]{3,40}$')
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_links: {e}"))?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS marketing_links_origin_idx ON marketing_links(origin, created_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_links origin index: {e}"))?;

    // Per-click event log with the browser-sent identifiers used to attribute
    // and segment traffic.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketing_link_clicks (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            link_id UUID NOT NULL REFERENCES marketing_links(id) ON DELETE CASCADE,
            referrer TEXT,
            user_agent TEXT,
            ip TEXT,
            accept_language TEXT,
            device TEXT,
            utm_source TEXT,
            utm_medium TEXT,
            utm_campaign TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_link_clicks: {e}"))?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS marketing_link_clicks_link_idx ON marketing_link_clicks(link_id, created_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_link_clicks index: {e}"))?;

    // Page-arrival event log. Separate from the click log on purpose: a click
    // is a redirect served, an arrival is a rendered page. Keeping both lets
    // the dashboard show the gap between them instead of guessing.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketing_link_landings (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            link_id UUID NOT NULL REFERENCES marketing_links(id) ON DELETE CASCADE,
            code TEXT NOT NULL,
            path TEXT,
            visitor TEXT,
            ip TEXT,
            referrer TEXT,
            user_agent TEXT,
            device TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_link_landings: {e}"))?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS marketing_link_landings_link_idx ON marketing_link_landings(link_id, created_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_link_landings index: {e}"))?;

    // Signup attribution: at most one link per user (the first that converts).
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketing_link_attributions (
            user_id UUID PRIMARY KEY,
            link_id UUID NOT NULL REFERENCES marketing_links(id) ON DELETE CASCADE,
            code TEXT NOT NULL,
            origin TEXT NOT NULL,
            email TEXT,
            attributed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_link_attributions: {e}"))?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS marketing_link_attributions_link_idx ON marketing_link_attributions(link_id)",
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_link_attributions index: {e}"))?;

    // Direct `?origin=` / `?utm_source=` campaign attribution. Keep it
    // separate from tracked links because those retain link-level detail.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS marketing_origin_attributions (
            user_id UUID PRIMARY KEY,
            origin TEXT NOT NULL,
            email TEXT,
            attributed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_origin_attributions: {e}"))?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS marketing_origin_attributions_origin_idx ON marketing_origin_attributions(origin, attributed_at DESC)",
    )
    .execute(pool)
    .await
    .map_err(|e| format!("Failed to create marketing_origin_attributions index: {e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tier(t: i32, count: i64) -> TierCount {
        TierCount {
            tier: t,
            tier_name: tier_name(t).to_string(),
            count,
        }
    }

    #[test]
    fn funnel_reports_step_and_overall_rates() {
        // 1000 clicks -> 800 reached the page -> 200 signed up -> 50 paid.
        let funnel = build_funnel(1000, 800, 200, 50);
        assert_eq!(funnel.len(), 4);

        assert_eq!(funnel[0].key, "click");
        assert_eq!(funnel[0].count, 1000);
        assert!((funnel[0].step_rate - 1.0).abs() < 1e-9);

        // Landings are measured against clicks, both as a step and end-to-end.
        assert!((funnel[1].step_rate - 0.8).abs() < 1e-9);
        assert!((funnel[1].overall_rate - 0.8).abs() < 1e-9);

        // Signups convert 200/800 of arrivals but only 200/1000 of clicks —
        // conflating those two is exactly the error the funnel exists to avoid.
        assert!((funnel[2].step_rate - 0.25).abs() < 1e-9);
        assert!((funnel[2].overall_rate - 0.2).abs() < 1e-9);

        assert!((funnel[3].step_rate - 0.25).abs() < 1e-9);
        assert!((funnel[3].overall_rate - 0.05).abs() < 1e-9);
    }

    #[test]
    fn funnel_on_an_unused_link_is_all_zeroes_not_a_divide_by_zero() {
        let funnel = build_funnel(0, 0, 0, 0);
        assert_eq!(funnel.len(), 4);
        for step in &funnel {
            assert_eq!(step.count, 0);
            assert_eq!(step.step_rate, 0.0);
            assert_eq!(step.overall_rate, 0.0);
            assert!(step.step_rate.is_finite() && step.overall_rate.is_finite());
        }
    }

    #[test]
    fn mrr_values_only_paid_tiers() {
        // Free accounts are attributed signups but contribute no revenue.
        let tiers = vec![tier(0, 40), tier(1, 2), tier(2, 1)];
        assert_eq!(mrr_from_tiers(&tiers), 2 * 1470 + 3470);
        assert_eq!(mrr_from_tiers(&[tier(0, 100)]), 0);
        assert_eq!(mrr_from_tiers(&[]), 0);
    }

    #[test]
    fn ratio_guards_zero_denominators() {
        assert_eq!(ratio(5, 0), 0.0);
        assert!((ratio(1, 4) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn channel_summary_derives_conversion_and_revenue() {
        let rows = vec![
            ("google_ads".to_string(), 0, 10),
            ("google_ads".to_string(), 2, 2),
            ("newsletter".to_string(), 1, 1),
        ];
        let channel = build_channel("marketing_link", "Marketing links", &rows, 500, 400);

        assert_eq!(channel.signup_count, 13);
        assert_eq!(channel.subscription_count, 3);
        assert_eq!(channel.click_count, 500);
        assert_eq!(channel.landing_count, 400);
        assert_eq!(channel.mrr_cents, 2 * 3470 + 1470);
        assert!((channel.conversion_rate - 3.0 / 13.0).abs() < 1e-9);

        // Entries are ranked by paid accounts first, so the channel's best
        // source leads the list.
        assert_eq!(channel.entries[0].key, "google_ads");
        assert_eq!(channel.entries[0].subscription_count, 2);
        assert_eq!(channel.entries[0].mrr_cents, 2 * 3470);
        assert!((channel.entries[0].conversion_rate - 2.0 / 12.0).abs() < 1e-9);
    }

    #[test]
    fn channels_without_a_click_log_report_zero_traffic() {
        // Affiliates and resellers have no click log; their funnel must start
        // at signups rather than inventing traffic they never measured.
        let rows = vec![("0xabc".to_string(), 1, 3)];
        let channel = build_channel("affiliate", "Affiliates", &rows, 0, 0);
        assert_eq!(channel.click_count, 0);
        assert_eq!(channel.landing_count, 0);
        assert_eq!(channel.signup_count, 3);
    }

    #[test]
    fn landing_beacon_only_accepts_link_shaped_codes() {
        assert!(is_valid_code("abc"));
        assert!(is_valid_code("spring-2026_promo"));
        assert!(!is_valid_code("ab"));
        assert!(!is_valid_code("has spaces"));
        assert!(!is_valid_code("drop/../table"));
        assert!(!is_valid_code(&"x".repeat(41)));
    }
}
