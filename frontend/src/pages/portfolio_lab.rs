//! Model lab: every model portfolio, a plain BTC hold and the user's own mix,
//! replayed on the same daily closes and then simulated forward.
//!
//! Ported in spirit from the allocation lab in the Quant project:
//!
//! * History: one shared window (the days every asset traded). Each mix starts
//!   at its target weights and, when the band rule is on, trades back to
//!   target at the close of any day an asset drifted by the band or more, as
//!   the rebalance plan does. Fees are charged on the traded side of each
//!   rebalance (the stablecoin leg is the quote, not a trade).
//! * Simulation: block bootstrap of the window's daily returns, in 30-day
//!   blocks so crashes keep their shape. Every mix walks the same drawn paths
//!   (common random numbers), so the differences between mixes come from the
//!   mixes, not from the luck of the draw. The seed is fixed: a re-run gives
//!   the same numbers.
//! * Wording: describe, don't prescribe. Tables are sorts by a named metric
//!   over a named window, never "best for you".
//!
//! * DeFi: yield-bearing tokens (wstETH, rETH, sDAI, sUSDe) are priced from
//!   DefiLlama's coin prices, which already carry the accrued yield and any
//!   depeg. Aave USDC is the USDC price times an index compounded daily from
//!   DefiLlama's APY history. Both are resampled onto Binance's days (gaps up
//!   to five days carried forward). History holds the depegs that happened,
//!   never the exploits that didn't; the simulation can add a protocol
//!   failure rate as a stated assumption.
//!
//! Prices: Binance's public daily klines and DefiLlama's public APIs, fetched
//! by the browser (both allowed in the CSP's connect-src).

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use std::collections::{BTreeMap, BTreeSet};

use dioxus::prelude::*;

use super::{fixed, is_cash, pct, pct_signed, t, tf, Icon, Pf};

#[path = "portfolio_lp.rs"]
mod lp;

/// Categorical slots (dark steps), validated on the page surface #0b1118:
/// all checks pass, worst adjacent CVD ΔE 8.4. Fixed per entity, never by rank.
pub const SLOTS: [&str; 6] = ["#3987e5", "#d95926", "#199e70", "#c98500", "#d55181", "#9085e9"];
pub const CASH: &str = "USDT";
const DAY_MS: i64 = 86_400_000;
/// Five years plus a margin; the longest window offered.
const FETCH_DAYS: i64 = 1_830;
const PATHS: usize = 2_000;
const BLOCK: usize = 30;
const SEED: u64 = 0xA60_7EAD;
/// Largest holdings that make up "your mix".
const YOUR_TOP: usize = 8;
/// Longest carry-forward for a DeFi feed's missing day.
const MAX_GAP_DAYS: i64 = 5;

/// Where a DeFi asset's daily value comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Src {
    /// DefiLlama coin price of a yield-bearing token.
    Coin(&'static str),
    /// A lending deposit: `coin`'s price × an index compounded from the pool's APY.
    Lending { pool: &'static str, coin: &'static str },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feed {
    pub sym: &'static str,
    pub name: &'static str,
    pub src: Src,
}

const USDC_ETH: &str = "ethereum:0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";

/// The DeFi positions the lab can test, in their fixed series order.
pub const DEFI: &[Feed] = &[
    Feed { sym: "WSTETH", name: "Lido wstETH", src: Src::Coin("ethereum:0x7f39C581F595B53c5cb19bD0b3f8dA6c935E2Ca0") },
    Feed { sym: "RETH", name: "Rocket Pool rETH", src: Src::Coin("ethereum:0xae78736Cd615f374D3085123A210448E74Fc6393") },
    Feed { sym: "AUSDC", name: "Aave v3 USDC", src: Src::Lending { pool: "aa70268e-4b52-42bf-a116-608b370f9501", coin: USDC_ETH } },
    Feed { sym: "SDAI", name: "Sky sDAI", src: Src::Coin("ethereum:0x83F20F44975D03b1b09e64809B757c47f942BEeA") },
    Feed { sym: "SUSDE", name: "Ethena sUSDe", src: Src::Coin("ethereum:0x9D39A5DE30e57443BfF2A8307A4256c8797A3497") },
];

pub fn feed(sym: &str) -> Option<&'static Feed> {
    DEFI.iter().find(|f| f.sym == sym)
}

pub fn is_defi(sym: &str) -> bool {
    feed(sym).is_some()
}

/// Display name: the protocol position for DeFi, the ticker otherwise.
pub fn asset_name(sym: &str) -> String {
    feed(sym).map(|f| f.name.to_string()).unwrap_or_else(|| sym.to_string())
}

/// Which mixes the lab compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Models,
    Defi,
    Protocols,
    /// Uniswap v3 range positions against holding the tokens.
    Lp,
}

impl Set {
    pub fn key(self) -> &'static str {
        match self {
            Set::Models => "models",
            Set::Defi => "defi",
            Set::Protocols => "protocols",
            Set::Lp => "lp",
        }
    }
}

/// Model ids in each set, in series-slot order.
const MODELS_SET: [&str; 4] = ["defensive", "btc_reserve", "core", "core_plus"];
/// Each DeFi model sits in the slot after its exchange twin.
const DEFI_SET: [&str; 5] = ["defensive", "defensive_earning", "core", "core_staked", "stable_yield"];

/// A model card's series color: its slot in the set it is compared in.
pub fn model_color(id: &str) -> &'static str {
    MODELS_SET
        .iter()
        .position(|m| *m == id)
        .or_else(|| DEFI_SET.iter().position(|m| *m == id))
        .map(|i| SLOTS[i])
        .unwrap_or(SLOTS[0])
}

#[derive(Clone, PartialEq, Debug)]
pub struct Mix {
    pub key: String,
    pub label: String,
    /// (asset, fraction); fractions sum to 1.
    pub targets: Vec<(String, f64)>,
    /// Drift (as a fraction) that triggers a rebalance under the band rule.
    pub band: f64,
    pub color: &'static str,
}

// ───────────────────────────────── engine ────────────────────────────────────

/// Daily gross returns for a set of assets over one window.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// Open time (ms) of each close in the window; `days.len()` closes.
    pub days: Vec<i64>,
    pub symbols: Vec<String>,
    /// (days − 1) × symbols, row-major: close[t+1] / close[t].
    pub growth: Vec<f64>,
}

impl Panel {
    /// The last `window + 1` closes that every non-cash symbol shares.
    /// Cash is priced at 1.
    pub fn build(series: &BTreeMap<String, BTreeMap<i64, f64>>, symbols: &[String], window: usize) -> Option<Panel> {
        let priced: Vec<&BTreeMap<i64, f64>> = symbols.iter().filter(|s| !is_cash(s)).map(|s| series.get(s)).collect::<Option<_>>()?;
        let mut shared: BTreeSet<i64> = priced.first().map(|m| m.keys().copied().collect()).unwrap_or_default();
        for m in priced.iter().skip(1) {
            shared.retain(|d| m.contains_key(d));
        }
        let all: Vec<i64> = shared.into_iter().collect();
        if all.len() < 2 * BLOCK {
            return None;
        }
        let days = all[all.len().saturating_sub(window.saturating_add(1))..].to_vec();
        let price = |s: &String, d: i64| if is_cash(s) { 1.0 } else { series[s][&d] };
        let mut growth = Vec::with_capacity((days.len() - 1) * symbols.len());
        for pair in days.windows(2) {
            for s in symbols {
                let (a, b) = (price(s, pair[0]), price(s, pair[1]));
                growth.push(if a > 0.0 && b > 0.0 { b / a } else { 1.0 });
            }
        }
        Some(Panel { days, symbols: symbols.to_vec(), growth })
    }

