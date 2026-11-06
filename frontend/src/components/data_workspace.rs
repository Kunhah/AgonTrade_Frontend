//! The dashboard's Data workspace: every data input a bot can consume, in one
//! place.
//!
//! | Sub-tab | Panel |
//! |---|---|
//! | Sentiment | `sentiment_panel::SentimentPanel` — the reading a bot's sentiment gate acts on |
//! | Data layer | `research_panel::ResearchDataPanel` — series catalogue, IC feature screen, uploads |
//! | Bot inputs | [`BotInputsReference`] — indicators, ML feature keys, `ext:` data-layer specs |
//!
//! The sub-tab is a signal owned by the dashboard so the header's sentiment
//! chip can open this workspace directly on the Sentiment tab.

use dioxus::prelude::*;
use serde_json::Value;

use crate::components::research_panel::{ResearchDataPanel, AXES, MACRO_SERIES};
use crate::components::sentiment_panel::SentimentPanel;
use crate::utils::http::rest_json;

pub const SUB_TABS: [(&str, &str, &str); 3] = [
    ("sentiment", "Sentiment", "fa-tachometer-alt"),
    ("layer", "Data layer", "fa-database"),
    ("inputs", "Bot inputs", "fa-list"),
];

const INK: &str = "#f8fafc";
const MUTED: &str = "rgba(148,163,184,0.72)";
const LINE: &str = "rgba(148,163,184,0.22)";
const TH: &str = "padding:0.4rem 0.5rem; border-bottom:1px solid rgba(148,163,184,0.22); text-align:left; font-weight:600;";
const TD: &str = "padding:0.4rem 0.5rem; border-bottom:1px solid rgba(148,163,184,0.22); vertical-align:top;";
const THEAD: &str = "color:rgba(148,163,184,0.72); font-size:0.68rem; text-transform:uppercase; letter-spacing:0.06em;";

#[component]
pub fn DataWorkspace(tab: Signal<String>) -> Element {
    let mut tab = tab;
    let current = tab.read().clone();
    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color:{INK}; font-weight:800; font-size:1.02rem;", "Data" }
            p { style: "color:{MUTED}; font-size:0.82rem; margin:0.3rem 0 0.8rem; line-height:1.5; max-width:92ch;",
                "Every input a bot can act on: the sentiment index its gate reads, the unified data layer behind ext: features (funding, order flow, open interest, basis, liquidations, macro, your uploads) with its signal screen, and the full list of indicator and feature keys a bot config accepts."
            }
            div { style: "display:flex; gap:0.4rem; flex-wrap:wrap;", role: "tablist",
                for (key, label, icon) in SUB_TABS.iter() {
                    button {
                        r#type: "button",
                        role: "tab",
                        "aria-selected": current == *key,
                        class: if current == *key { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                        onclick: {
                            let key = key.to_string();
                            move |_| tab.set(key.clone())
                        },
                        i { class: "fas {icon}", style: "margin-right: 0.4rem; opacity: 0.85;" }
                        "{label}"
                    }
                }
            }
        }
        match current.as_str() {
            "layer" => rsx! { ResearchDataPanel {} },
            "inputs" => rsx! { BotInputsReference {} },
            _ => rsx! { SentimentPanel {} },
        }
    }
}

/// What each data-layer spec kind provides, as written into `ml.feature_specs`.
const SPEC_KINDS: [(&str, &str, &str); 7] = [
    ("funding", "—", "Perp funding rate: level, z-score and cumulative"),
    ("taker_flow", "—", "Taker buy/sell flow and order-flow imbalance (OFI)"),
    ("open_interest", "—", "Open interest level and change"),
    ("basis", "—", "Spot–perp basis"),
    ("liquidations", "—", "Forced long/short liquidation flow"),
    ("macro", "dataset (FRED id)", "Daily macro series; use a 1d data timeframe"),
    ("custom", "dataset (your upload slug)", "Columns of a CSV you uploaded, as _lvl / _chg / _chgz"),
];

