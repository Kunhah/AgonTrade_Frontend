//! Arbitrage terminal panels.
//!
//! [`ArbTerminal`] polls `/api/arbitrage/api/v1/terminal` and renders the
//! funding matrix, a per-asset spread matrix, venue health and one screener
//! that puts every arbitrage screen's rows in the same columns. Asset and
//! venue selections are shared by every panel. Size per leg and fee tier are
//! applied here, on the components the service returns.

use std::collections::{BTreeSet, HashMap};

use dioxus::prelude::*;
use serde::Deserialize;

use super::*;
use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

const BASE: &str = "/api/arbitrage/api/v1/terminal";
const POLL_MS: u32 = 60_000;

// ───────────────────────────── data ─────────────────────────────

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Overview {
    pub screened_at: Option<String>,
    pub status: String,
    pub funding: FundingData,
    pub venues: Vec<VenueRow>,
    pub opportunities: Vec<Opp>,
    pub methodology: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct FundingData {
    pub assets: Vec<AssetRow>,
    pub history_points: usize,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct AssetRow {
    pub base: String,
    pub perp_volume_24h_usd: f64,
    pub spot_venues: Vec<String>,
    pub cells: HashMap<String, FundingCell>,
    pub apr_spread_pts: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct FundingCell {
    pub symbol: String,
    pub apr_pct: f64,
    pub rate: f64,
    pub interval_hours: u32,
    pub next_funding_ms: Option<i64>,
    pub volume_24h_usd: f64,
    pub persistence_pct: Option<u32>,
    pub flipped: Option<bool>,
    pub history_apr: Option<Vec<f64>>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct VenueRow {
    pub venue: String,
    pub fees: Fees,
    pub funding_interval_hours: Option<u32>,
    pub perps_listed: usize,
    pub spots_listed: usize,
    pub feeds_ok: bool,
    pub latency_ms: Option<f64>,
    pub latency_p95_ms: Option<f64>,
    pub latency_success: Option<f64>,
    pub latency_region: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Fees {
    pub spot_taker_bps: Option<f64>,
    pub spot_maker_bps: Option<f64>,
    pub perp_taker_bps: Option<f64>,
    pub perp_maker_bps: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Opp {
    pub id: String,
    pub kind: String,
    pub asset: String,
    pub buy_venue: String,
    pub buy_market: String,
    pub sell_venue: String,
    pub sell_market: String,
    pub unit: String,
    pub gross_bps: Option<f64>,
    pub gross_apr: Option<f64>,
    pub fees_bps: f64,
    pub slip_bps: Option<f64>,
    pub gas_usd: Option<f64>,
    pub net_bps: Option<f64>,
    pub net_apr: Option<f64>,
    pub net_7d_bps: Option<f64>,
    pub per: String,
    pub top_size_usd: Option<f64>,
    pub persistence: Option<f64>,
    pub persistence_label: String,
    pub breakeven_hours: Option<f64>,
    pub liq_distance_pct: Option<f64>,
    pub flags: Vec<String>,
    pub qualified: bool,
    pub reject_reason: Option<String>,
    pub note: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct SpreadData {
    pub asset: String,
    pub mode: String,
    pub status: String,
    pub buy_venues: Vec<String>,
    pub sell_venues: Vec<String>,
    pub cells: Vec<SpreadCell>,
    pub note: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct SpreadCell {
    pub buy: String,
    pub sell: String,
    pub buy_px: f64,
    pub sell_px: f64,
    pub gross_bps: f64,
    pub fees_bps: f64,
    pub net_bps: f64,
    pub top_size_usd: Option<f64>,
}

#[cfg(target_arch = "wasm32")]
async fn get<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    rest_json("GET", path, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn get<T: serde::de::DeserializeOwned>(_path: &str) -> Result<T, String> {
    std::future::pending::<()>().await;
    Err(String::new())
}

// ───────────────────────────── derived numbers ─────────────────────────────

/// Fee-tier multiplier applied to every taker fee (VIP tiers).
fn tier_fm(tier: &str) -> f64 {
    match tier {
        "vip1" => 0.8,
        "vip3" => 0.55,
        _ => 1.0,
    }
}

/// An opportunity re-priced at the viewer's fee tier and size.
#[derive(Clone, Debug, PartialEq)]
struct Priced {
    o: Opp,
    fees_bps: f64,
    net_bps: Option<f64>,
    net_apr: Option<f64>,
    net_usd: f64,
    /// Net in the row's own unit, for sorting and the positive filter.
    net_key: f64,
    fill_pct: Option<f64>,
}

fn price_opp(o: &Opp, size: f64, fm: f64) -> Priced {
    let fees = o.fees_bps * fm;
    let saved = o.fees_bps - fees;
    let (net_bps, net_apr, net_usd, key) = if o.unit == "apr" {
        let n7 = o.net_7d_bps.unwrap_or(0.0) + saved;
        let apr = n7 * 365.0 / 7.0 / 100.0;
        (None, Some(apr), size * n7 / 1e4 / 7.0, apr)
    } else {
        let gas_bps = o.gas_usd.map(|g| g / size.max(1.0) * 1e4).unwrap_or(0.0);
        // Screens quote gas at their own notional; re-spread it over this size.
        let quoted_gas_bps = o.gas_usd.zip(o.top_size_usd).map(|(g, n)| g / n.max(1.0) * 1e4).unwrap_or(0.0);
        let n = o.net_bps.unwrap_or(0.0) + saved + if o.kind == "dex" { quoted_gas_bps - gas_bps } else { 0.0 };
        (Some(n), None, size * n / 1e4, n)
    };
    Priced {
        o: o.clone(),
        fees_bps: fees,
        net_bps,
        net_apr,
        net_usd,
        net_key: key,
        fill_pct: o.top_size_usd.map(|s| (s / size * 100.0).min(100.0)),
    }
}

const KINDS: [(&str, &str, &str); 5] = [
    ("carry", "term.arb.kind.carry", "var(--tm-accent)"),
    ("fspread", "term.arb.kind.fspread", "var(--tm-gold)"),
    ("spot", "term.arb.kind.spot", "#7fb2ff"),
    ("pspread", "term.arb.kind.pspread", "#c49cff"),
    ("dex", "term.arb.kind.dex", "#f08fc0"),
];

fn kind_meta(k: &str) -> (&'static str, &'static str) {
    KINDS.iter().find(|x| x.0 == k).map(|x| (x.1, x.2)).unwrap_or(("term.arb.kind.other", "var(--tm-fg-3)"))
}

// ───────────────────────────── state ─────────────────────────────

#[derive(Clone, Copy, PartialEq)]
struct ArbSel {
    size: Signal<f64>,
    tier: Signal<&'static str>,
    unit_apr: Signal<bool>,
    kinds: Signal<BTreeSet<&'static str>>,
    negative: Signal<bool>,
    asset: Signal<Option<String>>,
    venues: Signal<BTreeSet<String>>,
    sel: Signal<Option<String>>,
    sort: Signal<(&'static str, i8)>,
    groups: Signal<BTreeSet<&'static str>>,
}

const ARB_GROUPS: [(&str, &str); 6] = [
    ("gross", "term.arb.grp.gross"),
    ("costs", "term.arb.grp.costs"),
    ("net", "term.arb.grp.net"),
    ("depth", "term.arb.grp.depth"),
    ("persist", "term.arb.grp.persist"),
    ("risk", "term.arb.grp.risk"),
];

fn venue_match(sel: &ArbSel, o: &Opp) -> bool {
    let v = sel.venues.read();
    if v.is_empty() {
        return true;
    }
    let legs = [o.buy_venue.as_str(), o.sell_venue.as_str()];
    if v.len() == 1 {
        let only = v.iter().next().unwrap();
        legs.iter().any(|l| l == only)
    } else {
        legs.iter().all(|l| v.contains(*l) || (!v.iter().any(|x| x == l) && (l.contains(" · "))))
    }
}

fn base_filter(sel: &ArbSel, o: &Opp) -> bool {
    sel.kinds.read().contains(o.kind.as_str())
        && sel.asset.read().as_ref().is_none_or(|a| &o.asset == a)
        && venue_match(sel, o)
}

// ───────────────────────────── container ─────────────────────────────

#[component]
pub fn ArbTerminal(lang: Language, variant: super::bot::Variant) -> Element {
    let compact = variant == super::bot::Variant::Compact;
    let sel = ArbSel {
        size: use_signal(|| 10_000.0),
        tier: use_signal(|| "vip0"),
        unit_apr: use_signal(|| true),
        kinds: use_signal(|| KINDS.iter().map(|k| k.0).collect()),
        negative: use_signal(|| false),
        asset: use_signal(|| None),
        venues: use_signal(BTreeSet::new),
        sel: use_signal(|| None),
        sort: use_signal(|| ("net_usd", -1)),
        groups: use_signal(|| {
            let all: BTreeSet<&'static str> = ARB_GROUPS.iter().map(|g| g.0).collect();
            if compact {
                return ["net", "risk"].into_iter().collect();
            }
            store_get("tm.arb.groups")
                .map(|raw| ARB_GROUPS.iter().map(|g| g.0).filter(|g| raw.split(',').any(|x| x == *g)).collect::<BTreeSet<_>>())
                .filter(|s| !s.is_empty())
                .unwrap_or(all)
        }),
    };
    let mut tick = use_signal(|| 0u32);
    use_future(move || async move {
        loop {
            sleep_ms(POLL_MS).await;
            tick += 1;
        }
    });
    let data = use_resource(move || {
        let _ = tick();
        async move { get::<Overview>(BASE).await }
    });

    let body = match &*data.read() {
        None => rsx! { div { class: "panel", div { class: "empty", { t(lang, "term.loading") } } } },
        Some(Err(_)) if compact => rsx! {},
        Some(Err(e)) => {
            let msg = e.clone();
            rsx! { div { class: "panel", div { class: "empty", { t(lang, "term.arb.unavailable") } br {} small { class: "dimv", "{msg}" } } } }
        }
        Some(Ok(d)) => {
            let d = d.clone();
            if compact {
                rsx! {
                    ArbStats { lang, sel, data: d.clone() }
                    Screener { lang, sel, data: d.clone(), limit: Some(8), compact: true }
                }
            } else {
                rsx! {
                    ArbControls { lang, sel }
                    ArbSelBar { lang, sel }
                    ArbStats { lang, sel, data: d.clone() }
                    div { class: "grid2",
                        FundingMatrix { lang, sel, data: d.clone() }
                        div { class: "stack",
                            SpreadMatrix { lang, sel, data: d.clone() }
                            VenueHealth { lang, sel, data: d.clone() }
                        }
                    }
                    div { class: "lower",
                        Screener { lang, sel, data: d.clone(), limit: None, compact: false }
                        Drawer { lang, sel, data: d.clone() }
                    }
                    details { class: "note",
                        summary { { t(lang, "term.how_measured") } }
                        p { class: "note", "{d.methodology}" }
                    }
                }
            }
        }
    };
    rsx! {
        style { {TERMINAL_CSS} }
        div { class: "tm", {body} }
    }
}

#[component]
fn ArbControls(lang: Language, sel: ArbSel) -> Element {
    let ArbSel { mut size, mut tier, mut unit_apr, mut kinds, mut negative, .. } = sel;
    rsx! {
        section { class: "controls", "aria-label": t(lang, "term.settings"),
            label { class: "ctl", { t(lang, "term.arb.size") }
                select { value: "{size() as i64}", onchange: move |e| size.set(e.value().parse().unwrap_or(10_000.0)),
                    for v in [1_000i64, 10_000, 50_000, 100_000, 250_000] {
                        option { value: "{v}", selected: size() as i64 == v, { usd(Some(v as f64)) } }
                    }
                }
            }
            label { class: "ctl", { t(lang, "term.arb.fee_tier") }
                select { onchange: move |e| tier.set(match e.value().as_str() { "vip1" => "vip1", "vip3" => "vip3", _ => "vip0" }),
                    option { value: "vip0", selected: tier() == "vip0", { t(lang, "term.arb.tier.vip0") } }
                    option { value: "vip1", selected: tier() == "vip1", "VIP 1" }
                    option { value: "vip3", selected: tier() == "vip3", "VIP 3" }
                }
            }
            div { class: "ctl", { t(lang, "term.arb.funding_as") }
                div { class: "seg", role: "group",
                    button { r#type: "button", class: if unit_apr() { "on" } else { "" }, onclick: move |_| unit_apr.set(true), "APR" }
                    button { r#type: "button", class: if !unit_apr() { "on" } else { "" }, onclick: move |_| unit_apr.set(false), { t(lang, "term.arb.per_interval") } }
                }
            }
            div { class: "chips", role: "group",
                for (k, label, c) in KINDS {
                    {
                        let on = kinds().contains(k);
                        rsx! {
                            button { r#type: "button", class: if on { "chip on" } else { "chip" }, style: "--c:{c}", "aria-pressed": "{on}",
                                onclick: move |_| { let mut s = kinds(); if !s.remove(k) { s.insert(k); } kinds.set(s); },
                                i {} { t(lang, label) }
                            }
                        }
                    }
                }
            }
            label { class: "chk",
                input { r#type: "checkbox", checked: negative(), oninput: move |e| negative.set(e.checked()) }
                { t(lang, "term.arb.show_negative") }
            }
        }
    }
}

#[component]
fn ArbSelBar(lang: Language, sel: ArbSel) -> Element {
    let ArbSel { mut asset, mut venues, .. } = sel;
    let any = asset().is_some() || !venues().is_empty();
    rsx! {
        section { class: "selbar", "aria-live": "polite",
            span { class: "lab", { t(lang, "term.filter") } }
            if let Some(a) = asset() {
                span { class: "fchip", "{a}" button { r#type: "button", "aria-label": t(lang, "term.remove_filter"), onclick: move |_| asset.set(None), "×" } }
            }
            for v in venues().into_iter() {
                {
                    let v2 = v.clone();
                    rsx! { span { class: "fchip", "{v}" button { r#type: "button", "aria-label": t(lang, "term.remove_filter"), onclick: move |_| { let mut s = venues(); s.remove(&v2); venues.set(s); }, "×" } } }
                }
            }
            if any {
                button { r#type: "button", class: "clear", onclick: move |_| { asset.set(None); venues.set(BTreeSet::new()); }, { t(lang, "term.clear_all") } }
            } else {
                span { class: "hint", { t(lang, "term.arb.filter_hint") } }
            }
        }
    }
}

#[component]
fn ArbStats(lang: Language, sel: ArbSel, data: Overview) -> Element {
    let size = (sel.size)();
    let fm = tier_fm((sel.tier)());
    let all: Vec<Priced> = data.opportunities.iter().filter(|o| base_filter(&sel, o)).map(|o| price_opp(o, size, fm)).collect();
    let pos: Vec<&Priced> = all.iter().filter(|p| p.net_key > 0.0).collect();
    let best_carry = pos.iter().filter(|p| p.o.unit == "apr").max_by(|a, b| a.net_key.partial_cmp(&b.net_key).unwrap_or(std::cmp::Ordering::Equal));
    let best_spread = pos.iter().filter(|p| p.o.unit == "bps").max_by(|a, b| a.net_key.partial_cmp(&b.net_key).unwrap_or(std::cmp::Ordering::Equal));
    let mut aprs: Vec<f64> = data
        .funding
        .assets
        .iter()
        .filter(|a| sel.asset.read().as_ref().is_none_or(|x| x == &a.base))
        .flat_map(|a| a.cells.iter().filter(|(v, _)| sel.venues.read().is_empty() || sel.venues.read().contains(*v)).map(|(_, c)| c.apr_pct).collect::<Vec<_>>())
        .collect();
    aprs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let med = aprs.get(aprs.len() / 2).copied();
    let feeds_down = data.venues.iter().filter(|v| !v.feeds_ok).count();
    let (np, na, nm) = (pos.len(), all.len(), aprs.len());
    let carry_v = best_carry.map(|p| sgn(p.net_apr, 1) + "%").unwrap_or_else(|| "—".into());
    let carry_s = best_carry.map(|p| format!("{} · {}→{}", p.o.asset, p.o.buy_venue, p.o.sell_venue)).unwrap_or_default();
    let spread_v = best_spread.map(|p| sgn(p.net_bps, 1) + " bps").unwrap_or_else(|| "—".into());
    let spread_s = best_spread.map(|p| format!("{} · {} / trade", p.o.asset, susd(Some(p.net_usd)))).unwrap_or_default();
    rsx! {
        section { class: "stats",
            div { class: "stat", span { class: "k", { t(lang, "term.arb.stat.positive") } }
                span { class: "v", "{np} " small { { t(lang, "term.stat.of") } " {na}" } }
                span { class: "s", { t(lang, "term.arb.stat.at_size") } " " { usd(Some(size)) } } }
            div { class: "stat", span { class: "k", { t(lang, "term.arb.stat.best_carry") } }
                span { class: "v pos", "{carry_v}" } span { class: "s", "{carry_s}" } }
            div { class: "stat", span { class: "k", { t(lang, "term.arb.stat.best_spread") } }
                span { class: "v pos", "{spread_v}" } span { class: "s", "{spread_s}" } }
            div { class: "stat", span { class: "k", { t(lang, "term.arb.stat.median_funding") } }
                span { class: "v {cls(med)}", { sgn(med, 1) } "%" }
                span { class: "s", { t(lang, "term.arb.stat.across") } " {nm} perps" } }
            div { class: "stat", span { class: "k", { t(lang, "term.arb.stat.feeds") } }
                span { class: if feeds_down > 0 { "v warnv" } else { "v" }, "{feeds_down}" }
                span { class: "s", { t(lang, "term.arb.stat.feeds_sub") } } }
        }
    }
}

// ───────────────────────────── funding matrix ─────────────────────────────

#[component]
fn FundingMatrix(lang: Language, sel: ArbSel, data: Overview) -> Element {
    let ArbSel { mut asset, mut venues, unit_apr, .. } = sel;
    let mut cols: Vec<String> = Vec::new();
    for a in &data.funding.assets {
        for v in a.cells.keys() {
            if !cols.contains(v) {
                cols.push(v.clone());
            }
        }
    }
    let order: Vec<String> = data.venues.iter().map(|v| v.venue.clone()).collect();
    cols.sort_by_key(|v| order.iter().position(|x| x == v).unwrap_or(usize::MAX));
    let apr = unit_apr();
    let vsel = venues();
    let interval_of = |v: &str| data.venues.iter().find(|x| x.venue == v).and_then(|x| x.funding_interval_hours);
    rsx! {
        section { class: "panel",
            div { class: "ph", div { h2 { { t(lang, "term.arb.funding") } } p { { t(lang, "term.arb.funding_sub") } } } }
            div { class: "scroll", style: "max-height:640px",
                table { class: "mx",
                    thead { tr {
                        th { class: "sl", { t(lang, "term.arb.asset") } }
                        for v in cols.iter() {
                            {
                                let v2 = v.clone();
                                let on = vsel.contains(v);
                                let iv = interval_of(v).map(|h| format!("{h}h")).unwrap_or_default();
                                rsx! { th { class: if on { "hc on" } else { "hc" }, onclick: move |_| { let mut s = venues(); if !s.remove(&v2) { s.insert(v2.clone()); } venues.set(s); }, "{v}" small { "{iv}" } } }
                            }
                        }
                        th { { t(lang, "term.arb.maxmin") } small { "APR pts" } }
                        th { { t(lang, "term.arb.trend") } small { { t(lang, "term.arb.avg") } } }
                    } }
                    tbody {
                        for a in data.funding.assets.iter() {
                            {
                                let base = a.base.clone();
                                let on = asset().as_deref() == Some(base.as_str());
                                let dim = asset().is_some() && !on;
                                let hists: Vec<&Vec<f64>> = a.cells.values().filter_map(|c| c.history_apr.as_ref()).collect();
                                let n = hists.iter().map(|h| h.len()).min().unwrap_or(0);
                                let avg: Vec<f64> = (0..n).map(|i| hists.iter().map(|h| h[h.len() - n + i]).sum::<f64>() / hists.len() as f64).collect();
                                rsx! {
                                    tr { class: if on { "on" } else if dim { "dim" } else { "" },
                                        th { class: if on { "sl hc on" } else { "sl hc" }, onclick: move |_| asset.set(if on { None } else { Some(base.clone()) }), "{a.base}" }
                                        for v in cols.iter() {
                                            {
                                                let vd = !vsel.is_empty() && !vsel.contains(v);
                                                match a.cells.get(v) {
                                                    Some(c) => {
                                                        let text = if apr { sgn(Some(c.apr_pct), 1) } else { sgn(Some(c.rate * 100.0), 4) };
                                                        let style = heat_style(Some(c.apr_pct), 40.0, 1.0);
                                                        let tip = format!(
                                                            "{} · {} perp\nAPR: {}%\n{} {}h: {}%\n{}: {}\n{}: {}\n24h vol: {}",
                                                            a.base, v, sgn(Some(c.apr_pct), 1),
                                                            t(lang, "term.arb.per"), c.interval_hours, sgn(Some(c.rate * 100.0), 4),
                                                            t(lang, "term.arb.same_sign"), c.persistence_pct.map(|p| format!("{p}%")).unwrap_or_else(|| "—".into()),
                                                            t(lang, "term.arb.flipped"), match c.flipped { Some(true) => t(lang, "term.yes"), Some(false) => t(lang, "term.no"), None => "—" },
                                                            usd(Some(c.volume_24h_usd)),
                                                        );
                                                        let class = if vd { "mc vd" } else { "mc" };
                                                        let persist = c.persistence_pct;
                                                        let flipped = c.flipped == Some(true);
                                                        rsx! { td { class: "{class}", style: "{style}", title: "{tip}", "{text}"
                                                            if let Some(p) = persist { i { class: "ps", style: "width:{p}%" } }
                                                            if flipped { b { class: "fl" } }
                                                        } }
                                                    }
                                                    None => rsx! { td { class: if vd { "na vd" } else { "na" }, "·" } },
                                                }
                                            }
                                        }
                                        td { class: "xc", { num(a.apr_spread_pts, 1) } }
                                        td { class: "xc", { sparkline(&avg, None, 58.0, 16.0, true) } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "pf",
                span { class: "scale", "−40% " i {} " +40% APR" }
                span { { t(lang, "term.arb.key_stripe") } }
                span { b { class: "fl", style: "position:static;display:inline-block;width:6px;height:6px;border-radius:50%;background:var(--tm-gold)" } " " { t(lang, "term.arb.key_flip") } }
                span { "· " { t(lang, "term.arb.not_listed") } }
            }
        }
    }
}

// ───────────────────────────── spread matrix ─────────────────────────────

#[component]
fn SpreadMatrix(lang: Language, sel: ArbSel, data: Overview) -> Element {
    let ArbSel { asset, mut venues, size, tier, .. } = sel;
    let mut mode = use_signal(|| "spot");
    let mut pick = use_signal(|| Option::<(String, String)>::None);
    let coin = asset().or_else(|| data.funding.assets.first().map(|a| a.base.clone())).unwrap_or_else(|| "BTC".into());
    let coin_for_fetch = coin.clone();
    let grid = use_resource(use_reactive!(|(coin_for_fetch)| async move {
        let m = mode();
        get::<SpreadData>(&format!("{BASE}/spreads?asset={coin_for_fetch}&mode={m}")).await
    }));
    let fm = tier_fm(tier());
    let size_v = size();
    let picked = !asset().is_none();
    let desc = match mode() {
        "perp" => "term.arb.spread.perp_desc",
        "basis" => "term.arb.spread.basis_desc",
        _ => "term.arb.spread.spot_desc",
    };
    let body = match &*grid.read() {
        None => rsx! { div { class: "empty", { t(lang, "term.loading") } } },
        Some(Err(_)) => rsx! { div { class: "empty", { t(lang, "term.arb.unavailable") } } },
        Some(Ok(g)) if g.cells.is_empty() => rsx! { div { class: "empty", { t(lang, "term.arb.spread.none") } } },
        Some(Ok(g)) => {
            let g = g.clone();
            let vsel = venues();
            rsx! {
                div { class: "scroll",
                    table { class: "mx",
                        thead { tr {
                            th { class: "sl", span { class: "axis", { t(lang, "term.arb.buy_sell") } } }
                            for v in g.sell_venues.iter() {
                                {
                                    let v2 = v.clone();
                                    rsx! { th { class: if vsel.contains(v) { "hc on" } else { "hc" }, onclick: move |_| { let mut s = venues(); if !s.remove(&v2) { s.insert(v2.clone()); } venues.set(s); }, "{v}" } }
                                }
                            }
                        } }
                        tbody {
                            for b in g.buy_venues.iter() {
                                tr {
                                    th { class: "sl", "{b}" }
                                    for s in g.sell_venues.iter() {
                                        {
                                            match g.cells.iter().find(|c| &c.buy == b && &c.sell == s) {
                                                Some(c) => {
                                                    let net = c.gross_bps - c.fees_bps * fm;
                                                    let fill = c.top_size_usd.map(|z| (z / size_v * 100.0).min(100.0));
                                                    let alpha = fill.map(|f| 0.3 + 0.7 * f / 100.0).unwrap_or(0.5);
                                                    let style = heat_style(Some(net), 20.0, alpha);
                                                    let thin = fill.is_none_or(|f| f < 60.0);
                                                    let is_pick = pick().as_ref() == Some(&(c.buy.clone(), c.sell.clone()));
                                                    let class = format!("mc{}{}", if thin { " thin" } else { "" }, if is_pick { " pick" } else { "" });
                                                    let tip = format!(
                                                        "{}: {} {} → {} {}\n{}: {}\n{}: {} bps\n{}: −{:.1} bps\nNet: {} bps\n{}: {}\n{}: {}",
                                                        g.asset, t(lang, "term.arb.buy"), c.buy, t(lang, "term.arb.sell"), c.sell,
                                                        t(lang, "term.col.price"), format!("{} → {}", price(Some(c.buy_px)), price(Some(c.sell_px))),
                                                        t(lang, "term.arb.grp.gross"), sgn(Some(c.gross_bps), 1),
                                                        t(lang, "term.col.fees"), c.fees_bps * fm,
                                                        sgn(Some(net), 1),
                                                        t(lang, "term.arb.top_size"), usd(c.top_size_usd),
                                                        t(lang, "term.arb.net_at_size"), susd(Some(size_v * net / 1e4)),
                                                    );
                                                    let key = (c.buy.clone(), c.sell.clone());
                                                    rsx! { td { class: "{class}", style: "{style}", title: "{tip}",
                                                        onclick: move |_| pick.set(if pick().as_ref() == Some(&key) { None } else { Some(key.clone()) }),
                                                        { sgn(Some(net), 1) } } }
                                                }
                                                None => rsx! { td { class: "na", "·" } },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "pf", span { class: "scale", "−20 " i {} " +20 bps net" } span { "{g.note}" } }
            }
        }
    };
    rsx! {
        section { class: "panel",
            div { class: "ph",
                div {
                    h2 { { t(lang, "term.arb.spread") } " · " span { "{coin}" } if !picked { small { class: "dimv", " " { t(lang, "term.arb.pick_asset") } } } }
                    p { { t(lang, desc) } }
                }
                div { class: "seg", role: "group",
                    for (k, label) in [("spot", "Spot→Spot"), ("perp", "Perp→Perp"), ("basis", "Spot→Perp")] {
                        button { r#type: "button", class: if mode() == k { "on" } else { "" }, onclick: move |_| mode.set(k), "{label}" }
                    }
                }
            }
            {body}
        }
    }
}

// ───────────────────────────── venues ─────────────────────────────

#[component]
fn VenueHealth(lang: Language, sel: ArbSel, data: Overview) -> Element {
    let mut venues = sel.venues;
    let fm = tier_fm((sel.tier)());
    let fee = |v: Option<f64>| v.map(|x| format!("{:.1}", x * fm)).unwrap_or_else(|| "—".into());
    rsx! {
        section { class: "panel",
            div { class: "ph", div { h2 { { t(lang, "term.arb.venues") } } p { { t(lang, "term.arb.venues_sub") } } } }
            div { class: "scroll",
                table { class: "pt",
                    thead { tr {
                        th { { t(lang, "term.col.venue") } }
                        th { { t(lang, "term.arb.spot_fee") } }
                        th { { t(lang, "term.arb.perp_fee") } }
                        th { { t(lang, "term.arb.funding_every") } }
                        th { { t(lang, "term.arb.listed") } }
                        th { { t(lang, "term.arb.latency") } }
                        th { { t(lang, "term.arb.feeds") } }
                    } }
                    tbody {
                        for v in data.venues.iter() {
                            {
                                let name = v.venue.clone();
                                let on = venues().contains(&name);
                                let (st, c) = if v.feeds_ok { (t(lang, "term.arb.feed_ok"), "var(--tm-pos)") } else { (t(lang, "term.arb.feed_down"), "var(--tm-neg)") };
                                let lat_tip = format!("p95 {} ms · {} · {}", num(v.latency_p95_ms, 0), v.latency_success.map(|s| format!("{:.0}% ok", s * 100.0)).unwrap_or_default(), v.latency_region.clone().unwrap_or_default());
                                let spot_fee = if v.fees.spot_taker_bps.is_some() { format!("{} / {}", fee(v.fees.spot_taker_bps), fee(v.fees.spot_maker_bps)) } else { t(lang, "term.arb.no_spot").to_string() };
                                let perp_fee = if v.fees.perp_taker_bps.is_some() { format!("{} / {}", fee(v.fees.perp_taker_bps), fee(v.fees.perp_maker_bps)) } else { "—".into() };
                                rsx! {
                                    tr { class: if on { "row on" } else { "row" }, tabindex: "0",
                                        onclick: move |_| { let mut s = venues(); if !s.remove(&name) { s.insert(name.clone()); } venues.set(s); },
                                        td { "{v.venue}" }
                                        td { "{spot_fee}" }
                                        td { "{perp_fee}" }
                                        td { { v.funding_interval_hours.map(|h| format!("{h}h")).unwrap_or_else(|| "—".into()) } }
                                        td { "{v.perps_listed} / {v.spots_listed}" }
                                        td { title: "{lat_tip}", { num(v.latency_ms, 0) } " ms" }
                                        td { span { class: "st", style: "--c:{c}", "{st}" } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "pf", span { { t(lang, "term.arb.venues_foot") } } }
        }
    }
}

// ───────────────────────────── screener ─────────────────────────────

struct OCol {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    unit: &'static str,
    left: bool,
}

const OCOLS: &[OCol] = &[
    OCol { key: "kind", group: "opp", label: "term.arb.col.type", unit: "", left: true },
    OCol { key: "asset", group: "opp", label: "term.arb.asset", unit: "", left: true },
    OCol { key: "buy", group: "opp", label: "term.arb.col.buy", unit: "", left: true },
    OCol { key: "sell", group: "opp", label: "term.arb.col.sell", unit: "", left: true },
    OCol { key: "gross_bps", group: "gross", label: "term.arb.col.spread", unit: "bps", left: false },
    OCol { key: "gross_apr", group: "gross", label: "term.arb.col.funding", unit: "APR %", left: false },
    OCol { key: "fees", group: "costs", label: "term.col.fees", unit: "bps", left: false },
    OCol { key: "slip", group: "costs", label: "term.arb.col.slip", unit: "bps", left: false },
    OCol { key: "gas", group: "costs", label: "term.arb.col.gas", unit: "$", left: false },
    OCol { key: "net_bps", group: "net", label: "Net", unit: "bps", left: false },
    OCol { key: "net_apr", group: "net", label: "Net", unit: "APR %", left: false },
    OCol { key: "net_usd", group: "net", label: "term.arb.net_at_size", unit: "$", left: false },
    OCol { key: "top", group: "depth", label: "term.arb.top_size", unit: "$", left: false },
    OCol { key: "fill", group: "depth", label: "term.arb.col.fills", unit: "%", left: false },
    OCol { key: "persist", group: "persist", label: "term.arb.col.persistence", unit: "", left: false },
    OCol { key: "breakeven", group: "persist", label: "term.arb.col.breakeven", unit: "h", left: false },
    OCol { key: "liq", group: "risk", label: "term.arb.col.liq", unit: "term.arb.col.liq_unit", left: false },
    OCol { key: "flags", group: "risk", label: "term.arb.col.flags", unit: "", left: true },
];

fn o_sort(p: &Priced, key: &str) -> (Option<f64>, Option<String>) {
    match key {
        "kind" => (None, Some(p.o.kind.clone())),
        "asset" => (None, Some(p.o.asset.clone())),
        "buy" => (None, Some(p.o.buy_venue.clone())),
        "sell" => (None, Some(p.o.sell_venue.clone())),
        "gross_bps" => (p.o.gross_bps, None),
        "gross_apr" => (p.o.gross_apr, None),
        "fees" => (Some(p.fees_bps), None),
        "slip" => (p.o.slip_bps, None),
        "gas" => (p.o.gas_usd, None),
        "net_bps" => (p.net_bps, None),
        "net_apr" => (p.net_apr, None),
        "top" => (p.o.top_size_usd, None),
        "fill" => (p.fill_pct, None),
        "persist" => (p.o.persistence, None),
        "breakeven" => (p.o.breakeven_hours, None),
        "liq" => (p.o.liq_distance_pct, None),
        _ => (Some(p.net_usd), None),
    }
}

fn o_cell(lang: Language, c: &OCol, p: &Priced) -> Element {
    let o = &p.o;
    match c.key {
        "kind" => {
            let (label, color) = kind_meta(&o.kind);
            rsx! { span { class: "tp", style: "--c:{color}", { t(lang, label) } } }
        }
        "asset" => rsx! { b { "{o.asset}" } },
        "buy" => rsx! { span { class: "leg", "{o.buy_venue}" small { "{o.buy_market}" } } },
        "sell" => rsx! { span { class: "leg", "{o.sell_venue}" small { "{o.sell_market}" } } },
        "gross_bps" => rsx! { span { class: if o.gross_bps.is_none() { "dimv" } else { "" }, { sgn(o.gross_bps, 1) } } },
        "gross_apr" => rsx! { span { class: cls(o.gross_apr), { sgn(o.gross_apr, 1) } } },
        "fees" => rsx! { { sgn(Some(-p.fees_bps), 1) } },
        "slip" => rsx! { span { class: if o.slip_bps.is_none() { "dimv" } else { "" }, { sgn(o.slip_bps.map(|s| -s), 1) } } },
        "gas" => rsx! { span { class: if o.gas_usd.is_none() { "dimv" } else { "" }, { usd(o.gas_usd) } } },
        "net_bps" => rsx! { span { class: cls(p.net_bps), { sgn(p.net_bps, 1) } } },
        "net_apr" => rsx! { span { class: cls(p.net_apr), { sgn(p.net_apr, 1) } } },
        "net_usd" => {
            let per = if o.per == "day" { t(lang, "term.arb.per_day") } else { t(lang, "term.arb.per_trade") };
            rsx! { span { class: cls(Some(p.net_usd)), { susd(Some(p.net_usd)) } } span { class: "dimv", "/{per}" } }
        }
        "top" => rsx! { span { class: if o.top_size_usd.is_none() { "dimv" } else { "" }, { usd(o.top_size_usd) } } },
        "fill" => match p.fill_pct {
            Some(f) => rsx! { span { class: if f < 100.0 { "warnv" } else { "" }, "{f:.0}%" } },
            None => rsx! { span { class: "dimv", "—" } },
        },
        "persist" => match (o.persistence, o.persistence_label.as_str()) {
            (Some(v), "observations") => rsx! { "{v:.0}× " small { class: "dimv", { t(lang, "term.arb.seen") } } },
            (Some(v), _) => rsx! { "{v:.0}% " small { class: "dimv", { t(lang, "term.arb.collected") } } },
            _ => rsx! { span { class: "dimv", "—" } },
        },
        "breakeven" => rsx! { span { class: if o.breakeven_hours.is_none() { "dimv" } else { "" }, { num(o.breakeven_hours, 0) } } },
        "liq" => rsx! { span { class: if o.liq_distance_pct.is_none() { "dimv" } else { "" }, { o.liq_distance_pct.map(|l| format!("{l:.0}%")).unwrap_or_else(|| t(lang, "term.arb.none").to_string()) } } },
        "flags" => {
            let text = o.reject_reason.clone().into_iter().chain(o.flags.iter().cloned()).collect::<Vec<_>>().join(" · ");
            rsx! { span { class: "why", title: "{text}", "{text}" } }
        }
        _ => rsx! {},
    }
}

#[component]
fn Screener(lang: Language, sel: ArbSel, data: Overview, limit: Option<usize>, compact: bool) -> Element {
    let (mut sort, mut groups, mut sel_id) = (sel.sort, sel.groups, sel.sel);
    let (negative, size, tier) = (sel.negative, sel.size, sel.tier);
    let fm = tier_fm(tier());
    let (key, dir) = sort();
    let base: Vec<Priced> = data.opportunities.iter().filter(|o| base_filter(&sel, o)).map(|o| price_opp(o, size(), fm)).collect();
    let hidden = base.iter().filter(|p| p.net_key <= 0.0).count();
    let mut rows: Vec<Priced> = base.into_iter().filter(|p| negative() || p.net_key > 0.0).collect();
    rows.sort_by(|a, b| {
        use std::cmp::Ordering::*;
        match (o_sort(a, key), o_sort(b, key)) {
            ((_, Some(x)), (_, Some(y))) => if dir < 0 { y.cmp(&x) } else { x.cmp(&y) },
            ((x, None), (y, None)) => match (x, y) {
                (None, None) => Equal,
                (None, _) => Greater,
                (_, None) => Less,
                (Some(x), Some(y)) => { let o = x.partial_cmp(&y).unwrap_or(Equal); if dir < 0 { o.reverse() } else { o } }
            },
            _ => Equal,
        }
    });
    let total = rows.len();
    if let Some(n) = limit {
        rows.truncate(n);
    }
    let gs = groups();
    let cols: Vec<&OCol> = OCOLS.iter().filter(|c| c.group == "opp" || gs.contains(c.group)).collect();
    let mut spans: Vec<(&'static str, usize)> = Vec::new();
    for c in &cols {
        match spans.last_mut() {
            Some(s) if s.0 == c.group => s.1 += 1,
            _ => spans.push((c.group, 1)),
        }
    }
    let gname = |g: &str| if g == "opp" { t(lang, "term.arb.grp.opp") } else { ARB_GROUPS.iter().find(|x| x.0 == g).map(|x| t(lang, x.1)).unwrap_or("") };
    let ncols = cols.len();
    let lab = |s: &'static str| if s.starts_with("term.") { t(lang, s) } else { s };
    rsx! {
        section { class: "panel",
            div { class: "ph",
                div {
                    h2 { { t(lang, "term.arb.opps") } " " span { "· {total}" } }
                    p { { t(lang, "term.arb.opps_sub") } " "
                        if negative() { { t(lang, "term.arb.neg_shown") } } else { "{hidden} " { t(lang, "term.arb.neg_hidden") } } }
                }
                if compact {
                    dioxus_router::Link { class: "btn ghost", to: crate::app::Route::ArbitrageRoute { lang }, { t(lang, "term.arb.open_terminal") } }
                } else {
                    div { class: "tools",
                        span { class: "lab", { t(lang, "term.columns") } }
                        div { class: "chips",
                            for (id, label) in ARB_GROUPS {
                                button { r#type: "button", class: if gs.contains(id) { "gchip on" } else { "gchip" },
                                    onclick: move |_| { let mut g = groups(); if !g.remove(id) { g.insert(id); } store_set("tm.arb.groups", &g.iter().copied().collect::<Vec<_>>().join(",")); groups.set(g); },
                                    { t(lang, label) } }
                            }
                        }
                        button { r#type: "button", class: "preset", onclick: move |_| { let mut k = sel.kinds; k.set(["carry", "fspread"].into_iter().collect()); sort.set(("net_apr", -1)); }, { t(lang, "term.arb.preset.funding") } }
                        button { r#type: "button", class: "preset", onclick: move |_| { let mut k = sel.kinds; k.set(["spot", "pspread", "dex"].into_iter().collect()); sort.set(("net_bps", -1)); }, { t(lang, "term.arb.preset.spread") } }
                        button { r#type: "button", class: "preset", onclick: move |_| { let mut k = sel.kinds; k.set(KINDS.iter().map(|k| k.0).collect()); sort.set(("net_usd", -1)); }, { t(lang, "term.mode.all") } }
                    }
                }
            }
            div { class: "scroll", style: if compact { "max-height:360px" } else { "max-height:620px" },
                table { class: "wt",
                    thead {
                        tr { class: "g", for (g, n) in spans.iter() { th { colspan: "{n}", { gname(g) } } } }
                        tr { class: "c",
                            for (i, c) in cols.iter().enumerate() {
                                {
                                    let gs_cls = if i > 0 && cols[i - 1].group != c.group { " gs" } else { "" };
                                    let left = if c.left { " l" } else { "" };
                                    let sorted = key == c.key;
                                    let arrow = if sorted { if dir < 0 { " ↓" } else { " ↑" } } else { "" };
                                    let k = c.key;
                                    let label = lab(c.label);
                                    let unit = lab(c.unit);
                                    let class = format!("{left}{gs_cls}{}", if sorted { " sorted" } else { "" });
                                    rsx! { th { class: "{class}",
                                        button { r#type: "button", onclick: move |_| { let (kk, d) = sort(); sort.set(if kk == k { (k, -d) } else { (k, -1) }); },
                                            "{label}{arrow}" small { if unit.is_empty() { "\u{a0}" } else { "{unit}" } } }
                                    } }
                                }
                            }
                        }
                    }
                    tbody {
                        if rows.is_empty() {
                            tr { td { colspan: "{ncols}", class: "empty", { t(lang, "term.arb.no_match") } } }
                        }
                        for p in rows.iter() {
                            {
                                let id = p.o.id.clone();
                                let on = sel_id().as_deref() == Some(id.as_str());
                                rsx! {
                                    tr { class: if on { "row sel" } else { "row" }, tabindex: "0",
                                        onclick: move |_| sel_id.set(Some(id.clone())),
                                        for (i, c) in cols.iter().enumerate() {
                                            {
                                                let gs_cls = if i > 0 && cols[i - 1].group != c.group { " gs" } else { "" };
                                                let left = if c.left { " l" } else { "" };
                                                rsx! { td { class: "{left}{gs_cls}", { o_cell(lang, c, p) } } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ───────────────────────────── drawer ─────────────────────────────

#[component]
fn Drawer(lang: Language, sel: ArbSel, data: Overview) -> Element {
    let fm = tier_fm((sel.tier)());
    let size = (sel.size)();
    let chosen = (sel.sel)().and_then(|id| data.opportunities.iter().find(|o| o.id == id).cloned());
    let o = chosen.or_else(|| {
        data.opportunities
            .iter()
            .filter(|o| base_filter(&sel, o) && o.qualified)
            .max_by(|a, b| price_opp(a, size, fm).net_usd.partial_cmp(&price_opp(b, size, fm).net_usd).unwrap_or(std::cmp::Ordering::Equal))
            .cloned()
    });
    let Some(o) = o else {
        return rsx! { aside { class: "panel drawer", div { class: "dr", p { class: "note", { t(lang, "term.arb.drawer_empty") } } } } };
    };
    let p = price_opp(&o, size, fm);
    let apr = o.unit == "apr";
    // Waterfall in the row's unit: APR points for funding, bps for spreads.
    let mut items: Vec<(&'static str, f64)> = Vec::new();
    if apr {
        let g = o.gross_apr.unwrap_or(0.0);
        let net = p.net_apr.unwrap_or(0.0);
        items.push((t(lang, "term.arb.col.funding"), g));
        items.push((t(lang, "term.arb.costs_and_history"), net - g));
    } else {
        items.push((t(lang, "term.arb.grp.gross"), o.gross_bps.unwrap_or(0.0)));
        items.push((t(lang, "term.col.fees"), -p.fees_bps));
        if let Some(s) = o.slip_bps {
            items.push((t(lang, "term.arb.col.slip"), -s));
        }
        if let Some(g) = o.gas_usd {
            items.push((t(lang, "term.arb.col.gas"), -(g / size.max(1.0) * 1e4)));
        }
    }
    let net = p.net_key;
    let mx = items.iter().map(|i| i.1.abs()).fold(net.abs(), f64::max).max(1e-9);
    let unit = if apr { "APR pts" } else { "bps" };
    let (klabel, kcolor) = kind_meta(&o.kind);
    let net_cls = cls(Some(net));
    let net_color = if net >= 0.0 { "var(--tm-pos)" } else { "var(--tm-neg)" };
    let net_w = net.abs() / mx * 100.0;
    let per = if o.per == "day" { t(lang, "term.arb.per_day") } else { t(lang, "term.arb.per_trade") };
    rsx! {
        aside { class: "panel drawer", "aria-label": t(lang, "term.arb.detail"),
            div { class: "dr",
                div {
                    div { class: "sechead", span { class: "tp", style: "--c:{kcolor}", { t(lang, klabel) } } }
                    h3 { "{o.asset}: {o.buy_venue} {o.buy_market} → {o.sell_venue} {o.sell_market}" }
                }
                div { class: "legs",
                    span { { t(lang, "term.arb.col.buy") } } span { "{o.buy_venue} {o.buy_market}" }
                    span { { t(lang, "term.arb.col.sell") } } span { "{o.sell_venue} {o.sell_market}" }
                }
                div {
                    div { class: "sechead", { t(lang, "term.arb.where_net") } " ({unit})" }
                    div { class: "wfall",
                        for (i, (k, v)) in items.iter().enumerate() {
                            {
                                let w = v.abs() / mx * 100.0;
                                let color = if i == 0 { if *v >= 0.0 { "var(--tm-fg-3)" } else { "var(--tm-neg)" } } else { "color-mix(in oklab, var(--tm-neg) 70%, var(--tm-cell))" };
                                rsx! { div { class: "r", span { "{k}" } span { class: "t", i { style: "width:{w:.1}%;background:{color}" } } span { { sgn(Some(*v), 1) } } } }
                            }
                        }
                        div { class: "r total", span { "Net" } span { class: "t", i { style: "width:{net_w:.1}%;background:{net_color}" } } span { class: "{net_cls}", { sgn(Some(net), 1) } } }
                    }
                }
                dl { class: "dl",
                    dt { { t(lang, "term.arb.net_at_size") } } dd { class: "{net_cls}", { susd(Some(p.net_usd)) } " / {per}" }
                    if let Some(n7) = o.net_7d_bps { dt { { t(lang, "term.arb.net_7d") } } dd { { sgn(Some(n7), 1) } " bps" } }
                    dt { { t(lang, "term.arb.top_size") } } dd { { usd(o.top_size_usd) } }
                    dt { { t(lang, "term.arb.col.breakeven") } } dd { { num(o.breakeven_hours, 0) } " h" }
                    dt { { t(lang, "term.arb.col.liq") } } dd { { o.liq_distance_pct.map(|l| format!("{l:.0}%")).unwrap_or_else(|| t(lang, "term.arb.none").to_string()) } }
                }
                if let Some(r) = o.reject_reason.clone() {
                    p { class: "note warnv", { t(lang, "term.arb.rejected") } " {r}" }
                }
                p { class: "note", "{o.note}" }
                if !o.flags.is_empty() {
                    p { class: "note", { o.flags.join(" · ") } }
                }
            }
        }
    }
}
