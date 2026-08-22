//! Headlines with a tone score, and the tone score's error rate beside it.
//!
//! # The thing that makes this defensible
//!
//! A tone badge on a headline is easy to ship and easy to mislead with. The
//! competing readers put a green or red dot on every article and publish no
//! accuracy figure at all, which means a reader has no way to know whether the
//! dot is worth anything.
//!
//! This panel shows the badge and, on the same screen and without a click:
//!
//! * **How often the classifier is right when it commits** — measured on a
//!   corpus written before the lexicon was tuned.
//! * **How often it refuses to commit.** `unclear` is a badge here, not a
//!   missing one. On unseen text it declines a large minority of headlines —
//!   the exact share is read from the API rather than written here, so this
//!   comment cannot go stale.
//! * **The terms that produced each score**, with their weights and what
//!   modified them, so a reader can take the number apart.
//!
//! # The scorer
//!
//! The "score your own headline" box is not a demo. It is the fastest way for
//! a user to find out where the classifier fails, and a classifier nobody can
//! poke at is one they have to take on trust.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde_json::{Value, json};

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[component]
pub fn NewsTonePanel() -> Element {
    let mut symbol = use_signal(String::new);
    let feed = use_signal(|| None::<Value>);
    let status = use_signal(String::new);
    let loading = use_signal(|| false);
    let mut loaded = use_signal(|| false);

    // A free function rather than a closure: several controls trigger the same
    // fetch, and a closure capturing signals is `FnMut`, so it cannot be called
    // from more than one event handler.
    //
    // `loaded` is set before the request so a failure leaves an error on screen
    // rather than re-firing the effect for as long as the panel is open.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect(move || {
            if *loaded.read() {
                return;
            }
            loaded.set(true);
            load_headlines(feed, status, loading, String::new());
        });
    }

    let value = feed.read().clone();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "News and tone" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.9rem; line-height:1.5; max-width:92ch;",
                "Headlines from public feeds, matched to an asset by the words in them, each scored for the tone of its wording. The score reads the headline and nothing else — it does not know whether the market had already priced the news in, and it is not a forecast."
            }

            div { style: "display:flex; gap:0.55rem; flex-wrap:wrap; align-items:flex-end; margin-bottom:0.8rem;",
                div { style: "display:flex; flex-direction:column; gap:0.15rem;",
                    span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "Filter by asset" }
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
                    onclick: move |_| load_headlines(feed, status, loading, symbol.read().clone()),
                    i { class: "fas fa-newspaper" }
                    span { "Load headlines" }
                }
                button {
                    r#type: "button",
                    class: "dex-workspace-tab",
                    onclick: move |_| {
                        symbol.set(String::new());
                        load_headlines(feed, status, loading, String::new());
                    },
                    "All assets"
                }
            }

            if *loading.read() {
                p { style: "color: rgba(148,163,184,0.8); font-size:0.82rem;", "Loading…" }
            }
            if !status.read().is_empty() {
                p { style: "color:#fca5a5; font-size:0.82rem;", "{status}" }
            }

            if let Some(value) = value {
                ToneSummary { value: value.clone() }
                Headlines { value }
            }
        }

        HeadlineScorer {}
    }
}

