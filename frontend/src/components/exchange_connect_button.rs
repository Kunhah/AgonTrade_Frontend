//! Per-exchange "Connect" button + collapsible setup checklist.
//!
//! Renders next to the broker dropdown on the credential form. When the user picks an
//! exchange, this component fetches `GET /api/exchanges/{slug}/connect-guide` and shows:
//!   - **Manual-key exchanges** (Binance, Kraken, KuCoin, OKX, Bybit, MEXC, Bitget):
//!     a button that opens the exchange's API-key page in a new tab, plus a collapsible
//!     panel with the permissions/IP-whitelist/passphrase checklist.
//!   - **OAuth exchanges** (Coinbase): a single "Connect with Coinbase" button that
//!     redirects the current tab to the backend's OAuth start route. The callback
//!     persists the credential — nothing to paste back.
//!
//! Brokers without a corresponding guide (on-chain venues, niche exchanges) render
//! nothing — the existing manual paste form remains the fallback.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ConnectionGuide {
    pub exchange: String,
    pub slug: String,
    pub flow: ConnectFlow,
    pub deep_link: String,
    pub suggested_label: String,
    pub required_fields: Vec<String>,
    pub enable_permissions: Vec<String>,
    pub disable_permissions: Vec<String>,
    pub ip_whitelist_hint: Option<String>,
    pub help_url: String,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectFlow {
    ManualKey,
    // Mirrors the backend's explicit rename — the default snake_case heuristic
    // would split `OAuth` into `o_auth`, which is wrong on the wire.
    #[serde(rename = "oauth")]
    Oauth,
}

#[derive(Clone, Debug, PartialEq)]
enum LoadState {
    /// No broker selected yet, or the picked broker isn't backed by a guide.
    Inactive,
    Loading,
    Loaded(ConnectionGuide),
    Error(String),
}

/// Map a broker-dropdown slug (e.g. `binance_spot`, `kucoin_futures`) to a connect-guide
/// slug. Spot/futures venues on the same exchange share an API-key page, so they
/// collapse to the same guide. Returns `None` for on-chain or unsupported brokers.
fn connect_slug(broker_slug: &str) -> Option<&'static str> {
    match broker_slug.trim().to_ascii_lowercase().as_str() {
        "binance" | "binance_spot" | "binance_futures" => Some("binance"),
        "binance_us" | "binance-us" => Some("binance-us"),
        "coinbase" | "coinbase_pro" | "coinbase_advanced" => Some("coinbase"),
        "kraken" | "kraken_spot" | "kraken_futures" => Some("kraken"),
        "kucoin" | "kucoin_spot" | "kucoin_futures" => Some("kucoin"),
        "okx" | "okx_spot" | "okx_futures" => Some("okx"),
        "bybit" | "bybit_spot" | "bybit_perpetuals" | "bybit_futures" => Some("bybit"),
        "mexc" | "mexc_spot" | "mexc_futures" => Some("mexc"),
        "bitget" | "bitget_spot" | "bitget_futures" => Some("bitget"),
        // BloFin lists perps only, so there is no spot variant to collapse.
        "blofin" | "blofin_futures" => Some("blofin"),
        _ => None,
    }
}

