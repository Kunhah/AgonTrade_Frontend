//! LP positions: a Uniswap v3 range position replayed on a pool's real daily
//! history, next to simply holding the tokens.
//!
//! Data: `/static/data/lp_pools.json`, built by `scripts/build_lp_pools.py`
//! from on-chain pool state. Per pool and UTC day it holds the pool price
//! (quote per base) and the **fee yield of a full-range position** that day,
//! from Uniswap's own fee-growth counters. A position whose price stayed in its
//! range earns `y × (full-range value of its liquidity)`, which is exact. That
//! is the counter the pool pays LPs from.
//!
//! Approximations, all stated on the page:
//! * Daily closes. A day earns for the share of a straight log-price path
//!   between its two closes that lies inside the range; intraday exits and
//!   returns are not seen, which flatters narrow ranges. So the menu stops
//!   at ±10%: ETH's typical daily move is a few percent, and daily data can't
//!   say how long a ±2% or ±5% range really stayed in.
//! * Fees are kept aside in the quote token and not reinvested.
//! * The position is small next to the pool (it doesn't dilute the fee rate).
//! * Re-centring swaps half the position at the pool's fee tier and pays a
//!   gas cost; no price impact. Minting pays gas once; holding pays nothing.
//! * Stablecoins count as $1. WBTC/WETH is valued in dollars through the
//!   USDC/WETH 0.05% pool's price on the same day.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;

use super::{iso_day, pct, pct_signed, t, tf, ymd, EquityChart, Icon, Mix, Pf, Replay, Row, SLOTS};

pub const DATA_URL: &str = "/static/data/lp_pools.json";

#[derive(Clone, Debug, PartialEq)]
pub struct PoolDay {
    pub day_ms: i64,
    /// Quote per base.
    pub price: f64,
    /// That day's fees paid to a full-range position, as a fraction of its value.
    pub fee_yield: f64,
    /// Dollars per quote token.
    pub quote_usd: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    pub id: String,
    pub name: String,
    pub base: String,
    pub quote: String,
    pub fee_bps: f64,
    pub days: Vec<PoolDay>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dataset {
    pub through: String,
    pub pools: Vec<Pool>,
}

pub fn parse(v: &serde_json::Value) -> Option<Dataset> {
    let pools = v
        .get("pools")?
        .as_array()?
        .iter()
        .filter_map(|p| {
            let days = p
                .get("days")?
                .as_array()?
                .iter()
                .filter_map(|r| {
                    let r = r.as_array()?;
                    Some(PoolDay {
                        day_ms: iso_day(r.first()?.as_str()?)?,
                        price: r.get(1)?.as_f64()?,
                        fee_yield: r.get(2)?.as_f64()?,
                        quote_usd: r.get(3)?.as_f64()?,
                    })
                })
                .filter(|d| d.price > 0.0 && d.quote_usd > 0.0 && d.fee_yield >= 0.0)
                .collect();
            Some(Pool {
                id: p.get("id")?.as_str()?.to_string(),
                name: p.get("name")?.as_str()?.to_string(),
                base: p.get("base")?.as_str()?.to_string(),
                quote: p.get("quote")?.as_str()?.to_string(),
                fee_bps: p.get("fee_bps")?.as_f64()?,
                days,
            })
        })
        .collect();
    Some(Dataset { through: v.get("through")?.as_str()?.to_string(), pools })
}

// ───────────────────────────────── engine ────────────────────────────────────

/// A range as a multiple around the centre price: `[p / (1 + w), p × (1 + w)]`.
/// `None` is the full range.
pub type Width = Option<f64>;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Range {
    sa: f64,
    /// `1 / √pb`; zero for an unbounded top.
    inv_sb: f64,
    pa: f64,
    pb: f64,
}

impl Range {
    fn around(p: f64, w: Width) -> Self {
        match w {
            None => Range { sa: 0.0, inv_sb: 0.0, pa: 0.0, pb: f64::INFINITY },
            Some(w) => {
                let (pa, pb) = (p / (1.0 + w), p * (1.0 + w));
                Range { sa: pa.sqrt(), inv_sb: 1.0 / pb.sqrt(), pa, pb }
            }
        }
    }