/// Fetch the feed, optionally filtered to one asset.
///
/// `Signal` is `Copy`, so this takes its handles by value and any number of
/// event handlers can call it.
fn load_headlines(
    mut feed: Signal<Option<Value>>,
    mut status: Signal<String>,
    mut loading: Signal<bool>,
    query_symbol: String,
) {
    loading.set(true);
    status.set(String::new());
    // Stripped to alphanumerics here rather than trusted from the field: it is
    // interpolated into a query string.
    let cleaned: String = query_symbol
        .trim()
        .to_uppercase()
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .collect();
    let url = if cleaned.is_empty() {
        "/api/market/news".to_string()
    } else {
        format!("/api/market/news?symbol={cleaned}")
    };
    #[cfg(target_arch = "wasm32")]
    spawn(async move {
        match rest_json::<Value>("GET", &url, None).await {
            Ok(value) => feed.set(Some(value)),
            Err(error) => status.set(error),
        }
        loading.set(false);
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = url;
        loading.set(false);
    }
}

/// The feed's tone, and the classifier's measured accuracy.
///
/// Accuracy sits beside the verdict rather than in a tooltip: a tone label
/// without its error rate is exactly what makes this feature category
/// misleading, and the number is the whole reason it was built.
#[component]
fn ToneSummary(value: Value) -> Element {
    let tone = value.get("tone").cloned().unwrap_or(Value::Null);
    let holdout = value.get("tone_accuracy").cloned().unwrap_or(Value::Null);
    let in_sample = value.get("tone_accuracy_in_sample").cloned().unwrap_or(Value::Null);

    let label = tone.get("tone").and_then(Value::as_str).unwrap_or("unclear").to_string();
    let reading = tone.get("reading").and_then(Value::as_str).unwrap_or_default().to_string();
    let positive = tone.get("positive").and_then(Value::as_u64).unwrap_or(0);
    let negative = tone.get("negative").and_then(Value::as_u64).unwrap_or(0);
    let unclear = tone.get("unclear").and_then(Value::as_u64).unwrap_or(0);

    let precision = holdout.get("precision_when_confident").and_then(Value::as_f64).unwrap_or(0.0) * 100.0;
    let coverage = holdout.get("coverage").and_then(Value::as_f64).unwrap_or(0.0) * 100.0;
    let sign_errors = holdout.get("sign_errors").and_then(Value::as_u64).unwrap_or(0);
    let headlines = holdout.get("headlines").and_then(Value::as_u64).unwrap_or(0);
    let in_sample_precision =
        in_sample.get("precision_when_confident").and_then(Value::as_f64).unwrap_or(0.0) * 100.0;

    if reading.is_empty() {
        return rsx! {};
    }

    rsx! {
        div { style: "background:rgba(20,33,50,0.7); border:1px solid rgba(148,163,184,0.15); border-radius:12px; padding:0.75rem; margin-bottom:0.8rem;",
            div { style: "display:flex; justify-content:space-between; align-items:center; gap:0.6rem; flex-wrap:wrap;",
                div { style: "color:#f8fafc; font-weight:700; font-size:0.9rem;", "Tone across these headlines" }
                span { style: tone_chip(&label), "{label}" }
            }
            p { style: "color:rgba(148,163,184,0.85); font-size:0.8rem; margin:0.35rem 0;", "{reading}" }
            div { style: "display:flex; gap:0.4rem; flex-wrap:wrap; margin:0.4rem 0;",
                span { style: tone_chip("positive"), "{positive} positive" }
                span { style: tone_chip("negative"), "{negative} negative" }
                span { style: tone_chip("unclear"), "{unclear} unclear" }
            }

            div { style: "border-top:1px solid rgba(148,163,184,0.15); margin-top:0.6rem; padding-top:0.6rem;",
                div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.78rem;",
                    "How often this score is right"
                }
                div { style: "display:grid; grid-template-columns:repeat(auto-fill,minmax(180px,1fr)); gap:0.5rem; margin-top:0.4rem;",
                    AccuracyStat {
                        label: "Right when it commits".to_string(),
                        value: format!("{precision:.0}%"),
                        note: format!("on {headlines} headlines it had never seen"),
                    }
                    AccuracyStat {
                        label: "Headlines it will call".to_string(),
                        value: format!("{coverage:.0}%"),
                        note: "the rest come back unclear, which is a real answer".to_string(),
                    }
                    AccuracyStat {
                        label: "Wrong-direction calls".to_string(),
                        value: format!("{sign_errors}"),
                        note: "the only failure a reader could act on".to_string(),
                    }
                    AccuracyStat {
                        label: "In-sample, for comparison".to_string(),
                        value: format!("{in_sample_precision:.0}%"),
                        note: "on the corpus the lexicon was written against — an upper bound".to_string(),
                    }
                }
                p { style: "color:rgba(148,163,184,0.6); font-size:0.72rem; margin:0.45rem 0 0; line-height:1.5;",
                    "This is a financial-domain lexicon, not a trained model. It handles negation, hedging, and idioms like \"crashes through resistance\" — and it abstains rather than guessing. The gap between the two percentages above is what fitting a lexicon to its own examples buys, which is why both are shown."
                }
            }
        }
    }
}

