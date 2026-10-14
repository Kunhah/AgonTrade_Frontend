#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::beginner_explain::BeginnerCallout;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, broker_api_guide_seo};

#[derive(Clone, Copy, PartialEq, Eq)]
enum BrokerKind {
    BinanceSpot,
    BinanceFutures,
    Bybit,
    Okx,
    Coinbase,
    Kraken,
    KrakenFutures,
    KuCoin,
    Mexc,
    Bitget,
    BloFin,
    CoinEx,
    Onchain,
}

impl BrokerKind {
    fn slug(self) -> &'static str {
        match self {
            Self::BinanceSpot => "binance-spot",
            Self::BinanceFutures => "binance-futures",
            Self::Bybit => "bybit",
            Self::Okx => "okx",
            Self::Coinbase => "coinbase",
            Self::Kraken => "kraken",
            Self::KrakenFutures => "kraken-futures",
            Self::KuCoin => "kucoin",
            Self::Mexc => "mexc",
            Self::Bitget => "bitget",
            Self::BloFin => "blofin",
            Self::CoinEx => "coinex",
            Self::Onchain => "onchain",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::BinanceSpot => "🟡",
            Self::BinanceFutures => "🟠",
            Self::Bybit => "⚫",
            Self::Okx => "⬛",
            Self::Coinbase => "🔵",
            Self::Kraken => "🟣",
            Self::KrakenFutures => "🔮",
            Self::KuCoin => "🟢",
            Self::Mexc => "🔷",
            Self::Bitget => "🌀",
            Self::BloFin => "🔺",
            Self::CoinEx => "💠",
            Self::Onchain => "⛓",
        }
    }
}

