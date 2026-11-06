//! Prediction tab additions ported from the source dashboard: the Phase-0 edge
//! verdict over the recorded scanner feed, and non-custodial Polymarket
//! delegation setup.

use super::*;

/// One-click, paper-only comparison run for the two arbitrage engines.  The
/// service owns the creation so repeated clicks resume the same two bots and
/// preserve a continuous performance history.
#[component]
pub(super) fn QuickPaperTests(lang: Language) -> Element {
    let mut running = use_signal(|| false);
    let mut message = use_signal(|| None::<(bool, String)>);
    let start = move |_| {
        if running() {
            return;
        }
        running.set(true);
        message.set(None);
        spawn(async move {
            match post_json("/api/arbitrage/api/v1/paper-tests/quick-start", "{}".to_string()).await {
                Ok(_) => message.set(Some((true, "Both paper tests are running. P2P results appear in the P2P scanner; Polymarket results are measured below.".into()))),
                Err(error) => message.set(Some((false, error))),
            }
            running.set(false);
        });
    };

    rsx! {
        div { class: "arb-card", style: "margin-bottom: 1rem;",
            div { class: "arb-opp-head",
                div {
                    p { class: "arb-eyebrow", "Quick paper comparison" }
                    h3 { "Test P2P + Polymarket" }
                    p { class: "arb-opp-sub", "Starts or resumes one paper-only bot for each strategy. No orders or funds are used." }
                }
                button { class: "arb-btn", disabled: running(), onclick: start,
                    if running() { "Starting…" } else { "Start paper tests" }
                }
            }
            p { class: "arb-opp-sub", "Use each bot's realized/expected performance panels to compare results over the same observation window." }
            if let Some((ok, text)) = message() {
                p { class: if ok { "arb-opp-sub" } else { "arb-opp-sub warn" }, "{text}" }
            }
        }
    }
}

/// Per-bot, fee-adjusted paper metrics. Unlike P2P's simulated settlement
/// P&L, prediction bots do not place paper orders; their profit is therefore
/// labelled theoretical and only reflects recorded, fillable opportunities.
#[component]
pub(super) fn PredictionPaperPerformance(bot_id: String) -> Element {
    let path = format!("/api/arbitrage/api/v1/prediction/bots/{bot_id}/performance");
    let mut summary = use_resource(use_reactive!(|path| async move { fetch(&path).await }));
    use_future(move || async move {
        loop {
            sleep_ms(30_000).await;
            summary.restart();
        }
    });
    let value = summary.read().as_ref().and_then(|result| result.as_ref()).cloned();
    let Some(metrics) = value else {
        return rsx!(p { class: "arb-opp-sub", "Measuring paper performance…" });
    };
    let edge = num_opt(&metrics, "avg_net_edge_bps").unwrap_or(0.0);
    let edge_tone = if edge > 0.0 { "arb-num pos" } else if edge < 0.0 { "arb-num neg" } else { "arb-num" };
    let profit = num_opt(&metrics, "theoretical_profit_usd").unwrap_or(0.0);
    let profit_tone = if profit > 0.0 { "arb-num pos" } else if profit < 0.0 { "arb-num neg" } else { "arb-num" };
    rsx! {
        div { class: "arb-kpi", style: "margin-top: 0.7rem;",
            span { "Detected " b { "{str_field(&metrics, \"opportunities\")}" } }
            span { "Markets " b { "{str_field(&metrics, \"markets\")}" } }
            span { "Avg net edge " b { class: "{edge_tone}", "{format_bps_as_percent(Some(edge))}" } }
            span { "Expected P&L " b { class: "{profit_tone}", { format!("${profit:.2}") } } }
        }
        p { class: "arb-opp-sub", "Expected P&L is the fee-adjusted opportunity total, not realized trading profit." }
    }
}

/// `(label, tone, blurb)` for a verdict code from `/prediction/edge-summary`.
fn verdict(lang: Language, code: &str) -> (&'static str, &'static str, &'static str) {
    let (key, tone) = match code {
        "no_fillable_edge" => ("none", "neg"),
        "marginal" => ("marginal", "warn"),
        "edge_present" => ("edge", "pos"),
        _ => ("nodata", "flat"),
    };
    let (label, blurb) = match key {
        "none" => ("arbitrage.pe.v.none.label", "arbitrage.pe.v.none.blurb"),
        "marginal" => ("arbitrage.pe.v.marginal.label", "arbitrage.pe.v.marginal.blurb"),
        "edge" => ("arbitrage.pe.v.edge.label", "arbitrage.pe.v.edge.blurb"),
        _ => ("arbitrage.pe.v.nodata.label", "arbitrage.pe.v.nodata.blurb"),
    };
    (t(lang, label), tone, t(lang, blurb))
}

