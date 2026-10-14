//! The landing page's slice of the arbitrage terminal.
//!
//! Anonymous visitors cannot call the terminal API, so the backend polls it and
//! serves a delayed, trimmed copy at `/api/public/terminal-preview` (see
//! `backend/src/public_terminal.rs`). Two views read it: [`ArbPreview`], the
//! hero panel (funding matrix plus the best net row per kind), and
//! [`VenueRoster`], the exchange list further down the page. [`use_preview`]
//! owns the one fetch both share.
//!
//! Numbers here are never invented. Loading keeps the panel's final shape,
//! "unavailable" says so in words, and a screen where nothing clears fees says
//! that too: it is a normal state of the market, not an error.

use dioxus::prelude::*;
use serde::Deserialize;

use super::{heat_style, num, sgn, usd, TERMINAL_CSS};
use crate::i18n::{t, Language};

const PATH: &str = "/api/public/terminal-preview";
#[cfg(target_arch = "wasm32")]
const POLL_MS: u32 = 60_000;
/// Older than this, the provenance stamp turns to a warning.
const STALE_S: i64 = 30 * 60;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preview {
    pub screened_at: Option<String>,
    pub age_seconds: i64,
    pub venue_count: usize,
    pub venues_ok: usize,
    pub columns: Vec<String>,
    pub assets: Vec<PAsset>,
    pub opportunities: Vec<POpp>,
    pub qualified_count: usize,
    pub venues: Vec<PVenue>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PAsset {
    pub base: String,
    pub perp_volume_24h_usd: f64,
    pub apr_spread_pts: Option<f64>,
    pub cells: Vec<Option<PCell>>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PCell {
    pub apr_pct: f64,
    pub rate: f64,
    pub interval_hours: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct POpp {
    pub kind: String,
    pub asset: String,
    pub buy_venue: String,
    pub buy_market: String,
    pub sell_venue: String,
    pub sell_market: String,
    pub unit: String,
    pub gross: Option<f64>,
    pub fees_bps: f64,
    pub net: Option<f64>,
    pub top_size_usd: Option<f64>,
    pub persistence_label: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PFees {
    pub spot_taker_bps: Option<f64>,
    pub perp_taker_bps: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PVenue {
    pub venue: String,
    pub perps_listed: usize,
    pub spots_listed: usize,
    pub funding_interval_hours: Option<u32>,
    pub fees: PFees,
    pub feeds_ok: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PreviewState {
    Loading,
    Ready(Preview),
    Unavailable,
}

/// One fetch for the whole page, refreshed every minute. A failed refresh
/// keeps the last good snapshot; its age stamp keeps it honest.
pub fn use_preview() -> Signal<PreviewState> {
    let state = use_signal(|| PreviewState::Loading);
    #[cfg(target_arch = "wasm32")]
    {
        let mut state = state;
        use_hook(move || {
            wasm_bindgen_futures::spawn_local(async move {
                loop {
                    match crate::utils::http::rest_json::<Preview>("GET", PATH, None).await {
                        Ok(p) => state.set(PreviewState::Ready(p)),
                        Err(_) => {
                            if !matches!(*state.peek(), PreviewState::Ready(_)) {
                                state.set(PreviewState::Unavailable);
                            }
                        }
                    }
                    gloo_timers::future::TimeoutFuture::new(POLL_MS).await;
                }
            });
        });
    }
    state
}

const KINDS: [(&str, &str); 5] = [
    ("carry", "term.arb.kind.carry"),
    ("fspread", "term.arb.kind.fspread"),
    ("spot", "term.arb.kind.spot"),
    ("pspread", "term.arb.kind.pspread"),
    ("dex", "term.arb.kind.dex"),
];

fn kind_label(lang: Language, k: &str) -> &'static str {
    KINDS.iter().find(|x| x.0 == k).map(|x| t(lang, x.1)).unwrap_or_else(|| t(lang, "term.arb.kind.other"))
}

fn age_label(lang: Language, s: i64) -> String {
    let m = (s + 30) / 60;
    if m < 1 {
        t(lang, "home.arbp.age_now").to_string()
    } else if m < 120 {
        t(lang, "home.arbp.age_min").replace("{n}", &m.to_string())
    } else {
        t(lang, "home.arbp.age_h").replace("{n}", &(m / 60).to_string())
    }
}

/// `"2026-10-08T14:20:11Z"` → `"14:20 UTC"`.
fn clock(ts: &Option<String>) -> Option<String> {
    let s = ts.as_deref()?;
    let hm = s.split('T').nth(1)?.get(..5)?;
    Some(format!("{hm} UTC"))
}

fn net_text(o: &POpp, v: Option<f64>) -> String {
    if o.unit == "apr" {
        format!("{}%", sgn(v, 1))
    } else {
        sgn(v, 1)
    }
}

/// The hero panel.
#[component]
pub fn ArbPreview(lang: Language, state: Signal<PreviewState>, cta_href: String) -> Element {
    let st = state();
    rsx! {
        style { {TERMINAL_CSS} }
        div { class: "tm eq-arbp",
            match st {
                PreviewState::Ready(p) => rsx! { Matrix { lang, p: p.clone(), cta_href: cta_href.clone() } Opps { lang, p, cta_href } },
                PreviewState::Loading => rsx! { Skeleton { lang } },
                PreviewState::Unavailable => rsx! { Unavailable { lang, cta_href } },
            }
        }
    }
}

#[component]
fn Provenance(lang: Language, p: Preview) -> Element {
    let stale = p.age_seconds > STALE_S;
    let when = clock(&p.screened_at);
    rsx! {
        p { class: if stale { "eq-arbp__prov warnv" } else { "eq-arbp__prov" },
            span { class: "eq-arbp__delay",
                if stale { { t(lang, "home.arbp.stale") } " · " }
                { age_label(lang, p.age_seconds) }
            }
            if let Some(w) = when { span { { t(lang, "home.arbp.screened") } " {w}" } }
            span { { t(lang, "home.arbp.venues").replace("{n}", &p.venue_count.to_string()).replace("{ok}", &p.venues_ok.to_string()) } }
        }
    }
}

#[component]
fn Matrix(lang: Language, p: Preview, cta_href: String) -> Element {
    let nav = use_navigator();
    rsx! {
        section { class: "panel",
            div { class: "ph",
                div {
                    h2 { { t(lang, "home.arbp.funding") } }
                    Provenance { lang, p: p.clone() }
                }
            }
            div { class: "scroll",
                table { class: "mx eq-arbp__mx",
                    caption { class: "sr-only", { t(lang, "home.arbp.funding_caption") } }
                    thead { tr {
                        th { class: "sl", scope: "col", { t(lang, "term.arb.asset") } }
                        for v in p.columns.iter() { th { scope: "col", "{v}" } }
                        th { scope: "col", { t(lang, "term.arb.maxmin") } small { "APR pts" } }
                    } }
                    tbody {
                        for a in p.assets.iter() {
                            {
                                let base = a.base.clone();
                                rsx! {
                                    tr {
                                        th { class: "sl", scope: "row",
                                            a { href: "{cta_href}", class: "eq-arbp__asset", "{base}" }
                                            small { { usd(Some(a.perp_volume_24h_usd)) } }
                                        }
                                        for (i, c) in a.cells.iter().enumerate() {
                                            match c {
                                                Some(c) => {
                                                    let venue = p.columns.get(i).cloned().unwrap_or_default();
                                                    let tip = format!("{} · {} perp\nAPR {}%\n{} {}h: {}%", base, venue, sgn(Some(c.apr_pct), 1), t(lang, "term.arb.per"), c.interval_hours, sgn(Some(c.rate * 100.0), 4));
                                                    let href = cta_href.clone();
                                                    rsx! { td { class: "mc", style: "{heat_style(Some(c.apr_pct), 40.0, 1.0)}", title: "{tip}",
                                                        onclick: move |_| { nav.push(href.clone()); },
                                                        { sgn(Some(c.apr_pct), 1) }
                                                    } }
                                                }
                                                None => rsx! { td { class: "na", title: t(lang, "term.arb.not_listed"), "·" } },
                                            }
                                        }
                                        td { class: "xc", { num(a.apr_spread_pts, 1) } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "pf",
                span { class: "scale", "−40% " i {} " +40% APR" }
                span { { t(lang, "home.arbp.funding_key") } }
            }
        }
    }
}

#[component]
fn Opps(lang: Language, p: Preview, cta_href: String) -> Element {
    rsx! {
        section { class: "panel eq-arbp__opps",
            div { class: "ph",
                div {
                    h2 { { t(lang, "home.arbp.best") } }
                    p { { t(lang, "home.arbp.best_sub").replace("{n}", &p.qualified_count.to_string()) } }
                }
            }
            if p.opportunities.is_empty() {
                p { class: "eq-arbp__empty", { t(lang, "home.arbp.none") } }
            } else {
                table { class: "eq-arbp__ot",
                    caption { class: "sr-only", { t(lang, "home.arbp.best") } }
                    thead { tr {
                        th { scope: "col", class: "l", { t(lang, "home.arbp.col.route") } }
                        th { scope: "col", { t(lang, "home.arbp.col.gross") } }
                        th { scope: "col", { t(lang, "home.arbp.col.fees") } }
                        th { scope: "col", { t(lang, "home.arbp.col.net") } }
                        th { scope: "col", { t(lang, "home.arbp.col.depth") } }
                        th { scope: "col", class: "x", span { class: "sr-only", { t(lang, "home.arbp.col.action") } } }
                    } }
                    tbody {
                        for o in p.opportunities.iter() {
                            {
                                let unit = if o.unit == "apr" { "APR" } else { "bps" };
                                let net_cls = if o.net.unwrap_or(0.0) > 0.0 { "n pos" } else { "n" };
                                rsx! {
                                    tr {
                                        th { scope: "row", class: "l",
                                            span { class: "k", { kind_label(lang, &o.kind) } }
                                            b { "{o.asset}" }
                                            span { class: "r", "{o.buy_venue}" i { "aria-hidden": "true", " → " } "{o.sell_venue}" }
                                        }
                                        td { "data-label": t(lang, "home.arbp.col.gross"), { net_text(o, o.gross) } small { " {unit}" } }
                                        td { "data-label": t(lang, "home.arbp.col.fees"), "−" { num(Some(o.fees_bps), 1) } small { " bps" } }
                                        td { class: "{net_cls}", "data-label": t(lang, "home.arbp.col.net"), { net_text(o, o.net) } small { " {unit}" } }
                                        td { "data-label": t(lang, "home.arbp.col.depth"), { usd(o.top_size_usd) } small { " {o.persistence_label}" } }
                                        td { class: "x",
                                            a { class: "eq-arbp__exec", href: "{cta_href}",
                                                svg { width: "11", height: "11", view_box: "0 0 16 16", "aria-hidden": "true",
                                                    path { d: "M4.5 7V5a3.5 3.5 0 0 1 7 0v2M3.5 7h9v7h-9z", fill: "none", stroke: "currentColor", stroke_width: "1.5", stroke_linejoin: "round" }
                                                }
                                                { t(lang, "home.arbp.execute") }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "pf", span { { t(lang, "home.arbp.net_key") } } }
        }
    }
}

#[component]
fn Skeleton(lang: Language) -> Element {
    rsx! {
        section { class: "panel eq-arbp__skel", "aria-busy": "true",
            div { class: "ph", div { h2 { { t(lang, "home.arbp.funding") } } p { class: "eq-arbp__prov", { t(lang, "home.arbp.loading") } } } }
            div { class: "eq-arbp__skel-grid", "aria-hidden": "true",
                for _ in 0..42 { i {} }
            }
        }
        section { class: "panel eq-arbp__skel eq-arbp__skel--opps", "aria-hidden": "true" }
    }
}

#[component]
fn Unavailable(lang: Language, cta_href: String) -> Element {
    rsx! {
        section { class: "panel eq-arbp__down",
            div { class: "ph", div { h2 { { t(lang, "home.arbp.funding") } } } }
            p { { t(lang, "home.arbp.down") } }
            a { class: "eq-arbp__down-link", href: "{cta_href}", { t(lang, "home.arbp.down_cta") } }
        }
    }
}

/// The exchange board further down the page, from the same snapshot.
///
/// One tile per venue instead of table rows: listings drawn as bars against
/// the largest venue, so breadth reads at a glance, then the taker fees every
/// net figure subtracts and the funding interval. Sortable by breadth or by
/// cost; the first twelve show, the rest open on demand.
/// Tiles shown before "Show all": 12 on desktop, 6 on phones (the phone
/// limit is applied in CSS; every tile is rendered).
const BOARD_FIRST: usize = 12;
const BOARD_FIRST_PHONE: usize = 6;

fn monogram(name: &str) -> String {
    let caps: String = name.chars().filter(|c| c.is_ascii_uppercase()).take(2).collect();
    if caps.chars().count() >= 2 {
        caps
    } else {
        name.chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default()
    }
}

#[component]
pub fn VenueBoard(lang: Language, state: Signal<PreviewState>) -> Element {
    let mut by_fees = use_signal(|| false);
    let mut show_all = use_signal(|| false);
    let PreviewState::Ready(p) = state() else {
        return rsx! { p { class: "eq-vboard__pending", { t(lang, "home.roster.pending") } } };
    };
    let mut venues = p.venues.clone();
    let taker = |v: &PVenue| v.fees.spot_taker_bps.or(v.fees.perp_taker_bps).unwrap_or(f64::MAX);
    if by_fees() {
        venues.sort_by(|a, b| taker(a).total_cmp(&taker(b)));
    } else {
        venues.sort_by(|a, b| (b.perps_listed + b.spots_listed).cmp(&(a.perps_listed + a.spots_listed)));
    }
    let max_listed = venues.iter().map(|v| v.perps_listed.max(v.spots_listed)).max().unwrap_or(1).max(1) as f64;
    let total = venues.len();
    let open = show_all();
    let bps = |v: Option<f64>| v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "—".into());
    let summary = t(lang, "home.board.summary").replace("{n}", &p.venue_count.to_string()).replace("{ok}", &p.venues_ok.to_string());
    rsx! {
        div { class: "eq-vboard",
            div { class: "eq-vboard__bar",
                p { class: "eq-vboard__summary", "{summary}" }
                div { class: "eq-vboard__sort", role: "group", aria_label: t(lang, "home.board.sort"),
                    button { r#type: "button", class: if !by_fees() { "on" } else { "" }, aria_pressed: "{!by_fees()}",
                        onclick: move |_| by_fees.set(false), { t(lang, "home.board.sort_listed") } }
                    button { r#type: "button", class: if by_fees() { "on" } else { "" }, aria_pressed: "{by_fees()}",
                        onclick: move |_| by_fees.set(true), { t(lang, "home.board.sort_fees") } }
                }
            }
            ul { class: if open { "eq-vboard__grid is-open" } else { "eq-vboard__grid" },
                for v in venues.iter() {
                    {
                        let perps_w = (v.perps_listed as f64 / max_listed * 100.0).round();
                        let spots_w = (v.spots_listed as f64 / max_listed * 100.0).round();
                        let status = if v.feeds_ok { t(lang, "home.roster.ok") } else { t(lang, "home.roster.degraded") };
                        let funding = v.funding_interval_hours.map(|h| format!("{h}h")).unwrap_or_else(|| "—".into());
                        rsx! {
                            li { class: if v.feeds_ok { "eq-vtile" } else { "eq-vtile eq-vtile--warn" },
                                div { class: "eq-vtile__head",
                                    span { class: "eq-vtile__mark", aria_hidden: "true", { monogram(&v.venue) } }
                                    h3 { class: "eq-vtile__name", "{v.venue}" }
                                    span { class: "eq-vtile__feed", i { aria_hidden: "true" } "{status}" }
                                }
                                dl { class: "eq-vtile__bars",
                                    div { class: "eq-vtile__row",
                                        dt { { t(lang, "home.roster.perps") } }
                                        dd { span { class: "eq-vtile__track", span { class: "eq-vtile__fill eq-vtile__fill--perp", style: "width: {perps_w}%" } } b { "{v.perps_listed}" } }
                                    }
                                    div { class: "eq-vtile__row",
                                        dt { { t(lang, "home.roster.spots") } }
                                        dd { span { class: "eq-vtile__track", span { class: "eq-vtile__fill eq-vtile__fill--spot", style: "width: {spots_w}%" } } b { "{v.spots_listed}" } }
                                    }
                                }
                                div { class: "eq-vtile__foot",
                                    span { class: "eq-vtile__chip",
                                        small { { t(lang, "home.board.taker") } }
                                        " " { bps(v.fees.spot_taker_bps) } " / " { bps(v.fees.perp_taker_bps) } small { " bps" }
                                    }
                                    span { class: "eq-vtile__chip",
                                        small { { t(lang, "home.roster.funding") } }
                                        " {funding}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if total > BOARD_FIRST_PHONE {
                button { r#type: "button",
                    // Between 7 and 12 venues everything already shows on
                    // desktop, so the button is for phones only.
                    class: if total > BOARD_FIRST { "eq-vboard__more" } else { "eq-vboard__more eq-vboard__more--phone" },
                    aria_expanded: "{show_all()}",
                    onclick: move |_| { let v = show_all(); show_all.set(!v); },
                    if show_all() { { t(lang, "home.board.less") } } else { { t(lang, "home.board.all").replace("{n}", &total.to_string()) } }
                }
            }
        }
    }
}
