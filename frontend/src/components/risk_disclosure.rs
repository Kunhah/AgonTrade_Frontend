#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

//! Automated-trading risk disclosure UX:
//! * [`RiskDisclosureModal`] — an explicit, blocking acknowledgement shown the
//!   first time a user launches a bot (acceptance is remembered locally).
//! * [`RiskDisclosureBanner`] — a persistent "not financial advice / past
//!   performance ≠ future results" notice for the dashboard, marketplace, and
//!   leaderboard surfaces.

use dioxus::prelude::*;

use crate::i18n::{t, Language};

const RISK_ACK_STORAGE_KEY: &str = "agon_risk_ack_v1";

/// Whether this browser has already acknowledged the trading-risk disclosure.
/// On non-web targets there is no bot launch path that places real orders, so
/// we treat it as acknowledged to avoid a pointless prompt.
pub fn risk_disclosure_acknowledged() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item(RISK_ACK_STORAGE_KEY).ok().flatten())
            .as_deref()
            == Some("accepted")
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        true
    }
}

/// Record that the user has acknowledged the trading-risk disclosure.
pub fn persist_risk_disclosure() {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.set_item(RISK_ACK_STORAGE_KEY, "accepted");
        }
    }
}

/// Blocking modal a first-time launcher must accept before a bot is created.
/// The parent owns visibility and reacts to `on_accept` / `on_cancel`.
#[component]
pub fn RiskDisclosureModal(
    lang: Language,
    on_accept: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    let mut agreed = use_signal(|| false);

    rsx! {
        div {
            style: "position: fixed; inset: 0; z-index: 1400; display: flex; align-items: center; justify-content: center; padding: 1rem; background: rgba(2, 6, 12, 0.72); backdrop-filter: blur(4px);",
            onclick: move |_| on_cancel.call(()),
            div {
                style: "width: min(560px, 100%); max-height: min(90vh, 42rem); overflow: auto; padding: clamp(1.1rem, 4vw, 1.6rem); border-radius: 20px; border: 1px solid rgba(251, 191, 36, 0.3); background: linear-gradient(165deg, rgba(8, 14, 24, 0.99), rgba(12, 18, 26, 0.98)); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);",
                onclick: move |evt| evt.stop_propagation(),
                span {
                    style: "display: inline-flex; align-items: center; padding: 0.26rem 0.6rem; border-radius: 999px; background: rgba(251, 191, 36, 0.14); border: 1px solid rgba(251, 191, 36, 0.28); color: #fde68a; font-size: 0.7rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase;",
                    { t(lang, "risk.modal.badge") }
                }
                h2 {
                    style: "margin: 0.7rem 0 0.5rem; color: var(--text-light); font-size: clamp(1.1rem, 4vw, 1.3rem); letter-spacing: -0.02em;",
                    { t(lang, "risk.modal.title") }
                }
                p {
                    style: "margin: 0 0 0.8rem; color: var(--text-muted); line-height: 1.6; font-size: 0.9rem;",
                    { t(lang, "risk.modal.body") }
                }
                ul {
                    style: "margin: 0 0 1rem; padding-left: 1.1rem; color: var(--text-muted); line-height: 1.6; font-size: 0.88rem;",
                    li { { t(lang, "risk.modal.point1") } }
                    li { { t(lang, "risk.modal.point2") } }
                    li { { t(lang, "risk.modal.point3") } }
                }
                label {
                    style: "display: flex; gap: 0.55rem; align-items: flex-start; cursor: pointer; color: var(--text-light); font-size: 0.9rem; line-height: 1.5;",
                    input {
                        r#type: "checkbox",
                        checked: *agreed.read(),
                        onchange: move |_| {
                            let current = *agreed.read();
                            agreed.set(!current);
                        },
                    }
                    span { { t(lang, "risk.modal.checkbox") } }
                }
                div {
                    style: "display: flex; gap: 0.6rem; flex-wrap: wrap; margin-top: 1.2rem;",
                    button {
                        r#type: "button",
                        class: "btn btn-outline-custom",
                        onclick: move |_| on_cancel.call(()),
                        { t(lang, "risk.modal.cancel") }
                    }
                    button {
                        r#type: "button",
                        class: "btn btn-primary-custom",
                        disabled: !*agreed.read(),
                        onclick: move |_| {
                            if *agreed.read() {
                                on_accept.call(());
                            }
                        },
                        { t(lang, "risk.modal.accept") }
                    }
                }
            }
        }
    }
}

/// Persistent, non-blocking risk/disclaimer banner for analytics-heavy pages.
///
/// `compact` renders a tighter, smaller-type variant for embedding inline next
/// to a specific control (e.g. directly above the bot creation form) where the
/// full-size page banner would be too heavy.
#[component]
pub fn RiskDisclosureBanner(lang: Language, #[props(default = false)] compact: bool) -> Element {
    let style = if compact {
        "margin: 0 0 0.6rem; padding: 0.4rem 0.65rem; border-radius: 8px; border: 1px solid rgba(251, 191, 36, 0.3); background: rgba(251, 191, 36, 0.08); color: #fde68a; font-size: 0.72rem; line-height: 1.4;"
    } else {
        "margin: 0 0 1rem; padding: 0.7rem 0.95rem; border-radius: 10px; border: 1px solid rgba(251, 191, 36, 0.3); background: rgba(251, 191, 36, 0.08); color: #fde68a; font-size: 0.82rem; line-height: 1.5;"
    };
    rsx! {
        div {
            style: "{style}",
            { t(lang, "risk.banner.text") }
        }
    }
}
