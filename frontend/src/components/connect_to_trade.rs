//! "How do you want to trade?" — the one connection screen.
//!
//! Opened from the bot wizard, the dashboard's Connections tab and the
//! profile. The wallet is the default answer; an exchange API key is the
//! alternative. The user never picks a DEX or a perps protocol: spot orders
//! from the wallet go through our swap contract, which takes the cheapest
//! aggregator route, and leveraged orders go to the perps venue the backend
//! chooses. Connecting the wallet therefore means two one-time approvals,
//! shown as two steps:
//!
//! 1. token allowance + wallet link for on-chain spot ([`AllowanceApprovalCard`]);
//! 2. a trade-only agent for leveraged trading ([`HyperliquidConnect`]).

use dioxus::prelude::*;

use crate::components::allowance_approval::AllowanceApprovalCard;
use crate::components::hyperliquid_connect::HyperliquidConnect;
use crate::i18n::{t, Language};

#[derive(Props, Clone, PartialEq)]
pub struct ConnectToTradeProps {
    pub lang: Language,
    /// Show the leveraged-trading step first (the bot uses leverage).
    #[props(default)]
    pub futures_first: bool,
    /// Called after a step completes, so the caller can re-check what is
    /// connected.
    #[props(default)]
    pub on_changed: Option<EventHandler<()>>,
    /// Only the wallet steps, without the title and the wallet/exchange
    /// choice: the dashboard's Connections tab asks that question itself and
    /// shows the exchange-key form in place.
    #[props(default)]
    pub embedded: bool,
}

#[component]
pub fn ConnectToTradePanel(props: ConnectToTradeProps) -> Element {
    let language = props.lang;
    let mut method = use_signal(|| "wallet".to_string());
    let futures_done = use_signal(|| false);
    let on_changed = props.on_changed;

    let futures_step = rsx! {
        div { class: "connect-step", style: "display: grid; gap: 0.4rem;",
            div { class: "dex-section-title", { t(language, "connect.wallet.futures_title") } }
            p { style: "margin: 0; color: var(--text-muted); font-size: 0.9rem;", { t(language, "connect.wallet.futures_body") } }
            if *futures_done.read() {
                p { style: "margin: 0; color: var(--accent-brand);", "✓ " { t(language, "connect.wallet.done") } }
            } else {
                HyperliquidConnect {
                    language,
                    on_connected: move |_credential_id: String| {
                        let mut done = futures_done;
                        done.set(true);
                        if let Some(handler) = on_changed {
                            handler.call(());
                        }
                    },
                }
            }
        }
    };
    let spot_step = rsx! {
        div { class: "connect-step", style: "display: grid; gap: 0.4rem;",
            div { class: "dex-section-title", { t(language, "connect.wallet.spot_title") } }
            p { style: "margin: 0; color: var(--text-muted); font-size: 0.9rem;", { t(language, "connect.wallet.spot_body") } }
            AllowanceApprovalCard { lang: language }
            if let Some(handler) = on_changed {
                button {
                    r#type: "button",
                    class: "btn btn-outline-custom",
                    style: "justify-self: start;",
                    onclick: move |_| handler.call(()),
                    { t(language, "connect.wallet.recheck") }
                }
            }
        }
    };

    if props.embedded {
        return rsx! {
            div { class: "connect-to-trade eq-panel eq-panel--tight eq-panel--no-crosshair", style: "display: grid; gap: 1.25rem;",
                if props.futures_first {
                    {futures_step}
                    {spot_step}
                } else {
                    {spot_step}
                    {futures_step}
                }
            }
        };
    }

    rsx! {
        div { class: "connect-to-trade eq-panel eq-panel--tight eq-panel--no-crosshair", style: "display: grid; gap: 1rem;",
            div {
                h3 { style: "margin: 0; color: var(--text-light);", { t(language, "connect.title") } }
                p { style: "margin: 0.25rem 0 0; color: var(--text-muted);", { t(language, "connect.subtitle") } }
            }
            div { role: "radiogroup", style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem;",
                ConnectChoice {
                    selected: method.read().as_str() == "wallet",
                    title: t(language, "connect.choice.wallet"),
                    badge: Some(t(language, "connect.choice.recommended")),
                    body: t(language, "connect.choice.wallet_body"),
                    on_select: move |_| method.set("wallet".to_string()),
                }
                ConnectChoice {
                    selected: method.read().as_str() == "exchange",
                    title: t(language, "connect.choice.exchange"),
                    badge: None,
                    body: t(language, "connect.choice.exchange_body"),
                    on_select: move |_| method.set("exchange".to_string()),
                }
            }
            if method.read().as_str() == "wallet" {
                if props.futures_first {
                    {futures_step}
                    {spot_step}
                } else {
                    {spot_step}
                    {futures_step}
                }
            } else {
                div { style: "display: grid; gap: 0.5rem;",
                    p { style: "margin: 0; color: var(--text-muted);", { t(language, "connect.exchange.body") } }
                    a {
                        class: "btn btn-primary",
                        style: "justify-self: start;",
                        href: format!("/{}/dashboard?tab=connections&method=exchange", language.as_path()),
                        target: "_blank",
                        rel: "noopener",
                        { t(language, "connect.exchange.cta") }
                    }
                }
            }
        }
    }
}

#[derive(Props, Clone, PartialEq)]
struct ConnectChoiceProps {
    selected: bool,
    title: &'static str,
    badge: Option<&'static str>,
    body: &'static str,
    on_select: EventHandler<()>,
}

#[component]
fn ConnectChoice(props: ConnectChoiceProps) -> Element {
    rsx! {
        button {
            r#type: "button",
            role: "radio",
            "aria-checked": if props.selected { "true" } else { "false" },
            class: "btn",
            style: format!(
                "text-align: left; display: grid; gap: 0.3rem; padding: 0.9rem 1rem; border-radius: 16px; color: var(--text-light); border: 1px solid {}; background: {};",
                if props.selected { "rgba(52, 211, 153, 0.7)" } else { "rgba(148, 163, 184, 0.2)" },
                if props.selected { "rgba(0, 43, 134, 0.45)" } else { "rgba(10, 14, 22, 0.6)" },
            ),
            onclick: move |_| props.on_select.call(()),
            div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.5rem;",
                strong { "{props.title}" }
                if let Some(badge) = props.badge {
                    span { class: "eq-pill eq-pill--accent", style: "font-size: 0.7rem;", "{badge}" }
                }
            }
            span { style: "color: var(--text-muted); font-size: 0.88rem; line-height: 1.5;", "{props.body}" }
        }
    }
}