fn edge_pct(v: Option<f64>) -> String {
    v.map(|bps| format!("{:.2}%", bps / 100.0)).unwrap_or_else(|| "—".into())
}

/// "Is there an edge?" - aggregated over the recorded scanner feed: how many
/// distinct opportunities cleared the depth edge and stood long enough to work
/// both legs, and what a real-sized fill would have earned.
#[component]
pub(super) fn EdgeVerdict(lang: Language) -> Element {
    let mut hours = use_signal(|| 168u32);
    let mut summary = use_resource(move || {
        let h = hours();
        async move { fetch(&format!("/api/arbitrage/api/v1/prediction/edge-summary?hours={h}")).await }
    });
    let loading = summary.read().is_none();
    let value = summary.read().as_ref().and_then(|o| o.clone());
    let (label, tone, blurb) = value
        .as_ref()
        .map(|v| verdict(lang, &str_field(v, "verdict")))
        .unwrap_or(("—", "flat", ""));

    rsx! {
        div { class: "arb-card", style: "margin-bottom: 1rem;",
            div { class: "arb-opp-head",
                div {
                    p { class: "arb-eyebrow", { t(lang, "arbitrage.pe.is_edge") } }
                    div { class: "arb-stat", style: "border: 0; padding: 0;",
                        div { class: "sv {tone}", "{label}" }
                    }
                }
                div { class: "arb-botbar-actions",
                    select {
                        value: "{hours}",
                        onchange: move |e| hours.set(e.value().parse().unwrap_or(168)),
                        option { value: "24", "24h" }
                        option { value: "168", "7d" }
                        option { value: "720", "30d" }
                    }
                    button {
                        class: "arb-btn ghost",
                        disabled: loading,
                        onclick: move |_| summary.restart(),
                        { t(lang, if loading { "arbitrage.pe.loading" } else { "arbitrage.scan.refresh" }) }
                    }
                }
            }
            if !blurb.is_empty() {
                p { class: "arb-opp-sub", "{blurb}" }
            }
            match value.as_ref() {
                None => rsx! {
                    p { class: "arb-opp-sub", { t(lang, if loading { "arbitrage.pe.measuring" } else { "arbitrage.pe.no_summary" }) } }
                },
                Some(v) => {
                    let depth_edge = num_opt(v, "median_depth_edge_bps");
                    rsx! {
                        div { class: "arb-stat-grid",
                            div { class: "arb-stat", title: t(lang, "arbitrage.pe.fillable_tip"),
                                p { class: "sl", { t(lang, "arbitrage.pe.fillable") } }
                                div { class: "sv flat", { format!("{} / {}", str_field(v, "fillable_episodes"), str_field(v, "episodes")) } }
                            }
                            div { class: "arb-stat",
                                p { class: "sl", { t(lang, "arbitrage.pe.markets") } }
                                div { class: "sv flat", { str_field(v, "markets") } }
                            }
                            div { class: "arb-stat", title: t(lang, "arbitrage.pe.touch_tip"),
                                p { class: "sl", { t(lang, "arbitrage.pe.touch") } }
                                div { class: "sv flat", { edge_pct(num_opt(v, "median_touch_edge_bps")) } }
                            }
                            div { class: "arb-stat", title: t(lang, "arbitrage.pe.depth_tip"),
                                p { class: "sl", { t(lang, "arbitrage.pe.depth") } }
                                div { class: if depth_edge.map(|e| e > 0.0).unwrap_or(false) { "sv pos" } else { "sv neg" }, { edge_pct(depth_edge) } }
                            }
                            div { class: "arb-stat", title: t(lang, "arbitrage.pe.size_tip"),
                                p { class: "sl", { t(lang, "arbitrage.pe.size") } }
                                div { class: "sv flat", { tf(lang, "arbitrage.pe.sets", &[("n", format!("{:.0}", num_opt(v, "median_depth_sets").unwrap_or(0.0)))]) } }
                            }
                            div { class: "arb-stat", title: t(lang, "arbitrage.pe.persist_tip"),
                                p { class: "sl", { t(lang, "arbitrage.pe.persist") } }
                                div { class: "sv flat", { tf(lang, "arbitrage.pe.scans", &[("n", format!("{:.1}", num_opt(v, "median_persistence_scans").unwrap_or(0.0)))]) } }
                            }
                            div { class: "arb-stat",
                                p { class: "sl", { t(lang, "arbitrage.pe.longest") } }
                                div { class: "sv flat", { tf(lang, "arbitrage.pe.scans", &[("n", str_field(v, "max_persistence_scans"))]) } }
                            }
                            div { class: "arb-stat", title: t(lang, "arbitrage.pe.profit_tip"),
                                p { class: "sl", { t(lang, "arbitrage.pe.profit") } }
                                div { class: "sv flat", { format!("${:.2}", num_opt(v, "theoretical_profit_usd").unwrap_or(0.0)) } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Non-custodial delegation (custody model D3): the user authorizes the
/// platform's session signer to trade against THEIR OWN deposit wallet. The
/// platform never holds the key or funds, and the granted authority is
/// trade-only - it cannot withdraw. Without it a live bot stays paper, and
/// order signing is still gated service-side until the path is verified.
#[component]
pub(super) fn DelegationCard(lang: Language) -> Element {
    let mut status = use_resource(|| async move {
        fetch("/api/arbitrage/api/v1/polymarket/delegation").await
    });
    let mut wallet = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<String>);

    let current = status.read().as_ref().and_then(|o| o.clone()).unwrap_or(Value::Null);
    let delegated = bool_field(&current, "delegated");
    let armed = delegated && bool_field(&current, "live_enabled") && bool_field(&current, "delegation_verified");
    let deposit_wallet = str_field(&current, "deposit_wallet");
    let signer = str_field(&current, "session_signer");
    let live_enabled = bool_field(&current, "live_enabled");

    let submit = move |_| {
        let trimmed = wallet().trim().to_string();
        let valid = trimmed.len() == 42
            && trimmed.starts_with("0x")
            && trimmed[2..].chars().all(|c| c.is_ascii_hexdigit());
        if !valid {
            error.set(Some(t(lang, "arbitrage.pe.bad_wallet").into()));
            return;
        }
        busy.set(true);
        error.set(None);
        note.set(None);
        let body = serde_json::json!({ "deposit_wallet": trimmed }).to_string();
        spawn(async move {
            match post_json("/api/arbitrage/api/v1/polymarket/delegation", body).await {
                Ok(v) => {
                    let n = str_field(&v, "note");
                    note.set(Some(if n.is_empty() || n == "—" { t(lang, "arbitrage.pe.saved").into() } else { n }));
                    wallet.set(String::new());
                    status.restart();
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    let revoke = move |_| {
        busy.set(true);
        error.set(None);
        spawn(async move {
            if let Err(e) = send_json("DELETE", "/api/arbitrage/api/v1/polymarket/delegation", String::new()).await {
                error.set(Some(e));
            }
            note.set(None);
            status.restart();
            busy.set(false);
        });
    };

    rsx! {
        div { class: "arb-card", style: "margin-bottom: 1rem;",
            div { class: "arb-opp-head",
                div {
                    p { class: "arb-eyebrow", { t(lang, "arbitrage.pe.noncustodial") } }
                    p { class: "arb-opp-sub",
                        if delegated { { t(lang, "arbitrage.pe.delegated_wallet") } code { class: "arb-code", "{deposit_wallet}" } } else { { t(lang, "arbitrage.pe.no_wallet") } }
                    }
                }
                span {
                    class: if armed { "arb-pill" } else { "arb-pill warn" },
                    { t(lang, if armed { "arbitrage.pe.armed" } else if delegated { "arbitrage.pe.delegated_not_armed" } else { "arbitrage.pe.not_set" }) }
                }
            }
            p { class: "arb-opp-sub", { t(lang, "arbitrage.pe.explain") } }
            if !signer.is_empty() && signer != "—" {
                p { class: "arb-opp-sub", { t(lang, "arbitrage.pe.signer") } code { class: "arb-code", "{signer}" } }
            }
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.pe.wallet_label") } }
                    input { value: "{wallet}", placeholder: "0x…", oninput: move |e| wallet.set(e.value()) }
                }
            }
            div { class: "arb-card-actions",
                button { class: "arb-btn", disabled: busy(), onclick: submit,
                    { t(lang, if busy() { "arbitrage.pe.saving" } else if delegated { "arbitrage.pe.update" } else { "arbitrage.pe.delegate" }) }
                }
                if delegated {
                    button { class: "arb-btn ghost", disabled: busy(), onclick: revoke, { t(lang, "arbitrage.pe.revoke") } }
                }
            }
            if delegated && !armed {
                p { class: "arb-opp-sub warn",
                    { t(lang, if live_enabled { "arbitrage.pe.pending_verify" } else { "arbitrage.pe.live_disabled" }) }
                }
            }
            if let Some(n) = note() {
                p { class: "arb-opp-sub", "{n}" }
            }
            if let Some(e) = error() {
                p { class: "arb-opp-sub warn", "{e}" }
            }
        }
    }
}