#[component]
fn AccuracyStat(label: String, value: String, note: String) -> Element {
    rsx! {
        div { style: "background:rgba(14,24,38,0.8); border:1px solid rgba(148,163,184,0.12); border-radius:10px; padding:0.5rem 0.6rem;",
            div { style: "color:rgba(148,163,184,0.7); font-size:0.66rem; text-transform:uppercase; letter-spacing:0.03em;", "{label}" }
            div { style: "color:#f8fafc; font-weight:800; font-size:1.1rem; font-variant-numeric:tabular-nums;", "{value}" }
            div { style: "color:rgba(148,163,184,0.6); font-size:0.68rem; line-height:1.4;", "{note}" }
        }
    }
}

#[component]
fn Headlines(value: Value) -> Element {
    let items = value.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let caveat = value.get("caveat").and_then(Value::as_str).unwrap_or_default().to_string();

    rsx! {
        if items.is_empty() {
            p { style: "color: rgba(148,163,184,0.75); font-size:0.82rem;",
                "Nothing in the feeds mentioned that asset. Matching is whole-word against the ticker and the asset's common name, so a thinly-covered token often has no headlines rather than irrelevant ones."
            }
        }
        for item in items.iter() {
            HeadlineRow { item: item.clone() }
        }
        if !caveat.is_empty() {
            div { style: "border-left:3px solid rgba(148,163,184,0.5); background:rgba(20,33,50,0.6); padding:0.6rem 0.75rem; border-radius:0 10px 10px 0; margin-top:0.7rem; font-size:0.78rem; color:rgba(226,232,240,0.85); line-height:1.5;",
                "{caveat}"
            }
        }
    }
}

#[component]
fn HeadlineRow(item: Value) -> Element {
    let title = item.get("title").and_then(Value::as_str).unwrap_or_default().to_string();
    let source = item.get("source").and_then(Value::as_str).unwrap_or_default().to_string();
    let link = item.get("link").and_then(Value::as_str).unwrap_or_default().to_string();
    let sentiment = item.get("sentiment").cloned().unwrap_or(Value::Null);

    rsx! {
        div { style: "border-top:1px solid rgba(148,163,184,0.12); padding:0.6rem 0;",
            div { style: "display:flex; justify-content:space-between; gap:0.6rem; align-items:flex-start; flex-wrap:wrap;",
                div { style: "color:#e2e8f0; font-weight:600; font-size:0.86rem; flex:1 1 320px;", "{title}" }
                ToneBadge { sentiment: sentiment.clone() }
            }
            ToneTerms { sentiment }
            p { style: "color:rgba(148,163,184,0.6); font-size:0.72rem; margin:0.25rem 0 0;",
                "{source}"
                if link.starts_with("https://") {
                    " · "
                    a { href: "{link}", target: "_blank", rel: "noopener noreferrer", style: "color:#34d399;", "read" }
                }
            }
        }
    }
}

#[component]
fn ToneBadge(sentiment: Value) -> Element {
    let tone = sentiment.get("tone").and_then(Value::as_str).unwrap_or("unclear").to_string();
    let hedged = sentiment.get("hedged").and_then(Value::as_bool).unwrap_or(false);
    let score = sentiment.get("score").and_then(Value::as_f64).unwrap_or(0.0);
    rsx! {
        span { style: tone_chip(&tone),
            "{tone}"
            if tone != "unclear" { " {score:+.1}" }
            if hedged { " · hedged" }
        }
    }
}

/// The terms behind one score.
///
/// Inline rather than behind a tap: a reader who cannot see *why* a headline
/// was called bullish has been handed a verdict, not a measurement.
#[component]
fn ToneTerms(sentiment: Value) -> Element {
    if let Some(reason) = sentiment.get("abstained_because").and_then(Value::as_str) {
        return rsx! {
            p { style: "color:rgba(148,163,184,0.6); font-size:0.72rem; margin:0.25rem 0 0;", "{reason}" }
        };
    }
    let matches = sentiment.get("matches").and_then(Value::as_array).cloned().unwrap_or_default();
    if matches.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { style: "display:flex; flex-wrap:wrap; gap:0.3rem; margin-top:0.3rem;",
            for entry in matches.iter() {
                span { style: "font-size:0.68rem; padding:0.1rem 0.45rem; border-radius:999px; background:rgba(20,33,50,0.9); border:1px solid rgba(148,163,184,0.2); color:rgba(148,163,184,0.9); font-variant-numeric:tabular-nums;",
                    "{entry.get(\"term\").and_then(Value::as_str).unwrap_or_default()} "
                    "{entry.get(\"weight\").and_then(Value::as_f64).unwrap_or(0.0):+.1}"
                    if let Some(modifiers) = entry.get("modifiers").and_then(Value::as_array) {
                        if !modifiers.is_empty() {
                            " · "
                            {modifiers.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")}
                        }
                    }
                }
            }
        }
    }
}

