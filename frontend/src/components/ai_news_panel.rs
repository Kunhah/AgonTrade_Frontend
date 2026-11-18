//! AI news brief: a model-written sentiment score, summary and opinion over
//! the same public headlines the "News and tone" tab shows.
//!
//! Reads `/api/market/news/ai`. The server only answers when a model key is
//! configured (the same key the AI trader uses); [`ai_news_enabled`] asks
//! `/api/market/news/ai/status` — which never calls the model — so the markets
//! workspace can hide this tab entirely when the feature is off.
//!
//! Each headline shows the model's score beside the lexicon's call on the same
//! text, so a reader can see where the two disagree instead of trusting either.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

const BRIEF_PATH: &str = "/api/market/news/ai";
pub const STATUS_PATH: &str = "/api/market/news/ai/status";

const INK: &str = "#f8fafc";
const MUTED: &str = "rgba(148,163,184,0.78)";
const CARD: &str = "background:rgba(20,33,50,0.7); border:1px solid rgba(148,163,184,0.15); border-radius:12px; padding:0.8rem; margin-bottom:0.8rem;";

/// Whether the brief is on. `None` while the status call is in flight.
pub fn ai_news_enabled() -> Signal<Option<bool>> {
    let enabled = use_signal(|| None::<bool>);
    #[cfg(target_arch = "wasm32")]
    {
        let mut enabled = enabled;
        use_effect(move || {
            if enabled.peek().is_some() {
                return;
            }
            spawn(async move {
                let on = rest_json::<Value>("GET", STATUS_PATH, None)
                    .await
                    .ok()
                    .and_then(|v| v.get("enabled").and_then(Value::as_bool))
                    .unwrap_or(false);
                enabled.set(Some(on));
            });
        });
    }
    enabled
}

#[component]
pub fn AiNewsPanel() -> Element {
    let mut symbol = use_signal(String::new);
    let brief = use_signal(|| None::<Value>);
    let status = use_signal(String::new);
    let loading = use_signal(|| false);
    let mut loaded = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect(move || {
            if *loaded.read() {
                return;
            }
            loaded.set(true);
            load_brief(brief, status, loading, String::new());
        });
    }

    let value = brief.read().clone();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: {INK}; font-weight: 800; font-size: 1.02rem;", "AI news brief" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.9rem; line-height:1.5; max-width:92ch;",
                "A model reads the latest public headlines and writes a sentiment score, a summary and its opinion of what the news means. It is refreshed every 30 minutes, sees headlines only — not prices or your positions — and is not a trade signal."
            }

            div { style: "display:flex; gap:0.55rem; flex-wrap:wrap; align-items:flex-end; margin-bottom:0.8rem;",
                div { style: "display:flex; flex-direction:column; gap:0.15rem;",
                    span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "Asset (optional)" }
                    input {
                        class: "dex-trade-input",
                        style: "max-width:160px;",
                        value: "{symbol}",
                        placeholder: "BTCUSDT",
                        oninput: move |event| symbol.set(event.value()),
                    }
                }
                button {
                    r#type: "button",
                    class: "dex-research-action backtest",
                    disabled: *loading.read(),
                    onclick: move |_| load_brief(brief, status, loading, symbol.read().clone()),
                    i { class: "fas fa-robot" }
                    span { "Get brief" }
                }
                button {
                    r#type: "button",
                    class: "dex-workspace-tab",
                    disabled: *loading.read(),
                    onclick: move |_| {
                        symbol.set(String::new());
                        load_brief(brief, status, loading, String::new());
                    },
                    "Whole market"
                }
            }

            if *loading.read() {
                p { style: "color: {MUTED}; font-size:0.82rem;", "Reading the headlines… this can take a few seconds the first time." }
            }
            if !status.read().is_empty() {
                p { style: "color:#fca5a5; font-size:0.82rem;", "{status}" }
            }

            if let Some(value) = value {
                if value.get("enabled").and_then(Value::as_bool) == Some(false) {
                    p { style: "color: {MUTED}; font-size:0.82rem;", "The AI brief is not enabled on this server." }
                } else {
                    BriefCard { value: value.clone() }
                    BriefHeadlines { value }
                }
            }
        }
    }
}