#[component]
fn BotInputsReference() -> Element {
    let mut indicators = use_signal(|| None::<Result<Vec<Value>, String>>);
    let mut features = use_signal(|| None::<Result<Value, String>>);

    use_hook(move || {
        spawn(async move {
            indicators.set(Some(rest_json::<Vec<Value>>("GET", "/api/bots/indicators", None).await));
            features.set(Some(rest_json::<Value>("GET", "/api/bots/ml/features", None).await));
        });
    });

    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let ind = indicators.read().clone();
    let feat = features.read().clone();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 12px;",
            div { style: "color:{INK}; font-weight:800; font-size:0.95rem;", "Data-layer specs (ext: features)" }
            p { style: "color:{MUTED}; font-size:0.78rem; margin:0.2rem 0 0.5rem; line-height:1.45; max-width:96ch;",
                "Each ext: feature key in a bot's ML config must be backed by one of these specs in feature_specs. Training resolves them from history and the live engine resolves the same specs live, so the model sees identical columns both times. The Data layer tab lists the exact columns per symbol and screens them for signal."
            }
            div { style: "overflow-x:auto;",
                table { style: "width:100%; border-collapse:collapse; font-size:0.8rem; min-width:560px; color:{INK};",
                    thead { tr { style: THEAD, th { style: TH, "kind" } th { style: TH, "Needs" } th { style: TH, "Provides" } th { style: TH, "Spec" } } }
                    tbody {
                        for (kind, needs, provides) in SPEC_KINDS.iter() {
                            tr {
                                td { style: "{TD} font-family:monospace;", "{kind}" }
                                td { style: "{TD} color:{MUTED};", "{needs}" }
                                td { style: TD, "{provides}" }
                                td { style: "{TD} font-family:monospace; font-size:0.74rem; color:{MUTED};",
                                    match *kind {
                                        "macro" => format!("{{\"kind\":\"macro\",\"dataset\":\"VIXCLS\"}}"),
                                        "custom" => format!("{{\"kind\":\"custom\",\"dataset\":\"mydata\"}}"),
                                        k => format!("{{\"kind\":\"{k}\"}}"),
                                    }
                                }
                            }
                        }
                    }
                }
            }
            p { style: "color:{MUTED}; font-size:0.76rem; margin:0.5rem 0 0;",
                "Macro datasets: "
                span { style: "font-family:monospace; color:{INK};", { MACRO_SERIES.join(", ") } }
                ". Exchange axes screened by default: "
                { AXES.iter().map(|(_, label)| *label).collect::<Vec<_>>().join(", ") }
                "."
            }
        }

        div { class: "dex-research-card", style: "margin-top: 12px;",
            div { style: "color:{INK}; font-weight:800; font-size:0.95rem;", "ML feature keys" }
            p { style: "color:{MUTED}; font-size:0.78rem; margin:0.2rem 0 0.5rem; line-height:1.45;",
                "Values accepted in ml.feature_keys besides ext: columns. Highlighted keys are the default set."
            }
            match feat {
                None => rsx! { p { style: "color:{MUTED}; font-size:0.8rem;", "Loading…" } },
                Some(Err(e)) => rsx! { p { style: "color:#fca5a5; font-size:0.8rem;", "{e}" } },
                Some(Ok(v)) if v.get("success").and_then(Value::as_bool) == Some(false) => rsx! {
                    p { style: "color:{MUTED}; font-size:0.8rem;", "{text(&v, \"error\")}" }
                },
                Some(Ok(v)) => {
                    let defaults: Vec<String> = v.get("default_features").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    let keys: Vec<String> = v.get("features").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    rsx! {
                        div { style: "display:flex; flex-wrap:wrap; gap:0.35rem;",
                            for k in keys.iter() {
                                span {
                                    style: if defaults.contains(k) { format!("font-family:monospace; font-size:0.76rem; padding:0.15rem 0.45rem; border-radius:6px; border:1px solid #9edcff; color:#9edcff;") } else { format!("font-family:monospace; font-size:0.76rem; padding:0.15rem 0.45rem; border-radius:6px; border:1px solid {LINE}; color:{INK};") },
                                    "{k}"
                                }
                            }
                        }
                    }
                }
            }
        }

        div { class: "dex-research-card", style: "margin-top: 12px;",
            div { style: "color:{INK}; font-weight:800; font-size:0.95rem;", "Indicators" }
            p { style: "color:{MUTED}; font-size:0.78rem; margin:0.2rem 0 0.5rem;", "Every indicator the signal engine computes, by category." }
            match ind {
                None => rsx! { p { style: "color:{MUTED}; font-size:0.8rem;", "Loading…" } },
                Some(Err(e)) => rsx! { p { style: "color:#fca5a5; font-size:0.8rem;", "{e}" } },
                Some(Ok(list)) => {
                    let mut rows = list.clone();
                    rows.sort_by_key(|r| (text(r, "category"), text(r, "name")));
                    rsx! {
                        div { style: "overflow-x:auto;",
                            table { style: "width:100%; border-collapse:collapse; font-size:0.8rem; color:{INK};",
                                thead { tr { style: THEAD, th { style: TH, "Category" } th { style: TH, "Indicator" } th { style: TH, "Description" } } }
                                tbody {
                                    for r in rows.iter() {
                                        tr {
                                            td { style: "{TD} color:{MUTED};", "{text(r, \"category\")}" }
                                            td { style: "{TD} font-weight:600;", "{text(r, \"name\")}" }
                                            td { style: TD, "{text(r, \"description\")}" }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_tabs_are_unique_and_include_sentiment() {
        let mut keys: Vec<&str> = SUB_TABS.iter().map(|(k, _, _)| *k).collect();
        assert!(keys.contains(&"sentiment"));
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len());
    }

    #[test]
    fn every_screened_axis_is_documented_as_a_spec_kind() {
        for (kind, _) in AXES.iter() {
            assert!(SPEC_KINDS.iter().any(|(k, _, _)| k == kind), "{kind} missing from SPEC_KINDS");
        }
    }
}