/// Score arbitrary headlines.
///
/// Exists so a user can find where the classifier fails, which is the only
/// honest way to sell one.
#[component]
fn HeadlineScorer() -> Element {
    let mut text = use_signal(|| {
        "Bitcoin crashes through resistance at $70,000\nBitcoin crashes to a six-month low\nSEC denies the ETF approval"
            .to_string()
    });
    let mut result = use_signal(|| None::<Value>);
    let mut status = use_signal(String::new);

    let submit = move |_| {
        let headlines: Vec<String> = text
            .read()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        if headlines.is_empty() {
            status.set("Type at least one headline.".to_string());
            return;
        }
        status.set(String::new());
        let body = json!({ "headlines": headlines }).to_string();
        #[cfg(target_arch = "wasm32")]
        spawn(async move {
            match rest_json::<Value>("POST", "/api/market/news/tone", Some(body)).await {
                Ok(value) => result.set(Some(value)),
                Err(error) => status.set(error),
            }
        });
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = body;
        }
    };

    let scored = result
        .read()
        .as_ref()
        .and_then(|value| value.get("scored").and_then(Value::as_array).cloned())
        .unwrap_or_default();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Score your own headlines" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.7rem; line-height:1.5; max-width:92ch;",
                "One per line. The two Bitcoin lines below are the reason a general-purpose sentiment lexicon is unusable on financial text — they share a word and not a meaning."
            }
            textarea {
                class: "dex-trade-input",
                style: "width:100%; min-height:96px; font-family:inherit;",
                value: "{text}",
                oninput: move |event| text.set(event.value()),
            }
            button {
                r#type: "button",
                class: "dex-research-action montecarlo",
                style: "margin-top:0.5rem;",
                onclick: submit,
                i { class: "fas fa-flask" }
                span { "Score them" }
            }
            if !status.read().is_empty() {
                p { style: "color:#fca5a5; font-size:0.82rem;", "{status}" }
            }
            for entry in scored.iter() {
                div { style: "border-top:1px solid rgba(148,163,184,0.12); padding:0.55rem 0;",
                    div { style: "display:flex; justify-content:space-between; gap:0.6rem; align-items:flex-start; flex-wrap:wrap;",
                        div { style: "color:#e2e8f0; font-size:0.84rem; flex:1 1 320px;",
                            "{entry.get(\"headline\").and_then(Value::as_str).unwrap_or_default()}"
                        }
                        ToneBadge { sentiment: entry.get("sentiment").cloned().unwrap_or(Value::Null) }
                    }
                    ToneTerms { sentiment: entry.get("sentiment").cloned().unwrap_or(Value::Null) }
                }
            }
        }
    }
}

/// Chip style per tone. `unclear` is amber rather than grey on purpose: it is
/// an answer the classifier gave, not one it failed to give.
fn tone_chip(tone: &str) -> &'static str {
    match tone {
        "positive" => "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#34d399; background:rgba(5,46,29,0.9); border:1px solid #14532d; white-space:nowrap;",
        "negative" => "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#f87171; background:rgba(42,15,15,0.9); border:1px solid #4c1d1d; white-space:nowrap;",
        _ => "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#fbbf24; background:rgba(42,32,7,0.9); border:1px solid #4d3a0c; white-space:nowrap;",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three tones must be visually distinct, and `unclear` must not be
    /// styled as an absence — it is a call the classifier made.
    #[test]
    fn every_tone_has_its_own_chip() {
        let positive = tone_chip("positive");
        let negative = tone_chip("negative");
        let unclear = tone_chip("unclear");
        assert_ne!(positive, negative);
        assert_ne!(positive, unclear);
        assert_ne!(negative, unclear);
        assert!(!unclear.is_empty());
    }

    #[test]
    fn an_unknown_tone_falls_back_to_the_unclear_chip() {
        assert_eq!(tone_chip("something_new"), tone_chip("unclear"));
    }
}