    fn contains(&self, p: f64) -> bool {
        p >= self.pa && p <= self.pb
    }

    /// Share of a straight log-price path from `a` to `b` that lies inside.
    fn path_inside(&self, a: f64, b: f64) -> f64 {
        let (la, lb) = (a.ln(), b.ln());
        let (lo, hi) = (la.min(lb), la.max(lb));
        let (rlo, rhi) = (if self.pa > 0.0 { self.pa.ln() } else { f64::NEG_INFINITY }, self.pb.ln());
        if hi - lo < 1e-12 {
            return self.contains(a) as u8 as f64;
        }
        ((hi.min(rhi) - lo.max(rlo)) / (hi - lo)).clamp(0.0, 1.0)
    }

    /// Value, in quote, of one unit of liquidity at price `p`.
    fn value_per_l(&self, p: f64) -> f64 {
        let sp = p.sqrt();
        if p <= self.pa {
            // All base.
            (1.0 / self.sa - self.inv_sb) * p
        } else if p >= self.pb {
            // All quote.
            1.0 / self.inv_sb - self.sa
        } else {
            2.0 * sp - self.sa - p * self.inv_sb
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Mint once and never touch it.
    SetOnce,
    /// After any close outside the range, swap back to half and half and mint
    /// a new range around that close.
    Recentre,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub width: Width,
    pub rule: Rule,
    pub capital_usd: f64,
    pub gas_usd: f64,
    /// The pool's fee tier as a fraction, paid on the swap when re-centring.
    pub swap_fee: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LpRun {
    /// Value of 100 at each close: position plus fees kept, after costs.
    pub equity: Vec<f64>,
    /// Fees collected, as a fraction of the starting value.
    pub fees: f64,
    /// Gas and swap fees paid, as a fraction of the starting value.
    pub costs: f64,
    pub recentres: u32,
    /// Share of days in range (crossing days count the share of the path inside).
    pub in_range: f64,
}

/// Replay one LP position over `days` (one pool, consecutive days).
pub fn run_lp(days: &[PoolDay], params: Params) -> LpRun {
    let n = days.len();
    let mut equity = Vec::with_capacity(n);
    if n == 0 {
        return LpRun { equity, fees: 0.0, costs: 0.0, recentres: 0, in_range: 0.0 };
    }
    let usd0 = params.capital_usd;
    let p0 = days[0].price;
    let mut range = Range::around(p0, params.width);
    let mut costs_usd = params.gas_usd;
    // Value in quote at mint, after the mint's gas.
    let start_q = (usd0 - params.gas_usd).max(0.0) / days[0].quote_usd;
    let mut liq = start_q / range.value_per_l(p0);
    let mut fees_q = 0.0;
    let mut fees_usd = 0.0;
    let (mut recentres, mut in_days) = (0u32, 0.0);
    equity.push((liq * range.value_per_l(p0) * days[0].quote_usd) / usd0 * 100.0);

    for t in 1..n {
        let (prev, d) = (&days[t - 1], &days[t]);
        let frac = range.path_inside(prev.price, d.price);
        in_days += frac;
        // Full-range value of this liquidity at the close, times that day's yield.
        let fee = d.fee_yield * 2.0 * liq * d.price.sqrt() * frac;
        fees_q += fee;
        fees_usd += fee * d.quote_usd;

        if params.rule == Rule::Recentre && !range.contains(d.price) {
            let value_q = liq * range.value_per_l(d.price);
            // Half the position changes token; the new range starts half and half.
            let swap_fee_q = value_q * 0.5 * params.swap_fee;
            let gas_q = params.gas_usd / d.quote_usd;
            let after = (value_q - swap_fee_q - gas_q).max(0.0);
            costs_usd += (swap_fee_q + gas_q) * d.quote_usd;
            range = Range::around(d.price, params.width);
            liq = after / range.value_per_l(d.price);
            recentres += 1;
        }
        let v = liq * range.value_per_l(d.price) + fees_q;
        equity.push(v * d.quote_usd / usd0 * 100.0);
    }
    LpRun {
        equity,
        fees: fees_usd / usd0,
        costs: costs_usd / usd0,
        recentres,
        in_range: in_days / (n - 1).max(1) as f64,
    }
}

/// Hold `base_share` of the start value in base and the rest in quote, untouched.
pub fn run_hold(days: &[PoolDay], base_share: f64) -> Vec<f64> {
    let Some(d0) = days.first() else { return Vec::new() };
    let usd0 = 100.0;
    let base_units = usd0 * base_share / (d0.price * d0.quote_usd);
    let quote_units = usd0 * (1.0 - base_share) / d0.quote_usd;
    days.iter().map(|d| (base_units * d.price + quote_units) * d.quote_usd).collect()
}

pub fn stats(equity: Vec<f64>, rebalances: u32, fees: f64) -> Replay {
    let end = *equity.last().unwrap_or(&100.0);
    let years = (equity.len().saturating_sub(1)) as f64 / 365.0;
    let daily: Vec<f64> = equity.windows(2).map(|x| x[1] / x[0] - 1.0).collect();
    let mean = daily.iter().sum::<f64>() / daily.len().max(1) as f64;
    let var = daily.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / daily.len().max(1) as f64;
    let mut peak = f64::MIN;
    let max_dd = equity.iter().fold(0.0f64, |m, x| {
        peak = peak.max(*x);
        if peak > 0.0 { m.min(x / peak - 1.0) } else { m }
    });
    Replay {
        total: end / 100.0 - 1.0,
        cagr: if years > 0.0 && end > 0.0 { (end / 100.0).powf(1.0 / years) - 1.0 } else { 0.0 },
        max_dd,
        worst_year: (equity.len() > 365).then(|| equity.windows(366).map(|x| x[365] / x[0] - 1.0).fold(f64::INFINITY, f64::min)),
        vol: var.sqrt() * 365f64.sqrt(),
        rebalances,
        fees,
        equity,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LpRow {
    pub key: &'static str,
    pub replay: Replay,
    /// LP rows only: fees collected, costs paid, share of days in range.
    pub lp: Option<(f64, f64, f64)>,
}

/// Every row the page compares, on one pool's window.
pub fn replay_pool(days: &[PoolDay], fee_bps: f64, width: Width, capital_usd: f64, gas_usd: f64) -> Vec<LpRow> {
    let swap_fee = fee_bps / 10_000.0;
    let lp = |key: &'static str, width: Width, rule: Rule| {
        let r = run_lp(days, Params { width, rule, capital_usd, gas_usd, swap_fee });
        LpRow { key, lp: Some((r.fees, r.costs, r.in_range)), replay: stats(r.equity, r.recentres, r.costs) }
    };
    let hold = |key: &'static str, share: f64| LpRow { key, lp: None, replay: stats(run_hold(days, share), 0, 0.0) };
    let mut rows = vec![lp("lp_once", width, Rule::SetOnce)];
    if width.is_some() {
        rows.push(lp("lp_recentre", width, Rule::Recentre));
        rows.push(lp("lp_full", None, Rule::SetOnce));
    }
    rows.push(hold("hold_mix", 0.5));
    rows.push(hold("hold_base", 1.0));
    rows.push(hold("hold_quote", 0.0));
    rows
}

// ─────────────────────────────────── UI ──────────────────────────────────────

#[derive(Clone, PartialEq)]
enum Load {
    Loading,
    Failed(String),
    Ready(Dataset),
}

#[cfg(target_arch = "wasm32")]
async fn fetch_dataset() -> Result<Dataset, String> {
    use wasm_bindgen::JsCast;
    let window = web_sys::window().ok_or("no window")?;
    let resp = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(DATA_URL)).await.map_err(|_| "pool history did not load".to_string())?;
    let resp: web_sys::Response = resp.dyn_into().map_err(|_| "unreadable pool history".to_string())?;
    if !resp.ok() {
        return Err(format!("pool history answered HTTP {}", resp.status()));
    }
    let json = wasm_bindgen_futures::JsFuture::from(resp.json().map_err(|_| "unreadable pool history".to_string())?).await.map_err(|_| "unreadable pool history".to_string())?;
    let v: serde_json::Value = serde_wasm_bindgen::from_value(json).map_err(|_| "unreadable pool history".to_string())?;
    parse(&v).ok_or_else(|| "unreadable pool history".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_dataset() -> Result<Dataset, String> {
    std::future::pending::<()>().await;
    Err(String::new())
}

/// Narrower ranges are left out: daily closes can't tell how long they stayed in.
const WIDTHS: [(&str, Width); 4] = [("10", Some(0.10)), ("25", Some(0.25)), ("50", Some(0.50)), ("full", None)];

fn width_label(lang: crate::i18n::Language, key: &str) -> String {
    if key == "full" { t(lang, "pf.lp.full_range").to_string() } else { format!("±{key}%") }
}

#[component]
pub(super) fn LpLab() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut load = use_signal(|| Load::Loading);
    let mut pool_id = use_signal(|| "usdc_weth_005".to_string());
    let mut width_key = use_signal(|| "25".to_string());
    let mut window = use_signal(|| 1_095usize);
    let mut gas = use_signal(|| 5u32);
    let mut capital = use_signal(|| 10_000u32);
    let hover = use_signal(|| None::<usize>);

    use_hook(move || {
        spawn(async move {
            load.set(match fetch_dataset().await {
                Ok(d) => Load::Ready(d),
                Err(e) => Load::Failed(e),
            });
        });
    });

    let computed = use_memo(move || {
        let Load::Ready(data) = load() else { return None };
        let pool = data.pools.iter().find(|p| p.id == pool_id()).or_else(|| data.pools.first())?.clone();
        let all = &pool.days;
        if all.len() < 30 {
            return None;
        }
        let n = if window() == 0 { all.len() } else { (window() + 1).min(all.len()) };
        let days = &all[all.len() - n..];
        let width = WIDTHS.iter().find(|(k, _)| *k == width_key()).map(|(_, w)| *w).unwrap_or(Some(0.10));
        let rows = replay_pool(days, pool.fee_bps, width, capital() as f64, gas() as f64);
        let day_ms: Vec<i64> = days.iter().map(|d| d.day_ms).collect();
        Some((pool, day_ms, rows, data.through.clone()))
    });

    let label = move |key: &str, pool: &Pool, wk: &str| -> String {
        match key {
            "lp_once" => tf(lang, "pf.lp.row_once", &[("w", width_label(lang, wk))]),
            "lp_recentre" => tf(lang, "pf.lp.row_recentre", &[("w", width_label(lang, wk))]),
            "lp_full" => t(lang, "pf.lp.row_full").to_string(),
            "hold_mix" => tf(lang, "pf.lp.row_hold_mix", &[("base", pool.base.clone()), ("quote", pool.quote.clone())]),
            "hold_base" => tf(lang, "pf.lp.row_hold", &[("token", pool.base.clone())]),
            _ => tf(lang, "pf.lp.row_hold", &[("token", pool.quote.clone())]),
        }
    };

    let state = load();
    let pools: Vec<(String, String)> = match &state {
        Load::Ready(d) => d.pools.iter().map(|p| (p.id.clone(), p.name.clone())).collect(),
        _ => Vec::new(),
    };

    rsx! {
        p { class: "pf-lab-note", { t(lang, "pf.lp.intro") } }
        match state {
            Load::Loading => rsx! { div { class: "pf-empty-sm", role: "status", { t(lang, "pf.lp.loading") } } },
            Load::Failed(e) => rsx! { div { class: "pf-note caution", role: "alert", Icon { name: "alert", size: 14 } span { { tf(lang, "pf.lp.failed", &[("e", e)]) } } } },
            Load::Ready(_) => rsx! {
                div { class: "pf-lab-controls",
                    label { class: "pf-field",
                        span { { t(lang, "pf.lp.pool") } }
                        select { class: "pf-select", onchange: move |e| pool_id.set(e.value()),
                            for (id, name) in pools.iter() {
                                option { key: "{id}", value: "{id}", selected: *id == pool_id(), "{name}" }
                            }
                        }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.lp.width") } }
                        select { class: "pf-select", onchange: move |e| width_key.set(e.value()),
                            for (k, _) in WIDTHS {
                                option { key: "{k}", value: "{k}", selected: width_key() == k, { width_label(lang, k) } }
                            }
                        }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.lab.window") } }
                        select { class: "pf-select", onchange: move |e| window.set(e.value().parse().unwrap_or(1_095)),
                            option { value: "365", selected: window() == 365, { t(lang, "pf.lab.y1") } }
                            option { value: "1095", selected: window() == 1_095, { t(lang, "pf.lab.y3") } }
                            option { value: "0", selected: window() == 0, { t(lang, "pf.lab.w_all") } }
                        }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.lp.capital") } }
                        select { class: "pf-select", onchange: move |e| capital.set(e.value().parse().unwrap_or(10_000)),
                            for c in [1_000u32, 10_000, 100_000] {
                                option { key: "{c}", value: "{c}", selected: capital() == c, "${c}" }
                            }
                        }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.lp.gas") } }
                        select { class: "pf-select", onchange: move |e| gas.set(e.value().parse().unwrap_or(5)),
                            for g in [0u32, 5, 20, 50] {
                                option { key: "{g}", value: "{g}", selected: gas() == g, "${g}" }
                            }
                        }
                    }
                }
                {match computed() {
                    None => rsx! { div { class: "pf-empty-sm", { t(lang, "pf.lp.no_data") } } },
                    Some((pool, day_ms, rows, through)) => {
                        let wk = width_key();
                        let chart_rows: Vec<Row> = rows
                            .iter()
                            .enumerate()
                            .map(|(i, r)| Row {
                                mix: Mix { key: r.key.to_string(), label: label(r.key, &pool, &wk), targets: Vec::new(), band: 1.0, color: SLOTS[i % SLOTS.len()] },
                                replay: r.replay.clone(),
                            })
                            .collect();
                        let first = day_ms.first().copied().unwrap_or(0);
                        let last = day_ms.last().copied().unwrap_or(0);
                        let n = day_ms.len().saturating_sub(1);
                        let once = rows.iter().find(|r| r.key == "lp_once");
                        let mix = rows.iter().find(|r| r.key == "hold_mix");
                        let gap = match (once, mix) {
                            (Some(o), Some(m)) => o.lp.map(|(fees, costs, _)| {
                                let diff = o.replay.total - m.replay.total;
                                // What's left after fees and costs is the price effect of the range.
                                (diff, fees, diff - fees + costs, costs)
                            }),
                            _ => None,
                        };
                        rsx! {
                            h3 { class: "pf-lab-h", { tf(lang, "pf.lp.hist_title", &[("pool", pool.name.clone())]) }
                                span { class: "meta", { tf(lang, "pf.lab.hist_meta", &[("from", ymd(first)), ("to", ymd(last)), ("n", n.to_string())]) } }
                            }
                            EquityChart { rows: chart_rows.clone(), days: day_ms.clone(), hover }
                            div { class: "pf-scroll",
                                table { class: "pf-table pf-lab-table",
                                    thead { tr {
                                        th { { t(lang, "pf.lp.col_strategy") } }
                                        th { class: "r", { t(lang, "pf.lab.col_total") } }
                                        th { class: "r", { t(lang, "pf.lab.col_cagr") } }
                                        th { class: "r", { t(lang, "pf.lab.col_dd") } }
                                        th { class: "r", { t(lang, "pf.lp.col_fees") } }
                                        th { class: "r", { t(lang, "pf.lp.col_in_range") } }
                                        th { class: "r", { t(lang, "pf.lp.col_recentres") } }
                                    } }
                                    tbody {
                                        for (r, c) in rows.iter().zip(chart_rows.iter()) {
                                            tr { key: "{r.key}",
                                                td { span { class: "pf-sw", style: "background: {c.mix.color};" } "{c.mix.label}" }
                                                td { class: "num", "{pct_signed(lang, r.replay.total * 100.0)}" }
                                                td { class: "num", "{pct_signed(lang, r.replay.cagr * 100.0)}" }
                                                td { class: "num", "{pct(lang, r.replay.max_dd * 100.0, 1)}" }
                                                td { class: "num", { r.lp.map(|(f, _, _)| pct(lang, f * 100.0, 1)).unwrap_or_else(|| "—".into()) } }
                                                td { class: "num", { r.lp.map(|(_, _, i)| pct(lang, i * 100.0, 0)).unwrap_or_else(|| "—".into()) } }
                                                td { class: "num dim",
                                                    { match r.lp {
                                                        Some((_, costs, _)) if r.key == "lp_recentre" => tf(lang, "pf.lab.reb_cell", &[("n", r.replay.rebalances.to_string()), ("f", pct(lang, costs * 100.0, 2))]),
                                                        _ => "—".to_string(),
                                                    } }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some((diff, fees, price, costs)) = gap {
                                p { class: "pf-lab-note", { tf(lang, "pf.lp.gap", &[
                                    ("w", width_label(lang, &wk)),
                                    ("diff", pct_signed(lang, diff * 100.0)),
                                    ("fees", pct_signed(lang, fees * 100.0)),
                                    ("price", pct_signed(lang, price * 100.0)),
                                    ("costs", pct(lang, costs * 100.0, 2)),
                                ]) } }
                            }
                            p { class: "pf-lab-note", { tf(lang, "pf.lp.through", &[("d", through)]) } }
                        }
                    }
                }}
                div { class: "pf-note caution", Icon { name: "alert", size: 14 } span { { t(lang, "pf.lp.caveats") } } }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(prices: &[f64], y: f64) -> Vec<PoolDay> {
        prices.iter().enumerate().map(|(i, p)| PoolDay { day_ms: i as i64 * 86_400_000, price: *p, fee_yield: y, quote_usd: 1.0 }).collect()
    }

    fn params(width: Width, rule: Rule) -> Params {
        Params { width, rule, capital_usd: 10_000.0, gas_usd: 0.0, swap_fee: 0.0 }
    }

    #[test]
    fn full_range_value_is_the_constant_product() {
        // Full range behaves like x*y=k: value scales with sqrt(price).
        let r = run_lp(&path(&[100.0, 400.0], 0.0), params(None, Rule::SetOnce));
        assert!((r.equity[1] - 200.0).abs() < 1e-9, "{}", r.equity[1]);
    }

    #[test]
    fn flat_price_earns_yield_times_concentration() {
        // ±10% range: capital efficiency 2√p / (2√p - √pa - p/√pb).
        let y = 0.001;
        let r = run_lp(&path(&[100.0; 11], y), params(Some(0.10), Rule::SetOnce));
        let e = 2.0 / (2.0 - (1.0f64 / 1.1).sqrt() - 1.0 / 1.1f64.sqrt());
        let expect = 10.0 * y * e;
        assert!((r.fees - expect).abs() < 1e-9, "{} vs {expect}", r.fees);
        assert_eq!(r.in_range, 1.0);
        let full = run_lp(&path(&[100.0; 11], y), params(None, Rule::SetOnce));
        assert!((full.fees - 10.0 * y).abs() < 1e-12);
    }

    #[test]
    fn out_of_range_earns_nothing_and_holds_one_token() {
        // Price doubles and stays: the position is all quote, worth its upper-edge value.
        let r = run_lp(&path(&[100.0, 200.0, 200.0, 200.0], 0.01), params(Some(0.10), Rule::SetOnce));
        // Day 1's path 100 -> 200 is inside up to 110: ln 1.1 / ln 2 of it. Days 2-3 out.
        assert!((r.in_range - (1.1f64.ln() / 2f64.ln()) / 3.0).abs() < 1e-12, "{}", r.in_range);
        let flat = run_lp(&path(&[100.0, 200.0, 200.0, 200.0], 0.0), params(Some(0.10), Rule::SetOnce));
        // Below the 50/50 hold, which rose 50%: the divergence loss of a range.
        assert!(*flat.equity.last().unwrap() < 150.0);
        assert!((flat.equity[2] - flat.equity[3]).abs() < 1e-9, "no change once out of range");
    }

    #[test]
    fn a_path_through_the_whole_range_counts_its_share() {
        let r = Range::around(100.0, Some(0.10));
        // 80 -> 130 crosses [90.9, 110] entirely.
        let expect = (110.0f64.ln() - (100.0f64 / 1.1).ln()) / (130.0f64.ln() - 80.0f64.ln());
        assert!((r.path_inside(80.0, 130.0) - expect).abs() < 1e-12);
        assert_eq!(r.path_inside(100.0, 105.0), 1.0);
        assert_eq!(r.path_inside(120.0, 130.0), 0.0);
        assert_eq!(Range::around(100.0, None).path_inside(1.0, 1e6), 1.0);
    }

    #[test]
    fn recentre_pays_swap_fee_and_gas_each_time() {
        let days = path(&[100.0, 120.0, 150.0, 190.0], 0.0);
        let p = Params { width: Some(0.05), rule: Rule::Recentre, capital_usd: 10_000.0, gas_usd: 20.0, swap_fee: 0.003 };
        let r = run_lp(&days, p);
        assert_eq!(r.recentres, 3);
        // Mint gas + 3 × (gas + half the position at 0.3%). Out of range the
        // position is all quote at its upper edge, so worth 100-110% of the start.
        let gas = 4.0 * 20.0 / 10_000.0;
        let swaps = 3.0 * 0.5 * 0.003;
        assert!(r.costs > gas + swaps * 0.99 && r.costs < gas + swaps * 1.12, "{}", r.costs);
    }

    #[test]
    fn holds_track_their_tokens() {
        let days = path(&[100.0, 300.0], 0.0);
        assert_eq!(run_hold(&days, 1.0), vec![100.0, 300.0]);
        assert_eq!(run_hold(&days, 0.0), vec![100.0, 100.0]);
        assert_eq!(run_hold(&days, 0.5), vec![100.0, 200.0]);
    }

    #[test]
    fn quote_priced_in_dollars_moves_every_row() {
        // WBTC/WETH-like: price flat in ETH, ETH doubles in dollars.
        let days: Vec<PoolDay> = (0..3).map(|i| PoolDay { day_ms: i * 86_400_000, price: 14.0, fee_yield: 0.0, quote_usd: 1000.0 * (1 + i) as f64 }).collect();
        let rows = replay_pool(&days, 5.0, Some(0.1), 10_000.0, 0.0);
        for r in &rows {
            if r.key != "hold_quote" && r.key != "hold_base" && r.key != "hold_mix" {
                assert!((r.replay.total - 2.0).abs() < 1e-9, "{} {}", r.key, r.replay.total);
            }
        }
    }

    #[test]
    fn parses_the_built_file_shape() {
        let v = serde_json::json!({"through": "2026-12-03", "pools": [{"id": "x", "name": "X", "base": "WETH", "quote": "USDC", "fee_bps": 5,
            "days": [["2026-12-01", 1590.5, 0.0004, 1.0], ["2026-12-02", 1600.0, 0.0005, 1.0]]}]});
        let d = parse(&v).unwrap();
        assert_eq!(d.pools[0].days.len(), 2);
        assert_eq!(d.pools[0].fee_bps, 5.0);
    }
    /// The real file, every pool and width over the full history and the last
    /// year: `cargo test -p agontrade_frontend --lib --no-default-features
    /// --features ssg lp_real_data -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn lp_real_data() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../static/data/lp_pools.json");
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let data = parse(&v).unwrap();
        println!("through {}", data.through);
        for pool in &data.pools {
            for span in [365usize, 0] {
                let n = if span == 0 { pool.days.len() } else { (span + 1).min(pool.days.len()) };
                let days = &pool.days[pool.days.len() - n..];
                let fee_apr = days.iter().map(|d| d.fee_yield).sum::<f64>() / (n - 1).max(1) as f64 * 365.0;
                println!("\n{} · {} days from {} · full-range fee yield {:.1}%/yr", pool.name, n - 1, ymd(days[0].day_ms), fee_apr * 100.0);
                for (k, w) in WIDTHS {
                    let rows = replay_pool(days, pool.fee_bps, w, 10_000.0, 5.0);
                    let get = |key: &str| rows.iter().find(|r| r.key == key).map(|r| r.replay.total * 100.0);
                    let once = rows.iter().find(|r| r.key == "lp_once").unwrap();
                    let (fees, _, inr) = once.lp.unwrap();
                    println!(
                        "  {:>5}  once {:>+8.1}%  recentre {:>8}  hold-mix {:>+7.1}%  hold-base {:>+7.1}%  fees {:>6.1}%  in-range {:>3.0}%",
                        k, once.replay.total * 100.0,
                        get("lp_recentre").map(|x| format!("{x:+.1}%")).unwrap_or("-".into()),
                        get("hold_mix").unwrap(), get("hold_base").unwrap(), fees * 100.0, inr * 100.0
                    );
                }
            }
        }
    }
}
