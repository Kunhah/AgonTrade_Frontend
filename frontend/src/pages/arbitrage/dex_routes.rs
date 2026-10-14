//! Two venue-level screens that share a shape - a ranked list plus "closest
//! that did not clear":
//!
//! * Triangular - three trades inside one exchange that end where they start.
//! * DEX ↔ CEX - the same token through a DEX aggregator on-chain and on the
//!   best spot exchange.
//!
//! Both are signals only.

use super::*;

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

#[component]
pub(super) fn TriangularScanner(lang: Language) -> Element {
    let mut screen = use_resource(|| async move {
        fetch("/api/arbitrage/api/v1/triangular-screen").await
    });
    let loading = screen.read().is_none();
    let value = screen.read().as_ref().and_then(|r| r.as_ref()).cloned();
    rsx! {
        div { class: "arb-card",
            div { class: "arb-opp-head",
                div {
                    h3 { { t(lang, "arbitrage.dex.tri.title") } }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.dex.tri.sub") } }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| screen.restart(),
                    { t(lang, if loading { "arbitrage.scan.scanning" } else { "arbitrage.scan.refresh" }) }
                }
            }
            if let Some(v) = value.as_ref() {
                {
                    let venues = array_at(v, "venues");
                    rsx! {
                        div { class: "arb-table-wrap",
                            table { class: "arb-table",
                                thead { tr {
                                    th { { t(lang, "arbitrage.dex.col.venue") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.markets") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.loops") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.stale") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.best") } }
                                    th { { t(lang, "arbitrage.dex.col.status") } }
                                } }
                                tbody {
                                    for s in venues.iter() {
                                        {
                                            let best = num_opt(s, "best_net_bps");
                                            let status = if bool_field(s, "ok") { t(lang, "arbitrage.p2p.ok").to_string() } else { str_field(s, "detail") };
                                            rsx! {
                                                tr {
                                                    td { { str_field(s, "venue") } }
                                                    td { class: "arb-num", { str_field(s, "markets") } }
                                                    td { class: "arb-num", { str_field(s, "loops") } }
                                                    td { class: "arb-num", { str_field(s, "stale_markets_excluded") } }
                                                    td { class: edge_class(best), { format_bps_as_percent(best) } }
                                                    td { "{status}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                {
                    let routes = array_at(v, "routes");
                    rsx! {
                        if routes.is_empty() {
                            div { class: "arb-empty", { t(lang, "arbitrage.dex.tri.none") } }
                        } else {
                            { TriangleTable(lang, &routes) }
                        }
                    }
                }
                details { style: "margin-top: 0.8rem;",
                    summary { { t(lang, "arbitrage.dex.tri.closest") } }
                    { TriangleTable(lang, &array_at(v, "closest")) }
                }
                details { style: "margin-top: 0.8rem;",
                    summary { { t(lang, "arbitrage.p2p.how") } }
                    p { class: "arb-opp-sub", { str_field(v, "methodology") } }
                }
            } else if loading {
                div { class: "arb-empty", { t(lang, "arbitrage.dex.tri.loading") } }
            } else {
                div { class: "arb-empty", { t(lang, "arbitrage.dex.tri.unreachable") } }
            }
        }
    }
}

#[allow(non_snake_case)]
fn TriangleTable(lang: Language, routes: &[Value]) -> Element {
    rsx! {
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { "#" }
                    th { { t(lang, "arbitrage.dex.col.venue") } }
                    th { { t(lang, "arbitrage.dex.col.loop") } }
                    th { { t(lang, "arbitrage.dex.col.trades") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.gross") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.fees") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.net") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.fits") } }
                    th { { t(lang, "arbitrage.dex.col.why") } }
                } }
                tbody {
                    for r in routes.iter() {
                        {
                            let path = array_at(r, "path")
                                .iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect::<Vec<_>>()
                                .join(" → ");
                            let trades = array_at(r, "legs")
                                .iter()
                                .map(|l| format!("{} {} @ {}", str_field(l, "side"), str_field(l, "symbol"), format_price(f(l, "price"))))
                                .collect::<Vec<_>>()
                                .join(" · ");
                            let net = num_opt(r, "net_bps");
                            let fits = num_opt(r, "capacity_usd").map(|c| format!("${c:.0}")).unwrap_or_else(|| t(lang, "arbitrage.dex.size_unknown").into());
                            let why = {
                                let w = str_field(r, "reject_reason");
                                if w == "—" { String::new() } else { w }
                            };
                            rsx! {
                                tr {
                                    td { { str_field(r, "rank") } }
                                    td { { str_field(r, "venue") } }
                                    td { "{path}" }
                                    td { class: "arb-opp-sub", "{trades}" }
                                    td { class: "arb-num", { format_bps_as_percent(num_opt(r, "gross_bps")) } }
                                    td { class: "arb-num", { format_bps_as_percent(num_opt(r, "fee_bps")) } }
                                    td { class: edge_class(net), { format_bps_as_percent(net) } }
                                    td { class: "arb-num", "{fits}" }
                                    td { class: "arb-opp-sub", "{why}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn DexCexScanner(lang: Language) -> Element {
    let mut screen = use_resource(|| async move {
        fetch("/api/arbitrage/api/v1/dex-cex-screen").await
    });
    let loading = screen.read().is_none();
    let value = screen.read().as_ref().and_then(|r| r.as_ref()).cloned();
    rsx! {
        div { class: "arb-card",
            div { class: "arb-opp-head",
                div {
                    h3 { { t(lang, "arbitrage.dex.title") } }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.dex.sub") } }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| screen.restart(),
                    { t(lang, if loading { "arbitrage.scan.scanning" } else { "arbitrage.scan.refresh" }) }
                }
            }
            if let Some(v) = value.as_ref() {
                {
                    let chains = array_at(v, "chains")
                        .iter()
                        .map(|c| {
                            let mut s = format!("{} {}/{}", str_field(c, "chain"), str_field(c, "quoted"), str_field(c, "tokens"));
                            if f(c, "failures") > 0.0 {
                                s.push_str(&tf(lang, "arbitrage.dex.failed", &[("n", str_field(c, "failures"))]));
                            }
                            s
                        })
                        .collect::<Vec<_>>()
                        .join(" · ");
                    let line = tf(lang, "arbitrage.dex.status", &[
                        ("status", str_field(v, "status")),
                        ("notional", str_field(v, "notional_usd")),
                        ("chains", chains),
                    ]);
                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                }
                {
                    let routes = array_at(v, "routes");
                    rsx! {
                        if routes.is_empty() {
                            div { class: "arb-empty", { t(lang, "arbitrage.dex.none") } }
                        } else {
                            { DexCexTable(lang, &routes) }
                        }
                    }
                }
                details { style: "margin-top: 0.8rem;",
                    summary { { t(lang, "arbitrage.dex.closest") } }
                    { DexCexTable(lang, &array_at(v, "closest")) }
                }
                details { style: "margin-top: 0.8rem;",
                    summary { { t(lang, "arbitrage.p2p.how") } }
                    p { class: "arb-opp-sub", { str_field(v, "methodology") } }
                }
            } else if loading {
                div { class: "arb-empty", { t(lang, "arbitrage.dex.loading") } }
            } else {
                div { class: "arb-empty", { t(lang, "arbitrage.dex.unreachable") } }
            }
            p { class: "arb-opp-sub", { t(lang, "arbitrage.dex.footer") } }
        }
    }
}

#[allow(non_snake_case)]
fn DexCexTable(lang: Language, routes: &[Value]) -> Element {
    rsx! {
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { "#" }
                    th { { t(lang, "arbitrage.dex.col.token") } }
                    th { { t(lang, "arbitrage.dex.col.direction") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.dex_price") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.cex_price") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.gas") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.gross") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.net") } }
                    th { class: "arb-num", { t(lang, "arbitrage.dex.col.net_usd") } }
                    th { { t(lang, "arbitrage.dex.col.routed") } }
                } }
                tbody {
                    for r in routes.iter() {
                        {
                            let token = tf(lang, "arbitrage.dex.token_on", &[("token", str_field(r, "token")), ("chain", str_field(r, "chain"))]);
                            let direction = tf(
                                lang,
                                if str_field(r, "direction") == "cex_to_dex" { "arbitrage.dex.cex_to_dex" } else { "arbitrage.dex.dex_to_cex" },
                                &[("venue", str_field(r, "cex_venue"))],
                            );
                            let net = num_opt(r, "net_bps");
                            let dexes = array_at(r, "dexes")
                                .iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect::<Vec<_>>()
                                .join(", ");
                            let gas = format!("${:.3}", f(r, "gas_usd"));
                            let net_usd = format!("${:.2}", f(r, "net_usd"));
                            rsx! {
                                tr {
                                    td { { str_field(r, "rank") } }
                                    td { "{token}" }
                                    td { "{direction}" }
                                    td { class: "arb-num", { format_price(f(r, "dex_price")) } }
                                    td { class: "arb-num", { format_price(f(r, "cex_price")) } }
                                    td { class: "arb-num", "{gas}" }
                                    td { class: "arb-num", { format_bps_as_percent(num_opt(r, "gross_bps")) } }
                                    td { class: edge_class(net), { format_bps_as_percent(net) } }
                                    td { class: edge_class(net), "{net_usd}" }
                                    td { class: "arb-opp-sub", "{dexes}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
