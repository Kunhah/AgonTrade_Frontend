//! Fund manager page — asset-manager dashboard for Fund-tier users.
//!
//! Lists the manager's funds, creates a fund, shows managed (client) accounts +
//! aggregate performance, and deploys a VALIDATED strategy across consented
//! accounts. Honest-by-design: only the validated defensive strategies are
//! selectable, deployments default to paper (simulation) mode, and the copy is
//! explicit that this is risk-managed tooling, not a returns promise.
//!
//! Backend: /api/funds/* (see AgonTrade_Bot/src/api/funds.rs).

#![allow(non_snake_case)]

use dioxus::prelude::*;
use dioxus_router::Link;
use serde::Deserialize;

use crate::app::Route;
use crate::i18n::{t, Language};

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
        border: 1px solid rgba(0, 178, 252, 0.65);
        background: linear-gradient(135deg, rgba(0, 178, 252, 0.95), rgba(46,170,125,0.95));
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
    .fund-alert.ok  { background: rgba(63, 207, 155,0.12); color: #7fe3c0; }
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
    /// Set once the client has granted trade-only consent. Until then the
    /// account cannot be activated (backend rejects activate without consent).
    #[serde(default)]
    consent_granted_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Deployment {
    #[serde(default)]
    strategy_kind: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    per_account_sizing: String,
    #[serde(default)]
    target_account_ids: Vec<String>,
    #[serde(default)]
    created_at: String,
}

/// Minimal view of the signed-in user — we only need the tier to gate the page.
/// Unknown fields from /api/users/me are ignored.
#[derive(Debug, Clone, Deserialize)]
struct CurrentUser {
    #[serde(default)]
    tier: i32,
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

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user() -> Result<CurrentUser, String> {
    grpc_json("GET", "/api/users/me", None).await
}

#[component]
pub fn FundManagerPage(lang: Language) -> Element {
    // Access gate: resolved tier (None = still checking), and whether the lookup
    // has completed at least once (so we can distinguish "loading" from "denied").
    let me = use_signal(|| Option::<CurrentUser>::None);
    let me_loaded = use_signal(|| false);
    let funds = use_signal(Vec::<Fund>::new);
    let selected = use_signal(|| Option::<String>::None);
    let accounts = use_signal(Vec::<ManagedAccount>::new);
    let deployments = use_signal(Vec::<Deployment>::new);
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
    let mut deploy_strategy = use_signal(String::new);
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

    // Resolve the signed-in user's tier so we can gate the page to Fund/Enterprise.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![me, me_loaded];
            move || {
                to_owned![me, me_loaded];
                spawn_local(async move {
                    if let Ok(u) = fetch_current_user().await {
                        me.set(Some(u));
                    }
                    me_loaded.set(true);
                });
            }
        });
    }

    // ── Access gate (Fund tier 5 + Enterprise tier 6+ only) ────────────────
    // Mirrors the backend require_fund_tier guard in AgonTrade_Bot. We render
    // the gate (not the console) until the tier check resolves so the management
    // tooling never flashes for ineligible users.
    let tier = me.read().as_ref().map(|u| u.tier);
    let allowed = tier.map(|t| t >= 5).unwrap_or(false);
    if !allowed {
        let checked = *me_loaded.read();
        return rsx! {
            style { "{FUND_CSS}" }
            // The `main` landmark is owned by AppShell (app.rs), which renders it once
            // around the router Outlet and uses it as the skip-link target. A second
            // `main` here would nest the element (invalid HTML) and give the document
            // two `main` landmarks. This keeps the layout, drops the duplicate role.
            div { class: "fund-shell",
                div { class: "fund-card", style: "text-align:center; padding:2.5rem 1.4rem;",
                    if !checked {
                        p { class: "fund-sub", { t(lang, "fund_manager.gate_checking") } }
                    } else {
                        h1 { class: "fund-h", { t(lang, "fund_manager.gate_title") } }
                        p { class: "fund-sub", style: "max-width:560px; margin:0.6rem auto 1.2rem;",
                            { t(lang, "fund_manager.gate_body") }
                        }
                        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                        // Link {
                            // class: "fund-btn",
                            // to: Route::PricingRoute { lang },
                            // { t(lang, "fund_manager.gate_cta") }
                        // }
                    }
                }
            }
        };
    }

    let load_fund_detail = {
        to_owned![accounts, deployments, perf, selected, error, notice];
        move |fund_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![accounts, deployments, perf, selected, error, notice];
                selected.set(Some(fund_id.clone()));
                notice.set(None);
                error.set(None);
                spawn_local(async move {
                    if let Ok(a) =
                        grpc_json::<Vec<ManagedAccount>>("GET", &format!("/api/funds/{fund_id}/managed-accounts"), None).await
                    {
                        accounts.set(a);
                    }
                    if let Ok(d) =
                        grpc_json::<Vec<Deployment>>("GET", &format!("/api/funds/{fund_id}/deployments"), None).await
                    {
                        deployments.set(d);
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
                    error.set(Some(t(lang, "fund_manager.err_fund_name_required").into()));
                    return;
                }
                if !*attest.read() {
                    error.set(Some(
                        t(lang, "fund_manager.err_attest_required").into(),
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
                    error.set(Some(t(lang, "fund_manager.err_client_id_required").into()));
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
                            error.set(Some(t(lang, "fund_manager.err_allocation_positive").into()));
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
                            notice.set(Some(t(lang, "fund_manager.notice_client_invited").into()));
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

    // Activate a consented client account so it becomes deployable. The backend
    // rejects this if the client has not yet granted trade-only consent.
    let activate_account = {
        to_owned![accounts, perf, selected, error, notice];
        move |managed_account_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![accounts, perf, selected, error, notice];
                let Some(fund_id) = selected.read().clone() else { return };
                spawn_local(async move {
                    match grpc_json::<ManagedAccount>(
                        "POST",
                        &format!("/api/funds/{fund_id}/managed-accounts/{managed_account_id}/activate"),
                        None,
                    )
                    .await
                    {
                        Ok(_) => {
                            notice.set(Some(t(lang, "fund_manager.notice_account_activated").into()));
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
                            if let Ok(p) = grpc_json::<FundPerformance>(
                                "GET",
                                &format!("/api/funds/{fund_id}/performance"),
                                None,
                            )
                            .await
                            {
                                perf.set(p);
                            }
                        }
                        Err(e) => error.set(Some(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = managed_account_id;
        }
    };

    // Revoke a managed account — stops trading and removes it from deployments.
    // Either the manager or the client may revoke (backend enforces).
    let revoke_account = {
        to_owned![accounts, perf, selected, error, notice];
        move |managed_account_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                to_owned![accounts, perf, selected, error, notice];
                let Some(fund_id) = selected.read().clone() else { return };
                spawn_local(async move {
                    match grpc_json::<ManagedAccount>(
                        "DELETE",
                        &format!("/api/managed-accounts/{managed_account_id}"),
                        None,
                    )
                    .await
                    {
                        Ok(_) => {
                            notice.set(Some(t(lang, "fund_manager.notice_account_revoked").into()));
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
                            if let Ok(p) = grpc_json::<FundPerformance>(
                                "GET",
                                &format!("/api/funds/{fund_id}/performance"),
                                None,
                            )
                            .await
                            {
                                perf.set(p);
                            }
                        }
                        Err(e) => error.set(Some(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = managed_account_id;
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
                    error.set(Some(t(lang, "fund_manager.err_no_active_accounts").into()));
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
                                "{} {} {} {} {}{}.",
                                t(lang, "fund_manager.notice_deployed_prefix"),
                                created,
                                t(lang, "fund_manager.notice_deployed_created"),
                                failed,
                                t(lang, "fund_manager.notice_deployed_failed"),
                                if sim {
                                    format!(" {}", t(lang, "fund_manager.notice_deployed_paper"))
                                } else {
                                    format!(" {}", t(lang, "fund_manager.notice_deployed_live"))
                                }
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
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { class: "fund-shell",
            h1 { class: "fund-h", { t(lang, "fund_manager.title") } }
            p { class: "fund-sub",
                { t(lang, "fund_manager.intro") }
            }

            if let Some(e) = error.read().clone() {
                div { class: "fund-alert err", "{e}" }
            }
            if let Some(n) = notice.read().clone() {
                div { class: "fund-alert ok", "{n}" }
            }

            // ── Create fund ────────────────────────────────────────────────
            div { class: "fund-card",
                h2 { class: "fund-h", { t(lang, "fund_manager.create_fund") } }
                input {
                    class: "fund-field",
                    r#type: "text",
                    placeholder: t(lang, "fund_manager.ph_fund_name"),
                    value: "{new_name}",
                    oninput: move |e| new_name.set(e.value()),
                }
                label { class: "fund-sub", style: "display:flex; gap:0.5rem; align-items:center; margin:0.4rem 0;",
                    input {
                        r#type: "checkbox",
                        checked: "{attest}",
                        onchange: move |e| attest.set(e.checked()),
                    }
                    { t(lang, "fund_manager.attest_label") }
                }
                button { class: "fund-btn", onclick: create_fund, { t(lang, "fund_manager.create_fund") } }
                p { class: "fund-note",
                    { t(lang, "fund_manager.create_fund_note") }
                }
            }

            // ── Fund list ──────────────────────────────────────────────────
            div { class: "fund-card",
                h2 { class: "fund-h", { t(lang, "fund_manager.your_funds") } }
                if *loading.read() {
                    p { class: "fund-sub", { t(lang, "fund_manager.loading") } }
                } else if funds.read().is_empty() {
                    p { class: "fund-sub", { t(lang, "fund_manager.no_funds") } }
                } else {
                    table { class: "fund-tbl",
                        thead { tr { th { { t(lang, "fund_manager.th_name") } } th { { t(lang, "fund_manager.th_status") } } th { { t(lang, "fund_manager.th_mgmt") } } th { { t(lang, "fund_manager.th_perf") } } th { "" } } }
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
                                                    { t(lang, "fund_manager.open") }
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
                    h2 { class: "fund-h", { t(lang, "fund_manager.performance") } }
                    div { class: "fund-row",
                        div { class: "fund-metric",
                            div { class: "v", "${perf.read().aum_usd:.0}" } div { class: "l", { t(lang, "fund_manager.metric_aum") } }
                        }
                        div { class: "fund-metric",
                            div { class: "v", "${perf.read().total_pnl_usd:.0}" } div { class: "l", { t(lang, "fund_manager.metric_total_pnl") } }
                        }
                        div { class: "fund-metric",
                            div { class: "v", "{perf.read().active_clients}" } div { class: "l", { t(lang, "fund_manager.metric_clients") } }
                        }
                        div { class: "fund-metric",
                            div { class: "v", "${(perf.read().total_mgmt_fee_usd + perf.read().total_perf_fee_usd):.0}" }
                            div { class: "l", { t(lang, "fund_manager.metric_fees_accrued") } }
                        }
                    }
                }
                div { class: "fund-card",
                    h2 { class: "fund-h", { t(lang, "fund_manager.managed_accounts") } }
                    if accounts.read().is_empty() {
                        p { class: "fund-sub", { t(lang, "fund_manager.no_accounts") } }
                    } else {
                        table { class: "fund-tbl",
                            thead { tr {
                                th { { t(lang, "fund_manager.th_client_alias") } }
                                th { { t(lang, "fund_manager.th_status") } }
                                th { { t(lang, "fund_manager.th_allocated_aum") } }
                                th { { t(lang, "fund_manager.th_actions") } }
                            } }
                            tbody {
                                for a in accounts.read().iter().cloned() {
                                    {
                                        let act = activate_account.clone();
                                        let rev = revoke_account.clone();
                                        let aid_act = a.managed_account_id.clone();
                                        let aid_rev = a.managed_account_id.clone();
                                        let is_active = a.status == "active";
                                        let is_revoked = a.status == "revoked";
                                        let consented = a.consent_granted_at.is_some();
                                        let fund_for_links = selected.read().clone().unwrap_or_default();
                                        let aid_stmt = a.managed_account_id.clone();
                                        let alloc = a.allocation_target_usd.clone().unwrap_or_default();
                                        let alloc_shown = if alloc.is_empty() || alloc == "0" {
                                            "—".to_string()
                                        } else {
                                            format!("{alloc} USDT")
                                        };
                                        rsx! {
                                            tr {
                                                td { "{a.alias.clone().unwrap_or_else(|| a.managed_account_id.clone())}" }
                                                td { "{a.status}" }
                                                td { "{alloc_shown}" }
                                                td {
                                                    if is_revoked {
                                                        span { class: "fund-sub", "—" }
                                                    } else {
                                                        if !is_active && consented {
                                                            button {
                                                                class: "fund-btn",
                                                                style: "padding:0.35rem 0.7rem; font-size:0.8rem;",
                                                                onclick: move |_| act(aid_act.clone()),
                                                                { t(lang, "fund_manager.activate") }
                                                            }
                                                        } else if !is_active {
                                                            span { class: "fund-sub", { t(lang, "fund_manager.awaiting_consent") } }
                                                        }
                                                        button {
                                                            class: "fund-btn",
                                                            style: "padding:0.35rem 0.7rem; font-size:0.8rem; margin-left:0.4rem; background:rgba(255,71,87,0.15); border-color:rgba(255,71,87,0.5); color:#ff8b95;",
                                                            onclick: move |_| rev(aid_rev.clone()),
                                                            { t(lang, "fund_manager.revoke") }
                                                        }
                                                    }
                                                    // Investor statement: printable HTML + CSV ledger,
                                                    // fee accrual and platform-ladder preview included.
                                                    a {
                                                        class: "fund-btn",
                                                        style: "padding:0.35rem 0.7rem; font-size:0.8rem; margin-left:0.4rem; text-decoration:none;",
                                                        href: "/api/funds/{fund_for_links}/accounts/{aid_stmt}/statement?format=html",
                                                        target: "_blank",
                                                        "Statement"
                                                    }
                                                    a {
                                                        class: "fund-btn",
                                                        style: "padding:0.35rem 0.7rem; font-size:0.8rem; margin-left:0.4rem; text-decoration:none;",
                                                        href: "/api/funds/{fund_for_links}/accounts/{aid_stmt}/statement?format=csv",
                                                        target: "_blank",
                                                        "CSV"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // Invite a client account.
                    h3 { class: "fund-h", style: "font-size:1rem; margin-top:1rem;", { t(lang, "fund_manager.invite_client") } }
                    input {
                        class: "fund-field",
                        r#type: "text",
                        placeholder: t(lang, "fund_manager.ph_client_id"),
                        value: "{invite_client_id}",
                        oninput: move |e| invite_client_id.set(e.value()),
                    }
                    input {
                        class: "fund-field",
                        r#type: "text",
                        placeholder: t(lang, "fund_manager.ph_alias"),
                        value: "{invite_alias}",
                        oninput: move |e| invite_alias.set(e.value()),
                    }
                    input {
                        class: "fund-field",
                        r#type: "number",
                        min: "0",
                        step: "any",
                        placeholder: t(lang, "fund_manager.ph_allocation"),
                        value: "{invite_allocation}",
                        oninput: move |e| invite_allocation.set(e.value()),
                    }
                    button { class: "fund-btn", onclick: invite_client, { t(lang, "fund_manager.invite_client") } }
                }

                // ── Deploy a validated strategy ────────────────────────────
                div { class: "fund-card",
                    h2 { class: "fund-h", { t(lang, "fund_manager.deploy_strategy") } }
                    p { class: "fund-sub",
                        { t(lang, "fund_manager.deploy_intro") }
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
                                    option { value: "", disabled: true, "Choose a validated strategy" }
                                    for tpl in list.iter().cloned() {
                                        option { key: "{tpl.id}", value: "{tpl.id}", "{tpl.name}  ·  {tpl.category}" }
                                    }
                                }
                                if let Some(t) = chosen {
                                    p { class: "fund-sub", style: "margin:0.3rem 0 0;", "{t.summary}" }
                                    p { class: "fund-sub", style: "margin:0.2rem 0 0; font-style:italic;",
                                        { format!("{} {}", crate::i18n::t(lang, "fund_manager.heads_up"), t.honest_caveat) }
                                    }
                                }
                            }
                        }
                        _ => rsx! {
                            // Fail closed when the validated catalog cannot load.
                            select {
                                class: "fund-field",
                                value: "{deploy_strategy}",
                                disabled: true,
                                option { value: "", "Validated strategies unavailable" }
                            }
                        }
                    }
                    input {
                        class: "fund-field",
                        r#type: "text",
                        placeholder: t(lang, "fund_manager.ph_symbol"),
                        value: "{deploy_symbol}",
                        oninput: move |e| deploy_symbol.set(e.value()),
                    }
                    label { class: "fund-sub", style: "display:flex; gap:0.5rem; align-items:center; margin:0.4rem 0;",
                        input {
                            r#type: "checkbox",
                            checked: "{deploy_sim}",
                            onchange: move |e| deploy_sim.set(e.checked()),
                        }
                        { t(lang, "fund_manager.paper_mode_label") }
                    }
                    button {
                        class: "fund-btn",
                        disabled: strategy_library.read().as_ref().map_or(true, |list| list.is_empty()) || deploy_strategy.read().is_empty(),
                        onclick: deploy,
                        { t(lang, "fund_manager.deploy_btn") }
                    }
                    p { class: "fund-note",
                        { t(lang, "fund_manager.deploy_note") }
                    }
                }

                // ── Deployment history ─────────────────────────────────────
                div { class: "fund-card",
                    h2 { class: "fund-h", { t(lang, "fund_manager.deployments") } }
                    if deployments.read().is_empty() {
                        p { class: "fund-sub", { t(lang, "fund_manager.no_deployments") } }
                    } else {
                        table { class: "fund-tbl",
                            thead { tr {
                                th { { t(lang, "fund_manager.th_strategy") } }
                                th { { t(lang, "fund_manager.th_status") } }
                                th { { t(lang, "fund_manager.th_accounts") } }
                                th { { t(lang, "fund_manager.th_sizing") } }
                                th { { t(lang, "fund_manager.th_created") } }
                            } }
                            tbody {
                                for d in deployments.read().iter().cloned() {
                                    tr {
                                        td { "{d.strategy_kind}" }
                                        td { "{d.status}" }
                                        td { "{d.target_account_ids.len()}" }
                                        td { "{d.per_account_sizing}" }
                                        td { "{d.created_at.chars().take(10).collect::<String>()}" }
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
