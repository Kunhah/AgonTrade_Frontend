//! Funding screen: delta-neutral funding-rate routes across eleven perp
//! venues (nine exchanges plus Hyperliquid and dYdX), perp/perp and
//! spot/perp. Signals only.
//!
//! Every route shows two seven-day figures - today's rate projected, and what
//! the same legs actually paid last week - and is ranked on the smaller.

use super::*;

const FUNDING_PATH: &str = "/api/arbitrage/api/v1/funding-screen";

fn f(v: &Value, key: &str) -> f64 {
    num_opt(v, key).unwrap_or(0.0)
}

fn edge_class(bps: Option<f64>) -> &'static str {
    match bps {
        Some(n) if n > 0.0 => "arb-num pos",
        Some(n) if n < 0.0 => "arb-num neg",
        _ => "arb-num",
    }
}

fn projection(route: &Value, hours: u64) -> Option<f64> {
    array_at(route, "projections")
        .iter()
        .find(|p| p.get("hours").and_then(Value::as_u64) == Some(hours))
        .and_then(|p| num_opt(p, "net_bps"))
}

fn leg_label(lang: Language, leg: &Value) -> String {
    if str_field(leg, "market") == "spot" {
        tf(lang, "arbitrage.fund.spot", &[("venue", str_field(leg, "venue"))])
    } else {
        let rate = f(leg, "funding_rate") * 100.0;
        format!(
            "{} perp · {}{:.4}%/{}h",
            str_field(leg, "venue"),
            if rate > 0.0 { "+" } else { "" },
            rate,
            str_field(leg, "interval_hours")
        )
    }
}

fn usd_compact(v: f64) -> String {
    if v >= 1e9 {
        format!("${:.1}B", v / 1e9)
    } else if v >= 1e6 {
        format!("${:.1}M", v / 1e6)
    } else if v >= 1e3 {
        format!("${:.0}k", v / 1e3)
    } else {
        format!("${v:.0}")
    }
}

