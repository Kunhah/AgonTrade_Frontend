//! Public, delayed preview of the arbitrage terminal for the landing page.
//!
//! The arbitrage service only answers signed-in callers, but the landing page
//! opens on its data: the funding matrix, the best net opportunities and the
//! venue list. This module is the one anonymous door to that data, and it is
//! deliberately narrow:
//!
//! * **Polled, not proxied.** One task fetches `/api/v1/terminal` every minute
//!   with a short-lived access token for a fixed service identity (the same
//!   signer `generate_public_token` uses for logins). Visitors read memory; the
//!   arbitrage container sees one request a minute however busy the page is.
//! * **Delayed.** Snapshots are kept for twenty minutes and visitors get the
//!   newest one at least [`DELAY_MIN`] minutes old. Real time stays a reason to
//!   sign in. Right after a restart nothing is that old yet, so the oldest
//!   snapshot is served instead, and `age_seconds` says exactly how old it is
//!   rather than claiming a delay it does not have.
//! * **Trimmed.** Only what the landing renders leaves the server: six assets
//!   by perp volume across the five venues that list most of them, the best
//!   qualified opportunity per kind (three at most), and the venue roster.
//!
//! When the arbitrage module is locked (`ARBITRAGE_MODULE_LOCKED`) the poller
//! never starts and the route answers `503`, which the page renders as
//! "unavailable" rather than as made-up numbers.

use std::collections::{HashMap, VecDeque};
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

