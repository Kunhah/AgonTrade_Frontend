//! Automation hub page.
//!
//! One place for the self-serve growth + automation features that don't have a
//! natural home elsewhere:
//!   * the free Pro trial banner (only for eligible free accounts),
//!   * event-based triggers (create / list / delete),
//!   * TradingView / webhook trade alerts (create token / list / revoke),
//!   * volume-overage settings.
//!
//! Each gated section reads `/api/features` and renders either the working UI
//! or a locked card with an upgrade prompt — the tier gate is expressed by the
//! backend, never hardcoded here.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::json;

use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

// ─────────────────────────── shared feature-gate model ────────────────────────

#[derive(Debug, Clone, Default, Deserialize)]
struct FeatureFlag {
    #[serde(default)]
    available: bool,
    #[serde(default)]
    required_tier: String,
    #[serde(default)]
    label: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct FeaturesResponse {
    #[serde(default)]
    tier: String,
    #[serde(default)]
    features: std::collections::HashMap<String, FeatureFlag>,
}

impl FeaturesResponse {
    fn flag(&self, key: &str) -> FeatureFlag {
        self.features.get(key).cloned().unwrap_or_default()
    }
}

// ──────────────────────────────── data models ─────────────────────────────────

#[derive(Debug, Clone, Default, Deserialize)]
struct TrialStatus {
    #[serde(default)]
    eligible: bool,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    trial_tier_name: String,
    #[serde(default)]
    trial_days: i64,
    #[serde(default)]
    expires_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct TriggerRow {
    trigger_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    timeframe: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    fire_count: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct TriggersResponse {
    #[serde(default)]
    triggers: Vec<TriggerRow>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct BotOption {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct WebhookTokenRow {
    token_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    token_prefix: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    fire_count: i64,
    #[serde(default)]
    last_error: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct WebhookListResponse {
    #[serde(default)]
    tokens: Vec<WebhookTokenRow>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct WebhookCreateResponse {
    #[serde(default)]
    webhook_url: String,
    #[serde(default)]
    message: String,
}

#[component]
pub fn AutomationPage(lang: Language) -> Element {
    let _ = lang;
    let features = use_signal(FeaturesResponse::default);

    {
        #[cfg(target_arch = "wasm32")]
        {
            let mut features = features;
            use_effect(move || {
                spawn(async move {
                    if let Ok(resp) = rest_json::<FeaturesResponse>("GET", "/api/features", None).await {
                        features.set(resp);
                    }
                });
            });
        }
    }

    rsx! {
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { style: "max-width: 1000px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            div { style: "margin-bottom: 1.5rem;",
                span { style: "display:inline-block; padding:0.25rem 0.65rem; border:1px solid rgba(52,211,153,0.45); color:#a6e1ff; border-radius:999px; font-size:0.75rem; text-transform:uppercase; letter-spacing:0.04em;",
                    "Automation" }
                h1 { style: "margin:0.5rem 0 0.25rem; font-size:1.85rem;", "Automation & alerts" }
                p { style: "margin:0; color:var(--text-muted); max-width:65ch;",
                    "Set rules that watch the market for you, connect TradingView alerts to your bots, and manage your plan limits — all in one place." }
            }

            TrialCard {}
            TriggersCard { features }
            WebhooksCard { features }
            OverageCard {}
        }
    }
}

// ──────────────────────────────── trial card ──────────────────────────────────

#[component]
fn TrialCard() -> Element {
    let mut status = use_signal(TrialStatus::default);
    let mut msg = use_signal(String::new);
    let mut busy = use_signal(|| false);

    {
        #[cfg(target_arch = "wasm32")]
        {
            let mut status = status;
            use_effect(move || {
                spawn(async move {
                    if let Ok(resp) = rest_json::<TrialStatus>("GET", "/api/trial/status", None).await {
                        status.set(resp);
                    }
                });
            });
        }
    }

    let start = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            busy.set(true);
            msg.set(String::new());
            spawn(async move {
                match rest_text("POST", "/api/trial/start", Some("{}".to_string())).await {
                    Ok(_) => {
                        msg.set("Trial started! Your plan has been upgraded — reload to see your new limits.".to_string());
                        if let Ok(resp) = rest_json::<TrialStatus>("GET", "/api/trial/status", None).await {
                            status.set(resp);
                        }
                    }
                    Err(e) => msg.set(e),
                }
                busy.set(false);
            });
        }
    };

    let s = status.read();
    // Only show the card when there's something to say: eligible or on a trial.
    if !s.eligible && !s.active {
        return rsx! {};
    }

    rsx! {
        section { style: "margin-bottom:1.25rem; padding:1.25rem; border:1px solid rgba(52,211,153,0.35); border-radius:12px; background:rgba(52,211,153,0.06);",
            if s.active {
                h2 { style: "margin:0 0 0.35rem; font-size:1.1rem; color:#a6e1ff;", "Your {s.trial_tier_name} trial is active" }
                p { style: "margin:0; color:var(--text-secondary); font-size:0.9rem;",
                    if let Some(exp) = s.expires_at.as_ref() {
                        "It runs until {exp} and then downgrades to Starter automatically — no charge."
                    } else {
                        "Enjoy your upgraded plan."
                    }
                }
            } else {
                h2 { style: "margin:0 0 0.35rem; font-size:1.1rem; color:#a6e1ff;", "Try {s.trial_tier_name} free for {s.trial_days} days" }
                p { style: "margin:0 0 0.85rem; color:var(--text-secondary); font-size:0.9rem;",
                    "Unlock the full strategy set, deeper research, and automation. No card required — it downgrades to Starter on its own when the trial ends." }
                button {
                    r#type: "button",
                    disabled: *busy.read(),
                    style: "padding:0.6rem 1.2rem; border:none; border-radius:8px; background:#34d399; color:#02110b; font-weight:600; cursor:pointer;",
                    onclick: start,
                    if *busy.read() { "Starting…" } else { "Start free trial" }
                }
            }
            if !msg.read().is_empty() {
                p { style: "margin:0.75rem 0 0; color:#a6e1ff; font-size:0.85rem;", "{msg}" }
            }
        }
    }
}

// ─────────────────────────────── triggers card ────────────────────────────────

#[component]
fn TriggersCard(features: Signal<FeaturesResponse>) -> Element {
    let mut triggers = use_signal(TriggersResponse::default);
    let mut name = use_signal(String::new);
    let mut symbol = use_signal(|| "BTCUSDT".to_string());
    let mut metric = use_signal(|| "rsi".to_string());
    let mut period = use_signal(|| "14".to_string());
    let mut op = use_signal(|| "lt".to_string());
    let mut value = use_signal(|| "30".to_string());
    let mut status = use_signal(String::new);

    let reload = move || {
        #[cfg(target_arch = "wasm32")]
        {
            let mut triggers = triggers;
            spawn(async move {
                if let Ok(resp) = rest_json::<TriggersResponse>("GET", "/api/triggers", None).await {
                    triggers.set(resp);
                }
            });
        }
    };
    {
        let reload = reload;
        use_effect(move || reload());
    }

    let create = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let p: usize = period.read().trim().parse().unwrap_or(14);
            let v: f64 = value.read().trim().parse().unwrap_or(0.0);
            let body = json!({
                "name": name.read().trim(),
                "symbol": symbol.read().trim().to_uppercase(),
                "timeframe": "1h",
                "condition": { "metric": metric.read().clone(), "period": p, "op": op.read().clone(), "value": v },
                "action": { "type": "notify" },
            })
            .to_string();
            status.set("Creating…".to_string());
            spawn(async move {
                match rest_text("POST", "/api/triggers", Some(body)).await {
                    Ok(_) => {
                        status.set(String::new());
                        name.set(String::new());
                        if let Ok(resp) = rest_json::<TriggersResponse>("GET", "/api/triggers", None).await {
                            triggers.set(resp);
                        }
                    }
                    Err(e) => status.set(e),
                }
            });
        }
    };

    let delete = move |id: String| {
        #[cfg(target_arch = "wasm32")]
        {
            spawn(async move {
                let _ = rest_text("DELETE", &format!("/api/triggers/{id}"), None).await;
                if let Ok(resp) = rest_json::<TriggersResponse>("GET", "/api/triggers", None).await {
                    triggers.set(resp);
                }
            });
        }
    };

    let flag = features.read().flag("market_triggers");
    let t = triggers.read();

    rsx! {
        section { style: CARD_STYLE,
            h2 { style: CARD_TITLE_STYLE, "Event-based triggers" }
            p { style: CARD_SUB_STYLE,
                "Watch a market for a condition — like RSI dropping below 30 — and get alerted the moment it happens. Fires once per crossing, not every bar." }

            if !flag.available {
                LockedNotice { required_tier: flag.required_tier.clone(), what: "Event-based triggers" }
            } else {
                div { style: "display:flex; flex-wrap:wrap; gap:0.6rem; align-items:flex-end; margin-bottom:1rem;",
                    input { style: FIELD_STYLE, placeholder: "Name (optional)", value: "{name}", oninput: move |e| name.set(e.value()) }
                    input { style: "{FIELD_STYLE} width:120px;", placeholder: "Symbol", value: "{symbol}", oninput: move |e| symbol.set(e.value()) }
                    select { style: FIELD_STYLE, value: "{metric}", onchange: move |e| metric.set(e.value()),
                        option { value: "rsi", "RSI" }
                        option { value: "change_pct", "% change" }
                        option { value: "volume_ratio", "Volume spike" }
                        option { value: "adx", "Trend strength" }
                        option { value: "range_position_pct", "Range position" }
                    }
                    input { style: "{FIELD_STYLE} width:90px;", r#type: "number", value: "{period}", oninput: move |e| period.set(e.value()) }
                    select { style: FIELD_STYLE, value: "{op}", onchange: move |e| op.set(e.value()),
                        option { value: "lt", "below" }
                        option { value: "gt", "above" }
                    }
                    input { style: "{FIELD_STYLE} width:90px;", r#type: "number", value: "{value}", oninput: move |e| value.set(e.value()) }
                    button { r#type: "button", style: BTN_PRIMARY, onclick: create, "Add trigger" }
                }
                if !status.read().is_empty() {
                    p { style: "margin:0 0 0.75rem; color:#fca5a5; font-size:0.85rem;", "{status}" }
                }
                if t.triggers.is_empty() {
                    p { style: "color:var(--text-muted); font-size:0.85rem;", "No triggers yet." }
                } else {
                    for row in t.triggers.iter() {
                        div { key: "{row.trigger_id}", style: ROW_STYLE,
                            div {
                                span { style: "font-weight:600; color:#e2e8f0;", "{row.name}" }
                                span { style: "color:var(--text-muted); font-size:0.82rem; margin-left:0.5rem;",
                                    "{row.symbol} · {row.timeframe} · {row.state} · fired {row.fire_count}×" }
                            }
                            button {
                                r#type: "button",
                                style: BTN_DANGER,
                                onclick: {
                                    let id = row.trigger_id.clone();
                                    move |_| delete(id.clone())
                                },
                                "Delete"
                            }
                        }
                    }
                }
            }
        }
    }
}

// ─────────────────────────────── webhooks card ────────────────────────────────

#[component]
fn WebhooksCard(features: Signal<FeaturesResponse>) -> Element {
    let mut tokens = use_signal(WebhookListResponse::default);
    let mut bots = use_signal(Vec::<BotOption>::new);
    let mut bot_id = use_signal(String::new);
    let mut wh_name = use_signal(String::new);
    let mut default_qty = use_signal(String::new);
    let mut created_url = use_signal(String::new);
    let mut status = use_signal(String::new);

    {
        #[cfg(target_arch = "wasm32")]
        {
            let mut tokens = tokens;
            let mut bots = bots;
            use_effect(move || {
                spawn(async move {
                    if let Ok(resp) = rest_json::<WebhookListResponse>("GET", "/api/bot-webhooks", None).await {
                        tokens.set(resp);
                    }
                    if let Ok(list) = rest_json::<Vec<BotOption>>("GET", "/api/bots", None).await {
                        bots.set(list);
                    }
                });
            });
        }
    }

    let create = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let bid = bot_id.read().clone();
            if bid.is_empty() {
                status.set("Pick a bot first.".to_string());
                return;
            }
            let mut body = json!({ "bot_id": bid, "name": wh_name.read().trim() });
            if let Ok(q) = default_qty.read().trim().parse::<f64>() {
                if q > 0.0 {
                    body["default_quantity"] = json!(q);
                }
            }
            status.set("Creating…".to_string());
            created_url.set(String::new());
            spawn(async move {
                match rest_json::<WebhookCreateResponse>("POST", "/api/bot-webhooks", Some(body.to_string())).await {
                    Ok(resp) => {
                        status.set(String::new());
                        created_url.set(resp.webhook_url);
                        if let Ok(list) = rest_json::<WebhookListResponse>("GET", "/api/bot-webhooks", None).await {
                            tokens.set(list);
                        }
                    }
                    Err(e) => status.set(e),
                }
            });
        }
    };

    let revoke = move |id: String| {
        #[cfg(target_arch = "wasm32")]
        {
            spawn(async move {
                let _ = rest_text("DELETE", &format!("/api/bot-webhooks/{id}"), None).await;
                if let Ok(list) = rest_json::<WebhookListResponse>("GET", "/api/bot-webhooks", None).await {
                    tokens.set(list);
                }
            });
        }
    };

    let flag = features.read().flag("inbound_webhooks");
    let list = tokens.read();
    let bot_list = bots.read();

    rsx! {
        section { style: CARD_STYLE,
            h2 { style: CARD_TITLE_STYLE, "TradingView / webhook alerts" }
            p { style: CARD_SUB_STYLE,
                "Turn a TradingView alert (or any system that can POST) into a real trade on one of your bots. The alert flows through the same safety checks as every other order." }

            if !flag.available {
                LockedNotice { required_tier: flag.required_tier.clone(), what: "Webhook trade alerts" }
            } else {
                div { style: "display:flex; flex-wrap:wrap; gap:0.6rem; align-items:flex-end; margin-bottom:1rem;",
                    select { style: FIELD_STYLE, value: "{bot_id}", onchange: move |e| bot_id.set(e.value()),
                        option { value: "", "Choose a bot…" }
                        for b in bot_list.iter() {
                            option { value: "{b.id}", "{b.name} ({b.symbol})" }
                        }
                    }
                    input { style: FIELD_STYLE, placeholder: "Label (optional)", value: "{wh_name}", oninput: move |e| wh_name.set(e.value()) }
                    input { style: "{FIELD_STYLE} width:150px;", r#type: "number", placeholder: "Default size", value: "{default_qty}", oninput: move |e| default_qty.set(e.value()) }
                    button { r#type: "button", style: BTN_PRIMARY, onclick: create, "Create webhook URL" }
                }
                if bot_list.is_empty() {
                    p { style: "margin:0 0 0.75rem; color:var(--text-muted); font-size:0.85rem;",
                        "A webhook trades through one of your bots, and you have none yet. "
                        a { href: "/bots/new", style: "color: var(--accent-brand);", "Create a bot" }
                    }
                }
                if !status.read().is_empty() {
                    p { style: "margin:0 0 0.75rem; color:#fca5a5; font-size:0.85rem;", "{status}" }
                }
                if !created_url.read().is_empty() {
                    div { style: "margin-bottom:1rem; padding:0.85rem; border:1px solid rgba(52,211,153,0.4); border-radius:8px; background:rgba(52,211,153,0.08);",
                        p { style: "margin:0 0 0.35rem; color:#a6e1ff; font-size:0.82rem; font-weight:600;", "Copy this URL now — it's shown only once:" }
                        code { style: "display:block; word-break:break-all; color:#e2e8f0; font-size:0.8rem;", "{created_url}" }
                        p { style: "margin:0.5rem 0 0; color:var(--text-muted); font-size:0.78rem;",
                            "Paste it into your TradingView alert's webhook URL, with a message like " code { "{{\"action\":\"buy\"}}" } "." }
                    }
                }
                if list.tokens.is_empty() {
                    p { style: "color:var(--text-muted); font-size:0.85rem;", "No webhooks yet." }
                } else {
                    for row in list.tokens.iter() {
                        div { key: "{row.token_id}", style: ROW_STYLE,
                            div {
                                span { style: "font-weight:600; color:#e2e8f0;", "{row.name}" }
                                span { style: "color:var(--text-muted); font-size:0.82rem; margin-left:0.5rem;",
                                    "{row.token_prefix}… · fired {row.fire_count}×" }
                                if let Some(err) = row.last_error.as_ref() {
                                    span { style: "color:#fca5a5; font-size:0.8rem; margin-left:0.5rem;", "last error: {err}" }
                                }
                            }
                            button {
                                r#type: "button",
                                style: BTN_DANGER,
                                onclick: {
                                    let id = row.token_id.clone();
                                    move |_| revoke(id.clone())
                                },
                                "Revoke"
                            }
                        }
                    }
                }
            }
        }
    }
}

// ─────────────────────────────── overage card ─────────────────────────────────

#[component]
fn OverageCard() -> Element {
    let mut enabled = use_signal(|| false);
    let mut limit = use_signal(|| "50000".to_string());
    let mut status = use_signal(String::new);

    let save = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let on = *enabled.read();
            let mut body = json!({ "enabled": on });
            if on {
                body["overage_limit_usd"] = json!(limit.read().trim().parse::<f64>().unwrap_or(0.0));
            }
            status.set("Saving…".to_string());
            spawn(async move {
                match rest_text("POST", "/api/users/me/volume-overage", Some(body.to_string())).await {
                    Ok(_) => status.set("Saved.".to_string()),
                    Err(e) => status.set(e),
                }
            });
        }
    };

    let on = *enabled.read();

    rsx! {
        section { style: CARD_STYLE,
            h2 { style: CARD_TITLE_STYLE, "Volume overage" }
            p { style: CARD_SUB_STYLE,
                "By default, trading pauses when you hit your monthly volume limit. Turn on overage to keep trading past the limit — up to a ceiling you set — so a bot never stops mid-position." }
            label { style: "display:flex; align-items:center; gap:0.5rem; font-size:0.9rem; color:var(--text-secondary); margin-bottom:0.75rem;",
                input { r#type: "checkbox", checked: on, onchange: move |e| enabled.set(e.value() == "true" || e.checked()) }
                "Allow trading past my monthly limit"
            }
            if on {
                label { style: "display:flex; flex-direction:column; gap:0.3rem; font-size:0.8rem; color:var(--text-muted); max-width:260px; margin-bottom:0.75rem;",
                    "Extra volume allowed (USD)"
                    input { style: FIELD_STYLE, r#type: "number", value: "{limit}", oninput: move |e| limit.set(e.value()) }
                }
            }
            button { r#type: "button", style: BTN_PRIMARY, onclick: save, "Save" }
            if !status.read().is_empty() {
                p { style: "margin:0.6rem 0 0; color:#a6e1ff; font-size:0.85rem;", "{status}" }
            }
        }
    }
}

// ──────────────────────────────── shared bits ─────────────────────────────────

#[component]
fn LockedNotice(required_tier: String, what: String) -> Element {
    let tier = if required_tier.is_empty() { "a paid".to_string() } else { required_tier };
    rsx! {
        div { style: "padding:1rem; border:1px dashed rgba(148,163,184,0.3); border-radius:8px; background:rgba(15,23,42,0.4); display:flex; align-items:center; gap:0.75rem;",
            span { style: "font-size:1.2rem;", "🔒" }
            div {
                p { style: "margin:0; color:var(--text-secondary); font-size:0.9rem;",
                    "{what} is available on the " span { style:"color:#a6e1ff; text-transform:capitalize;", "{tier}" } " plan and above." }
                // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                // a { href: "/en-US/pricing", style: "color:#60a5fa; font-size:0.85rem; text-decoration:underline;", "See plans →" }
            }
        }
    }
}

const CARD_STYLE: &str = "margin-bottom:1.25rem; padding:1.25rem; border:1px solid rgba(148,163,184,0.18); border-radius:12px; background:rgba(15,23,42,0.45);";
const CARD_TITLE_STYLE: &str = "margin:0 0 0.35rem; font-size:1.15rem; color:#e2e8f0;";
const CARD_SUB_STYLE: &str = "margin:0 0 1rem; color:var(--text-muted); font-size:0.88rem; line-height:1.55; max-width:70ch;";
const FIELD_STYLE: &str = "padding:0.5rem 0.6rem; border-radius:8px; border:1px solid rgba(148,163,184,0.3); background:#0b1220; color:#e2e8f0; min-width:130px;";
const BTN_PRIMARY: &str = "padding:0.55rem 1.1rem; border:none; border-radius:8px; background:#60a5fa; color:#02110b; font-weight:600; cursor:pointer;";
const BTN_DANGER: &str = "padding:0.4rem 0.85rem; border:1px solid rgba(248,113,113,0.4); border-radius:7px; background:transparent; color:#fca5a5; cursor:pointer; font-size:0.82rem;";
const ROW_STYLE: &str = "display:flex; align-items:center; justify-content:space-between; gap:1rem; padding:0.7rem 0.85rem; border-top:1px solid rgba(148,163,184,0.12);";
