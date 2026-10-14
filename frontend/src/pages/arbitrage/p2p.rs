//! P2P screen: fiat <-> USDT ad books across seven venues, ranked as
//! buy-here/sell-there routes for one fiat, ticket size and payment method,
//! with the market's premium over the official rate and cross-currency
//! (remittance) routes.
//!
//! Signals only. A P2P trade settles by a bank transfer between two people, so
//! there is no "use in paper" button - nothing here can be handed to a bot.

use super::*;

const P2P_PATH: &str = "/api/arbitrage/api/v1/p2p-screen";

fn f(v: &Value, key: &str) -> f64 {
    num_opt(v, key).unwrap_or(0.0)
}

fn opt_price(v: &Value, key: &str) -> String {
    num_opt(v, key)
        .map(format_price)
        .unwrap_or_else(|| "—".to_string())
}

fn edge_class(bps: Option<f64>) -> &'static str {
    match bps {
        Some(n) if n > 0.0 => "arb-num pos",
        Some(n) if n < 0.0 => "arb-num neg",
        _ => "arb-num",
    }
}

fn signed_pct(bps: Option<f64>) -> String {
    match bps {
        Some(n) if n.is_finite() => format!("{}{:.2}%", if n > 0.0 { "+" } else { "" }, n / 100.0),
        _ => "—".to_string(),
    }
}

fn route_kind_label(lang: Language, kind: &str) -> &'static str {
    t(lang, match kind {
        "taker_taker" => "arbitrage.p2p.kind.taker_taker",
        "taker_maker" => "arbitrage.p2p.kind.taker_maker",
        _ => "arbitrage.p2p.kind.route",
    })
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    array_at(v, key)
        .iter()
        .filter_map(|m| m.as_str().map(String::from))
        .collect()
}

fn minutes_label(lang: Language, minutes: f64) -> String {
    if minutes < 1.0 {
        t(lang, "arbitrage.p2p.just_opened").to_string()
    } else if minutes < 60.0 {
        tf(lang, "arbitrage.p2p.open_min", &[("n", format!("{minutes:.0}"))])
    } else {
        tf(lang, "arbitrage.p2p.open_h", &[("n", format!("{:.1}", minutes / 60.0))])
    }
}

