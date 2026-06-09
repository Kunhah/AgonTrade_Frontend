//! Fund manager page — asset-manager dashboard for Fund-tier users.
//!
//! Lists the manager's funds, creates a fund, shows managed (client) accounts +
//! aggregate performance, and deploys a VALIDATED strategy across consented
//! accounts. Honest-by-design: only the validated defensive strategies are
//! selectable, deployments default to paper (simulation) mode, and the copy is
//! explicit that this is risk-managed tooling, not a returns promise.
//!
//! Backend: /api/funds/* (see EpochalQuant_Bot/src/api/funds.rs).

#![allow(non_snake_case)]

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

const FUND_CSS: &str = r#"
    .fund-shell { max-width: 1100px; margin: 0 auto; padding: 1.5rem; }
    .fund-card {
        background: rgba(8, 16, 24, 0.75);
        border: 1px solid rgba(255,255,255,0.08);
        border-radius: 14px; padding: 1.2rem 1.4rem; margin-bottom: 1.1rem;
    }
    .fund-h { color: var(--text-light); font-weight: 700; margin: 0 0 0.4rem; }
    .fund-sub { color: var(--text-muted); font-size: 0.86rem; line-height: 1.5; }
    .fund-row { display: flex; gap: 1rem; flex-wrap: wrap; }
    .fund-metric { flex: 1; min-width: 140px; }
    .fund-metric .v { color: var(--text-light); font-size: 1.4rem; font-weight: 800; }
    .fund-metric .l { color: var(--text-muted); font-size: 0.78rem; text-transform: uppercase; }
    .fund-field {
        width: 100%; padding: 0.6rem 0.8rem; background: rgba(4,10,16,0.7);
        border: 1px solid rgba(255,255,255,0.1); color: var(--text-light);
        border-radius: 10px; margin: 0.3rem 0;
    }
    .fund-btn {
        padding: 0.7rem 1.2rem; border-radius: 11px; cursor: pointer; font-weight: 700;
        border: 1px solid rgba(63,207,155,0.65);
        background: linear-gradient(135deg, rgba(63,207,155,0.95), rgba(46,170,125,0.95));
        color: #04140d;
    }
    .fund-btn:disabled { opacity: 0.5; cursor: not-allowed; }
    .fund-tbl { width: 100%; border-collapse: collapse; margin-top: 0.5rem; }
    .fund-tbl th, .fund-tbl td {
        text-align: left; padding: 0.45rem 0.6rem; color: var(--text-light);
        border-bottom: 1px solid rgba(255,255,255,0.06); font-size: 0.86rem;
    }
    .fund-tbl th { color: var(--text-muted); font-weight: 600; }
    .fund-note { color: var(--text-muted); font-size: 0.8rem; line-height: 1.55; margin-top: 0.6rem; }
    .fund-alert { padding: 0.6rem 0.9rem; border-radius: 10px; margin: 0.6rem 0; }
    .fund-alert.err { background: rgba(255,71,87,0.12); color: #ff8b95; }
    .fund-alert.ok  { background: rgba(63,207,155,0.12); color: #7fe3c0; }
"#;

#[derive(Debug, Clone, Deserialize)]
struct Fund {
    fund_id: String,
    name: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    base_fee_bps: i32,
    #[serde(default)]
    perf_fee_bps: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct ManagedAccount {
    managed_account_id: String,
    #[serde(default)]
    alias: Option<String>,
    #[serde(default)]
    status: String,
    /// Allocated AUM (quote currency). rust_decimal serializes as a string.
    #[serde(default)]
    allocation_target_usd: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct FundPerformance {
    #[serde(default)]
    aum_usd: f64,
    #[serde(default)]
    total_pnl_usd: f64,
    #[serde(default)]
    total_mgmt_fee_usd: f64,
    #[serde(default)]
    total_perf_fee_usd: f64,
    #[serde(default)]
    active_clients: i64,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_funds() -> Result<Vec<Fund>, String> {
    grpc_json("GET", "/api/funds", None).await
}

#[component]
pub fn FundManagerPage(lang: Language) -> Element {
    let _language = lang;
    let funds = use_signal(Vec::<Fund>::new);
    let selected = use_signal(|| Option::<String>::None);
    let accounts = use_signal(Vec::<ManagedAccount>::new);
    let perf = use_signal(FundPerformance::default);
    let loading = use_signal(|| true);
    let error = use_signal(|| Option::<String>::None);
    let mut new_name = use_signal(String::new);
    let mut attest = use_signal(|| false);
    // Invite-client form
    let mut invite_client_id = use_signal(String::new);
    let mut invite_alias = use_signal(String::new);
    // Allocated AUM (quote currency, e.g. USDT). Required for by_aum sizing —
    // each deployed bot is capped to this so it never trades the client's whole
    // wallet, only the capital the manager allocated to the fund.
    let mut invite_allocation = use_signal(String::new);
    // Deploy form
    let mut deploy_strategy = use_signal(|| "vol_gated_mean_reversion".to_string());
    let mut deploy_symbol = use_signal(|| "ADAUSDT".to_string());
    // Curated strategy catalog (single source of truth = /api/strategy-library);
    // we offer only the fund-deployable (walk-forward-validated) templates.
    let strategy_library = use_resource(|| async move {
        crate::components::bot_form::fetch_strategy_library()
            .await
            .into_iter()
            .filter(|t| t.fund_deployable)
            .collect::<Vec<_>>()
    });
    let mut deploy_sim = use_signal(|| true);
    let mut notice = use_signal(|| Option::<String>::None);

    // Initial load of the manager's funds.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![funds, loading, error];
            move || {
                to_owned![funds, loading, error];
                loading.set(true);
                spawn_local(async move {
                    match fetch_funds().await {
                        Ok(list) => {
                            funds.set(list);
                            error.set(None);
                        }
                        Err(e) => error.set(Some(e)),
                    }
                    loading.set(false);
                });
            }
        });
    }

    let load_fund_detail = {
        to_owned![accounts, perf, selected, error];
        move |fund_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![accounts, perf, selected, error];
                selected.set(Some(fund_id.clone()));
                spawn_local(async move {
                    if let Ok(a) =
                        grpc_json::<Vec<ManagedAccount>>("GET", &format!("/api/funds/{fund_id}/managed-accounts"), None).await
                    {
                        accounts.set(a);
                    }
                    match grpc_json::<FundPerformance>("GET", &format!("/api/funds/{fund_id}/performance"), None).await {
                        Ok(p) => perf.set(p),
                        Err(e) => error.set(Some(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = fund_id;
        }
    };

    let create_fund = {
        to_owned![funds, new_name, attest, error];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![funds, new_name, attest, error];
                let name = new_name.read().trim().to_string();
                if name.is_empty() {
                    error.set(Some("Fund name is required".into()));
                    return;
                }
                if !*attest.read() {
                    error.set(Some(
                        "You must attest you hold any required adviser/asset-manager license.".into(),
                    ));
                    return;
                }
                spawn_local(async move {
                    let body = serde_json::json!({
                        "name": name,
                        "adviser_attestation": true,
                        "base_fee_bps": 100,
                        "perf_fee_bps": 2000,
                    })
                    .to_string();
                    match grpc_json::<Fund>("POST", "/api/funds", Some(body)).await {
                        Ok(_) => {
                            new_name.set(String::new());
                            if let Ok(list) = fetch_funds().await {
                                funds.set(list);
                            }
                            error.set(None);
                        }
                        Err(e) => error.set(Some(e)),
                    }
                });
            }
        }
    };

    // Invite a client account onto the selected fund.
    let invite_client = {
        to_owned![accounts, selected, invite_client_id, invite_alias, invite_allocation, error, notice];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![accounts, selected, invite_client_id, invite_alias, invite_allocation, error, notice];
                let Some(fund_id) = selected.read().clone() else { return };
                let cid = invite_client_id.read().trim().to_string();
                if cid.is_empty() {
                    error.set(Some("Client user id is required".into()));
                    return;
                }
                let alias = invite_alias.read().trim().to_string();
                let alloc_raw = invite_allocation.read().trim().to_string();
                // Allocation is optional at invite time but must parse if given.
                let alloc: Option<f64> = if alloc_raw.is_empty() {
                    None
                } else {
                    match alloc_raw.parse::<f64>() {
                        Ok(v) if v > 0.0 => Some(v),
                        _ => {
                            error.set(Some("Allocation must be a positive number (USDT)".into()));
                            return;
                        }
                    }
                };
                spawn_local(async move {
                    let body = serde_json::json!({
                        "client_user_id": cid,
                        "alias": if alias.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(alias) },
                        "allocation_target_usd": alloc,
                    })
                    .to_string();
                    match grpc_json::<ManagedAccount>(
                        "POST",
                        &format!("/api/funds/{fund_id}/managed-accounts"),
                        Some(body),
                    )
                    .await
                    {
                        Ok(_) => {
                            invite_client_id.set(String::new());
                            invite_alias.set(String::new());
                            invite_allocation.set(String::new());
                            notice.set(Some("Client invited. They must connect a trade-only key and grant consent before deployment.".into()));
                            error.set(None);
                            if let Ok(a) = grpc_json::<Vec<ManagedAccount>>(
                                "GET",
                                &format!("/api/funds/{fund_id}/managed-accounts"),
                                None,
                            )
                            .await
                            {
                                accounts.set(a);
                            }
                        }
                        Err(e) => error.set(Some(e)),
                    }
                });
            }
        }
    };

    // Deploy the chosen validated strategy to all active+consented accounts.
    let deploy = {
        to_owned![accounts, selected, deploy_strategy, deploy_symbol, deploy_sim, error, notice];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![accounts, selected, deploy_strategy, deploy_symbol, deploy_sim, error, notice];
                let Some(fund_id) = selected.read().clone() else { return };
                // Only active+consented accounts are deployable.
                let targets: Vec<String> = accounts
                    .read()
                    .iter()
                    .filter(|a| a.status == "active")
                    .map(|a| a.managed_account_id.clone())
                    .collect();
                if targets.is_empty() {
                    error.set(Some("No active, consented accounts to deploy to.".into()));
                    return;
                }
                let strat = deploy_strategy.read().clone();
                let symbol = deploy_symbol.read().trim().to_uppercase();
                let sim = *deploy_sim.read();
                spawn_local(async move {
                    let body = serde_json::json!({
                        "strategy_kind": strat,
                        "symbol": symbol,
                        "simulation_mode": sim,
                        "target_account_ids": targets,
                    })
                    .to_string();
                    match grpc_json::<serde_json::Value>(
                        "POST",
                        &format!("/api/funds/{fund_id}/deployments"),
                        Some(body),
                    )
                    .await
                    {
                        Ok(v) => {
                            let created = v.get("bots_created").and_then(|c| c.as_array()).map(|a| a.len()).unwrap_or(0);
                            let failed = v.get("bots_failed").and_then(|c| c.as_array()).map(|a| a.len()).unwrap_or(0);
                            notice.set(Some(format!(
                                "Deployed: {created} bot(s) created, {failed} failed{}.",
                                if sim { " (paper mode)" } else { " (LIVE)" }
                            )));
                            error.set(None);
                        }
                        Err(e) => error.set(Some(e)),
                    }
                });
            }
        }
    };

    rsx! {
        style { "{FUND_CSS}" }
        main { class: "fund-shell",
            h1 { class: "fund-h", "Asset-Manager Console" }
            p { class: "fund-sub",
                "Deploy validated, risk-managed strategies across your clients' own exchange "
                "accounts — they keep custody, you operate. We do not promise returns; these are "
                "drawdown-managed strategies validated out-of-sample."
            }

            if let Some(e) = error.read().clone() {
                div { class: "fund-alert err", "{e}" }
            }
            if let Some(n) = notice.read().clone() {
                div { class: "fund-alert ok", "{n}" }
            }

            // ── Create fund ────────────────────────────────────────────────
            div { class: "fund-card",
                h2 { class: "fund-h", "Create a fund" }
                input {
                    class: "fund-field",
                    r#type: "text",
                    placeholder: "Fund name",
                    value: "{new_name}",
                    oninput: move |e| new_name.set(e.value()),
                }
                label { class: "fund-sub", style: "display:flex; gap:0.5rem; align-items:center; margin:0.4rem 0;",
                    input {
                        r#type: "checkbox",
                        checked: "{attest}",
                        onchange: move |e| attest.set(e.checked()),
                    }
                    "I attest that I hold any investment-adviser / asset-manager license required "
                    "in my jurisdiction. I am the principal; EpochalQuant provides tooling only."
                }
                button { class: "fund-btn", onclick: create_fund, "Create fund" }
                p { class: "fund-note",
                    "Default fees: 1% annual management + 20% performance (high-water-mark). "
                    "Clients connect their OWN trade-only API key (withdrawals disabled) and grant "
                    "explicit, revocable consent before any trading."
                }
            }

            // ── Fund list ──────────────────────────────────────────────────
            div { class: "fund-card",
                h2 { class: "fund-h", "Your funds" }
                if *loading.read() {
                    p { class: "fund-sub", "Loading…" }
                } else if funds.read().is_empty() {
                    p { class: "fund-sub", "No funds yet. Create one above." }
                } else {
                    table { class: "fund-tbl",
                        thead { tr { th { "Name" } th { "Status" } th { "Mgmt" } th { "Perf" } th { "" } } }
                        tbody {
                            for f in funds.read().iter().cloned() {
                                {
                                    let fid = f.fund_id.clone();
                                    let open = load_fund_detail.clone();
                                    rsx! {
                                        tr {
                                            td { "{f.name}" }
                                            td { "{f.status}" }
                                            td { "{f.base_fee_bps as f64 / 100.0}%" }
                                            td { "{f.perf_fee_bps as f64 / 100.0}%" }
                                            td {
                                                button {
                                                    class: "fund-btn",
                                                    onclick: move |_| open(fid.clone()),
                                                    "Open"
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

            // ── Selected fund detail ───────────────────────────────────────
            if selected.read().is_some() {
                div { class: "fund-card",
                    h2 { class: "fund-h", "Performance" }
                    div { class: "fund-row",
                        div { class: "fund-metric",
                            div { class: "v", "${perf.read().aum_usd:.0}" } div { class: "l", "AUM" }
                        }
                        div { class: "fund-metric",
                            div { class: "v", "${perf.read().total_pnl_usd:.0}" } div { class: "l", "Total P&L" }
                        }
                        div { class: "fund-metric",
                            div { class: "v", "{perf.read().active_clients}" } div { class: "l", "Clients" }
                        }
                        div { class: "fund-metric",
                            div { class: "v", "${(perf.read().total_mgmt_fee_usd + perf.read().total_perf_fee_usd):.0}" }
                            div { class: "l", "Fees accrued" }
                        }
                    }
                }
                div { class: "fund-card",
                    h2 { class: "fund-h", "Managed accounts" }
                    if accounts.read().is_empty() {
                        p { class: "fund-sub", "No client accounts yet. Invite clients to connect a trade-only key." }
                    } else {
                        table { class: "fund-tbl",
                            thead { tr { th { "Client / alias" } th { "Status" } th { "Allocated AUM" } } }
                            tbody {
                                for a in accounts.read().iter().cloned() {
                                    tr {
                                        td { "{a.alias.clone().unwrap_or_else(|| a.managed_account_id.clone())}" }
                                        td { "{a.status}" }
                                        td {
                                            {
                                                let alloc = a.allocation_target_usd.clone().unwrap_or_default();
                                                let shown = if alloc.is_empty() || alloc == "0" {
                                                    "—".to_string()
                                                } else {
                                                    format!("{alloc} USDT")
                                                };
                                                rsx! { "{shown}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // Invite a client account.
                    h3 { class: "fund-h", style: "font-size:1rem; margin-top:1rem;", "Invite a client" }
                    input {
                        class: "fund-field",
                        r#type: "text",
                        placeholder: "Client user id (UUID)",
                        value: "{invite_client_id}",
                        oninput: move |e| invite_client_id.set(e.value()),
                    }
                    input {
                        class: "fund-field",
                        r#type: "text",
                        placeholder: "Alias (optional)",
                        value: "{invite_alias}",
                        oninput: move |e| invite_alias.set(e.value()),
                    }
                    input {
                        class: "fund-field",
                        r#type: "number",
                        min: "0",
                        step: "any",
                        placeholder: "Allocated AUM in USDT (e.g. 20000) — caps each bot's sizing",
                        value: "{invite_allocation}",
                        oninput: move |e| invite_allocation.set(e.value()),
                    }
                    button { class: "fund-btn", onclick: invite_client, "Invite client" }
                }

                // ── Deploy a validated strategy ────────────────────────────
                div { class: "fund-card",
                    h2 { class: "fund-h", "Deploy strategy" }
                    p { class: "fund-sub",
                        "Only validated, risk-managed strategies can be deployed. Runs on every "
                        "ACTIVE (consented) client account. Starts in paper mode by default."
                    }
                    match strategy_library.read().as_ref() {
                        Some(list) if !list.is_empty() => {
                            let sel = deploy_strategy.read().clone();
                            let chosen = list.iter().find(|t| t.id == sel).cloned();
                            rsx! {
                                select {
                                    class: "fund-field",
                                    value: "{deploy_strategy}",
                                    onchange: move |e| deploy_strategy.set(e.value()),
                                    for tpl in list.iter().cloned() {
                                        option { key: "{tpl.id}", value: "{tpl.id}", "{tpl.name}  ·  {tpl.category}" }
                                    }
                                }
                                if let Some(t) = chosen {
                                    p { class: "fund-sub", style: "margin:0.3rem 0 0;", "{t.summary}" }
                                    p { class: "fund-sub", style: "margin:0.2rem 0 0; font-style:italic;", "Heads-up: {t.honest_caveat}" }
                                }
                            }
                        }
                        _ => rsx! {
                            // Fallback if the catalog can't load: the two stable fund kinds.
                            select {
                                class: "fund-field",
                                value: "{deploy_strategy}",
                                onchange: move |e| deploy_strategy.set(e.value()),
                                option { value: "vol_gated_mean_reversion", "Defensive — choppy & high-volatility" }
                                option { value: "regime_defensive", "All-weather defensive — bull up / cash in bear" }
                            }
                        }
                    }
                    input {
                        class: "fund-field",
                        r#type: "text",
                        placeholder: "Symbol (e.g. ADAUSDT)",
                        value: "{deploy_symbol}",
                        oninput: move |e| deploy_symbol.set(e.value()),
                    }
                    label { class: "fund-sub", style: "display:flex; gap:0.5rem; align-items:center; margin:0.4rem 0;",
                        input {
                            r#type: "checkbox",
                            checked: "{deploy_sim}",
                            onchange: move |e| deploy_sim.set(e.checked()),
                        }
                        "Paper mode (simulate — uncheck only when you've reviewed and intend to trade live client funds)"
                    }
                    button { class: "fund-btn", onclick: deploy, "Deploy to consented accounts" }
                    p { class: "fund-note",
                        "We do not promise returns. These strategies are validated to reduce "
                        "drawdown vs. holding; they lag in strong bull markets. Clients keep custody "
                        "of their funds at all times."
                    }
                }
            }
        }
    }
}
