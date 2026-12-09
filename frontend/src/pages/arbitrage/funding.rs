//! Funding screen: delta-neutral funding-rate routes across fifteen perp
//! venues (nine exchanges plus six on-chain DEXes: Hyperliquid, dYdX,
//! Aster, Paradex, Lighter, and Solana Perps, which is Pacifica's markets), perp/perp and
//! spot/perp. Signals only.
//!
//! Every route shows two seven-day figures - today's rate projected, and what
//! the same legs actually paid last week - and is ranked on the smaller.

use super::*;

const FUNDING_PATH: &str = "/api/arbitrage/api/v1/funding-screen";
const REPLAY_PATH: &str = "/api/arbitrage/api/v1/funding-replay";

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

/// The name a venue is shown under. The id stays in queries and filters.
/// Mirrors `venue_label` in the arbitrage service.
fn venue_name(id: &str) -> String {
    match id {
        "pacifica" => "Solana Perps".to_string(),
        other => other.to_string(),
    }
}

fn leg_label(lang: Language, leg: &Value) -> String {
    if str_field(leg, "market") == "spot" {
        tf(lang, "arbitrage.fund.spot", &[("venue", venue_name(&str_field(leg, "venue")))])
    } else {
        let rate = f(leg, "funding_rate") * 100.0;
        format!(
            "{} perp · {}{:.4}%/{}h",
            venue_name(&str_field(leg, "venue")),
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
    // (query string, route label) of the route being replayed.
    let replay = use_signal(|| None::<(String, String)>);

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
                    let onchain: Vec<String> = array_at(v, "venues_onchain")
                        .iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect();
                    // Venues that settle on Solana: a route between them (or a
                    // same-venue spot/perp carry) runs from one Solana wallet.
                    let solana: Vec<String> = array_at(v, "venues_solana")
                        .iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect();
                    let solana_on = !solana.is_empty()
                        && venues().len() == solana.len()
                        && solana.iter().all(|x| venues().contains(x));
                    let onchain_on = !onchain.is_empty()
                        && venues().len() == onchain.len()
                        && onchain.iter().all(|x| venues().contains(x));
                    rsx! {
                        div { class: "arb-presets",
                            span { class: "arb-opp-sub", { t(lang, "arbitrage.fund.venues_label") } }
                            if !onchain.is_empty() {
                                button {
                                    class: if onchain_on { "arb-filter active" } else { "arb-filter" },
                                    r#type: "button",
                                    title: t(lang, "arbitrage.fund.onchain_tip"),
                                    onclick: move |_| venues.set(if onchain_on { Vec::new() } else { onchain.clone() }),
                                    { t(lang, "arbitrage.fund.onchain_only") }
                                }
                            }
                            if !solana.is_empty() {
                                button {
                                    class: if solana_on { "arb-filter active" } else { "arb-filter" },
                                    r#type: "button",
                                    title: t(lang, "arbitrage.fund.solana_tip"),
                                    onclick: move |_| venues.set(if solana_on { Vec::new() } else { solana.clone() }),
                                    { t(lang, "arbitrage.fund.solana_only") }
                                }
                            }
                            for venue in available.into_iter() {
                                {
                                    let on = venues().contains(&venue);
                                    let shown = venue_name(&venue);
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
                                            "{shown}"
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
                        .map(|m| format!("{} {}: {}", venue_name(&str_field(m, "venue")), str_field(m, "market"), str_field(m, "detail")))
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
                { FundingRoutes(lang, v, replay) }
                if let Some((query, label)) = replay() {
                    FundingReplay { key: "{query}", lang, query, label, open: replay }
                }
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
fn FundingRoutes(lang: Language, v: &Value, replay: Signal<Option<(String, String)>>) -> Element {
    let routes = array_at(v, "routes");
    if !routes.is_empty() {
        return FundingRouteTable(lang, &routes, false, replay);
    }
    // Nothing qualifies (common under a venue filter): show the nearest
    // rejected routes with the reason each was turned down. They can still be
    // replayed.
    let rejected: Vec<Value> = array_at(v, "rejected_preview").iter().take(10).cloned().collect();
    rsx! {
        div { class: "arb-empty", { t(lang, "arbitrage.fund.no_route") } }
        if !rejected.is_empty() {
            p { class: "arb-opp-sub", { t(lang, "arbitrage.fund.rejected_title") } }
            { FundingRouteTable(lang, &rejected, true, replay) }
        }
    }
}

#[allow(non_snake_case)]
fn FundingRouteTable(lang: Language, routes: &[Value], rejected: bool, mut replay: Signal<Option<(String, String)>>) -> Element {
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
                    th {}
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
                            let mut notes: Vec<String> = Vec::new();
                            if rejected {
                                let reason = str_field(r, "reject_reason");
                                if !reason.is_empty() {
                                    notes.push(tf(lang, "arbitrage.fund.rejected_reason", &[("reason", reason)]));
                                }
                            }
                            notes.extend(array_at(r, "flags").iter().filter_map(|x| x.as_str().map(String::from)));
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
                            let query = replay_query(&long, &short);
                            let label = format!("{} · {} → {}", str_field(r, "base"), leg_label(lang, &long), leg_label(lang, &short));
                            let active = replay().is_some_and(|(q, _)| q == query);
                            rsx! {
                                tr {
                                    td { if rejected { "—" } else { { str_field(r, "rank") } } }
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
                                    td {
                                        button {
                                            class: if active { "arb-filter active" } else { "arb-filter" },
                                            r#type: "button",
                                            title: t(lang, "arbitrage.fund.replay.button_tip"),
                                            onclick: move |_| {
                                                if active {
                                                    replay.set(None);
                                                } else {
                                                    replay.set(Some((query.clone(), label.clone())));
                                                }
                                            },
                                            { t(lang, "arbitrage.fund.replay.button") }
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

/// Percent-encode a query value (venue symbols can carry `/` or `:`).
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn replay_query(long: &Value, short: &Value) -> String {
    format!(
        "long_venue={}&long_symbol={}&long_market={}&short_venue={}&short_symbol={}",
        encode(&str_field(long, "venue")),
        encode(&str_field(long, "symbol")),
        encode(&str_field(long, "market")),
        encode(&str_field(short, "venue")),
        encode(&str_field(short, "symbol")),
    )
}

/// GET that keeps the server's reason on failure (the replay's errors are
/// worth reading: too little history, an unreadable venue).
#[cfg(target_arch = "wasm32")]
async fn fetch_reason(path: &str) -> Result<Value, String> {
    rest_json::<Value>("GET", path, None).await.map_err(|e| {
        serde_json::from_str::<Value>(&e)
            .ok()
            .and_then(|v| v.get("message").and_then(Value::as_str).map(String::from))
            .unwrap_or(e)
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_reason(_path: &str) -> Result<Value, String> {
    std::future::pending::<()>().await;
    Err(String::new())
}

fn pct(v: &Value, key: &str, signed: bool) -> String {
    match num_opt(v, key) {
        Some(n) if signed => format!("{n:+.2}%"),
        Some(n) => format!("{n:.2}%"),
        None => "—".into(),
    }
}

/// One route replayed on its real funding history under the carry manager's
/// rules, a seven-day-average rule and plain holding.
#[component]
fn FundingReplay(
    lang: Language,
    query: String,
    label: String,
    open: Signal<Option<(String, String)>>,
) -> Element {
    let mut open = open;
    let mut days = use_signal(|| 90u32);
    let mut leverage = use_signal(|| 1u32);
    let result = use_resource(move || {
        let path = format!("{REPLAY_PATH}?{query}&days={}&leverage={}", days(), leverage());
        async move { fetch_reason(&path).await }
    });
    let title = tf(lang, "arbitrage.fund.replay.title", &[("route", label.clone())]);

    rsx! {
        div { class: "arb-card", style: "margin-top: 0.8rem;",
            div { class: "arb-opp-head",
                div {
                    h4 { "{title}" }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.fund.replay.sub") } }
                }
                button { class: "arb-btn ghost", r#type: "button", onclick: move |_| open.set(None), { t(lang, "arbitrage.fund.replay.close") } }
            }
            div { class: "arb-presets",
                span { class: "arb-opp-sub", { t(lang, "arbitrage.fund.replay.days") } }
                for d in [30u32, 90, 180, 365] {
                    button {
                        class: if days() == d { "arb-filter active" } else { "arb-filter" },
                        r#type: "button",
                        onclick: move |_| days.set(d),
                        "{d}d"
                    }
                }
                span { class: "arb-opp-sub", title: t(lang, "arbitrage.fund.replay.leverage_tip"), { t(lang, "arbitrage.fund.replay.leverage") } }
                for x in [1u32, 2, 3] {
                    button {
                        class: if leverage() == x { "arb-filter active" } else { "arb-filter" },
                        r#type: "button",
                        title: t(lang, "arbitrage.fund.replay.leverage_tip"),
                        onclick: move |_| leverage.set(x),
                        "{x}×"
                    }
                }
            }
            match result.read().as_ref() {
                None => rsx! { div { class: "arb-empty", { t(lang, "arbitrage.fund.replay.loading") } } },
                Some(Err(msg)) => {
                    let line = tf(lang, "arbitrage.fund.replay.failed", &[("msg", msg.clone())]);
                    rsx! { div { class: "arb-note warn", "{line}" } }
                }
                Some(Ok(v)) => {
                    let report = v.get("report").cloned().unwrap_or(Value::Null);
                    let got = f(&report, "days");
                    let asked = f(v, "days_requested");
                    let window = tf(lang, "arbitrage.fund.replay.window", &[
                        ("days", format!("{got:.0}")),
                        ("asked", format!("{asked:.0}")),
                        ("n", str_field(&report, "settlements")),
                        ("cost", format_bps_as_percent(num_opt(&report, "round_trip_cost_bps"))),
                        ("capital", str_field(&report, "capital_per_notional")),
                    ]);
                    let short_window = got < asked * 0.9;
                    let short_line = tf(lang, "arbitrage.fund.replay.short_window", &[("days", format!("{got:.0}"))]);
                    let fee_table = str_field(v, "cost_source") == "fee_table";
                    let rows = array_at(&report, "results");
                    rsx! {
                        p { class: "arb-opp-sub", "{window}" }
                        if short_window { p { class: "arb-opp-sub", "{short_line}" } }
                        if fee_table { p { class: "arb-opp-sub", { t(lang, "arbitrage.fund.replay.fee_table") } } }
                        div { class: "arb-table-wrap",
                            table { class: "arb-table",
                                thead { tr {
                                    th { { t(lang, "arbitrage.fund.replay.col.rule") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.fund.replay.col.net") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.fund.replay.col.apr") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.fund.replay.col.funding") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.fund.replay.col.costs") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.fund.replay.col.entries") } }
                                    th { class: "arb-num", { t(lang, "arbitrage.fund.replay.col.time_in") } }
                                    th { class: "arb-num", title: t(lang, "arbitrage.fund.replay.col.drawdown_tip"), { t(lang, "arbitrage.fund.replay.col.drawdown") } }
                                } }
                                tbody {
                                    for p in rows.iter() {
                                        {
                                            let policy = str_field(p, "policy");
                                            let (name, tip) = match policy.as_str() {
                                                "manager" => ("arbitrage.fund.replay.rule.manager", "arbitrage.fund.replay.rule.manager_tip"),
                                                "trailing" => ("arbitrage.fund.replay.rule.trailing", "arbitrage.fund.replay.rule.trailing_tip"),
                                                _ => ("arbitrage.fund.replay.rule.hold", "arbitrage.fund.replay.rule.hold_tip"),
                                            };
                                            let (name, tip) = (t(lang, name), t(lang, tip));
                                            let net = num_opt(p, "net_pct");
                                            let time_in = format!("{:.0}%", f(p, "time_in_pct"));
                                            let drawdown = format!("{:.2}%", f(p, "max_drawdown_pct"));
                                            rsx! {
                                                tr {
                                                    td { title: "{tip}", "{name}" }
                                                    td { class: edge_class(net), { pct(p, "net_pct", true) } }
                                                    td { class: edge_class(net), { pct(p, "apr_pct", true) } }
                                                    td { class: "arb-num", { pct(p, "funding_pct", true) } }
                                                    td { class: "arb-num", { pct(p, "costs_pct", false) } }
                                                    td { class: "arb-num", { str_field(p, "entries") } }
                                                    td { class: "arb-num", "{time_in}" }
                                                    td { class: "arb-num", "{drawdown}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        p { class: "arb-opp-sub", { t(lang, "arbitrage.fund.replay.caveat") } }
                        details {
                            summary { { t(lang, "arbitrage.p2p.how") } }
                            p { class: "arb-opp-sub", { str_field(v, "methodology") } }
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
                                            td { { venue_name(&str_field(e, "venue")) } }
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