#[component]
pub(super) fn P2pScanner(lang: Language) -> Element {
    let mut fiat = use_signal(String::new);
    let mut ticket = use_signal(|| "200".to_string());
    let mut payment = use_signal(String::new);
    let mut open_only = use_signal(|| false);

    let mut screen = use_resource(move || {
        let path = format!(
            "{P2P_PATH}?fiat={}&ticket_usdt={}&payment={}&open_only={}",
            fiat(),
            ticket().trim(),
            payment(),
            open_only()
        );
        async move { fetch(&path).await }
    });
    let loading = screen.read().is_none();
    let value = screen.read().as_ref().and_then(|r| r.as_ref()).cloned();

    rsx! {
        div { class: "arb-card",
            div { class: "arb-opp-head",
                div {
                    h3 { { t(lang, "arbitrage.p2p.title") } }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.p2p.sub") } }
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
                    let current = str_field(v, "fiat");
                    let fiats = array_at(v, "fiats");
                    let methods = strings(v, "payment_methods");
                    rsx! {
                        if !fiats.is_empty() {
                            div { class: "arb-presets",
                                for s in fiats.iter() {
                                    {
                                        let code = str_field(s, "fiat");
                                        let chip = tf(lang, "arbitrage.p2p.chip", &[
                                            ("code", code.clone()),
                                            ("premium", signed_pct(num_opt(s, "premium_bps"))),
                                            ("take", format_bps_as_percent(num_opt(s, "best_taker_net_bps"))),
                                            ("list", format_bps_as_percent(num_opt(s, "best_maker_net_bps"))),
                                        ]);
                                        let selected = code == current;
                                        rsx! {
                                            button {
                                                class: if selected { "arb-filter active" } else { "arb-filter" },
                                                r#type: "button",
                                                title: t(lang, "arbitrage.p2p.chip_tip"),
                                                onclick: move |_| {
                                                    fiat.set(code.clone());
                                                    payment.set(String::new());
                                                },
                                                "{chip}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "arb-form-grid",
                            div { class: "arb-field",
                                label { { t(lang, "arbitrage.p2p.ticket") } }
                                input {
                                    r#type: "number",
                                    min: "10",
                                    step: "10",
                                    value: "{ticket}",
                                    onchange: move |e| ticket.set(e.value()),
                                }
                            }
                            div { class: "arb-field",
                                label { { t(lang, "arbitrage.p2p.payment") } }
                                select {
                                    value: "{payment}",
                                    onchange: move |e| payment.set(e.value()),
                                    option { value: "", { t(lang, "arbitrage.p2p.any") } }
                                    for m in methods.iter() {
                                        {
                                            let key: String = m
                                                .chars()
                                                .filter(char::is_ascii_alphanumeric)
                                                .map(|c| c.to_ascii_lowercase())
                                                .collect();
                                            rsx! { option { value: "{key}", "{m}" } }
                                        }
                                    }
                                }
                            }
                            div { class: "arb-field",
                                label {
                                    input {
                                        r#type: "checkbox",
                                        checked: open_only(),
                                        oninput: move |e| open_only.set(e.checked()),
                                    }
                                    { t(lang, "arbitrage.p2p.open_only") }
                                }
                                span { class: "hint", { t(lang, "arbitrage.p2p.open_only_hint") } }
                            }
                        }
                    }
                }
                { P2pMarketLine(lang, v) }
                if str_field(v, "status") == "warming_up" {
                    div { class: "arb-note", { t(lang, "arbitrage.p2p.warming") } }
                }
                { P2pHistory(lang, v) }
                { P2pVenues(lang, v) }
                { P2pRoutes(lang, v) }
                { P2pCrossFiat(lang, v) }
                { P2pBooks(lang, v) }
                {
                    let rejected = array_at(v, "rejected_preview");
                    rsx! {
                        details { style: "margin-top: 0.8rem;",
                            summary { { tf(lang, "arbitrage.p2p.rejected", &[("n", rejected.len().to_string())]) } }
                            for r in rejected.iter() {
                                {
                                    let line = tf(lang, "arbitrage.p2p.rejected_line", &[
                                        ("kind", route_kind_label(lang, &str_field(r, "kind")).to_string()),
                                        ("buy", str_field(r, "buy_venue")),
                                        ("sell", str_field(r, "sell_venue")),
                                        ("bp", format_price(f(r, "buy_price"))),
                                        ("sp", format_price(f(r, "sell_price"))),
                                        ("net", format_bps_as_percent(num_opt(r, "net_bps"))),
                                        ("reason", str_field(r, "reject_reason")),
                                    ]);
                                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                                }
                            }
                        }
                    }
                }
                details { style: "margin-top: 0.8rem;",
                    summary { { t(lang, "arbitrage.p2p.how") } }
                    p { class: "arb-opp-sub", { str_field(v, "methodology") } }
                }
                super::p2p_paper::P2pPaperPanel {
                    lang,
                    fiat: str_field(v, "fiat"),
                    ticket: ticket(),
                    payment: payment(),
                    open_only: open_only(),
                }
            } else if loading {
                div { class: "arb-empty", { t(lang, "arbitrage.p2p.loading") } }
            } else {
                div { class: "arb-empty", { t(lang, "arbitrage.p2p.unreachable") } }
            }
            div { class: "arb-note warn", style: "margin-top: 0.8rem;",
                strong { { t(lang, "arbitrage.p2p.signals_h") } }
                { t(lang, "arbitrage.p2p.signals") }
            }
        }
    }
}

#[allow(non_snake_case)]
fn P2pMarketLine(lang: Language, v: &Value) -> Element {
    let fiat = str_field(v, "fiat");
    let excluded = v.get("excluded").cloned().unwrap_or(Value::Null);
    let market = tf(lang, "arbitrage.p2p.market", &[
        ("fiat", fiat),
        ("mid", opt_price(v, "p2p_mid")),
        ("official", opt_price(v, "official_rate")),
        ("premium", signed_pct(num_opt(v, "premium_bps"))),
    ]);
    let counts = tf(lang, "arbitrage.p2p.excluded", &[
        ("junk", str_field(&excluded, "junk")),
        ("outliers", str_field(&excluded, "outliers")),
        ("restricted", str_field(&excluded, "restricted")),
        ("ticket", str_field(&excluded, "ticket")),
        ("payment", str_field(&excluded, "payment")),
    ]);
    let status = tf(lang, "arbitrage.p2p.status", &[("status", str_field(v, "status"))]);
    rsx! {
        p { class: "arb-opp-sub", strong { "{market}" } "{status}" }
        p { class: "arb-opp-sub", "{counts}" }
    }
}

/// 24h sparkline of one series: the premium over the official rate when the
/// FX feed is up, otherwise the P2P median. One series, one axis; the title
/// names it, the latest value is labelled, and every point has a tooltip.
#[allow(non_snake_case)]
fn P2pHistory(lang: Language, v: &Value) -> Element {
    let history = array_at(v, "history");
    let use_premium = history.iter().any(|p| num_opt(p, "premium_bps").is_some());
    let key = if use_premium { "premium_bps" } else { "p2p_mid" };
    let points: Vec<(String, f64)> = history
        .iter()
        .filter_map(|p| Some((fmt_time(&str_field(p, "at")), num_opt(p, key)?)))
        .collect();
    if points.len() < 2 {
        return rsx!();
    }
    let (w, h, pad) = (600.0_f64, 64.0_f64, 6.0_f64);
    let min = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let span = if (max - min).abs() < f64::EPSILON { 1.0 } else { max - min };
    let x = |i: usize| pad + (w - 2.0 * pad) * i as f64 / (points.len() - 1) as f64;
    let y = |val: f64| pad + (h - 2.0 * pad) * (1.0 - (val - min) / span);
    let line: String = points
        .iter()
        .enumerate()
        .map(|(i, (_, val))| format!("{:.1},{:.1}", x(i), y(*val)))
        .collect::<Vec<_>>()
        .join(" ");
    let fmt = |val: f64| {
        if use_premium {
            signed_pct(Some(val))
        } else {
            format_price(val)
        }
    };
    let title = t(lang, if use_premium { "arbitrage.p2p.hist_premium" } else { "arbitrage.p2p.hist_mid" });
    let last = points.last().map(|p| fmt(p.1)).unwrap_or_default();
    let range = tf(lang, "arbitrage.p2p.hist_range", &[("low", fmt(min)), ("high", fmt(max)), ("now", last)]);
    let dots: Vec<(f64, f64, String)> = points
        .iter()
        .enumerate()
        .map(|(i, (at, val))| (x(i), y(*val), format!("{at} · {}", fmt(*val))))
        .collect();
    rsx! {
        div { style: "margin: 0.6rem 0;",
            p { class: "arb-opp-sub", strong { "{title}" } " · {range}" }
            svg {
                view_box: "0 0 {w} {h}",
                width: "100%",
                height: "64",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "{title}: {range}",
                polyline {
                    points: "{line}",
                    fill: "none",
                    stroke: "var(--arb-accent)",
                    stroke_width: "2",
                    stroke_linejoin: "round",
                    vector_effect: "non-scaling-stroke",
                }
                for (cx, cy, tip) in dots.into_iter() {
                    // Invisible, larger-than-the-line hit targets carrying the
                    // native tooltip for each point.
                    circle {
                        cx: "{cx:.1}",
                        cy: "{cy:.1}",
                        r: "6",
                        fill: "transparent",
                        title { "{tip}" }
                    }
                }
            }
        }
    }
}

#[allow(non_snake_case)]
fn P2pVenues(lang: Language, v: &Value) -> Element {
    let fiat = str_field(v, "fiat");
    let venues = array_at(v, "venues");
    rsx! {
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { { t(lang, "arbitrage.p2p.col.venue") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.buy_at") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.sell_at") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.spread") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.usable") } }
                    th { { t(lang, "arbitrage.p2p.col.status") } }
                } }
                tbody {
                    for q in venues.iter() {
                        {
                            let ok = bool_field(q, "ok");
                            let listed = f(q, "asks_read") + f(q, "bids_read") > 0.0;
                            let note = str_field(q, "note");
                            let status = if !ok {
                                let d = str_field(q, "detail");
                                if d == "—" { t(lang, "arbitrage.scan.unavailable").to_string() } else { d }
                            } else if note != "—" {
                                note
                            } else if !listed {
                                tf(lang, "arbitrage.p2p.no_ads", &[("fiat", fiat.clone())])
                            } else {
                                t(lang, "arbitrage.p2p.ok").to_string()
                            };
                            let usable = tf(lang, "arbitrage.p2p.usable_line", &[
                                ("aq", str_field(q, "asks_qualified")),
                                ("ar", str_field(q, "asks_read")),
                                ("bq", str_field(q, "bids_qualified")),
                                ("br", str_field(q, "bids_read")),
                            ]);
                            rsx! {
                                tr { class: if ok { "" } else { "bad" },
                                    td { { str_field(q, "venue") } }
                                    td { class: "arb-num", { opt_price(q, "best_ask") } }
                                    td { class: "arb-num", { opt_price(q, "best_bid") } }
                                    td { class: "arb-num", { format_bps_as_percent(num_opt(q, "spread_bps")) } }
                                    td { class: "arb-num", "{usable}" }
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

#[allow(non_snake_case)]
fn P2pRoutes(lang: Language, v: &Value) -> Element {
    let routes = array_at(v, "routes");
    let fiat = str_field(v, "fiat");
    if routes.is_empty() {
        return rsx! {
            div { class: "arb-empty", { t(lang, "arbitrage.p2p.no_route") } }
        };
    }
    rsx! {
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { "#" }
                    th { { t(lang, "arbitrage.p2p.col.route") } }
                    th { { t(lang, "arbitrage.p2p.col.buy") } }
                    th { { t(lang, "arbitrage.p2p.col.sell") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.gross") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.costs") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.net") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.per_ticket") } }
                    th { { t(lang, "arbitrage.p2p.col.age_terms") } }
                } }
                tbody {
                    for r in routes.iter() {
                        {
                            let net = num_opt(r, "net_bps");
                            let maker = str_field(r, "kind") == "taker_maker";
                            let buy = format!(
                                "{} @ {} ({})",
                                str_field(r, "buy_venue"),
                                format_price(f(r, "buy_price")),
                                str_field(r, "buy_merchant")
                            );
                            let sell = if maker {
                                tf(lang, "arbitrage.p2p.list_on", &[("venue", str_field(r, "sell_venue")), ("price", format_price(f(r, "sell_price")))])
                            } else {
                                format!(
                                    "{} @ {} ({})",
                                    str_field(r, "sell_venue"),
                                    format_price(f(r, "sell_price")),
                                    str_field(r, "sell_merchant")
                                )
                            };
                            let costs = format_bps_as_percent(Some(f(r, "transfer_cost_bps") + f(r, "fee_bps")));
                            let profit = format!("{:.2} {fiat}", f(r, "net_profit_fiat"));
                            let age = num_opt(r, "open_minutes").map(|m| minutes_label(lang, m)).unwrap_or_default();
                            let terms = strings(r, "restrictions");
                            let terms_label = if terms.is_empty() {
                                t(lang, "arbitrage.p2p.no_terms").to_string()
                            } else {
                                tf(lang, "arbitrage.p2p.terms_n", &[("n", terms.len().to_string())])
                            };
                            let terms_tip = terms.join("\n");
                            rsx! {
                                tr {
                                    td { { str_field(r, "rank") } }
                                    td { { route_kind_label(lang, &str_field(r, "kind")) } }
                                    td { "{buy}" }
                                    td { "{sell}" }
                                    td { class: "arb-num", { format_bps_as_percent(num_opt(r, "gross_bps")) } }
                                    td { class: "arb-num", "{costs}" }
                                    td { class: edge_class(net), { format_bps_as_percent(net) } }
                                    td { class: "arb-num", "{profit}" }
                                    td {
                                        if !age.is_empty() { "{age} · " }
                                        if terms.is_empty() {
                                            span { "{terms_label}" }
                                        } else {
                                            span { class: "arb-pill warn", title: "{terms_tip}", "{terms_label}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        p { class: "arb-opp-sub", { t(lang, "arbitrage.p2p.maker_note") } }
    }
}

#[allow(non_snake_case)]
fn P2pCrossFiat(lang: Language, v: &Value) -> Element {
    let routes = array_at(v, "cross_fiat");
    let fiat = str_field(v, "fiat");
    if routes.is_empty() {
        return rsx!();
    }
    rsx! {
        h4 { style: "margin-top: 1rem;", { tf(lang, "arbitrage.p2p.cross_title", &[("fiat", fiat.clone())]) } }
        p { class: "arb-opp-sub", { tf(lang, "arbitrage.p2p.cross_sub", &[("fiat", fiat.clone())]) } }
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { { t(lang, "arbitrage.p2p.col.to") } }
                    th { { t(lang, "arbitrage.p2p.col.buy_usdt") } }
                    th { { t(lang, "arbitrage.p2p.col.sell_usdt") } }
                    th { class: "arb-num", { tf(lang, "arbitrage.p2p.col.per_fiat", &[("fiat", fiat.clone())]) } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.official") } }
                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.vs_official") } }
                } }
                tbody {
                    for r in routes.iter() {
                        {
                            let vs = num_opt(r, "vs_official_bps");
                            let buy = format!("{} @ {}", str_field(r, "buy_venue"), format_price(f(r, "buy_price")));
                            let sell = format!("{} @ {}", str_field(r, "sell_venue"), format_price(f(r, "sell_price")));
                            rsx! {
                                tr {
                                    td { { str_field(r, "to_fiat") } }
                                    td { "{buy}" }
                                    td { "{sell}" }
                                    td { class: "arb-num", { format_price(f(r, "implied_rate")) } }
                                    td { class: "arb-num", { opt_price(r, "official_rate") } }
                                    td { class: edge_class(vs), { signed_pct(vs) } }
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
fn P2pBooks(lang: Language, v: &Value) -> Element {
    let venues: Vec<Value> = array_at(v, "venues")
        .into_iter()
        .filter(|q| f(q, "asks_qualified") + f(q, "bids_qualified") > 0.0)
        .collect();
    rsx! {
        details { style: "margin-top: 0.8rem;",
            summary { { t(lang, "arbitrage.p2p.books") } }
            for q in venues.iter() {
                {
                    let venue = str_field(q, "venue");
                    let ads: Vec<(&'static str, Value)> = array_at(q, "top_asks")
                        .into_iter()
                        .map(|a| (t(lang, "arbitrage.p2p.side.buy"), a))
                        .chain(array_at(q, "top_bids").into_iter().map(|a| (t(lang, "arbitrage.p2p.side.sell"), a)))
                        .collect();
                    rsx! {
                        h4 { "{venue}" }
                        div { class: "arb-table-wrap",
                            table { class: "arb-table",
                                thead { tr {
                                    th { { t(lang, "arbitrage.p2p.col.you") } }
                                    th { { t(lang, "arbitrage.p2p.col.advertiser") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.price") } }
                                    th { class: "arb-num", "USDT" }
                                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.limits") } }
                                    th { { t(lang, "arbitrage.p2p.col.payment") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.orders") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.p2p.col.completion") } }
                                    th { { t(lang, "arbitrage.p2p.col.terms") } }
                                } }
                                tbody {
                                    for (side, ad) in ads.iter() {
                                        {
                                            let limits = format!(
                                                "{} – {}",
                                                format_price(f(ad, "min_fiat")),
                                                format_price(f(ad, "max_fiat"))
                                            );
                                            let pays = strings(ad, "payment_methods").join(", ");
                                            let terms = strings(ad, "restrictions").join("; ");
                                            let completion = format!("{:.1}%", f(ad, "completion_rate") * 100.0);
                                            rsx! {
                                                tr {
                                                    td { "{side}" }
                                                    td { { str_field(ad, "merchant") } }
                                                    td { class: "arb-num", { format_price(f(ad, "price")) } }
                                                    td { class: "arb-num", { format_price(f(ad, "available_usdt")) } }
                                                    td { class: "arb-num", "{limits}" }
                                                    td { "{pays}" }
                                                    td { class: "arb-num", { str_field(ad, "orders") } }
                                                    td { class: "arb-num", "{completion}" }
                                                    td { "{terms}" }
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
}