fn load_brief(mut brief: Signal<Option<Value>>, mut status: Signal<String>, mut loading: Signal<bool>, query_symbol: String) {
    loading.set(true);
    status.set(String::new());
    let cleaned: String = query_symbol
        .trim()
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let url = if cleaned.is_empty() { BRIEF_PATH.to_string() } else { format!("{BRIEF_PATH}?symbol={cleaned}") };
    #[cfg(target_arch = "wasm32")]
    spawn(async move {
        match rest_json::<Value>("GET", &url, None).await {
            Ok(value) => brief.set(Some(value)),
            Err(error) => {
                brief.set(None);
                status.set(error_text(&error));
            }
        }
        loading.set(false);
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (url, &mut brief, &mut status);
        loading.set(false);
    }
}

/// Pull the server's `error` field out of an error body, when there is one.
fn error_text(raw: &str) -> String {
    raw.find('{')
        .and_then(|i| serde_json::from_str::<Value>(&raw[i..]).ok())
        .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| raw.to_string())
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn list(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

fn label_chip(label: &str) -> &'static str {
    match label {
        "bullish" | "positive" => "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#34d399; background:rgba(5,46,29,0.9); border:1px solid #14532d; white-space:nowrap;",
        "bearish" | "negative" => "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#f87171; background:rgba(42,15,15,0.9); border:1px solid #4c1d1d; white-space:nowrap;",
        "mixed" => "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#c4b5fd; background:rgba(30,20,52,0.9); border:1px solid #3b2a63; white-space:nowrap;",
        _ => "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#cbd5e1; background:rgba(30,41,59,0.9); border:1px solid #334155; white-space:nowrap;",
    }
}

fn score_color(score: f64) -> &'static str {
    if score >= 15.0 {
        "#34d399"
    } else if score <= -15.0 {
        "#f87171"
    } else {
        "#cbd5e1"
    }
}

fn signed(score: f64) -> String {
    if score > 0.0 { format!("+{score:.0}") } else { format!("{score:.0}") }
}

/// Minutes since a millisecond timestamp, as "just now" / "12 min ago".
fn age(ms: i64) -> String {
    let now = js_sys_now();
    let mins = ((now - ms).max(0)) / 60_000;
    match mins {
        0 => "just now".into(),
        m if m < 60 => format!("{m} min ago"),
        m => format!("{}h ago", m / 60),
    }
}

#[cfg(target_arch = "wasm32")]
fn js_sys_now() -> i64 {
    js_sys::Date::now() as i64
}
#[cfg(not(target_arch = "wasm32"))]
fn js_sys_now() -> i64 {
    0
}