#[component]
pub fn ExchangeConnectButton(language: Language, broker_slug: String) -> Element {
    let mut state = use_signal(|| LoadState::Inactive);
    let mut expanded = use_signal(|| false);

    // Re-run whenever the parent passes a new broker_slug — `use_reactive!` makes the
    // String prop a tracked dependency, otherwise the effect would only fire on mount.
    use_effect(use_reactive!(|broker_slug| {
        let Some(slug) = connect_slug(&broker_slug) else {
            state.set(LoadState::Inactive);
            expanded.set(false);
            return;
        };
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen_futures::spawn_local;
            state.set(LoadState::Loading);
            let slug = slug.to_string();
            spawn_local(async move {
                let url = format!("/api/exchanges/{slug}/connect-guide");
                match rest_json::<ConnectionGuide>("GET", &url, None).await {
                    Ok(g) => state.set(LoadState::Loaded(g)),
                    Err(e) => state.set(LoadState::Error(e)),
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = slug;
    }));

    // Bind to a local so the signal's read guard drops before the match arms'
    // temporaries do — otherwise `state` would still be borrowed at function exit.
    let current = state.read().clone();
    match current {
        LoadState::Inactive => rsx! {},
        LoadState::Loading => rsx! {
            div { style: "margin-top: 0.6rem; font-size: 0.85rem; color: rgba(148,163,184,0.8);",
                { t(language, "dashboard.brokers.connect.loading") }
            }
        },
        LoadState::Error(err) => rsx! {
            div { class: "agon-form-error", style: "margin-top: 0.6rem; font-size: 0.85rem;",
                { format!("{} {err}", t(language, "dashboard.brokers.connect.error")) }
            }
        },
        LoadState::Loaded(guide) => match guide.flow {
            ConnectFlow::Oauth => render_oauth(language, &guide),
            ConnectFlow::ManualKey => render_manual_key(language, &guide, expanded),
        },
    }
}

fn render_oauth(language: Language, guide: &ConnectionGuide) -> Element {
    let deep_link = guide.deep_link.clone();
    let label = format!(
        "{} {}",
        t(language, "dashboard.brokers.connect.oauth_button"),
        guide.exchange,
    );
    rsx! {
        div { style: "margin-top: 0.6rem;",
            button {
                class: "btn btn-primary-custom",
                style: "width: 100%; padding: 0.6rem 1rem;",
                r#type: "button",
                onclick: move |_| navigate_self(&deep_link),
                "{label}"
            }
            p { style: "margin: 0.4rem 0 0 0; font-size: 0.78rem; color: rgba(148,163,184,0.7);",
                { t(language, "dashboard.brokers.connect.oauth_hint") }
            }
        }
    }
}

fn render_manual_key(
    language: Language,
    guide: &ConnectionGuide,
    mut expanded: Signal<bool>,
) -> Element {
    let deep_link = guide.deep_link.clone();
    let open_label = format!(
        "{} {} ↗",
        t(language, "dashboard.brokers.connect.open_button"),
        guide.exchange,
    );
    let is_expanded = *expanded.read();
    let toggle_key = if is_expanded {
        "dashboard.brokers.connect.help_collapse"
    } else {
        "dashboard.brokers.connect.help_toggle"
    };

    rsx! {
        div { style: "margin-top: 0.6rem; display: flex; flex-direction: column; gap: 0.4rem;",
            div { style: "display: flex; gap: 0.5rem;",
                button {
                    class: "btn btn-outline-custom",
                    style: "flex: 1; padding: 0.55rem 1rem;",
                    r#type: "button",
                    onclick: move |_| open_in_new_tab(&deep_link),
                    "{open_label}"
                }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.55rem 0.9rem; font-size: 0.85rem;",
                    r#type: "button",
                    onclick: move |_| expanded.set(!is_expanded),
                    { t(language, toggle_key) }
                }
            }
            if is_expanded { { render_checklist(language, guide) } }
        }
    }
}

fn render_checklist(language: Language, guide: &ConnectionGuide) -> Element {
    let label = guide.suggested_label.clone();
    let required = humanize_list(&guide.required_fields);
    let enable = humanize_list(&guide.enable_permissions);
    let disable = humanize_list(&guide.disable_permissions);
    let ip_hint = guide.ip_whitelist_hint.clone();
    let help_url = guide.help_url.clone();
    let notes = guide.notes.clone();

    rsx! {
        div { class: "agon-panel agon-panel--tight",
            style: "padding: 0.7rem 0.9rem; display: flex; flex-direction: column; gap: 0.5rem; font-size: 0.83rem;",
            div {
                strong { { t(language, "dashboard.brokers.connect.suggested_label") } ": " }
                code { style: "background: rgba(148,163,184,0.12); padding: 0 0.3rem; border-radius: 3px;", "{label}" }
            }
            div {
                strong { { t(language, "dashboard.brokers.connect.required_fields") } ": " }
                "{required}"
            }
            div { style: "color: var(--accent-green, #4ade80);",
                strong { "✓ " { t(language, "dashboard.brokers.connect.enable_permissions") } ": " }
                "{enable}"
            }
            if !guide.disable_permissions.is_empty() {
                div { style: "color: #f87171;",
                    strong { "✕ " { t(language, "dashboard.brokers.connect.disable_permissions") } ": " }
                    "{disable}"
                }
            }
            if let Some(hint) = ip_hint {
                div {
                    strong { { t(language, "dashboard.brokers.connect.ip_whitelist") } ": " }
                    "{hint}"
                }
            }
            if !notes.is_empty() {
                div {
                    strong { { t(language, "dashboard.brokers.connect.notes") } ":" }
                    ul { style: "margin: 0.2rem 0 0 1.1rem; padding: 0;",
                        for note in notes.iter() {
                            li { "{note}" }
                        }
                    }
                }
            }
            a {
                href: "{help_url}",
                target: "_blank",
                rel: "noopener noreferrer",
                style: "color: var(--accent-cyan, #67e8f9); text-decoration: underline;",
                { t(language, "dashboard.brokers.connect.help_link") }
            }
        }
    }
}

/// `snake_case` → `Title Case`. Used for fields/permissions returned by the backend
/// (`api_key`, `spot_trade`, …). Avoids needing 14 extra i18n keys for each variant.
fn humanize(token: &str) -> String {
    token
        .split('_')
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().chain(chars).collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn humanize_list(items: &[String]) -> String {
    items.iter().map(|s| humanize(s)).collect::<Vec<_>>().join(", ")
}

/// Open the exchange page in a new tab — keeps the credential form visible so the
/// user can paste the key/secret back when they're done.
fn open_in_new_tab(url: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(window) = web_sys::window() {
            let _ = window.open_with_url_and_target(url, "_blank");
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = url;
}

/// OAuth flow: redirect the current tab so the backend callback returns to the same
/// browser session and lands the user back on our page with the credential persisted.
fn navigate_self(url: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(window) = web_sys::window() {
            let _ = window.location().set_href(url);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = url;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_mapping_collapses_spot_and_futures() {
        assert_eq!(connect_slug("binance_spot"), Some("binance"));
        assert_eq!(connect_slug("binance_futures"), Some("binance"));
        assert_eq!(connect_slug("kucoin_futures"), Some("kucoin"));
    }

    #[test]
    fn slug_mapping_handles_kebab_and_case() {
        assert_eq!(connect_slug("BINANCE-US"), Some("binance-us"));
        assert_eq!(connect_slug("  OKX  "), Some("okx"));
    }

    #[test]
    fn unsupported_brokers_return_none() {
        assert_eq!(connect_slug("pancakeswap"), None);
        assert_eq!(connect_slug("coinex"), None);
        assert_eq!(connect_slug(""), None);
    }

    #[test]
    fn humanize_handles_snake_case_and_empty() {
        assert_eq!(humanize("api_key"), "Api Key");
        assert_eq!(humanize("spot_trade"), "Spot Trade");
        assert_eq!(humanize("read"), "Read");
        assert_eq!(humanize(""), "");
    }
}