/// A "what you'll need" chip. Pure technical field names (e.g. "API Key",
/// "Secret Key", "Passphrase") are kept as verbatim literals so users see the
/// exact field labels their exchange shows. Items with explanatory prose are
/// translated via an i18n key.
enum Need {
    /// Copy-verbatim technical literal — rendered as-is in every language.
    Lit(&'static str),
    /// Translatable label — resolved through `t(lang, key)`.
    Key(&'static str),
}

impl Need {
    fn text(&self, lang: Language) -> &'static str {
        match self {
            Need::Lit(s) => s,
            Need::Key(k) => t(lang, k),
        }
    }
}

/// One step of a broker setup guide. `title_key`/`body_key` resolve through the
/// i18n table; the step body may contain copy-verbatim technical literals
/// (permission names, menu paths) baked into the translation values.
struct Step {
    title_key: &'static str,
    body_key: &'static str,
}

struct Broker {
    kind: BrokerKind,
    /// Brand name — never translated.
    label: &'static str,
    section_title_key: &'static str,
    summary_key: &'static str,
    needs: &'static [Need],
    /// Official exchange docs URL — never translated.
    docs_url: &'static str,
    steps: &'static [Step],
}

#[component]
pub fn BrokerApiGuidePage(lang: Language) -> Element {
    let seo_content = broker_api_guide_seo(lang);

    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut active = use_signal(|| BrokerKind::BinanceSpot);
    let current = *active.read();

    rsx! {
        style { {PAGE_CSS} }

        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { class: "main-content bag-shell",

            // Soft background glow
            div { class: "bag-orb bag-orb-left", aria_hidden: "true" }
            div { class: "bag-orb bag-orb-right", aria_hidden: "true" }

            section { class: "bag-hero",
                span { class: "bag-eyebrow", { t(lang, "broker_api.eyebrow") } }
                h1 { class: "bag-title", { t(lang, "broker_api.title") } }
                p { class: "bag-lede", { t(lang, "broker_api.lede") } }
            }

            BeginnerCallout {
                title: t(lang, "broker_api.why_title").to_string(),
                body: t(lang, "broker_api.why_body").to_string(),
            }

            div { class: "bag-layout",
                aside { class: "bag-sidebar",
                    p { class: "bag-sidebar-title", { t(lang, "broker_api.sidebar_title") } }
                    nav { class: "bag-sidebar-nav",
                        for b in BROKERS.iter() {
                            {
                                let kind = b.kind;
                                let is_active = kind == current;
                                let label = b.label;
                                let icon = kind.icon();
                                let cls = if is_active { "bag-sidebar-item bag-sidebar-item-active" } else { "bag-sidebar-item" };
                                rsx! {
                                    button {
                                        r#type: "button",
                                        class: "{cls}",
                                        onclick: move |_| active.set(kind),
                                        span { class: "bag-sidebar-icon", "{icon}" }
                                        span { class: "bag-sidebar-label", "{label}" }
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "bag-content",
                    // Mobile-friendly pill row of brokers (visible on small screens)
                    div { class: "bag-pill-row",
                        for b in BROKERS.iter() {
                            {
                                let kind = b.kind;
                                let is_active = kind == current;
                                let label = b.label;
                                let cls = if is_active { "bag-pill bag-pill-active" } else { "bag-pill" };
                                rsx! {
                                    button {
                                        r#type: "button",
                                        class: "{cls}",
                                        onclick: move |_| active.set(kind),
                                        "{label}"
                                    }
                                }
                            }
                        }
                    }

                    BrokerSection { lang: lang, current: current }

                    section { class: "bag-security",
                        div { class: "bag-security-head",
                            span { class: "bag-security-icon", "🛡" }
                            h2 { class: "bag-security-title", { t(lang, "broker_api.security_title") } }
                        }
                        ul { class: "bag-security-list",
                            for key in SECURITY_ITEM_KEYS.iter() {
                                li { { t(lang, key) } }
                            }
                        }
                    }

                    div { class: "bag-footer",
                        { t(lang, "broker_api.footer_intro") }
                        " "
                        a { href: format!("/{}/dashboard", lang.as_path()), class: "bag-footer-link", { t(lang, "broker_api.footer_dashboard_label") } }
                        " · "
                        a { href: format!("/{}/trading-presets", lang.as_path()), class: "bag-footer-link", { t(lang, "broker_api.footer_copy_label") } }
                        "."
                    }
                }
            }
        }
    }
}

#[component]
fn BrokerSection(lang: Language, current: BrokerKind) -> Element {
    let broker = BROKERS
        .iter()
        .find(|b| b.kind == current)
        .unwrap_or(&BROKERS[0]);

    rsx! {
        section { id: "{broker.kind.slug()}", class: "bag-section",
            header { class: "bag-section-head",
                div { class: "bag-section-headline",
                    span { class: "bag-section-icon", "{broker.kind.icon()}" }
                    h2 { class: "bag-section-title", { t(lang, broker.section_title_key) } }
                }
                p { class: "bag-section-summary",
                    span { class: "bag-section-summary-label", { t(lang, "broker_api.summary_label") } }
                    " "
                    { t(lang, broker.summary_key) }
                }
                div { class: "bag-section-meta",
                    div { class: "bag-section-meta-block",
                        span { class: "bag-section-meta-label", { t(lang, "broker_api.needs_label") } }
                        div { class: "bag-chip-row",
                            for n in broker.needs.iter() {
                                span { class: "bag-chip", { n.text(lang) } }
                            }
                        }
                    }
                    a {
                        class: "bag-docs-link",
                        href: "{broker.docs_url}",
                        target: "_blank",
                        rel: "noopener noreferrer",
                        span { class: "bag-docs-icon", "↗" }
                        span { { t(lang, "broker_api.docs_label") } }
                    }
                }
            }

            div { class: "bag-steps-head",
                span { class: "bag-steps-label", { t(lang, "broker_api.steps_label") } }
            }

            ol { class: "bag-steps",
                for (i, step) in broker.steps.iter().enumerate() {
                    li { key: "{i}", class: "bag-step",
                        div { class: "bag-step-number", "{i + 1}" }
                        div { class: "bag-step-body",
                            strong { class: "bag-step-title", { t(lang, step.title_key) } }
                            p { class: "bag-step-text", { t(lang, step.body_key) } }
                        }
                    }
                }
            }
        }
    }
}

// ----------------- Content (i18n-keyed) -----------------

const SECURITY_ITEM_KEYS: &[&str] = &[
    "broker_api.security.item1",
    "broker_api.security.item2",
    "broker_api.security.item3",
    "broker_api.security.item4",
    "broker_api.security.item5",
];

const BROKERS: &[Broker] = &[
    Broker {
        kind: BrokerKind::BinanceSpot,
        label: "Binance Spot",
        section_title_key: "broker_api.binance_spot.section_title",
        summary_key: "broker_api.binance_spot.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key")],
        docs_url: "https://www.binance.com/en/support/faq/360002502072",
        steps: &[
            Step { title_key: "broker_api.binance_spot.step1.title", body_key: "broker_api.binance_spot.step1.body" },
            Step { title_key: "broker_api.binance_spot.step2.title", body_key: "broker_api.binance_spot.step2.body" },
            Step { title_key: "broker_api.binance_spot.step3.title", body_key: "broker_api.binance_spot.step3.body" },
            Step { title_key: "broker_api.binance_spot.step4.title", body_key: "broker_api.binance_spot.step4.body" },
            Step { title_key: "broker_api.binance_spot.step5.title", body_key: "broker_api.binance_spot.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::BinanceFutures,
        label: "Binance Futures",
        section_title_key: "broker_api.binance_futures.section_title",
        summary_key: "broker_api.binance_futures.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key")],
        docs_url: "https://www.binance.com/en/support/faq/how-to-create-api-keys-on-binance-360002502072",
        steps: &[
            Step { title_key: "broker_api.binance_futures.step1.title", body_key: "broker_api.binance_futures.step1.body" },
            Step { title_key: "broker_api.binance_futures.step2.title", body_key: "broker_api.binance_futures.step2.body" },
            Step { title_key: "broker_api.binance_futures.step3.title", body_key: "broker_api.binance_futures.step3.body" },
            Step { title_key: "broker_api.binance_futures.step4.title", body_key: "broker_api.binance_futures.step4.body" },
            Step { title_key: "broker_api.binance_futures.step5.title", body_key: "broker_api.binance_futures.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::Bybit,
        label: "Bybit",
        section_title_key: "broker_api.bybit.section_title",
        summary_key: "broker_api.bybit.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key")],
        docs_url: "https://www.bybit.com/app/user/api-management",
        steps: &[
            Step { title_key: "broker_api.bybit.step1.title", body_key: "broker_api.bybit.step1.body" },
            Step { title_key: "broker_api.bybit.step2.title", body_key: "broker_api.bybit.step2.body" },
            Step { title_key: "broker_api.bybit.step3.title", body_key: "broker_api.bybit.step3.body" },
            Step { title_key: "broker_api.bybit.step4.title", body_key: "broker_api.bybit.step4.body" },
            Step { title_key: "broker_api.bybit.step5.title", body_key: "broker_api.bybit.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::Okx,
        label: "OKX",
        section_title_key: "broker_api.okx.section_title",
        summary_key: "broker_api.okx.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key"), Need::Lit("Passphrase")],
        docs_url: "https://www.okx.com/account/my-api",
        steps: &[
            Step { title_key: "broker_api.okx.step1.title", body_key: "broker_api.okx.step1.body" },
            Step { title_key: "broker_api.okx.step2.title", body_key: "broker_api.okx.step2.body" },
            Step { title_key: "broker_api.okx.step3.title", body_key: "broker_api.okx.step3.body" },
            Step { title_key: "broker_api.okx.step4.title", body_key: "broker_api.okx.step4.body" },
            Step { title_key: "broker_api.okx.step5.title", body_key: "broker_api.okx.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::Coinbase,
        label: "Coinbase Advanced",
        section_title_key: "broker_api.coinbase.section_title",
        summary_key: "broker_api.coinbase.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key"), Need::Lit("Passphrase")],
        docs_url: "https://www.coinbase.com/settings/api",
        steps: &[
            Step { title_key: "broker_api.coinbase.step1.title", body_key: "broker_api.coinbase.step1.body" },
            Step { title_key: "broker_api.coinbase.step2.title", body_key: "broker_api.coinbase.step2.body" },
            Step { title_key: "broker_api.coinbase.step3.title", body_key: "broker_api.coinbase.step3.body" },
            Step { title_key: "broker_api.coinbase.step4.title", body_key: "broker_api.coinbase.step4.body" },
            Step { title_key: "broker_api.coinbase.step5.title", body_key: "broker_api.coinbase.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::Kraken,
        label: "Kraken",
        section_title_key: "broker_api.kraken.section_title",
        summary_key: "broker_api.kraken.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Private Key")],
        docs_url: "https://www.kraken.com/u/security/api",
        steps: &[
            Step { title_key: "broker_api.kraken.step1.title", body_key: "broker_api.kraken.step1.body" },
            Step { title_key: "broker_api.kraken.step2.title", body_key: "broker_api.kraken.step2.body" },
            Step { title_key: "broker_api.kraken.step3.title", body_key: "broker_api.kraken.step3.body" },
            Step { title_key: "broker_api.kraken.step4.title", body_key: "broker_api.kraken.step4.body" },
            Step { title_key: "broker_api.kraken.step5.title", body_key: "broker_api.kraken.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::KrakenFutures,
        label: "Kraken Futures",
        section_title_key: "broker_api.kraken_futures.section_title",
        summary_key: "broker_api.kraken_futures.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Private Key")],
        docs_url: "https://futures.kraken.com/trade/api-keys",
        steps: &[
            Step { title_key: "broker_api.kraken_futures.step1.title", body_key: "broker_api.kraken_futures.step1.body" },
            Step { title_key: "broker_api.kraken_futures.step2.title", body_key: "broker_api.kraken_futures.step2.body" },
            Step { title_key: "broker_api.kraken_futures.step3.title", body_key: "broker_api.kraken_futures.step3.body" },
            Step { title_key: "broker_api.kraken_futures.step4.title", body_key: "broker_api.kraken_futures.step4.body" },
            Step { title_key: "broker_api.kraken_futures.step5.title", body_key: "broker_api.kraken_futures.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::KuCoin,
        label: "KuCoin",
        section_title_key: "broker_api.kucoin.section_title",
        summary_key: "broker_api.kucoin.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key"), Need::Lit("Passphrase")],
        docs_url: "https://www.kucoin.com/account/api",
        steps: &[
            Step { title_key: "broker_api.kucoin.step1.title", body_key: "broker_api.kucoin.step1.body" },
            Step { title_key: "broker_api.kucoin.step2.title", body_key: "broker_api.kucoin.step2.body" },
            Step { title_key: "broker_api.kucoin.step3.title", body_key: "broker_api.kucoin.step3.body" },
            Step { title_key: "broker_api.kucoin.step4.title", body_key: "broker_api.kucoin.step4.body" },
            Step { title_key: "broker_api.kucoin.step5.title", body_key: "broker_api.kucoin.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::Mexc,
        label: "MEXC",
        section_title_key: "broker_api.mexc.section_title",
        summary_key: "broker_api.mexc.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key")],
        docs_url: "https://www.mexc.com/user/openapi",
        steps: &[
            Step { title_key: "broker_api.mexc.step1.title", body_key: "broker_api.mexc.step1.body" },
            Step { title_key: "broker_api.mexc.step2.title", body_key: "broker_api.mexc.step2.body" },
            Step { title_key: "broker_api.mexc.step3.title", body_key: "broker_api.mexc.step3.body" },
            Step { title_key: "broker_api.mexc.step4.title", body_key: "broker_api.mexc.step4.body" },
            Step { title_key: "broker_api.mexc.step5.title", body_key: "broker_api.mexc.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::Bitget,
        label: "Bitget",
        section_title_key: "broker_api.bitget.section_title",
        summary_key: "broker_api.bitget.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key"), Need::Lit("Passphrase")],
        docs_url: "https://www.bitget.com/account/newapi",
        steps: &[
            Step { title_key: "broker_api.bitget.step1.title", body_key: "broker_api.bitget.step1.body" },
            Step { title_key: "broker_api.bitget.step2.title", body_key: "broker_api.bitget.step2.body" },
            Step { title_key: "broker_api.bitget.step3.title", body_key: "broker_api.bitget.step3.body" },
            Step { title_key: "broker_api.bitget.step4.title", body_key: "broker_api.bitget.step4.body" },
            Step { title_key: "broker_api.bitget.step5.title", body_key: "broker_api.bitget.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::BloFin,
        label: "BloFin",
        section_title_key: "broker_api.blofin.section_title",
        summary_key: "broker_api.blofin.summary",
        needs: &[Need::Lit("API Key"), Need::Lit("Secret Key"), Need::Lit("Passphrase")],
        docs_url: "https://blofin.com/account/apis",
        steps: &[
            Step { title_key: "broker_api.blofin.step1.title", body_key: "broker_api.blofin.step1.body" },
            Step { title_key: "broker_api.blofin.step2.title", body_key: "broker_api.blofin.step2.body" },
            Step { title_key: "broker_api.blofin.step3.title", body_key: "broker_api.blofin.step3.body" },
            Step { title_key: "broker_api.blofin.step4.title", body_key: "broker_api.blofin.step4.body" },
            Step { title_key: "broker_api.blofin.step5.title", body_key: "broker_api.blofin.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::CoinEx,
        label: "CoinEx",
        section_title_key: "broker_api.coinex.section_title",
        summary_key: "broker_api.coinex.summary",
        needs: &[Need::Lit("Access ID"), Need::Lit("Secret Key")],
        docs_url: "https://www.coinex.com/apikey",
        steps: &[
            Step { title_key: "broker_api.coinex.step1.title", body_key: "broker_api.coinex.step1.body" },
            Step { title_key: "broker_api.coinex.step2.title", body_key: "broker_api.coinex.step2.body" },
            Step { title_key: "broker_api.coinex.step3.title", body_key: "broker_api.coinex.step3.body" },
            Step { title_key: "broker_api.coinex.step4.title", body_key: "broker_api.coinex.step4.body" },
            Step { title_key: "broker_api.coinex.step5.title", body_key: "broker_api.coinex.step5.body" },
        ],
    },
    Broker {
        kind: BrokerKind::Onchain,
        label: "On-chain wallet",
        section_title_key: "broker_api.onchain.section_title",
        summary_key: "broker_api.onchain.summary",
        needs: &[
            Need::Key("broker_api.onchain.need_wallet"),
            Need::Key("broker_api.onchain.need_gas"),
            Need::Lit("USDC / USDT"),
        ],
        docs_url: "https://revoke.cash/",
        steps: &[
            Step { title_key: "broker_api.onchain.step1.title", body_key: "broker_api.onchain.step1.body" },
            Step { title_key: "broker_api.onchain.step2.title", body_key: "broker_api.onchain.step2.body" },
            Step { title_key: "broker_api.onchain.step3.title", body_key: "broker_api.onchain.step3.body" },
            Step { title_key: "broker_api.onchain.step4.title", body_key: "broker_api.onchain.step4.body" },
            Step { title_key: "broker_api.onchain.step5.title", body_key: "broker_api.onchain.step5.body" },
        ],
    },
];

// ----------------- CSS -----------------

const PAGE_CSS: &str = r#"
.bag-shell {
    position: relative;
    max-width: 1200px;
    margin: 0 auto;
    padding: 5.5rem 1.25rem 4rem;
    color: var(--text-primary, #edf3f8);
    overflow: hidden;
}

.bag-orb {
    position: absolute;
    width: 480px;
    height: 480px;
    border-radius: 50%;
    filter: blur(120px);
    opacity: 0.35;
    pointer-events: none;
    z-index: 0;
}
.bag-orb-left {
    top: 4rem;
    left: -8rem;
    background: radial-gradient(circle, rgba(0, 178, 252, 0.55), transparent 60%);
}
.bag-orb-right {
    top: 16rem;
    right: -10rem;
    background: radial-gradient(circle, rgba(94,234,212,0.35), transparent 60%);
}

.bag-hero {
    position: relative;
    z-index: 1;
    margin-bottom: 1.25rem;
}
.bag-eyebrow {
    display: inline-block;
    padding: 0.28rem 0.7rem;
    border: 1px solid rgba(0, 178, 252, 0.315);
    color: #a6e1ff;
    border-radius: 999px;
    font-size: 0.72rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-weight: 600;
}
.bag-title {
    margin: 0.6rem 0 0.5rem;
    font-size: clamp(1.7rem, 3.4vw, 2.3rem);
    line-height: 1.2;
    background: linear-gradient(90deg, #ffffff 0%, #a6e1ff 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
}
.bag-lede {
    margin: 0;
    color: var(--text-muted, #8a98a8);
    max-width: 72ch;
    line-height: 1.65;
    font-size: 1rem;
}

.bag-layout {
    position: relative;
    z-index: 1;
    display: grid;
    grid-template-columns: 260px minmax(0, 1fr);
    gap: 2rem;
    margin-top: 1.25rem;
    align-items: start;
}

.bag-sidebar {
    position: sticky;
    top: 5.5rem;
    padding: 1rem;
    border: 1px solid rgba(148,163,184,0.18);
    border-radius: 14px;
    background: rgba(15,23,42,0.55);
    backdrop-filter: blur(6px);
    max-height: calc(100vh - 7rem);
    overflow-y: auto;
}
.bag-sidebar-title {
    margin: 0 0 0.65rem;
    font-size: 0.7rem;
    text-transform: uppercase;
    letter-spacing: 0.12em;
    color: var(--text-muted, #8a98a8);
}
.bag-sidebar-nav {
    display: flex;
    flex-direction: column;
    gap: 0.18rem;
}
.bag-sidebar-item {
    appearance: none;
    background: transparent;
    border: 1px solid transparent;
    border-left: 2px solid transparent;
    color: var(--text-secondary, #c8d2dc);
    padding: 0.5rem 0.65rem;
    border-radius: 8px;
    cursor: pointer;
    text-align: left;
    font-size: 0.9rem;
    display: flex;
    align-items: center;
    gap: 0.55rem;
    transition: background 0.15s ease, color 0.15s ease, border-color 0.15s ease;
}
.bag-sidebar-item:hover {
    background: rgba(0, 178, 252, 0.056);
    color: #a6e1ff;
    border-left-color: rgba(0, 178, 252, 0.55);
}
.bag-sidebar-item-active {
    background: rgba(0, 178, 252, 0.098);
    color: #a6e1ff;
    border-left-color: #00b2fc;
}
.bag-sidebar-icon {
    width: 1.4rem;
    text-align: center;
    font-size: 1rem;
}
.bag-sidebar-label {
    flex: 1;
    line-height: 1.2;
}

.bag-content {
    min-width: 0;
}

.bag-pill-row {
    display: none;
    gap: 0.4rem;
    flex-wrap: wrap;
    margin-bottom: 1rem;
}
.bag-pill {
    appearance: none;
    cursor: pointer;
    padding: 0.45rem 0.85rem;
    border-radius: 999px;
    background: transparent;
    color: var(--text-primary, #edf3f8);
    border: 1px solid rgba(148,163,184,0.35);
    font-weight: 600;
    font-size: 0.82rem;
}
.bag-pill-active {
    background: #00b2fc;
    color: #02110b;
    border-color: #00b2fc;
}

.bag-section {
    padding: 1.5rem;
    border: 1px solid rgba(148,163,184,0.18);
    border-radius: 16px;
    background:
        linear-gradient(180deg, rgba(0, 178, 252, 0.042) 0%, rgba(15,23,42,0.55) 60%);
    box-shadow: 0 18px 42px rgba(0,0,0,0.18);
}
.bag-section-head {
    margin-bottom: 1.25rem;
    display: grid;
    gap: 0.65rem;
}
.bag-section-headline {
    display: flex;
    align-items: center;
    gap: 0.6rem;
}
.bag-section-icon {
    width: 2.25rem;
    height: 2.25rem;
    border-radius: 10px;
    background: rgba(0, 178, 252, 0.098);
    border: 1px solid rgba(0, 178, 252, 0.245);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 1.2rem;
}
.bag-section-title {
    margin: 0;
    font-size: clamp(1.1rem, 2.2vw, 1.35rem);
    font-weight: 700;
    color: var(--text-primary, #edf3f8);
}
.bag-section-summary {
    margin: 0;
    color: var(--text-secondary, #c8d2dc);
    font-size: 0.94rem;
    line-height: 1.6;
}
.bag-section-summary-label {
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.7rem;
    color: #a6e1ff;
    font-weight: 700;
    margin-right: 0.25rem;
}
.bag-section-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
    padding-top: 0.65rem;
    border-top: 1px dashed rgba(148,163,184,0.18);
}
.bag-section-meta-block {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    flex-wrap: wrap;
}
.bag-section-meta-label {
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.7rem;
    color: var(--text-muted, #8a98a8);
    font-weight: 600;
}
.bag-chip-row {
    display: flex;
    gap: 0.35rem;
    flex-wrap: wrap;
}
.bag-chip {
    padding: 0.22rem 0.65rem;
    border-radius: 999px;
    background: rgba(148,163,184,0.10);
    border: 1px solid rgba(148,163,184,0.28);
    color: var(--text-secondary, #c8d2dc);
    font-size: 0.78rem;
    font-weight: 500;
}
.bag-docs-link {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.42rem 0.85rem;
    border-radius: 10px;
    border: 1px solid rgba(0, 178, 252, 0.245);
    background: rgba(0, 178, 252, 0.07);
    color: #a6e1ff;
    text-decoration: none;
    font-size: 0.85rem;
    font-weight: 600;
    transition: background 0.15s ease, border-color 0.15s ease;
}
.bag-docs-link:hover {
    background: rgba(0, 178, 252, 0.126);
    border-color: rgba(0, 178, 252, 0.6);
}
.bag-docs-icon {
    font-size: 0.95rem;
    line-height: 1;
}

.bag-steps-head {
    margin: 1rem 0 0.5rem;
}
.bag-steps-label {
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.7rem;
    color: var(--text-muted, #8a98a8);
    font-weight: 600;
}

.bag-steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.85rem;
}
.bag-step {
    display: grid;
    grid-template-columns: 2.4rem 1fr;
    gap: 0.85rem;
    padding: 0.85rem 1rem;
    border-radius: 12px;
    background: rgba(15,23,42,0.45);
    border: 1px solid rgba(148,163,184,0.14);
    transition: border-color 0.15s ease, background 0.15s ease;
}
.bag-step:hover {
    border-color: rgba(0, 178, 252, 0.245);
    background: rgba(0, 178, 252, 0.035);
}
.bag-step-number {
    width: 2.2rem;
    height: 2.2rem;
    border-radius: 999px;
    background: linear-gradient(135deg, #00b2fc, #7fd3ff);
    color: #02110b;
    font-weight: 800;
    font-size: 1rem;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 8px 18px rgba(0, 178, 252, 0.196);
}
.bag-step-body {
    min-width: 0;
}
.bag-step-title {
    display: block;
    color: var(--text-primary, #edf3f8);
    font-size: 1rem;
    margin-bottom: 0.25rem;
}
.bag-step-text {
    margin: 0;
    color: var(--text-secondary, #c8d2dc);
    font-size: 0.9rem;
    line-height: 1.6;
}

.bag-security {
    margin-top: 1.75rem;
    padding: 1.25rem 1.4rem;
    border: 1px solid rgba(252,165,165,0.35);
    background:
        linear-gradient(180deg, rgba(252,165,165,0.10) 0%, rgba(252,165,165,0.04) 100%);
    border-radius: 14px;
}
.bag-security-head {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    margin-bottom: 0.6rem;
}
.bag-security-icon {
    font-size: 1.2rem;
}
.bag-security-title {
    margin: 0;
    color: #fca5a5;
    font-size: 1.05rem;
}
.bag-security-list {
    margin: 0;
    padding-left: 1.25rem;
    color: var(--text-secondary, #c8d2dc);
    font-size: 0.9rem;
    line-height: 1.7;
    display: grid;
    gap: 0.2rem;
}

.bag-footer {
    margin-top: 1.5rem;
    padding: 1rem 1.1rem;
    border: 1px dashed rgba(148,163,184,0.25);
    border-radius: 12px;
    color: var(--text-muted, #8a98a8);
    font-size: 0.92rem;
    line-height: 1.6;
}
.bag-footer-link {
    color: #a6e1ff;
    text-decoration: none;
}
.bag-footer-link:hover { text-decoration: underline; }

@media (max-width: 960px) {
    .bag-shell { padding: 5rem 1rem 3.5rem; }
    .bag-layout { grid-template-columns: 1fr; gap: 1.25rem; }
    .bag-sidebar { display: none; }
    .bag-pill-row { display: flex; }
    .bag-section { padding: 1.1rem; }
    .bag-section-meta { align-items: flex-start; }
}

@media (max-width: 540px) {
    .bag-step { grid-template-columns: 1.9rem 1fr; padding: 0.75rem 0.85rem; }
    .bag-step-number { width: 1.85rem; height: 1.85rem; font-size: 0.92rem; }
    .bag-section-title { font-size: 1.1rem; }
    .bag-docs-link { width: 100%; justify-content: center; }
}
"#;