use axum::{
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use crate::arbitrage_proxy::{arbitrage_base_url, arbitrage_module_locked, http_client};
use crate::auth;

const POLL: Duration = Duration::from_secs(60);
const DELAY_MIN: i64 = 10;
const KEEP: usize = 20;
const ASSETS: usize = 6;
const COLUMNS: usize = 5;
const OPPS: usize = 3;
/// Fixed identity the poller signs as. It never logs in and owns nothing; the
/// arbitrage service only uses it as the rate-limit key.
const SERVICE_USER: Uuid = Uuid::from_u128(0x6571_7075_626c_6963_7072_6576_6965_7701);
/// Opportunity kinds in the order the terminal lists them.
const KIND_ORDER: [&str; 5] = ["carry", "fspread", "spot", "pspread", "dex"];

// ───────────────────────── upstream (subset) ─────────────────────────

/// Upstream fields are read leniently: a `null` (serde_json writes NaN that
/// way) or a value of another type becomes the field's default instead of
/// failing the whole screen. One odd cell must not blank the landing panel.
fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

/// The service's fee schedule is `rust_decimal`, which serializes as a string
/// (`"5"`); accept that as well as a plain number.
fn decimal<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Upstream {
    #[serde(deserialize_with = "lenient")]
    screened_at: Option<String>,
    #[serde(deserialize_with = "lenient")]
    status: String,
    #[serde(deserialize_with = "lenient")]
    funding: UpFunding,
    #[serde(deserialize_with = "lenient")]
    venues: Vec<UpVenue>,
    #[serde(deserialize_with = "lenient")]
    opportunities: Vec<UpOpp>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct UpFunding {
    #[serde(deserialize_with = "lenient")]
    assets: Vec<UpAsset>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct UpAsset {
    #[serde(deserialize_with = "lenient")]
    base: String,
    #[serde(deserialize_with = "lenient")]
    perp_volume_24h_usd: f64,
    #[serde(deserialize_with = "lenient")]
    cells: HashMap<String, UpCell>,
    #[serde(deserialize_with = "lenient")]
    apr_spread_pts: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct UpCell {
    #[serde(deserialize_with = "lenient")]
    apr_pct: f64,
    #[serde(deserialize_with = "lenient")]
    rate: f64,
    #[serde(deserialize_with = "lenient")]
    interval_hours: u32,
    #[serde(deserialize_with = "lenient")]
    next_funding_ms: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct UpVenue {
    #[serde(deserialize_with = "lenient")]
    venue: String,
    #[serde(deserialize_with = "lenient")]
    fees: UpFees,
    #[serde(deserialize_with = "lenient")]
    funding_interval_hours: Option<u32>,
    #[serde(deserialize_with = "lenient")]
    perps_listed: usize,
    #[serde(deserialize_with = "lenient")]
    spots_listed: usize,
    #[serde(deserialize_with = "lenient")]
    feeds_ok: bool,
}

#[derive(Deserialize, Default, Serialize, Clone)]
#[serde(default)]
pub struct UpFees {
    #[serde(deserialize_with = "decimal")]
    spot_taker_bps: Option<f64>,
    #[serde(deserialize_with = "decimal")]
    perp_taker_bps: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct UpOpp {
    #[serde(deserialize_with = "lenient")]
    kind: String,
    #[serde(deserialize_with = "lenient")]
    asset: String,
    #[serde(deserialize_with = "lenient")]
    buy_venue: String,
    #[serde(deserialize_with = "lenient")]
    buy_market: String,
    #[serde(deserialize_with = "lenient")]
    sell_venue: String,
    #[serde(deserialize_with = "lenient")]
    sell_market: String,
    #[serde(deserialize_with = "lenient")]
    unit: String,
    #[serde(deserialize_with = "lenient")]
    gross_bps: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    gross_apr: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    fees_bps: f64,
    #[serde(deserialize_with = "lenient")]
    net_bps: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    net_apr: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    top_size_usd: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    persistence_label: String,
    #[serde(deserialize_with = "lenient")]
    qualified: bool,
}

// ───────────────────────── served shape ─────────────────────────

#[derive(Serialize, Clone)]
pub struct Preview {
    screened_at: Option<String>,
    fetched_at: DateTime<Utc>,
    /// Seconds between the screen and this response. Set per request.
    age_seconds: i64,
    status: String,
    venue_count: usize,
    venues_ok: usize,
    /// Matrix columns, in the service's venue order.
    columns: Vec<String>,
    assets: Vec<Asset>,
    opportunities: Vec<Opp>,
    /// Qualified rows in the full screen, before trimming.
    qualified_count: usize,
    venues: Vec<Venue>,
}

#[derive(Serialize, Clone)]
struct Asset {
    base: String,
    perp_volume_24h_usd: f64,
    apr_spread_pts: Option<f64>,
    /// One per column; `None` where the venue does not list the perp.
    cells: Vec<Option<Cell>>,
}

#[derive(Serialize, Clone)]
struct Cell {
    apr_pct: f64,
    rate: f64,
    interval_hours: u32,
    next_funding_ms: Option<i64>,
}

#[derive(Serialize, Clone)]
struct Opp {
    kind: String,
    asset: String,
    buy_venue: String,
    buy_market: String,
    sell_venue: String,
    sell_market: String,
    /// `"apr"` for carry-style rows, otherwise a one-shot spread in bps.
    unit: String,
    gross: Option<f64>,
    fees_bps: f64,
    net: Option<f64>,
    top_size_usd: Option<f64>,
    persistence_label: String,
}

#[derive(Serialize, Clone)]
struct Venue {
    venue: String,
    perps_listed: usize,
    spots_listed: usize,
    funding_interval_hours: Option<u32>,
    fees: UpFees,
    feeds_ok: bool,
}

fn trim(up: Upstream, fetched_at: DateTime<Utc>) -> Preview {
    let mut assets = up.funding.assets;
    assets.sort_by(|a, b| b.perp_volume_24h_usd.total_cmp(&a.perp_volume_24h_usd));
    assets.truncate(ASSETS);

    // Columns: the venues listing the most of those assets, ties broken by the
    // service's own venue order so the pick is stable between polls.
    let order: Vec<&str> = up.venues.iter().map(|v| v.venue.as_str()).collect();
    let rank = |v: &str| order.iter().position(|x| *x == v).unwrap_or(usize::MAX);
    let mut coverage: HashMap<&str, usize> = HashMap::new();
    for a in &assets {
        for v in a.cells.keys() {
            *coverage.entry(v.as_str()).or_default() += 1;
        }
    }
    let mut columns: Vec<String> = coverage.keys().map(|v| v.to_string()).collect();
    columns.sort_by(|a, b| coverage[b.as_str()].cmp(&coverage[a.as_str()]).then(rank(a).cmp(&rank(b))));
    columns.truncate(COLUMNS);
    columns.sort_by_key(|v| rank(v));

    let assets = assets
        .into_iter()
        .map(|a| Asset {
            cells: columns
                .iter()
                .map(|v| {
                    a.cells.get(v).map(|c| Cell {
                        apr_pct: c.apr_pct,
                        rate: c.rate,
                        interval_hours: c.interval_hours,
                        next_funding_ms: c.next_funding_ms,
                    })
                })
                .collect(),
            base: a.base,
            perp_volume_24h_usd: a.perp_volume_24h_usd,
            apr_spread_pts: a.apr_spread_pts,
        })
        .collect();

    // Best qualified row per kind. Carry is quoted in APR and spreads in bps,
    // so rows are only ever compared with rows of their own kind.
    let net_of = |o: &UpOpp| if o.unit == "apr" { o.net_apr } else { o.net_bps };
    let qualified: Vec<UpOpp> = up.opportunities.into_iter().filter(|o| o.qualified).collect();
    let qualified_count = qualified.len();
    let mut best: HashMap<String, UpOpp> = HashMap::new();
    for o in qualified {
        let better = best
            .get(&o.kind)
            .is_none_or(|b| net_of(&o).unwrap_or(f64::MIN) > net_of(b).unwrap_or(f64::MIN));
        if better {
            best.insert(o.kind.clone(), o);
        }
    }
    let mut opportunities: Vec<Opp> = best
        .into_values()
        .filter(|o| net_of(o).is_some_and(|n| n > 0.0))
        .map(|o| Opp {
            gross: if o.unit == "apr" { o.gross_apr } else { o.gross_bps },
            net: net_of(&o),
            kind: o.kind,
            asset: o.asset,
            buy_venue: o.buy_venue,
            buy_market: o.buy_market,
            sell_venue: o.sell_venue,
            sell_market: o.sell_market,
            unit: o.unit,
            fees_bps: o.fees_bps,
            top_size_usd: o.top_size_usd,
            persistence_label: o.persistence_label,
        })
        .collect();
    opportunities.sort_by_key(|o| KIND_ORDER.iter().position(|k| *k == o.kind).unwrap_or(usize::MAX));
    opportunities.truncate(OPPS);

    let venues: Vec<Venue> = up
        .venues
        .into_iter()
        .map(|v| Venue {
            venue: v.venue,
            perps_listed: v.perps_listed,
            spots_listed: v.spots_listed,
            funding_interval_hours: v.funding_interval_hours,
            fees: v.fees,
            feeds_ok: v.feeds_ok,
        })
        .collect();

    Preview {
        screened_at: up.screened_at,
        fetched_at,
        age_seconds: 0,
        status: up.status,
        venue_count: venues.len(),
        venues_ok: venues.iter().filter(|v| v.feeds_ok).count(),
        columns,
        assets,
        opportunities,
        qualified_count,
        venues,
    }
}

// ───────────────────────── poller and store ─────────────────────────

fn store() -> &'static RwLock<VecDeque<Preview>> {
    static STORE: OnceLock<RwLock<VecDeque<Preview>>> = OnceLock::new();
    STORE.get_or_init(|| RwLock::new(VecDeque::with_capacity(KEEP + 1)))
}

async fn fetch_once() -> Result<Preview, String> {
    let (token, _) = auth::generate_public_token(SERVICE_USER, "public-terminal-preview", 0)
        .map_err(|e| format!("token: {e:?}"))?;
    let url = format!("{}/api/v1/terminal?assets=24", arbitrage_base_url());
    let resp = http_client()
        .get(&url)
        .bearer_auth(token)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("request: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("status {}", resp.status()));
    }
    let body = resp.bytes().await.map_err(|e| format!("body: {e}"))?;
    let up: Upstream = serde_json::from_slice(&body).map_err(|e| {
        let head = String::from_utf8_lossy(&body[..body.len().min(200)]).into_owned();
        format!("decode: {e} ({} bytes, starts {head:?})", body.len())
    })?;
    Ok(trim(up, Utc::now()))
}

/// Runs for the life of the process. Started once from `main`.
pub async fn run_poller() {
    if arbitrage_module_locked() {
        println!("⏸️  public terminal preview: arbitrage module locked, poller not started");
        return;
    }
    let mut failures: u32 = 0;
    loop {
        match fetch_once().await {
            Ok(p) => {
                failures = 0;
                if let Ok(mut s) = store().write() {
                    s.push_back(p);
                    while s.len() > KEEP {
                        s.pop_front();
                    }
                }
            }
            Err(e) => {
                failures += 1;
                // Log the first failure and then every tenth, not once a minute forever.
                if failures == 1 || failures % 10 == 0 {
                    eprintln!("public terminal preview: fetch failed ({failures}x): {e}");
                }
            }
        }
        tokio::time::sleep(POLL).await;
    }
}

/// `GET /api/public/terminal-preview`
pub async fn handler() -> Response {
    let now = Utc::now();
    let cutoff = now - chrono::Duration::minutes(DELAY_MIN);
    let picked = store().read().ok().and_then(|s| {
        s.iter()
            .rev()
            .find(|p| p.fetched_at <= cutoff)
            .or_else(|| s.front())
            .cloned()
    });
    let Some(mut p) = picked else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::CACHE_CONTROL, "no-store")],
            Json(serde_json::json!({ "error": "preview_unavailable" })),
        )
            .into_response();
    };
    let screened = p
        .screened_at
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or(p.fetched_at);
    p.age_seconds = (now - screened).num_seconds().max(0);
    (
        [(header::CACHE_CONTROL, "public, max-age=30")],
        Json(p),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(apr: f64) -> UpCell {
        UpCell { apr_pct: apr, rate: apr / 1095.0, interval_hours: 8, next_funding_ms: None }
    }

    fn opp(kind: &str, unit: &str, net: f64, qualified: bool) -> UpOpp {
        UpOpp {
            kind: kind.into(),
            asset: "BTC".into(),
            unit: unit.into(),
            net_bps: (unit != "apr").then_some(net),
            net_apr: (unit == "apr").then_some(net),
            qualified,
            ..Default::default()
        }
    }

    #[test]
    fn trims_to_top_assets_columns_and_one_opp_per_kind() {
        let venues = ["A", "B", "C", "D", "E", "F", "G"];
        let up = Upstream {
            venues: venues.iter().map(|v| UpVenue { venue: v.to_string(), feeds_ok: *v != "G", ..Default::default() }).collect(),
            funding: UpFunding {
                assets: (0..9)
                    .map(|i| UpAsset {
                        base: format!("X{i}"),
                        perp_volume_24h_usd: i as f64,
                        // G lists nothing; F lists only the smallest assets.
                        cells: venues[..if i < 3 { 6 } else { 5 }].iter().map(|v| (v.to_string(), cell(i as f64))).collect(),
                        apr_spread_pts: Some(1.0),
                    })
                    .collect(),
            },
            opportunities: vec![
                opp("spot", "bps", 4.0, true),
                opp("spot", "bps", 9.0, true),
                opp("spot", "bps", 50.0, false),
                opp("carry", "apr", 12.0, true),
                opp("dex", "bps", -1.0, true),
            ],
            ..Default::default()
        };
        let p = trim(up, Utc::now());
        assert_eq!(p.assets.len(), ASSETS);
        assert_eq!(p.assets[0].base, "X8");
        assert_eq!(p.columns, vec!["A", "B", "C", "D", "E"]);
        assert!(p.assets.iter().all(|a| a.cells.len() == COLUMNS));
        assert_eq!(p.qualified_count, 4);
        // Carry first (kind order), best spot (9, not the unqualified 50), no negative dex.
        let kinds: Vec<_> = p.opportunities.iter().map(|o| (o.kind.as_str(), o.net)).collect();
        assert_eq!(kinds, vec![("carry", Some(12.0)), ("spot", Some(9.0))]);
        assert_eq!((p.venue_count, p.venues_ok), (7, 6));
    }

    #[test]
    fn nulls_and_type_drift_do_not_fail_the_screen() {
        let body = r#"{
            "screened_at": "2026-10-14T12:00:00Z", "status": null,
            "funding": { "assets": [{ "base": "BTC", "perp_volume_24h_usd": null,
                "cells": { "binance": { "apr_pct": null, "rate": 0.0001, "interval_hours": 8.0 } } }] },
            "venues": [{ "venue": "binance", "fees": null, "perps_listed": "12", "feeds_ok": true },
                       { "venue": "bybit", "fees": { "spot_taker_bps": "10", "perp_taker_bps": 5.5 } }],
            "opportunities": [{ "kind": "carry", "asset": "BTC", "unit": "apr", "fees_bps": null,
                "net_apr": 12.0, "persistence_label": null, "qualified": true }]
        }"#;
        let up: Upstream = serde_json::from_str(body).expect("lenient decode");
        assert_eq!(up.funding.assets[0].base, "BTC");
        assert_eq!(up.funding.assets[0].cells["binance"].rate, 0.0001);
        assert_eq!(up.venues[0].perps_listed, 0);
        assert_eq!(up.venues[1].fees.spot_taker_bps, Some(10.0));
        assert_eq!(up.venues[1].fees.perp_taker_bps, Some(5.5));
        assert_eq!(up.opportunities[0].net_apr, Some(12.0));
    }

    /// `TERMINAL_JSON=/path/to/terminal.json cargo test real_payload` checks a
    /// captured `/api/v1/terminal` response end to end.
    #[test]
    fn real_payload() {
        let Ok(path) = std::env::var("TERMINAL_JSON") else { return };
        let body = std::fs::read(path).unwrap();
        let up: Upstream = serde_json::from_slice(&body).expect("decode");
        let p = trim(up, Utc::now());
        println!("{}", serde_json::to_string_pretty(&p).unwrap());
        assert!(!p.assets.is_empty() && !p.venues.is_empty());
        assert!(p.venues.iter().any(|v| v.fees.perp_taker_bps.is_some()));
    }
}