    fn n(&self) -> usize {
        self.symbols.len()
    }

    fn steps(&self) -> usize {
        self.days.len().saturating_sub(1)
    }

    fn row(&self, t: usize) -> &[f64] {
        &self.growth[t * self.n()..(t + 1) * self.n()]
    }

    /// The mix's weights in panel order, or `None` if it holds an asset the
    /// panel lacks.
    pub fn weights(&self, mix: &Mix) -> Option<Vec<f64>> {
        let mut w = vec![0.0; self.n()];
        for (a, f) in &mix.targets {
            let i = self.symbols.iter().position(|s| s == a)?;
            w[i] += f;
        }
        Some(w)
    }

    fn cash_mask(&self) -> Vec<bool> {
        self.symbols.iter().map(|s| is_cash(s)).collect()
    }
}

/// A holding, as values per asset, walked one day at a time.
struct Book {
    h: Vec<f64>,
}

impl Book {
    fn new(w: &[f64], start: f64) -> Self {
        Book { h: w.iter().map(|x| x * start).collect() }
    }

    /// Grow by one day's returns, then trade back to `w` if any asset drifted
    /// by `band` or more. Returns (value after the day, fee paid, traded).
    fn step(&mut self, g: &[f64], w: &[f64], cash: &[bool], band: Option<f64>, fee: f64) -> (f64, f64, bool) {
        for (h, g) in self.h.iter_mut().zip(g) {
            *h *= g;
        }
        let v: f64 = self.h.iter().sum();
        let Some(b) = band else { return (v, 0.0, false) };
        if !(v > 0.0) || !self.h.iter().zip(w).any(|(h, w)| (h / v - w).abs() >= b - 1e-12) {
            return (v, 0.0, false);
        }
        let traded: f64 = self.h.iter().zip(w).zip(cash).filter(|(_, c)| !**c).map(|((h, w), _)| (w * v - h).abs()).sum();
        let cost = traded * fee;
        let after = v - cost;
        for (h, w) in self.h.iter_mut().zip(w) {
            *h = w * after;
        }
        (after, cost, true)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Replay {
    /// Value of 100 at each close, `days.len()` points.
    pub equity: Vec<f64>,
    pub total: f64,
    pub cagr: f64,
    /// Deepest fall from a previous peak, ≤ 0.
    pub max_dd: f64,
    /// Worst return over any 365-day stretch; `None` for shorter windows.
    pub worst_year: Option<f64>,
    pub vol: f64,
    pub rebalances: u32,
    /// Fees paid, as a fraction of the starting value.
    pub fees: f64,
}

pub fn replay(panel: &Panel, w: &[f64], band: Option<f64>, fee: f64) -> Replay {
    let cash = panel.cash_mask();
    let mut book = Book::new(w, 100.0);
    let mut equity = Vec::with_capacity(panel.days.len());
    equity.push(100.0);
    let (mut rebalances, mut fees) = (0u32, 0.0);
    for t in 0..panel.steps() {
        let (v, cost, traded) = book.step(panel.row(t), w, &cash, band, fee);
        rebalances += traded as u32;
        fees += cost;
        equity.push(v);
    }
    let end = *equity.last().unwrap_or(&100.0);
    let years = panel.steps() as f64 / 365.0;
    let daily: Vec<f64> = equity.windows(2).map(|x| x[1] / x[0] - 1.0).collect();
    let mean = daily.iter().sum::<f64>() / daily.len().max(1) as f64;
    let var = daily.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / daily.len().max(1) as f64;
    Replay {
        total: end / 100.0 - 1.0,
        cagr: if years > 0.0 && end > 0.0 { (end / 100.0).powf(1.0 / years) - 1.0 } else { 0.0 },
        max_dd: max_drawdown(&equity),
        worst_year: (equity.len() > 365).then(|| equity.windows(366).map(|x| x[365] / x[0] - 1.0).fold(f64::INFINITY, f64::min)),
        vol: var.sqrt() * 365f64.sqrt(),
        rebalances,
        fees: fees / 100.0,
        equity,
    }
}

fn max_drawdown(v: &[f64]) -> f64 {
    let mut peak = f64::MIN;
    v.iter().fold(0.0f64, |m, x| {
        peak = peak.max(*x);
        if peak > 0.0 { m.min(x / peak - 1.0) } else { m }
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sim {
    /// Ending value of 100 at the 5th, 50th and 95th percentile of paths.
    pub p5: f64,
    pub p50: f64,
    pub p95: f64,
    pub prob_loss: f64,
    /// Median and 5th-percentile (bad case) of each path's deepest drop, ≤ 0.
    pub dd_median: f64,
    pub dd_bad: f64,
}

/// SplitMix64: small, seedable, good enough to draw block starts.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn quantile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let x = p * (sorted.len() - 1) as f64;
    let (lo, hi) = (x.floor() as usize, x.ceil() as usize);
    sorted[lo] + (sorted[hi] - sorted[lo]) * (x - lo as f64)
}

/// A protocol failure assumed on top of history: each DeFi asset, on its
/// own, has `annual` chance a year of losing `loss` of its value in one day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shock {
    pub annual: f64,
    pub loss: f64,
}

/// Block bootstrap: each path is `horizon` days made of random `block`-day
/// stretches of the panel. Every mix walks the same paths and, with `shock`,
/// the same failures (drawn from a separate stream, so switching the
/// assumption on or off leaves the paths themselves unchanged).
#[allow(clippy::too_many_arguments)]
pub fn simulate(panel: &Panel, mixes: &[(Vec<f64>, Option<f64>)], fee: f64, horizon: usize, paths: usize, block: usize, seed: u64, shock: Option<Shock>) -> Vec<Sim> {
    let steps = panel.steps();
    let block = block.min(steps).max(1);
    let cash = panel.cash_mask();
    let defi: Vec<usize> = panel.symbols.iter().enumerate().filter(|(_, s)| is_defi(s)).map(|(i, _)| i).collect();
    let p_hit = shock.map(|s| 1.0 - (1.0 - s.annual.clamp(0.0, 1.0)).powf(horizon as f64 / 365.0)).unwrap_or(0.0);
    let mut ends = vec![Vec::with_capacity(paths); mixes.len()];
    let mut dds = vec![Vec::with_capacity(paths); mixes.len()];
    let mut rng = Rng(seed);
    let mut fail_rng = Rng(seed ^ 0x5DEE_CE66_D1CE_5EED);
    let mut rows = Vec::with_capacity(horizon);
    let mut hits: Vec<(usize, usize)> = Vec::new();
    let mut g = vec![0.0; panel.n()];
    for _ in 0..paths {
        rows.clear();
        while rows.len() < horizon {
            let start = rng.below(steps - block + 1);
            rows.extend((start..start + block).take(horizon - rows.len()));
        }
        hits.clear();
        if shock.is_some() {
            for &i in &defi {
                let u = (fail_rng.next() >> 11) as f64 / (1u64 << 53) as f64;
                let day = fail_rng.below(horizon.max(1));
                if u < p_hit {
                    hits.push((day, i));
                }
            }
        }
        let loss = shock.map(|s| s.loss.clamp(0.0, 1.0)).unwrap_or(0.0);
        for (k, (w, band)) in mixes.iter().enumerate() {
            let mut book = Book::new(w, 100.0);
            let (mut peak, mut dd, mut v) = (100.0f64, 0.0f64, 100.0);
            for (s, &t) in rows.iter().enumerate() {
                g.copy_from_slice(panel.row(t));
                for &(day, i) in &hits {
                    if day == s {
                        g[i] *= 1.0 - loss;
                    }
                }
                v = book.step(&g, w, &cash, *band, fee).0;
                peak = peak.max(v);
                dd = dd.min(v / peak - 1.0);
            }
            ends[k].push(v);
            dds[k].push(dd);
        }
    }
    ends.iter_mut()
        .zip(dds.iter_mut())
        .map(|(e, d)| {
            e.sort_by(f64::total_cmp);
            d.sort_by(f64::total_cmp);
            Sim {
                p5: quantile(e, 0.05),
                p50: quantile(e, 0.5),
                p95: quantile(e, 0.95),
                prob_loss: e.iter().filter(|x| **x < 100.0).count() as f64 / e.len().max(1) as f64,
                dd_median: quantile(d, 0.5),
                dd_bad: quantile(d, 0.05),
            }
        })
        .collect()
}

/// "Your mix": the largest exchange holdings, stablecoins pooled as cash.
/// Returns the mix (unnormalised assets dropped later if unpriced) and the
/// share of exchange value it covers.
pub fn your_targets(holdings: &[(String, f64)]) -> (Vec<(String, f64)>, f64) {
    let total: f64 = holdings.iter().map(|(_, v)| v.max(0.0)).sum();
    if !(total > 0.0) {
        return (Vec::new(), 0.0);
    }
    let mut pooled: BTreeMap<String, f64> = BTreeMap::new();
    for (s, v) in holdings {
        let key = if is_cash(s) { CASH.to_string() } else { s.to_uppercase() };
        *pooled.entry(key).or_default() += v.max(0.0);
    }
    let mut rows: Vec<(String, f64)> = pooled.into_iter().filter(|(_, v)| *v > 0.0).collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    rows.truncate(YOUR_TOP);
    let kept: f64 = rows.iter().map(|r| r.1).sum();
    (rows.into_iter().map(|(s, v)| (s, v / kept)).collect(), kept / total)
}

/// Days since the epoch → "YYYY-MM-DD" (Hinnant's civil-from-days).
fn ymd(ms: i64) -> String {
    let z = ms.div_euclid(DAY_MS) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// The Binance kline (by open time) whose close is nearest to `ts_ms`.
pub fn close_key(ts_ms: i64) -> i64 {
    (ts_ms as f64 / DAY_MS as f64).round() as i64 * DAY_MS - DAY_MS
}

/// "2023-02-06T23:01:24.670Z" → open time (ms) of that UTC day.
pub fn iso_day(s: &str) -> Option<i64> {
    let (y, m, d) = (s.get(0..4)?.parse::<i64>().ok()?, s.get(5..7)?.parse::<i64>().ok()?, s.get(8..10)?.parse::<i64>().ok()?);
    // Hinnant's days-from-civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * DAY_MS)
}

/// Put a feed onto `days`: each day takes the latest point at or before it,
/// if that point is at most `MAX_GAP_DAYS` old. Days before the first point
/// (or after a longer gap) are left out.
pub fn resample(points: &BTreeMap<i64, f64>, days: &[i64]) -> BTreeMap<i64, f64> {
    days.iter()
        .filter_map(|d| {
            let (k, v) = points.range(..=*d).next_back()?;
            (*d - *k <= MAX_GAP_DAYS * DAY_MS && *v > 0.0).then_some((*d, *v))
        })
        .collect()
}

/// A lending deposit's value on `days`: the underlying price times an index
/// that starts at 1 on the first APY day and grows by each day's APY / 365.
pub fn lending_value(apy_pct: &BTreeMap<i64, f64>, underlying: &BTreeMap<i64, f64>, days: &[i64]) -> BTreeMap<i64, f64> {
    let rate = resample(apy_pct, days);
    let price = resample(underlying, days);
    let mut out = BTreeMap::new();
    let mut index = 1.0;
    let mut prev: Option<f64> = None;
    for d in days {
        let Some(r) = rate.get(d) else {
            prev = None;
            continue;
        };
        if let Some(p) = prev {
            index *= 1.0 + p.max(0.0) / 100.0 / 365.0;
        } else if !out.is_empty() {
            // A gap past the carry-forward limit ends the series.
            break;
        }
        prev = Some(*r);
        if let Some(px) = price.get(d) {
            out.insert(*d, px * index);
        }
    }
    out
}

// ───────────────────────────────── prices ────────────────────────────────────

/// Completed daily closes for `{asset}USDT`, keyed by open time.
#[cfg(target_arch = "wasm32")]
async fn fetch_daily(asset: &str) -> Result<BTreeMap<i64, f64>, String> {
    use serde_json::Value;
    use wasm_bindgen::JsCast;
    let now = js_sys::Date::now() as i64;
    let pair = format!("{asset}USDT");
    let mut out = BTreeMap::new();
    let mut start = now - FETCH_DAYS * DAY_MS;
    loop {
        let url = format!("https://api.binance.com/api/v3/klines?symbol={pair}&interval=1d&startTime={start}&limit=1000");
        let window = web_sys::window().ok_or("no window")?;
        let resp = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(&url)).await.map_err(|_| format!("{pair}: the price feed did not answer"))?;
        let resp: web_sys::Response = resp.dyn_into().map_err(|_| format!("{pair}: unreadable reply"))?;
        if !resp.ok() {
            return Err(format!("{pair}: not listed on Binance"));
        }
        let json = wasm_bindgen_futures::JsFuture::from(resp.json().map_err(|_| format!("{pair}: unreadable reply"))?).await.map_err(|_| format!("{pair}: unreadable reply"))?;
        let value: Value = serde_wasm_bindgen::from_value(json).map_err(|_| format!("{pair}: unreadable reply"))?;
        let rows = value.as_array().ok_or_else(|| format!("{pair}: unreadable reply"))?;
        let mut last = None;
        for row in rows {
            let Some(r) = row.as_array() else { continue };
            let (Some(open), Some(close)) = (r.first().and_then(Value::as_i64), r.get(4).and_then(Value::as_str).and_then(|s| s.parse::<f64>().ok())) else { continue };
            // Today's candle is still moving; keep completed days only.
            if open + DAY_MS <= now {
                out.insert(open, close);
            }
            last = Some(open);
        }
        match last {
            Some(l) if rows.len() == 1000 && l + DAY_MS < now => start = l + DAY_MS,
            _ => break,
        }
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
async fn get_json(url: &str) -> Result<serde_json::Value, String> {
    use wasm_bindgen::JsCast;
    let window = web_sys::window().ok_or("no window")?;
    let resp = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(url)).await.map_err(|_| "DefiLlama did not answer".to_string())?;
    let resp: web_sys::Response = resp.dyn_into().map_err(|_| "unreadable reply".to_string())?;
    if !resp.ok() {
        return Err(format!("DefiLlama answered HTTP {}", resp.status()));
    }
    let json = wasm_bindgen_futures::JsFuture::from(resp.json().map_err(|_| "unreadable reply".to_string())?).await.map_err(|_| "unreadable reply".to_string())?;
    serde_wasm_bindgen::from_value(json).map_err(|_| "unreadable reply".to_string())
}

/// Every DeFi feed on Binance's `days`, keyed by the feed's symbol.
#[cfg(target_arch = "wasm32")]
async fn fetch_defi(days: &[i64]) -> Result<BTreeMap<String, BTreeMap<i64, f64>>, String> {
    use serde_json::Value;
    let now_s = js_sys::Date::now() as i64 / 1000;
    let mut ids: Vec<&str> = DEFI.iter().map(|f| match f.src { Src::Coin(c) => c, Src::Lending { coin, .. } => coin }).collect();
    ids.sort();
    ids.dedup();
    // The coins chart takes several ids at once, at most ~500 days per call.
    let mut raw: BTreeMap<String, BTreeMap<i64, f64>> = BTreeMap::new();
    let mut start = now_s - FETCH_DAYS * 86_400;
    while start < now_s {
        let v = get_json(&format!("https://coins.llama.fi/chart/{}?start={start}&span=500&period=1d", ids.join(","))).await?;
        if let Some(coins) = v.get("coins").and_then(Value::as_object) {
            for (id, c) in coins {
                for p in c.get("prices").and_then(Value::as_array).into_iter().flatten() {
                    if let (Some(ts), Some(px)) = (p.get("timestamp").and_then(Value::as_i64), p.get("price").and_then(Value::as_f64)) {
                        raw.entry(id.clone()).or_default().insert(close_key(ts * 1000), px);
                    }
                }
            }
        }
        start += 500 * 86_400;
    }
    let mut out = BTreeMap::new();
    for f in DEFI {
        match f.src {
            Src::Coin(id) => {
                if let Some(points) = raw.get(id) {
                    out.insert(f.sym.to_string(), resample(points, days));
                }
            }
            Src::Lending { pool, coin } => {
                let v = get_json(&format!("https://yields.llama.fi/chart/{pool}")).await?;
                let apy: BTreeMap<i64, f64> = v
                    .get("data")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|r| Some((iso_day(r.get("timestamp")?.as_str()?)?, r.get("apy")?.as_f64()?)))
                    .collect();
                if let Some(px) = raw.get(coin) {
                    out.insert(f.sym.to_string(), lending_value(&apy, px, days));
                }
            }
        }
    }
    out.retain(|_, s| s.len() > 2 * BLOCK);
    Ok(out)
}

// ─────────────────────────────────── UI ──────────────────────────────────────

#[derive(Clone, PartialEq)]
enum Prices {
    Idle,
    Loading,
    Failed(String),
    Ready { series: BTreeMap<String, BTreeMap<i64, f64>>, unpriced: Vec<String>, defi_error: Option<String> },
}

#[derive(Clone, Copy, PartialEq)]
enum Col {
    Total,
    Cagr,
    Dd,
    Worst,
    Vol,
}

#[derive(Clone, PartialEq)]
struct Row {
    mix: Mix,
    replay: Replay,
}

#[derive(Clone, PartialEq)]
struct Computed {
    panel_days: Vec<i64>,
    rows: Vec<Row>,
    /// Weights in panel order and band, per row, for the simulation.
    sim_input: Vec<(Vec<f64>, Option<f64>)>,
    panel: Panel,
    /// Your-mix assets left out (unpriced or too short).
    left_out: Vec<String>,
    /// Whole mixes left out of this window, with the reason.
    dropped: Vec<String>,
    your_cover: Option<f64>,
    has_defi: bool,
}

/// Simulation failure assumptions offered: (annual chance, loss).
const SHOCKS: [Option<Shock>; 3] = [None, Some(Shock { annual: 0.02, loss: 0.5 }), Some(Shock { annual: 0.05, loss: 1.0 })];

fn single(key: &str, label: String, asset: &str) -> Mix {
    Mix { key: key.into(), label, targets: vec![(asset.into(), 1.0)], band: 1.0, color: SLOTS[0] }
}

#[component]
pub(super) fn ModelLab(mixes: Vec<Mix>, holdings: Vec<(String, f64)>) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut lab_set = pf.lab_set;
    let mut prices = use_signal(|| Prices::Idle);
    let mut window = use_signal(|| 1_095usize);
    let mut banded = use_signal(|| true);
    let mut fee_bp = use_signal(|| 10u32);
    let mut horizon = use_signal(|| 365usize);
    let mut shock_ix = use_signal(|| 0usize);
    let sort = use_signal(|| None::<Col>);
    let hover = use_signal(|| None::<usize>);
    let mut sims = use_signal(|| None::<(u64, Vec<Sim>)>);
    let mut sim_gen = use_signal(|| 0u64);

    let (your, your_cover) = your_targets(&holdings);
    let your_mix = (!your.is_empty()).then(|| Mix { key: "yours".into(), label: t(lang, "pf.lab.yours").to_string(), targets: your.clone(), band: 0.05, color: SLOTS[5] });
    let btc = single("btc_hold", t(lang, "pf.lab.bench_btc").to_string(), "BTC");
    let eth = single("eth_hold", t(lang, "pf.lab.bench_eth").to_string(), "ETH");
    let cash = single("cash", t(lang, "pf.lab.bench_cash").to_string(), CASH);

    // Binance pairs to fetch: every exchange asset any set uses. DeFi feeds come from DefiLlama.
    let assets: Vec<String> = {
        let mut set: BTreeSet<String> = ["BTC", "ETH"].iter().map(|s| s.to_string()).collect();
        for m in mixes.iter().chain(your_mix.iter()) {
            for (a, _) in &m.targets {
                if !is_cash(a) && !is_defi(a) {
                    set.insert(a.clone());
                }
            }
        }
        set.into_iter().collect()
    };

    let make_run = move |assets: Vec<String>| {
        move |_: MouseEvent| {
            let assets = assets.clone();
            prices.set(Prices::Loading);
            spawn(async move {
                #[cfg(target_arch = "wasm32")]
                {
                    let mut series = BTreeMap::new();
                    let mut unpriced = Vec::new();
                    for a in &assets {
                        match fetch_daily(a).await {
                            Ok(s) if s.len() > 2 * BLOCK => {
                                series.insert(a.clone(), s);
                            }
                            Ok(_) => unpriced.push(a.clone()),
                            Err(e) if ["BTC", "ETH", "SOL"].contains(&a.as_str()) => {
                                prices.set(Prices::Failed(e));
                                return;
                            }
                            Err(_) => unpriced.push(a.clone()),
                        }
                    }
                    let days: Vec<i64> = series.get("BTC").map(|s: &BTreeMap<i64, f64>| s.keys().copied().collect()).unwrap_or_default();
                    let mut defi_error = None;
                    match fetch_defi(&days).await {
                        Ok(d) => series.extend(d),
                        Err(e) => defi_error = Some(e),
                    }
                    prices.set(Prices::Ready { series, unpriced, defi_error });
                }
                #[cfg(not(target_arch = "wasm32"))]
                let _ = assets;
            });
        }
    };

    // History for every mix of the chosen set over one window. Cheap: recomputed on any change.
    let computed = use_memo({
        let mixes = mixes.clone();
        let your_mix = your_mix.clone();
        move || {
            let Prices::Ready { series, unpriced, .. } = prices() else { return None };
            let banded = banded();
            let fee = fee_bp() as f64 / 10_000.0;
            let by_key = |k: &str| mixes.iter().find(|m| m.key == k).cloned();
            let mut cands: Vec<Mix> = match lab_set() {
                Set::Models => MODELS_SET.iter().filter_map(|k| by_key(k)).chain([btc.clone()]).chain(your_mix.clone()).collect(),
                Set::Defi => DEFI_SET.iter().filter_map(|k| by_key(k)).chain([cash.clone()]).collect(),
                Set::Protocols | Set::Lp => std::iter::once(eth.clone()).chain(DEFI.iter().map(|f| single(&f.sym.to_lowercase(), f.name.to_string(), f.sym))).collect(),
            };
            for (i, m) in cands.iter_mut().enumerate() {
                m.color = SLOTS[i.min(SLOTS.len() - 1)];
            }
            let priced = |a: &String| is_cash(a) || series.contains_key(a);
            let w = window();
            let wlen = if w == 0 { usize::MAX } else { w };
            // "All shared": the days every priced asset of the set has; otherwise BTC's last `w` days.
            let base_syms: Vec<String> = if w == 0 {
                let mut b: BTreeSet<String> = cands.iter().filter(|m| m.key != "yours").flat_map(|m| m.targets.iter().map(|x| x.0.clone())).filter(|a| priced(a) && !is_cash(a)).collect();
                b.insert("BTC".into());
                b.into_iter().collect()
            } else {
                vec!["BTC".into()]
            };
            let base = Panel::build(&series, &base_syms, wlen)?;
            let covers = |a: &String| is_cash(a) || series.get(a).is_some_and(|s| base.days.iter().all(|d| s.contains_key(d)));
            let mut left_out: Vec<String> = unpriced.iter().filter(|a| your_mix.as_ref().is_some_and(|y| y.targets.iter().any(|x| &x.0 == *a))).cloned().collect();
            let mut dropped = Vec::new();
            let mut kept: Vec<Mix> = Vec::new();
            for m in cands {
                if m.key == "yours" {
                    let mut keep = Vec::new();
                    for (a, f) in &m.targets {
                        if covers(a) {
                            keep.push((a.clone(), *f));
                        } else if !left_out.contains(a) {
                            left_out.push(a.clone());
                        }
                    }
                    let sum: f64 = keep.iter().map(|k| k.1).sum();
                    if sum > 0.0 {
                        kept.push(Mix { targets: keep.into_iter().map(|(a, f)| (a, f / sum)).collect(), ..m });
                    }
                } else if m.targets.iter().all(|(a, _)| covers(a)) {
                    kept.push(m);
                } else {
                    // Name the latest-starting asset, or say it has no prices at all.
                    let start = m.targets.iter().filter(|(a, _)| !is_cash(a)).map(|(a, _)| series.get(a).and_then(|s| s.keys().next().copied())).collect::<Option<Vec<i64>>>().and_then(|v| v.into_iter().max());
                    dropped.push(match start {
                        Some(d) => tf(lang, "pf.lab.dropped_start", &[("m", m.label.clone()), ("d", ymd(d))]),
                        None => tf(lang, "pf.lab.dropped_none", &[("m", m.label.clone())]),
                    });
                }
            }
            let mut syms: Vec<String> = vec![CASH.into()];
            for (a, _) in kept.iter().flat_map(|m| m.targets.iter()) {
                if !syms.contains(a) {
                    syms.push(a.clone());
                }
            }
            if !syms.iter().any(|s| !is_cash(s)) {
                syms.push("BTC".into());
            }
            let panel = Panel::build(&series, &syms, wlen)?;
            let mut rows = Vec::new();
            let mut sim_input = Vec::new();
            for m in kept {
                let Some(wts) = panel.weights(&m) else { continue };
                let band = (banded && m.targets.len() > 1).then_some(m.band);
                rows.push(Row { replay: replay(&panel, &wts, band, fee), mix: m });
                sim_input.push((wts, band));
            }
            left_out.sort();
            let has_defi = rows.iter().any(|r| r.mix.targets.iter().any(|(a, _)| is_defi(a)));
            let your_cover = (lab_set() == Set::Models && your_mix.is_some()).then_some(your_cover);
            Some(Computed { panel_days: panel.days.clone(), rows, sim_input, panel, left_out, dropped, your_cover, has_defi })
        }
    });

    // Simulation: re-run off the render path whenever its inputs change.
    use_effect(move || {
        let Some(c) = computed() else { return };
        let h = horizon();
        let fee = fee_bp() as f64 / 10_000.0;
        let shock = if c.has_defi { SHOCKS[shock_ix().min(SHOCKS.len() - 1)] } else { None };
        let gen = *sim_gen.peek() + 1;
        sim_gen.set(gen);
        spawn(async move {
            // Let the "simulating" state paint before the CPU-bound loop.
            #[cfg(target_arch = "wasm32")]
            gloo_timers::future::TimeoutFuture::new(16).await;
            if *sim_gen.peek() != gen {
                return;
            }
            let out = simulate(&c.panel, &c.sim_input, fee, h, PATHS, BLOCK, SEED, shock);
            if *sim_gen.peek() == gen {
                sims.set(Some((gen, out)));
            }
        });
    });

    let state = prices();
    let body = match (&state, computed()) {
        (Prices::Idle, _) => rsx! {
            div { class: "pf-form-foot",
                button { r#type: "button", class: "pf-btn primary", onclick: make_run(assets.clone()), Icon { name: "play", size: 14 } { t(lang, "pf.lab.run") } }
                span { class: "pf-cell-sub", { t(lang, "pf.lab.source") } }
            }
        },
        (Prices::Loading, _) => rsx! { div { class: "pf-empty-sm", role: "status", { t(lang, "pf.lab.loading") } } },
        (Prices::Failed(e), _) => rsx! {
            div { class: "pf-note caution", role: "alert", Icon { name: "alert", size: 14 } span { { tf(lang, "pf.lab.err", &[("e", e.clone())]) } } }
            div { button { r#type: "button", class: "pf-btn sm", onclick: make_run(assets.clone()), { t(lang, "pf.action.retry") } } }
        },
        (Prices::Ready { .. }, None) => rsx! { div { class: "pf-empty-sm", { t(lang, "pf.lab.short") } } },
        (Prices::Ready { .. }, Some(c)) => {
            let first = c.panel_days.first().copied().unwrap_or(0);
            let last = c.panel_days.last().copied().unwrap_or(0);
            let n_days = c.panel_days.len().saturating_sub(1);
            let mut rows = c.rows.clone();
            if let Some(col) = sort() {
                let key = |r: &Row| match col {
                    Col::Total => r.replay.total,
                    Col::Cagr => r.replay.cagr,
                    Col::Dd => r.replay.max_dd,
                    Col::Worst => r.replay.worst_year.unwrap_or(f64::NEG_INFINITY),
                    Col::Vol => -r.replay.vol,
                };
                rows.sort_by(|a, b| key(b).total_cmp(&key(a)));
            }
            let sim = sims().filter(|(g, s)| *g == *sim_gen.read() && s.len() == c.rows.len()).map(|(_, s)| s);
            let long = horizon() > n_days;
            let th = move |col: Col, key: &'static str| {
                let mut sort = sort;
                let on = sort() == Some(col);
                rsx! {
                    th { class: "r", "aria-sort": if on { "descending" } else { "none" },
                        button { r#type: "button", class: if on { "pf-sort on" } else { "pf-sort" }, onclick: move |_| sort.set(if sort() == Some(col) { None } else { Some(col) }), { t(lang, key) } }
                    }
                }
            };
            rsx! {
                div { class: "pf-lab-controls",
                    label { class: "pf-field",
                        span { { t(lang, "pf.lab.window") } }
                        select { class: "pf-select", onchange: move |e| window.set(e.value().parse().unwrap_or(1_095)),
                            option { value: "365", selected: window() == 365, { t(lang, "pf.lab.y1") } }
                            option { value: "1095", selected: window() == 1_095, { t(lang, "pf.lab.y3") } }
                            option { value: "1825", selected: window() == 1_825, { t(lang, "pf.lab.y5") } }
                            option { value: "0", selected: window() == 0, { t(lang, "pf.lab.w_all") } }
                        }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.lab.rule") } }
                        select { class: "pf-select", onchange: move |e| banded.set(e.value() == "band"),
                            option { value: "band", selected: banded(), { t(lang, "pf.lab.rule_band") } }
                            option { value: "never", selected: !banded(), { t(lang, "pf.lab.rule_never") } }
                        }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.lab.fee") } }
                        select { class: "pf-select", onchange: move |e| fee_bp.set(e.value().parse().unwrap_or(10)),
                            for bp in [0u32, 10, 25, 50] {
                                option { key: "{bp}", value: "{bp}", selected: fee_bp() == bp, "{pct(lang, bp as f64 / 100.0, 2)}" }
                            }
                        }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.lab.horizon") } }
                        select { class: "pf-select", onchange: move |e| horizon.set(e.value().parse().unwrap_or(365)),
                            option { value: "365", selected: horizon() == 365, { t(lang, "pf.lab.y1") } }
                            option { value: "1095", selected: horizon() == 1_095, { t(lang, "pf.lab.y3") } }
                        }
                    }
                    if c.has_defi {
                        label { class: "pf-field",
                            span { { t(lang, "pf.lab.shock") } }
                            select { class: "pf-select", onchange: move |e| shock_ix.set(e.value().parse().unwrap_or(0)),
                                option { value: "0", selected: shock_ix() == 0, { t(lang, "pf.lab.shock_off") } }
                                option { value: "1", selected: shock_ix() == 1, { t(lang, "pf.lab.shock_mid") } }
                                option { value: "2", selected: shock_ix() == 2, { t(lang, "pf.lab.shock_high") } }
                            }
                        }
                    }
                }
                if !c.dropped.is_empty() {
                    div { class: "pf-note", Icon { name: "info", size: 14 } span { { tf(lang, "pf.lab.dropped", &[("list", c.dropped.join("; "))]) } } }
                }

                h3 { class: "pf-lab-h", { t(lang, "pf.lab.hist_title") }
                    span { class: "meta", { tf(lang, "pf.lab.hist_meta", &[("from", ymd(first)), ("to", ymd(last)), ("n", n_days.to_string())]) } }
                }
                EquityChart { rows: c.rows.clone(), days: c.panel_days.clone(), hover }
                div { class: "pf-scroll",
                    table { class: "pf-table pf-lab-table",
                        thead { tr {
                            th { { t(lang, "pf.lab.col_mix") } }
                            {th(Col::Total, "pf.lab.col_total")}
                            {th(Col::Cagr, "pf.lab.col_cagr")}
                            {th(Col::Dd, "pf.lab.col_dd")}
                            {th(Col::Worst, "pf.lab.col_worst12")}
                            {th(Col::Vol, "pf.lab.col_vol")}
                            th { class: "r", { t(lang, "pf.lab.col_reb") } }
                        } }
                        tbody {
                            for r in rows.iter() {
                                tr { key: "{r.mix.key}",
                                    td { span { class: "pf-sw", style: "background: {r.mix.color};" } "{r.mix.label}" }
                                    td { class: "num", "{pct_signed(lang, r.replay.total * 100.0)}" }
                                    td { class: "num", "{pct_signed(lang, r.replay.cagr * 100.0)}" }
                                    td { class: "num", "{pct(lang, r.replay.max_dd * 100.0, 1)}" }
                                    td { class: "num", { r.replay.worst_year.map(|x| pct_signed(lang, x * 100.0)).unwrap_or_else(|| "—".into()) } }
                                    td { class: "num", "{pct(lang, r.replay.vol * 100.0, 1)}" }
                                    td { class: "num dim",
                                        if r.mix.targets.len() <= 1 || !banded() { "—" } else { { tf(lang, "pf.lab.reb_cell", &[("n", r.replay.rebalances.to_string()), ("f", pct(lang, r.replay.fees * 100.0, 2))]) } }
                                    }
                                }
                            }
                        }
                    }
                }
                p { class: "pf-lab-note", { t(lang, "pf.lab.sort_hint") } }

                h3 { class: "pf-lab-h", { t(lang, "pf.lab.sim_title") }
                    span { class: "meta", { tf(lang, "pf.lab.sim_meta", &[("p", PATHS.to_string()), ("h", t(lang, if horizon() == 365 { "pf.lab.y1" } else { "pf.lab.y3" }).to_string())]) } }
                }
                if c.has_defi && shock_ix() > 0 {
                    div { class: "pf-note caution", Icon { name: "alert", size: 14 } span { { t(lang, if shock_ix() == 1 { "pf.lab.shock_on_mid" } else { "pf.lab.shock_on_high" }) } } }
                }
                if long {
                    div { class: "pf-note caution", Icon { name: "alert", size: 14 } span { { t(lang, "pf.lab.long_horizon") } } }
                }
                {match sim {
                    None => rsx! { div { class: "pf-empty-sm", role: "status", { t(lang, "pf.lab.simulating") } } },
                    Some(s) => {
                        let lo = s.iter().map(|x| x.p5).fold(f64::INFINITY, f64::min).max(1.0);
                        let hi = s.iter().map(|x| x.p95).fold(f64::NEG_INFINITY, f64::max).max(lo * 1.01);
                        let (llo, lhi) = (lo.ln(), hi.ln());
                        let at = move |v: f64| ((v.max(lo).ln() - llo) / (lhi - llo) * 100.0).clamp(0.0, 100.0);
                        let start = at(100.0);
                        rsx! {
                            div { class: "pf-scroll",
                                table { class: "pf-table pf-lab-table",
                                    thead { tr {
                                        th { { t(lang, "pf.lab.col_mix") } }
                                        th { class: "r", { t(lang, "pf.lab.col_median") } }
                                        th { class: "pf-range-h", { t(lang, "pf.lab.col_range") } }
                                        th { class: "r", { t(lang, "pf.lab.col_ploss") } }
                                        th { class: "r", { t(lang, "pf.lab.col_dd_med") } }
                                        th { class: "r", { t(lang, "pf.lab.col_dd_bad") } }
                                    } }
                                    tbody {
                                        for (r, x) in c.rows.iter().zip(s.iter()) {
                                            tr { key: "{r.mix.key}",
                                                td { span { class: "pf-sw", style: "background: {r.mix.color};" } "{r.mix.label}" }
                                                td { class: "num", "{fixed(lang, x.p50, 0)}" }
                                                td { class: "pf-range-c",
                                                    div { class: "pf-range", title: "{fixed(lang, x.p5, 0)} – {fixed(lang, x.p95, 0)}",
                                                        i { class: "start", style: "left: {start:.1}%;" }
                                                        i { class: "bar", style: "left: {at(x.p5):.1}%; width: {(at(x.p95) - at(x.p5)).max(0.5):.1}%; background: {r.mix.color};" }
                                                        i { class: "mid", style: "left: {at(x.p50):.1}%;" }
                                                    }
                                                    span { class: "pf-range-v", "{fixed(lang, x.p5, 0)} – {fixed(lang, x.p95, 0)}" }
                                                }
                                                td { class: "num", "{pct(lang, x.prob_loss * 100.0, 0)}" }
                                                td { class: "num", "{pct(lang, x.dd_median * 100.0, 0)}" }
                                                td { class: "num", "{pct(lang, x.dd_bad * 100.0, 0)}" }
                                            }
                                        }
                                    }
                                }
                            }
                            p { class: "pf-lab-note", { t(lang, "pf.lab.sim_explain") } }
                        }
                    }
                }}
                if let Some(cov) = c.your_cover {
                    p { class: "pf-lab-note", { tf(lang, "pf.lab.yours_cover", &[("n", YOUR_TOP.to_string()), ("c", pct(lang, cov * 100.0, 0))]) } }
                } else {
                    p { class: "pf-lab-note", { t(lang, "pf.lab.yours_none") } }
                }
                if !c.left_out.is_empty() {
                    p { class: "pf-lab-note", { tf(lang, "pf.lab.yours_excluded", &[("list", c.left_out.join(", "))]) } }
                }
            }
        }
    };

    rsx! {
        section { class: "pf-panel", "aria-labelledby": "pf-lab-h",
            div { class: "pf-panel-h",
                h2 { id: "pf-lab-h", { t(lang, "pf.lab.title") } }
            }
            div { class: "pf-panel-b pf-lab",
                p { class: "pf-model-for", { t(lang, "pf.lab.intro") } }
                div { class: "pf-seg", role: "group", "aria-label": t(lang, "pf.lab.set"),
                    for (set, key) in [(Set::Models, "pf.lab.set_models"), (Set::Defi, "pf.lab.set_defi"), (Set::Protocols, "pf.lab.set_protocols"), (Set::Lp, "pf.lab.set_lp")] {
                        button { key: "{set.key()}", r#type: "button", "aria-pressed": if lab_set() == set { "true" } else { "false" }, onclick: move |_| lab_set.set(set), { t(lang, key) } }
                    }
                }
                if lab_set() == Set::Protocols {
                    p { class: "pf-lab-note", { t(lang, "pf.lab.protocols_note") } }
                }
                if let Prices::Ready { defi_error: Some(e), .. } = &state {
                    if lab_set() != Set::Models && lab_set() != Set::Lp {
                        div { class: "pf-note caution", role: "alert", Icon { name: "alert", size: 14 } span { { tf(lang, "pf.lab.defi_err", &[("e", e.clone())]) } } }
                    }
                }
                if lab_set() == Set::Lp {
                    lp::LpLab {}
                } else {
                    {body}
                    div { class: "pf-note caution", Icon { name: "alert", size: 14 } span { { t(lang, "pf.lab.caveats") } } }
                }
            }
        }
    }
}

/// Value of 100 in each mix over the window: log scale, one 2px line per mix,
/// a legend, and a crosshair tooltip on hover. The table below is its table view.
#[component]
fn EquityChart(rows: Vec<Row>, days: Vec<i64>, hover: Signal<Option<usize>>) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut hover = hover;
    let len = days.len();
    if len < 2 || rows.is_empty() {
        return rsx! {};
    }
    const W: f64 = 1000.0;
    const H: f64 = 240.0;
    let step = len.div_ceil(260).max(1);
    let mut idx: Vec<usize> = (0..len).step_by(step).collect();
    if idx.last() != Some(&(len - 1)) {
        idx.push(len - 1);
    }
    let lo = rows.iter().flat_map(|r| r.replay.equity.iter()).copied().fold(f64::INFINITY, f64::min).max(1e-6);
    let hi = rows.iter().flat_map(|r| r.replay.equity.iter()).copied().fold(f64::NEG_INFINITY, f64::max).max(lo * 1.05);
    let (llo, lhi) = (lo.ln() - 0.04, hi.ln() + 0.04);
    let y = move |v: f64| H - (v.max(1e-6).ln() - llo) / (lhi - llo) * H;
    let x = |k: usize| k as f64 / (idx.len() - 1) as f64 * W;
    let ticks: Vec<f64> = [12.5f64, 25.0, 50.0, 100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0].into_iter().filter(|v| v.ln() >= llo && v.ln() <= lhi).collect();
    let paths: Vec<(String, &'static str, String)> = rows
        .iter()
        .map(|r| {
            let d = idx.iter().enumerate().map(|(k, i)| format!("{}{:.1},{:.1}", if k == 0 { "M" } else { "L" }, x(k), y(r.replay.equity[*i]))).collect::<String>();
            (r.mix.key.clone(), r.mix.color, d)
        })
        .collect();
    let n = idx.len();
    let tip = hover().filter(|k| *k < n).map(|k| {
        let i = idx[k];
        let mut vals: Vec<(String, &'static str, f64)> = rows.iter().map(|r| (r.mix.label.clone(), r.mix.color, r.replay.equity[i])).collect();
        vals.sort_by(|a, b| b.2.total_cmp(&a.2));
        (k, ymd(days[i]), vals)
    });
    let mid = days[len / 2];
    rsx! {
        ul { class: "pf-legend", style: "margin-bottom: 8px;",
            for r in rows.iter() {
                li { key: "{r.mix.key}", span { class: "sw", style: "background: {r.mix.color};" } "{r.mix.label}" }
            }
        }
        div { class: "pf-chart", role: "img", "aria-label": t(lang, "pf.lab.chart_label"),
            div { class: "pf-chart-y", "aria-hidden": "true",
                for v in ticks.iter() {
                    span { key: "{v}", style: "top: {y(*v) / H * 100.0:.2}%;", { fixed(lang, *v, if *v < 100.0 { 1 } else { 0 }) } }
                }
            }
            div { class: "pf-chart-plot", onmouseleave: move |_| hover.set(None),
                svg { view_box: "0 0 {W} {H}", preserve_aspect_ratio: "none", "aria-hidden": "true",
                    for v in ticks.iter() {
                        line { key: "g{v}", x1: "0", x2: "{W}", y1: "{y(*v):.1}", y2: "{y(*v):.1}", class: if (*v - 100.0).abs() < 1e-9 { "base" } else { "grid" } }
                    }
                    for (key, color, d) in paths.iter() {
                        path { key: "{key}", d: "{d}", stroke: "{color}", fill: "none", stroke_width: "2", vector_effect: "non-scaling-stroke", stroke_linejoin: "round" }
                    }
                    if let Some((k, _, _)) = tip.as_ref() {
                        line { class: "cross", x1: "{x(*k):.1}", x2: "{x(*k):.1}", y1: "0", y2: "{H}" }
                    }
                    for k in 0..n {
                        rect { key: "h{k}", class: "hit", x: "{(x(k) - W / n as f64 / 2.0).max(0.0):.1}", y: "0", width: "{W / n as f64 + 0.5:.1}", height: "{H}", onmouseenter: move |_| hover.set(Some(k)) }
                    }
                }
                if let Some((k, date, vals)) = tip {
                    div { class: if k * 2 > n { "pf-tip left" } else { "pf-tip" }, style: "left: {x(k) / W * 100.0:.2}%;",
                        strong { "{date}" }
                        for (label, color, v) in vals {
                            div { key: "{label}", class: "row",
                                span { class: "sw", style: "background: {color};" }
                                span { class: "l", "{label}" }
                                span { class: "v", "{fixed(lang, v, 0)}" }
                            }
                        }
                    }
                }
            }
            div { class: "pf-chart-x", "aria-hidden": "true",
                span { "{ymd(days[0])}" }
                span { "{ymd(mid)}" }
                span { "{ymd(days[len - 1])}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(prices: &[(&str, &[f64])]) -> Panel {
        let mut series = BTreeMap::new();
        let mut syms = Vec::new();
        for (s, p) in prices {
            syms.push(s.to_string());
            if !is_cash(s) {
                series.insert(s.to_string(), p.iter().enumerate().map(|(i, v)| (i as i64 * DAY_MS, *v)).collect());
            }
        }
        let len = prices.iter().map(|p| p.1.len()).max().unwrap();
        Panel::build(&series, &syms, len).unwrap()
    }

    fn ramp(n: usize, f: impl Fn(usize) -> f64) -> Vec<f64> {
        (0..n).map(f).collect()
    }

    #[test]
    fn hold_tracks_the_asset_and_cash_stays_flat() {
        let btc = ramp(100, |i| 100.0 * (1.0 + i as f64 / 100.0));
        let p = panel(&[("BTC", &btc), ("USDT", &[])]);
        let r = replay(&p, &[1.0, 0.0], None, 0.001);
        assert!((r.total - (btc[99] / btc[0] - 1.0)).abs() < 1e-9);
        let c = replay(&p, &[0.0, 1.0], Some(0.05), 0.001);
        assert_eq!(c.total, 0.0);
        assert_eq!(c.rebalances, 0);
    }

    #[test]
    fn band_rebalances_only_past_the_band_and_charges_the_traded_side() {
        // BTC doubles on day 1, then flat: a 50/50 mix drifts to 66.7/33.3.
        let mut btc = vec![100.0, 200.0];
        btc.extend(std::iter::repeat(200.0).take(80));
        let p = panel(&[("BTC", &btc), ("USDT", &[])]);
        let r = replay(&p, &[0.5, 0.5], Some(0.10), 0.001);
        assert_eq!(r.rebalances, 1);
        // Value 150 before trading; sell 25 of BTC, one traded side at 0.1%.
        assert!((r.fees - 25.0 * 0.001 / 100.0).abs() < 1e-12);
        let wide = replay(&p, &[0.5, 0.5], Some(0.20), 0.001);
        assert_eq!(wide.rebalances, 0);
    }

    #[test]
    fn drawdown_and_worst_year_are_measured_from_peaks() {
        let btc = ramp(400, |i| if i < 200 { 100.0 + i as f64 } else { 299.0 - (i - 200) as f64 });
        let p = panel(&[("BTC", &btc)]);
        let r = replay(&p, &[1.0], None, 0.0);
        assert!((r.max_dd - (btc[399] / 299.0 - 1.0)).abs() < 1e-9);
        assert!(r.worst_year.unwrap() < 0.0);
    }

    #[test]
    fn simulation_uses_common_paths_and_is_reproducible() {
        let btc = ramp(400, |i| 100.0 * (1.0 + 0.3 * ((i as f64) / 9.0).sin()) * (1.0 + i as f64 / 400.0));
        let p = panel(&[("BTC", &btc), ("USDT", &[])]);
        let mixes = vec![(vec![1.0, 0.0], None), (vec![0.5, 0.5], Some(0.05)), (vec![0.0, 1.0], Some(0.05))];
        let a = simulate(&p, &mixes, 0.001, 365, 300, 30, 7, None);
        let b = simulate(&p, &mixes, 0.001, 365, 300, 30, 7, None);
        assert_eq!(a, b);
        // Cash never moves; half cash never falls as far as all-in.
        assert_eq!(a[2].p50, 100.0);
        assert_eq!(a[2].prob_loss, 0.0);
        assert!(a[1].dd_bad > a[0].dd_bad);
        assert!(a[0].p5 <= a[0].p50 && a[0].p50 <= a[0].p95);
    }

    #[test]
    fn your_mix_pools_stables_and_keeps_the_largest() {
        let h: Vec<(String, f64)> = vec![("BTC".into(), 500.0), ("USDC".into(), 200.0), ("USDT".into(), 100.0), ("ETH".into(), 200.0)];
        let (m, cover) = your_targets(&h);
        assert_eq!(cover, 1.0);
        assert_eq!(m[0], ("BTC".to_string(), 0.5));
        assert!(m.iter().any(|(a, f)| a == "USDT" && (*f - 0.3).abs() < 1e-12));
        assert!(!m.iter().any(|(a, _)| a == "USDC"));
    }

    #[test]
    fn failures_hit_only_defi_and_leave_the_paths_unchanged() {
        let n = 400;
        let btc = ramp(n, |i| 100.0 * (1.0 + 0.2 * ((i as f64) / 7.0).sin()));
        let st = ramp(n, |i| 1.0 + i as f64 * 0.0001);
        let mut series = BTreeMap::new();
        series.insert("BTC".to_string(), btc.iter().enumerate().map(|(i, v)| (i as i64 * DAY_MS, *v)).collect());
        series.insert("SDAI".to_string(), st.iter().enumerate().map(|(i, v)| (i as i64 * DAY_MS, *v)).collect());
        let syms: Vec<String> = ["BTC", "SDAI", "USDT"].iter().map(|s| s.to_string()).collect();
        let p = Panel::build(&series, &syms, n).unwrap();
        let mixes = vec![(vec![1.0, 0.0, 0.0], None), (vec![0.0, 1.0, 0.0], None)];
        let calm = simulate(&p, &mixes, 0.0, 365, 500, 30, 3, None);
        let total = simulate(&p, &mixes, 0.0, 365, 500, 30, 3, Some(Shock { annual: 0.5, loss: 1.0 }));
        // BTC never fails, and its paths are the same with or without the assumption.
        assert_eq!(calm[0], total[0]);
        // sDAI never loses without failures; with a 50% yearly total-loss chance about half the paths end at 0.
        assert_eq!(calm[1].prob_loss, 0.0);
        assert!((total[1].prob_loss - 0.5).abs() < 0.08, "{}", total[1].prob_loss);
        assert_eq!(total[1].p5, 0.0);
    }

    #[test]
    fn defi_feeds_land_on_binance_days() {
        // A price stamped 22:15 on day 10 is the close of the kline opened on day 10.
        assert_eq!(close_key(10 * DAY_MS + 80_100_000), 10 * DAY_MS);
        assert_eq!(close_key(11 * DAY_MS + 600_000), 10 * DAY_MS);
        assert_eq!(iso_day("2023-02-06T23:01:24.670Z"), Some(1_675_641_600_000));
        let pts: BTreeMap<i64, f64> = [(0, 1.0), (2 * DAY_MS, 2.0), (20 * DAY_MS, 3.0)].into_iter().collect();
        let days: Vec<i64> = (0..22).map(|d| d * DAY_MS).collect();
        let r = resample(&pts, &days);
        assert_eq!(r[&(7 * DAY_MS)], 2.0);
        assert!(!r.contains_key(&(8 * DAY_MS)), "gaps past five days are not filled");
        assert_eq!(r[&(21 * DAY_MS)], 3.0);
    }

    #[test]
    fn lending_compounds_the_previous_days_rate() {
        let days: Vec<i64> = (0..366).map(|d| d * DAY_MS).collect();
        let apy: BTreeMap<i64, f64> = days.iter().map(|d| (*d, 3.65)).collect();
        let usdc: BTreeMap<i64, f64> = days.iter().map(|d| (*d, 1.0)).collect();
        let v = lending_value(&apy, &usdc, &days);
        assert_eq!(v[&0], 1.0);
        assert!((v[&DAY_MS] - 1.0001).abs() < 1e-12);
        assert!((v[&(365 * DAY_MS)] - 1.0001f64.powi(365)).abs() < 1e-9);
    }

    #[test]
    fn dates_format_as_iso() {
        assert_eq!(ymd(0), "1970-01-01");
        assert_eq!(ymd(1_763_769_600_000), "2025-11-22");
    }
}
