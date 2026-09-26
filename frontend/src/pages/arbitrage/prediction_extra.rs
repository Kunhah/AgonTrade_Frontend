//! Prediction tab additions ported from the source dashboard: the Phase-0 edge
//! verdict over the recorded scanner feed, and non-custodial Polymarket
//! delegation setup.

use super::*;

/// `(label, tone, blurb)` for a verdict code from `/prediction/edge-summary`.
fn verdict(code: &str) -> (&'static str, &'static str, &'static str) {
    match code {
        "no_fillable_edge" => (
            "No fillable edge",
            "neg",
            "Opportunities appear, but none clear the fee at real size AND persist long enough to actually fill both legs. Not worth arming.",
        ),
        "marginal" => (
            "Marginal",
            "warn",
            "A few opportunities are genuinely fillable, but they're rare. Live execution might not clear its operational risk - watch a longer window.",
        ),
        "edge_present" => (
            "Edge present",
            "pos",
            "Fillable, fee-clearing arbs recur often enough to be worth pursuing. This is the green light to verify the signing path and consider live.",
        ),
        _ => (
            "No data yet",
            "flat",
            "The scanner hasn't recorded anything in this window. Enable it on the service (POLYMARKET_SCANNER_ENABLED) and let it run.",
        ),
    }
}

fn edge_pct(v: Option<f64>) -> String {
    v.map(|bps| format!("{:.2}%", bps / 100.0)).unwrap_or_else(|| "—".into())
}

/// "Is there an edge?" - aggregated over the recorded scanner feed: how many
/// distinct opportunities cleared the depth edge and stood long enough to work
/// both legs, and what a real-sized fill would have earned.
#[component]
pub(super) fn EdgeVerdict() -> Element {
    let mut hours = use_signal(|| 168u32);
    let mut summary = use_resource(move || {
        let h = hours();
        async move { fetch(&format!("/api/arbitrage/api/v1/prediction/edge-summary?hours={h}")).await }
    });
    let loading = summary.read().is_none();
    let value = summary.read().as_ref().and_then(|o| o.clone());
    let (label, tone, blurb) = value
        .as_ref()
        .map(|v| verdict(&str_field(v, "verdict")))
        .unwrap_or(("—", "flat", ""));

    rsx! {
        div { class: "arb-card", style: "margin-bottom: 1rem;",
            div { class: "arb-opp-head",
                div {
                    p { class: "arb-eyebrow", "Is there an edge?" }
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
                        if loading { "Loading…" } else { "Refresh" }
                    }
                }
            }
            if !blurb.is_empty() {
                p { class: "arb-opp-sub", "{blurb}" }
            }
            match value.as_ref() {
                None => rsx! {
                    p { class: "arb-opp-sub", if loading { "Measuring…" } else { "No summary loaded - the prediction service may be unreachable." } }
                },
                Some(v) => {
                    let depth_edge = num_opt(v, "median_depth_edge_bps");
                    rsx! {
                        div { class: "arb-stat-grid",
                            div { class: "arb-stat", title: "Distinct arbs that cleared the depth edge AND stood for ≥2 scans (long enough to work both legs).",
                                p { class: "sl", "Fillable episodes" }
                                div { class: "sv flat", { format!("{} / {}", str_field(v, "fillable_episodes"), str_field(v, "episodes")) } }
                            }
                            div { class: "arb-stat",
                                p { class: "sl", "Markets seen" }
                                div { class: "sv flat", { str_field(v, "markets") } }
                            }
                            div { class: "arb-stat", title: "Edge on the first share - the optimistic number the detector fires on.",
                                p { class: "sl", "Median touch edge" }
                                div { class: "sv flat", { edge_pct(num_opt(v, "median_touch_edge_bps")) } }
                            }
                            div { class: "arb-stat", title: "Edge on a real-sized fill after walking the book. The honest number.",
                                p { class: "sl", "Median depth edge" }
                                div { class: if depth_edge.map(|e| e > 0.0).unwrap_or(false) { "sv pos" } else { "sv neg" }, { edge_pct(depth_edge) } }
                            }
                            div { class: "arb-stat", title: "Complete sets you could actually buy before the marginal set crosses $1.",
                                p { class: "sl", "Median fillable size" }
                                div { class: "sv flat", { format!("{:.0} sets", num_opt(v, "median_depth_sets").unwrap_or(0.0)) } }
                            }
                            div { class: "arb-stat", title: "How many consecutive 30s scans a typical opportunity survives. 1 = a flicker you can't fill.",
                                p { class: "sl", "Median persistence" }
                                div { class: "sv flat", { format!("{:.1} scans", num_opt(v, "median_persistence_scans").unwrap_or(0.0)) } }
                            }
                            div { class: "arb-stat",
                                p { class: "sl", "Longest persistence" }
                                div { class: "sv flat", { format!("{} scans", str_field(v, "max_persistence_scans")) } }
                            }
                            div { class: "arb-stat", title: "Sum of best est. profit across fillable episodes. A ceiling, not a forecast - it assumes perfect fills and ignores the naked-leg risk of racing two orders.",
                                p { class: "sl", "Theoretical profit" }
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
pub(super) fn DelegationCard() -> Element {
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
            error.set(Some("Enter a valid 0x… deposit wallet address (40 hex chars).".into()));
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
                    note.set(Some(if n.is_empty() || n == "—" { "Delegation saved.".into() } else { n }));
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
                    p { class: "arb-eyebrow", "Non-custodial setup" }
                    p { class: "arb-opp-sub",
                        if delegated { "Delegated wallet " code { class: "arb-code", "{deposit_wallet}" } } else { "No deposit wallet delegated yet." }
                    }
                }
                span {
                    class: if armed { "arb-pill" } else { "arb-pill warn" },
                    if armed { "ARMED" } else if delegated { "DELEGATED · not yet armed" } else { "NOT SET" }
                }
            }
            p { class: "arb-opp-sub", "Authorize the platform to trade against your own Polymarket deposit wallet. The granted authority is trade-only - it cannot withdraw your funds, and the platform never holds your key. A live bot uses this to trade your wallet; without it, your live bots stay paper." }
            if !signer.is_empty() && signer != "—" {
                p { class: "arb-opp-sub", "Session signer to authorize on-chain (trade-only): " code { class: "arb-code", "{signer}" } }
            }
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { "Your deposit wallet (0x…)" }
                    input { value: "{wallet}", placeholder: "0x…", oninput: move |e| wallet.set(e.value()) }
                }
            }
            div { class: "arb-card-actions",
                button { class: "arb-btn", disabled: busy(), onclick: submit,
                    if busy() { "Saving…" } else if delegated { "Update" } else { "Delegate" }
                }
                if delegated {
                    button { class: "arb-btn ghost", disabled: busy(), onclick: revoke, "Revoke" }
                }
            }
            if delegated && !armed {
                p { class: "arb-opp-sub warn",
                    if live_enabled {
                        "Signing path pending verification on the service - orders stay paper until it's confirmed."
                    } else {
                        "Live execution is disabled on the service - this delegation records your wallet but won't trade yet."
                    }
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