#[component]
fn BriefCard(value: Value) -> Element {
    let score = value.get("score").and_then(Value::as_f64).unwrap_or(0.0);
    let label = text(&value, "label");
    let summary = text(&value, "summary");
    let opinion = text(&value, "opinion");
    let model = text(&value, "model");
    let caveat = text(&value, "caveat");
    let query = value.get("query").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| "Whole market".into());
    let generated = value.get("generated_at_ms").and_then(Value::as_i64).map(age).unwrap_or_default();
    let key_points = list(&value, "key_points");
    let risks = list(&value, "risks");
    // Marker position on a −100..100 bar.
    let pos = ((score + 100.0) / 2.0).clamp(0.0, 100.0);
    let color = score_color(score);
    let score_text = signed(score);

    rsx! {
        div { style: "{CARD}",
            div { style: "display:flex; justify-content:space-between; align-items:center; gap:0.6rem; flex-wrap:wrap;",
                div { style: "color:{INK}; font-weight:700; font-size:0.9rem;", "{query}" }
                span { style: "color:{MUTED}; font-size:0.72rem;", "{model} · {generated}" }
            }
            div { style: "display:flex; align-items:baseline; gap:0.6rem; margin:0.6rem 0 0.35rem;",
                span { style: "color:{color}; font-weight:800; font-size:1.8rem; font-variant-numeric:tabular-nums;", "{score_text}" }
                span { style: label_chip(&label), "{label}" }
            }
            div { style: "position:relative; height:6px; border-radius:999px; background:linear-gradient(90deg,#f87171,#475569 50%,#34d399); margin-bottom:0.25rem;",
                div { style: "position:absolute; top:-4px; left:calc({pos}% - 7px); width:14px; height:14px; border-radius:50%; background:{INK}; border:2px solid #0f172a;" }
            }
            div { style: "display:flex; justify-content:space-between; color:{MUTED}; font-size:0.68rem; margin-bottom:0.8rem;",
                span { "−100 bearish" } span { "0" } span { "+100 bullish" }
            }

            div { style: "color:rgba(226,232,240,0.92); font-weight:700; font-size:0.8rem;", "Summary" }
            p { style: "color:rgba(226,232,240,0.86); font-size:0.85rem; line-height:1.55; margin:0.25rem 0 0.7rem; max-width:92ch;", "{summary}" }
            div { style: "color:rgba(226,232,240,0.92); font-weight:700; font-size:0.8rem;", "AI opinion" }
            p { style: "color:rgba(226,232,240,0.86); font-size:0.85rem; line-height:1.55; margin:0.25rem 0 0.7rem; max-width:92ch;", "{opinion}" }

            div { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(240px,1fr)); gap:0.8rem;",
                if !key_points.is_empty() {
                    div {
                        div { style: "color:rgba(226,232,240,0.92); font-weight:700; font-size:0.8rem;", "Key points" }
                        ul { style: "color:rgba(226,232,240,0.82); font-size:0.82rem; line-height:1.5; margin:0.25rem 0 0; padding-left:1.1rem;",
                            for p in key_points.iter() { li { "{p}" } }
                        }
                    }
                }
                if !risks.is_empty() {
                    div {
                        div { style: "color:rgba(226,232,240,0.92); font-weight:700; font-size:0.8rem;", "Risks to watch" }
                        ul { style: "color:rgba(226,232,240,0.82); font-size:0.82rem; line-height:1.5; margin:0.25rem 0 0; padding-left:1.1rem;",
                            for r in risks.iter() { li { "{r}" } }
                        }
                    }
                }
            }
            p { style: "color:{MUTED}; font-size:0.74rem; line-height:1.5; margin:0.8rem 0 0; border-top:1px solid rgba(148,163,184,0.15); padding-top:0.6rem;",
                "{caveat}"
            }
        }
    }
}

#[component]
fn BriefHeadlines(value: Value) -> Element {
    let items: Vec<Value> = value.get("headlines").and_then(Value::as_array).cloned().unwrap_or_default();
    if items.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { style: "color:{INK}; font-weight:700; font-size:0.9rem; margin:0.2rem 0 0.5rem;", "Headlines the model read" }
        div { style: "display:flex; flex-direction:column; gap:0.45rem;",
            for (i, h) in items.iter().enumerate() {
                {
                    let score = h.get("score").and_then(Value::as_f64).unwrap_or(0.0);
                    let label = text(h, "label");
                    let title = text(h, "title");
                    let link = text(h, "link");
                    let source = text(h, "source");
                    let reason = text(h, "reason");
                    let lexicon = text(h, "lexicon_tone");
                    let when = h.get("published_ms").and_then(Value::as_i64).map(age).unwrap_or_default();
                    let color = score_color(score);
                    let score_text = signed(score);
                    rsx! {
                        div { key: "{i}", style: "display:flex; gap:0.7rem; align-items:flex-start; padding:0.55rem 0.65rem; border:1px solid rgba(148,163,184,0.12); border-radius:10px; background:rgba(15,23,42,0.5);",
                            div { style: "min-width:3.2rem; text-align:right; color:{color}; font-weight:800; font-variant-numeric:tabular-nums;", "{score_text}" }
                            div { style: "flex:1; min-width:0;",
                                a { href: "{link}", target: "_blank", rel: "noopener noreferrer nofollow",
                                    style: "color:{INK}; font-size:0.85rem; font-weight:600; text-decoration:none; overflow-wrap:anywhere;",
                                    "{title}"
                                }
                                if !reason.is_empty() {
                                    div { style: "color:rgba(226,232,240,0.75); font-size:0.78rem; margin-top:0.15rem;", "{reason}" }
                                }
                                div { style: "display:flex; gap:0.4rem; flex-wrap:wrap; align-items:center; margin-top:0.3rem; color:{MUTED}; font-size:0.7rem;",
                                    span { style: label_chip(&label), "AI: {label}" }
                                    if !lexicon.is_empty() {
                                        span { style: label_chip(&lexicon), "Lexicon: {lexicon}" }
                                    }
                                    span { "{source} · {when}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