#[component]
pub(super) fn FundingScanner(lang: Language) -> Element {
    let mut kind = use_signal(String::new);
    let mut venues = use_signal(Vec::<String>::new);
    let mut unverified = use_signal(|| false);

    let mut screen = use_resource(move || {
        let path = format!(
            "{FUNDING_PATH}?kind={}&venues={}&include_unverified={}",
            kind(),
            venues().join(","),
            unverified()
        );
        async move { fetch(&path).await }
    });
    let loading = screen.read().is_none();
    let value = screen.read().as_ref().and_then(|r| r.as_ref()).cloned();

    rsx! {
        div { class: "arb-card",
            div { class: "arb-opp-head",
                div {
                    h3 { { t(lang, "arbitrage.fund.title") } }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.fund.sub") } }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| screen.restart(),
                    { t(lang, if loading { "arbitrage.scan.scanning" } else { "arbitrage.scan.refresh" }) }
                }
            }
            div { class: "arb-filters",
                for (key, label) in [
                    ("", t(lang, "arbitrage.fund.kind.both")),
                    ("perp_perp", t(lang, "arbitrage.fund.kind.perp_perp")),
                    ("spot_perp", t(lang, "arbitrage.fund.kind.spot_perp")),
                ] {
                    button {
                        class: if kind() == key { "arb-filter active" } else { "arb-filter" },
                        onclick: move |_| kind.set(key.to_string()),
                        "{label}"
                    }
                }
            }
            if let Some(v) = value.as_ref() {
                {
                    let available: Vec<String> = array_at(v, "venues_available")
                        .iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect();
                    rsx! {
                        div { class: "arb-presets",
                            span { class: "arb-opp-sub", { t(lang, "arbitrage.fund.venues_label") } }
                            for venue in available.into_iter() {
                                {
                                    let on = venues().contains(&venue);
                                    rsx! {
                                        button {
                                            class: if on { "arb-filter active" } else { "arb-filter" },
                                            r#type: "button",
                                            onclick: move |_| {
                                                let mut list = venues();
                                                if let Some(i) = list.iter().position(|x| *x == venue) {
                                                    list.remove(i);
                                                } else {
                                                    list.push(venue.clone());
                                                }
                                                venues.set(list);
                                            },
                                            "{venue}"
                                        }
                                    }
                                }
                            }
                            if !venues().is_empty() {
                                button { class: "arb-btn ghost", r#type: "button", onclick: move |_| venues.set(Vec::new()), { t(lang, "arbitrage.fund.all_venues") } }
                            }
                        }
                        div { class: "arb-field",
                            label {
                                input { r#type: "checkbox", checked: unverified(), oninput: move |e| unverified.set(e.checked()) }
                                { t(lang, "arbitrage.fund.unverified") }
                            }
                        }
                    }
                }
                {
                    let line = tf(lang, "arbitrage.fund.status", &[
                        ("status", str_field(v, "status")),
                        ("perps", str_field(v, "perps_read")),
                        ("assets", str_field(v, "assets_compared")),
                        ("collisions", str_field(v, "collisions_excluded")),
                        ("checked", str_field(v, "histories_checked")),
                    ]);
                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                }
                {
                    let failed: Vec<String> = array_at(v, "markets")
                        .iter()
                        .filter(|m| !bool_field(m, "ok"))
                        .map(|m| format!("{} {}: {}", str_field(m, "venue"), str_field(m, "market"), str_field(m, "detail")))
                        .collect();
                    rsx! {
                        if !failed.is_empty() {
                            div { class: "arb-note warn",
                                strong { { t(lang, "arbitrage.fund.some_failed") } }
                                for line in failed.iter() { p { class: "arb-opp-sub", "{line}" } }
                            }
                        }
                    }
                }
                { FundingRoutes(lang, v) }
                { FundingExtremes(lang, v) }
                {
                    let summary = array_at(v, "rejection_summary");
                    rsx! {
                        if !summary.is_empty() {
                            div { class: "arb-presets",
                                for entry in summary.iter() {
                                    {
                                        let chip = format!("{} · {}", str_field(entry, "reason"), str_field(entry, "count"));
                                        rsx! { span { class: "arb-pill", "{chip}" } }
                                    }
                                }
                            }
                        }
                    }
                }
                details { style: "margin-top: 0.8rem;",
                    summary { { t(lang, "arbitrage.p2p.how") } }
                    p { class: "arb-opp-sub", { str_field(v, "methodology") } }
                }
            } else if loading {
                div { class: "arb-empty", { t(lang, "arbitrage.fund.loading") } }
            } else {
                div { class: "arb-empty", { t(lang, "arbitrage.fund.unreachable") } }
            }
            p { class: "arb-opp-sub", { t(lang, "arbitrage.fund.footer") } }
        }
    }
}

#[allow(non_snake_case)]
fn FundingRoutes(lang: Language, v: &Value) -> Element {
    let routes = array_at(v, "routes");
    if routes.is_empty() {
        return rsx! {
            div { class: "arb-empty", { t(lang, "arbitrage.fund.no_route") } }
        };
    }
    rsx! {
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { "#" }
                    th { { t(lang, "arbitrage.fund.col.asset") } }
                    th { { t(lang, "arbitrage.fund.col.long") } }
                    th { { t(lang, "arbitrage.fund.col.short") } }
                    th { class: "arb-num", title: t(lang, "arbitrage.fund.col.carry_tip"), { t(lang, "arbitrage.fund.col.carry") } }
                    th { class: "arb-num", { t(lang, "arbitrage.fund.col.costs") } }
                    th { class: "arb-num", { t(lang, "arbitrage.fund.col.breakeven") } }
                    th { class: "arb-num", { t(lang, "arbitrage.fund.col.net24") } }
                    th { class: "arb-num", { t(lang, "arbitrage.fund.col.net7") } }
                    th { class: "arb-num", { t(lang, "arbitrage.fund.col.net30") } }
                    th { class: "arb-num", title: t(lang, "arbitrage.fund.col.real_tip"), { t(lang, "arbitrage.fund.col.real") } }
                    th { { t(lang, "arbitrage.fund.col.notes") } }
                } }
                tbody {
                    for r in routes.iter() {
                        {
                            let long = r.get("long").cloned().unwrap_or(Value::Null);
                            let short = r.get("short").cloned().unwrap_or(Value::Null);
                            let realized = num_opt(r, "realized_7d_net_bps");
                            let breakeven = num_opt(r, "breakeven_hours")
                                .map(|h| if h < 48.0 { format!("{h:.0} h") } else { format!("{:.1} d", h / 24.0) })
                                .unwrap_or_else(|| "—".into());
                            let mut notes: Vec<String> = array_at(r, "flags")
                                .iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect();
                            if let Some(share) = num_opt(r, "short_positive_share") {
                                notes.push(tf(lang, "arbitrage.fund.short_share", &[("n", format!("{:.0}", share * 100.0))]));
                            }
                            let alternatives = f(r, "alternatives");
                            if alternatives > 0.0 {
                                notes.push(tf(lang, "arbitrage.fund.alternatives", &[("n", format!("{alternatives:.0}"))]));
                            }
                            let volume = tf(lang, "arbitrage.fund.volume", &[
                                ("long", usd_compact(f(&long, "volume_24h_usd"))),
                                ("short", usd_compact(f(&short, "volume_24h_usd"))),
                            ]);
                            notes.push(volume);
                            let n24 = projection(r, 24);
                            let n7 = projection(r, 168);
                            let n30 = projection(r, 720);
                            let carry_day = format_bps_as_percent(Some(f(r, "hourly_carry_bps") * 24.0));
                            let apr_tip = tf(lang, "arbitrage.fund.apr_tip", &[("n", str_field(r, "current_apr_pct"))]);
                            rsx! {
                                tr {
                                    td { { str_field(r, "rank") } }
                                    td { strong { { str_field(r, "base") } } }
                                    td { { leg_label(lang, &long) } }
                                    td { { leg_label(lang, &short) } }
                                    td { class: "arb-num", title: "{apr_tip}", "{carry_day}" }
                                    td { class: "arb-num", { format_bps_as_percent(num_opt(r, "cost_bps")) } }
                                    td { class: "arb-num", "{breakeven}" }
                                    td { class: edge_class(n24), { format_bps_as_percent(n24) } }
                                    td { class: edge_class(n7), { format_bps_as_percent(n7) } }
                                    td { class: edge_class(n30), { format_bps_as_percent(n30) } }
                                    td { class: edge_class(realized), { format_bps_as_percent(realized) } }
                                    td { class: "arb-opp-sub", { notes.join(" · ") } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[allow(non_snake_case)]
fn FundingExtremes(lang: Language, v: &Value) -> Element {
    let lists = [
        (t(lang, "arbitrage.fund.highest"), array_at(v, "highest_funding")),
        (t(lang, "arbitrage.fund.lowest"), array_at(v, "lowest_funding")),
    ];
    rsx! {
        details { style: "margin-top: 0.8rem;",
            summary { { t(lang, "arbitrage.fund.extremes") } }
            p { class: "arb-opp-sub", { t(lang, "arbitrage.fund.extremes_sub") } }
            for (title, rows) in lists.into_iter() {
                h4 { "{title}" }
                div { class: "arb-table-wrap",
                    table { class: "arb-table",
                        thead { tr {
                            th { { t(lang, "arbitrage.fund.col.venue") } }
                            th { { t(lang, "arbitrage.fund.col.contract") } }
                            th { class: "arb-num", { t(lang, "arbitrage.fund.col.rate") } }
                            th { class: "arb-num", "APR" }
                            th { class: "arb-num", { t(lang, "arbitrage.fund.col.volume") } }
                        } }
                        tbody {
                            for e in rows.iter() {
                                {
                                    let rate = format!("{:.4}% / {}h", f(e, "funding_rate") * 100.0, str_field(e, "interval_hours"));
                                    let apr = format!("{}%", str_field(e, "apr_pct"));
                                    rsx! {
                                        tr {
                                            td { { str_field(e, "venue") } }
                                            td { { str_field(e, "symbol") } }
                                            td { class: "arb-num", "{rate}" }
                                            td { class: edge_class(num_opt(e, "apr_pct")), "{apr}" }
                                            td { class: "arb-num", { usd_compact(f(e, "volume_24h_usd")) } }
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
