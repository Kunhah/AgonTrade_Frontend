#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::beginner_explain::BeginnerCallout;
use crate::i18n::Language;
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
            Self::CoinEx => "💠",
            Self::Onchain => "⛓",
        }
    }
}

struct StepCopy {
    title: &'static str,
    body: &'static str,
}

struct BrokerCopy {
    kind: BrokerKind,
    label: &'static str,
    section_title: &'static str,
    summary: &'static str,
    needs: &'static [&'static str],
    docs_url: &'static str,
    steps: &'static [StepCopy],
}

struct PageCopy {
    eyebrow: &'static str,
    title: &'static str,
    lede: &'static str,
    why_title: &'static str,
    why_body: &'static str,
    sidebar_title: &'static str,
    summary_label: &'static str,
    needs_label: &'static str,
    steps_label: &'static str,
    docs_label: &'static str,
    security_title: &'static str,
    security_items: &'static [&'static str],
    footer_intro: &'static str,
    footer_dashboard_label: &'static str,
    footer_separator: &'static str,
    footer_copy_label: &'static str,
    brokers: &'static [&'static BrokerCopy],
}

fn page_copy(lang: Language) -> &'static PageCopy {
    match lang {
        Language::PtBr => &PAGE_PT_BR,
        Language::Es => &PAGE_ES,
        Language::EnUs => &PAGE_EN,
    }
}

#[component]
pub fn BrokerApiGuidePage(lang: Language) -> Element {
    let language = lang;
    let copy = page_copy(language);
    let seo_content = broker_api_guide_seo(language);

    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut active = use_signal(|| BrokerKind::BinanceSpot);
    let current = *active.read();

    rsx! {
        style { {PAGE_CSS} }

        main { class: "main-content bag-shell",

            // Soft background glow
            div { class: "bag-orb bag-orb-left", aria_hidden: "true" }
            div { class: "bag-orb bag-orb-right", aria_hidden: "true" }

            section { class: "bag-hero",
                span { class: "bag-eyebrow", "{copy.eyebrow}" }
                h1 { class: "bag-title", "{copy.title}" }
                p { class: "bag-lede", "{copy.lede}" }
            }

            BeginnerCallout {
                title: copy.why_title.to_string(),
                body: copy.why_body.to_string(),
            }

            div { class: "bag-layout",
                aside { class: "bag-sidebar",
                    p { class: "bag-sidebar-title", "{copy.sidebar_title}" }
                    nav { class: "bag-sidebar-nav",
                        for b in copy.brokers.iter() {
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
                        for b in copy.brokers.iter() {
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

                    BrokerSection { lang: language, current: current }

                    section { class: "bag-security",
                        div { class: "bag-security-head",
                            span { class: "bag-security-icon", "🛡" }
                            h2 { class: "bag-security-title", "{copy.security_title}" }
                        }
                        ul { class: "bag-security-list",
                            for item in copy.security_items.iter() {
                                li { "{item}" }
                            }
                        }
                    }

                    div { class: "bag-footer",
                        "{copy.footer_intro} "
                        a { href: format!("/{}/dashboard", language.as_path()), class: "bag-footer-link", "{copy.footer_dashboard_label}" }
                        " {copy.footer_separator} "
                        a { href: format!("/{}/trading-presets", language.as_path()), class: "bag-footer-link", "{copy.footer_copy_label}" }
                        "."
                    }
                }
            }
        }
    }
}

#[component]
fn BrokerSection(lang: Language, current: BrokerKind) -> Element {
    let copy = page_copy(lang);
    let broker = copy
        .brokers
        .iter()
        .copied()
        .find(|b| b.kind == current)
        .unwrap_or(copy.brokers[0]);

    rsx! {
        section { id: "{broker.kind.slug()}", class: "bag-section",
            header { class: "bag-section-head",
                div { class: "bag-section-headline",
                    span { class: "bag-section-icon", "{broker.kind.icon()}" }
                    h2 { class: "bag-section-title", "{broker.section_title}" }
                }
                p { class: "bag-section-summary",
                    span { class: "bag-section-summary-label", "{copy.summary_label}" }
                    " {broker.summary}"
                }
                div { class: "bag-section-meta",
                    div { class: "bag-section-meta-block",
                        span { class: "bag-section-meta-label", "{copy.needs_label}" }
                        div { class: "bag-chip-row",
                            for n in broker.needs.iter() {
                                span { class: "bag-chip", "{n}" }
                            }
                        }
                    }
                    a {
                        class: "bag-docs-link",
                        href: "{broker.docs_url}",
                        target: "_blank",
                        rel: "noopener noreferrer",
                        span { class: "bag-docs-icon", "↗" }
                        span { "{copy.docs_label}" }
                    }
                }
            }

            div { class: "bag-steps-head",
                span { class: "bag-steps-label", "{copy.steps_label}" }
            }

            ol { class: "bag-steps",
                for (i, step) in broker.steps.iter().enumerate() {
                    li { key: "{i}", class: "bag-step",
                        div { class: "bag-step-number", "{i + 1}" }
                        div { class: "bag-step-body",
                            strong { class: "bag-step-title", "{step.title}" }
                            p { class: "bag-step-text", "{step.body}" }
                        }
                    }
                }
            }
        }
    }
}

// ----------------- Content (English) -----------------

const BINANCE_SPOT_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::BinanceSpot,
    label: "Binance Spot",
    section_title: "Binance Spot — API key in 5 steps",
    summary: "Spot trading on the world's largest exchange. Pair a system-generated key with an IP allowlist for the safest setup.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.binance.com/en/support/faq/360002502072",
    steps: &[
        StepCopy { title: "Log into binance.com", body: "Use the account you want the bot to trade from. If this is for testing, create a sub-account first under \"Account → Sub Accounts\"." },
        StepCopy { title: "Go to API Management", body: "Profile icon (top right) → \"API Management\". Pass any 2FA / email checks Binance asks." },
        StepCopy { title: "Create a new API key", body: "Choose \"System generated\". Give it a memorable label like \"EpochalQuant\". Save the API Key and Secret — the secret is only shown once." },
        StepCopy { title: "Set permissions", body: "Enable: ☑ \"Enable Reading\" and ☑ \"Enable Spot & Margin Trading\". Disable: ☐ \"Enable Withdrawals\". Optional but recommended: add an IP allowlist." },
        StepCopy { title: "Paste into EpochalQuant", body: "On the dashboard → \"Connect exchange\" → choose Binance Spot → paste the API Key and Secret. Save. You're done." },
    ],
};

const BINANCE_FUTURES_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::BinanceFutures,
    label: "Binance Futures",
    section_title: "Binance USDⓈ-M Futures — API key",
    summary: "Perpetual futures with up to 125x leverage. Start with isolated margin and a sub-account to cap blast radius.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.binance.com/en/support/faq/how-to-create-api-keys-on-binance-360002502072",
    steps: &[
        StepCopy { title: "Open or fund your futures wallet", body: "On binance.com, go to \"Derivatives → USDⓈ-M Futures\" and ensure your futures wallet is enabled (you'll need to accept the futures terms once)." },
        StepCopy { title: "Go to API Management", body: "Profile icon (top right) → \"API Management\". Create a new system-generated key labelled \"EpochalQuant futures\"." },
        StepCopy { title: "Save Key + Secret", body: "Copy the API Key and Secret immediately — Binance shows the secret only once." },
        StepCopy { title: "Set futures permissions", body: "Enable: ☑ \"Enable Reading\" and ☑ \"Enable Futures\". Leave \"Enable Withdrawals\" OFF. IP allowlist strongly recommended for futures." },
        StepCopy { title: "Paste into EpochalQuant", body: "Dashboard → \"Connect exchange\" → \"Binance Futures\" → paste credentials. Pick isolated or cross margin in the bot form (isolated is safer)." },
    ],
};

const BYBIT_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Bybit,
    label: "Bybit",
    section_title: "Bybit — Unified Trading Account API key",
    summary: "Bybit's unified account covers spot, perpetuals, and options under one key. We support read + place orders without withdrawal permission.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.bybit.com/app/user/api-management",
    steps: &[
        StepCopy { title: "Sign in at bybit.com", body: "Make sure your account has finished KYC at the level needed for the products you intend to trade." },
        StepCopy { title: "Open API Management", body: "Profile icon (top right) → \"API\" → \"Create New Key\" → pick \"System-generated API Keys\" → \"API Transaction\"." },
        StepCopy { title: "Pick scope: Unified Trading", body: "Under \"Permissions\", choose Unified Trading → enable: ☑ Orders, ☑ Positions, ☑ USDC Derivatives if you want options. Leave Withdraw OFF." },
        StepCopy { title: "Restrict by IP (recommended)", body: "Bybit lets you restrict the key to up to 4 IPs. Add the EpochalQuant outbound IPs shown in your dashboard's Connect screen for the strongest protection." },
        StepCopy { title: "Save Key + Secret in EpochalQuant", body: "Bybit shows the secret only once. Paste both into Dashboard → \"Connect exchange\" → Bybit. Save and you're live." },
    ],
};

const OKX_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Okx,
    label: "OKX",
    section_title: "OKX — API key (3 fields required)",
    summary: "OKX requires three credentials: API Key, Secret, and a Passphrase you choose during creation. Save all three together.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.okx.com/account/my-api",
    steps: &[
        StepCopy { title: "Open OKX → Account → API", body: "From the top-right user menu pick \"API\". Confirm any 2FA / email prompts before continuing." },
        StepCopy { title: "Create a V5 API key", body: "Click \"Create V5 API Key\". Use a label like \"EpochalQuant\" and choose a Passphrase — this is NOT your account password; write it down, OKX will not show it again." },
        StepCopy { title: "Permissions: Read + Trade only", body: "Enable: ☑ Read, ☑ Trade. Disable: ☐ Withdraw. If you trade derivatives, leave Trade ON — it covers spot, margin, perp, and options." },
        StepCopy { title: "Optional: IP allowlist", body: "OKX lets you whitelist up to 20 IPs per key. Paste in the EpochalQuant outbound IPs shown on the Connect screen." },
        StepCopy { title: "Save in EpochalQuant", body: "Dashboard → \"Connect exchange\" → OKX → paste API Key, Secret, AND Passphrase. All three are required or the key will fail to authenticate." },
    ],
};

const COINBASE_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Coinbase,
    label: "Coinbase Advanced",
    section_title: "Coinbase Advanced Trade — API key",
    summary: "The old \"Coinbase Pro\" API has been replaced by \"Advanced Trade\". You'll need API Key, Secret, and a Passphrase.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.coinbase.com/settings/api",
    steps: &[
        StepCopy { title: "Sign in to coinbase.com", body: "If you used \"Coinbase Pro\" before, the API now lives under \"Advanced Trade\"." },
        StepCopy { title: "Go to Settings → API", body: "Click \"+ New API Key\". You may need to confirm via email and 2FA." },
        StepCopy { title: "Pick a portfolio", body: "Choose the portfolio you want the bot to trade from. Using a dedicated portfolio limits exposure." },
        StepCopy { title: "Set permissions", body: "Enable: ☑ View, ☑ Trade. Disable: ☐ Transfer. Tighten the IP allowlist if possible." },
        StepCopy { title: "Save the 3 fields", body: "You'll get an API Key, Secret, and a Passphrase. All three are needed — paste all three into EpochalQuant's connect screen." },
    ],
};

const KRAKEN_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Kraken,
    label: "Kraken",
    section_title: "Kraken Spot — API key",
    summary: "Kraken Spot supports two credentials. The \"Private key\" is what other exchanges call the Secret.",
    needs: &["API Key", "Private Key"],
    docs_url: "https://www.kraken.com/u/security/api",
    steps: &[
        StepCopy { title: "Log into kraken.com", body: "Make sure your account has been verified to the level needed for the asset you want to trade." },
        StepCopy { title: "Settings → API", body: "Click \"Add key\". Give it a description like \"EpochalQuant\"." },
        StepCopy { title: "Set key permissions", body: "Enable: ☑ Query Funds, ☑ Query Open/Closed Orders, ☑ Create & Modify Orders, ☑ Cancel Orders. Disable: ☐ Withdraw Funds." },
        StepCopy { title: "Optional — restrict to nonce window + IP", body: "Set a nonce window (Kraken's replay protection). Add an IP allowlist if you have a static IP." },
        StepCopy { title: "Copy API key + Private key", body: "Both are long strings. Paste into EpochalQuant's connect screen → Kraken." },
    ],
};

const KRAKEN_FUTURES_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::KrakenFutures,
    label: "Kraken Futures",
    section_title: "Kraken Futures — API key",
    summary: "Kraken Futures lives on a separate domain. Sign in there with your linked Kraken account.",
    needs: &["API Key", "Private Key"],
    docs_url: "https://futures.kraken.com/trade/api-keys",
    steps: &[
        StepCopy { title: "Open futures.kraken.com", body: "Sign in with the same Kraken account or its linked futures account." },
        StepCopy { title: "Settings → API Keys", body: "Click \"Generate API Keys\"." },
        StepCopy { title: "Permissions", body: "Enable: ☑ Read, ☑ Trade. Disable: ☐ Withdraw." },
        StepCopy { title: "Save Key + Secret", body: "You'll get a public key and private key — paste both into EpochalQuant's Kraken Futures connect screen." },
        StepCopy { title: "Pick contract size carefully", body: "Futures contracts can settle in BTC or USD. Confirm the contract you select in the bot form matches the asset you intended to trade." },
    ],
};

const KUCOIN_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::KuCoin,
    label: "KuCoin",
    section_title: "KuCoin — API key (3 fields required)",
    summary: "KuCoin also requires a Passphrase set when you create the key. It is not your KuCoin login password.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.kucoin.com/account/api",
    steps: &[
        StepCopy { title: "Log into kucoin.com", body: "Complete identity verification to the level needed for the markets you want to trade." },
        StepCopy { title: "API Management", body: "Profile icon → \"API Management\" → \"Create API\". Pass any required 2FA / email checks." },
        StepCopy { title: "Pick API Trading + a passphrase", body: "Type a name and a Passphrase (write it down — KuCoin will not show it again). Enable: ☑ General, ☑ Trade. Disable: ☐ Transfer." },
        StepCopy { title: "Optional IP allowlist", body: "KuCoin recommends restricting to a small list of IPs. Use the EpochalQuant outbound IPs shown on the Connect screen if you can." },
        StepCopy { title: "Save 3 fields in EpochalQuant", body: "Paste API Key, Secret, and Passphrase into Dashboard → \"Connect exchange\" → KuCoin." },
    ],
};

const MEXC_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Mexc,
    label: "MEXC",
    section_title: "MEXC — Spot API key",
    summary: "MEXC offers deep altcoin liquidity. API keys cover spot + futures with the same credentials.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.mexc.com/user/openapi",
    steps: &[
        StepCopy { title: "Sign in at mexc.com", body: "Finish identity verification at least to KYC1 — without it the API will refuse to place orders." },
        StepCopy { title: "Account → API Management", body: "Top-right avatar → \"API Management\" → \"Create API\"." },
        StepCopy { title: "Permissions: Read + Trade", body: "Enable: ☑ Read, ☑ Spot Account Trade (and ☑ Futures Trade if you want perps). Disable: ☐ Withdraw." },
        StepCopy { title: "Bind your IP (mandatory)", body: "MEXC currently requires at least one IP. Use the EpochalQuant outbound IPs shown on the Connect screen." },
        StepCopy { title: "Save in EpochalQuant", body: "MEXC shows the Secret only once. Paste the Key + Secret into Dashboard → \"Connect exchange\" → MEXC and save." },
    ],
};

const BITGET_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Bitget,
    label: "Bitget",
    section_title: "Bitget — API key (3 fields required)",
    summary: "Bitget keys carry a Passphrase you pick at creation time. The same key works for spot and contracts.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.bitget.com/account/newapi",
    steps: &[
        StepCopy { title: "Log into bitget.com", body: "Pass the KYC level required for the markets you want to trade." },
        StepCopy { title: "API Management → Create", body: "Top-right avatar → \"API Management\" → \"Create\" → pick \"System-generated\"." },
        StepCopy { title: "Permissions and Passphrase", body: "Type a Passphrase (Bitget will only show it once). Enable: ☑ Read-only, ☑ Spot Trade, ☑ Contract Trade if needed. Disable: ☐ Withdraw." },
        StepCopy { title: "Optional IP allowlist", body: "Bitget lets you restrict by IP. Highly recommended — add the EpochalQuant outbound IPs from the Connect screen." },
        StepCopy { title: "Save in EpochalQuant", body: "Paste API Key, Secret, and Passphrase into Dashboard → \"Connect exchange\" → Bitget." },
    ],
};

const COINEX_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::CoinEx,
    label: "CoinEx",
    section_title: "CoinEx — Spot API key",
    summary: "CoinEx Spot uses two simple credentials. Good entry-point exchange with deep mid-cap pairs.",
    needs: &["Access ID", "Secret Key"],
    docs_url: "https://www.coinex.com/apikey",
    steps: &[
        StepCopy { title: "Sign in at coinex.com", body: "Make sure you have completed identity verification — required before the API can place orders." },
        StepCopy { title: "Account → API", body: "Click \"Create API\". Use a label like \"EpochalQuant\"." },
        StepCopy { title: "Permissions", body: "Enable: ☑ Read, ☑ Trade. Disable: ☐ Withdraw. CoinEx will not let you change permissions after creation — recreate the key if you need to." },
        StepCopy { title: "Set an IP allowlist", body: "CoinEx requires at least one IP. Use the EpochalQuant outbound IPs shown on the Connect screen." },
        StepCopy { title: "Save in EpochalQuant", body: "Paste the Access ID (API Key) and Secret Key into Dashboard → \"Connect exchange\" → CoinEx." },
    ],
};

const ONCHAIN_EN: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Onchain,
    label: "On-chain wallet",
    section_title: "On-chain wallet (EVM)",
    summary: "Trade directly from your own wallet on EVM chains. No exchange custody — you sign one-time token approvals and we route swaps for you.",
    needs: &["Wallet (e.g. MetaMask)", "Native gas token", "USDC / USDT"],
    docs_url: "https://revoke.cash/",
    steps: &[
        StepCopy { title: "Choose a chain", body: "EpochalQuant currently supports Polygon and other EVM chains. Pick one with low gas if you're new — Polygon is a good starting point." },
        StepCopy { title: "Use a dedicated bot wallet", body: "Create a new wallet (e.g. fresh MetaMask account). Do NOT use your main wallet — bot wallets should hold only the funds you intend to trade." },
        StepCopy { title: "Fund it", body: "Send a small amount of the chain's native token (for gas) plus the trading capital in USDC/USDT." },
        StepCopy { title: "Connect via WalletConnect", body: "On the dashboard → \"Connect exchange\" → \"On-chain\" → choose chain → scan WalletConnect QR with your wallet, approve the session." },
        StepCopy { title: "Approve token spend (one time per token)", body: "The bot will request a one-time ERC-20 allowance for each trading token. You can revoke at any time via revoke.cash if you stop using the bot." },
    ],
};

const SECURITY_ITEMS_EN: &[&str] = &[
    "Never enable Withdraw permission — only Read and Trade.",
    "Set an IP allowlist if your exchange supports it; you'll see our outbound IPs on the Connect screen.",
    "Use a dedicated sub-account or portfolio for the bot when the exchange supports them. Limits blast radius.",
    "Rotate keys every 60–90 days. Revoke immediately if a device is lost or compromised.",
    "We store keys encrypted (AES-256-GCM). Your secret is never logged or shown again after you save it.",
];

const PAGE_EN: PageCopy = PageCopy {
    eyebrow: "Broker setup",
    title: "Connect your exchange (API keys)",
    lede: "To run a bot or copy a leader, the platform needs a read+trade API key from your exchange. We never see your password and we cannot withdraw funds.",
    why_title: "Why API keys?",
    why_body: "An API key is a long random string that lets one app place trades on your behalf — but only the actions you allow. Always disable withdrawal permission, and ideally set an IP allowlist.",
    sidebar_title: "Choose your exchange",
    summary_label: "Overview",
    needs_label: "What you'll need",
    steps_label: "Step-by-step",
    docs_label: "Open official docs",
    security_title: "Security checklist",
    security_items: SECURITY_ITEMS_EN,
    footer_intro: "Done?",
    footer_dashboard_label: "Add your key on the dashboard",
    footer_separator: "·",
    footer_copy_label: "or apply a trading preset",
    brokers: &[
        &BINANCE_SPOT_EN,
        &BINANCE_FUTURES_EN,
        &BYBIT_EN,
        &OKX_EN,
        &COINBASE_EN,
        &KRAKEN_EN,
        &KRAKEN_FUTURES_EN,
        &KUCOIN_EN,
        &MEXC_EN,
        &BITGET_EN,
        &COINEX_EN,
        &ONCHAIN_EN,
    ],
};

// ----------------- Content (Português BR) -----------------

const BINANCE_SPOT_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::BinanceSpot,
    label: "Binance Spot",
    section_title: "Binance Spot — chave de API em 5 passos",
    summary: "Trading à vista na maior exchange do mundo. Combine uma chave gerada pelo sistema com uma allowlist de IP para o setup mais seguro.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.binance.com/pt-BR/support/faq/360002502072",
    steps: &[
        StepCopy { title: "Entre em binance.com", body: "Use a conta de onde o bot irá operar. Para testes, crie antes uma subconta em \"Conta → Subcontas\"." },
        StepCopy { title: "Acesse Gestão de API", body: "Ícone do perfil (canto superior direito) → \"Gestão de API\". Passe pelos checks de 2FA / e-mail que a Binance pedir." },
        StepCopy { title: "Crie uma nova chave de API", body: "Escolha \"Gerada pelo sistema\". Use um nome fácil de lembrar como \"EpochalQuant\". Salve a API Key e a Secret — a Secret só aparece uma vez." },
        StepCopy { title: "Defina as permissões", body: "Habilite: ☑ \"Permitir Leitura\" e ☑ \"Permitir Trading Spot & Margem\". Desabilite: ☐ \"Permitir Saques\". Recomendado: adicione uma allowlist de IP." },
        StepCopy { title: "Cole na EpochalQuant", body: "No dashboard → \"Conectar exchange\" → escolha Binance Spot → cole API Key e Secret. Salve. Pronto." },
    ],
};

const BINANCE_FUTURES_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::BinanceFutures,
    label: "Binance Futuros",
    section_title: "Binance USDⓈ-M Futuros — chave de API",
    summary: "Perpétuos com até 125x de alavancagem. Comece com margem isolada e uma subconta para limitar o impacto de erros.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.binance.com/pt-BR/support/faq/360002502072",
    steps: &[
        StepCopy { title: "Ative ou financie sua carteira de futuros", body: "Na binance.com vá em \"Derivativos → USDⓈ-M Futuros\" e ative a carteira de futuros (é preciso aceitar os termos uma vez)." },
        StepCopy { title: "Gestão de API", body: "Ícone do perfil → \"Gestão de API\". Crie uma chave gerada pelo sistema com o nome \"EpochalQuant futuros\"." },
        StepCopy { title: "Salve Key + Secret", body: "Copie a API Key e a Secret imediatamente — a Binance mostra a Secret apenas uma vez." },
        StepCopy { title: "Permissões de futuros", body: "Habilite: ☑ \"Permitir Leitura\" e ☑ \"Permitir Futuros\". Mantenha \"Permitir Saques\" desligado. Allowlist de IP é fortemente recomendada para futuros." },
        StepCopy { title: "Cole na EpochalQuant", body: "Dashboard → \"Conectar exchange\" → \"Binance Futuros\" → cole as credenciais. Escolha margem isolada ou cruzada no formulário do bot (isolada é mais segura)." },
    ],
};

const BYBIT_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Bybit,
    label: "Bybit",
    section_title: "Bybit — chave da Unified Trading Account",
    summary: "A conta unificada da Bybit cobre spot, perpétuos e opções em uma só chave. Suportamos leitura e envio de ordens sem permissão de saque.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.bybit.com/app/user/api-management",
    steps: &[
        StepCopy { title: "Entre em bybit.com", body: "Garanta que o KYC esteja concluído no nível exigido para os produtos que pretende negociar." },
        StepCopy { title: "Abra Gestão de API", body: "Ícone do perfil (canto superior direito) → \"API\" → \"Criar nova chave\" → \"Chaves geradas pelo sistema\" → \"Transação via API\"." },
        StepCopy { title: "Escopo: Unified Trading", body: "Em \"Permissões\", escolha Unified Trading → habilite: ☑ Ordens, ☑ Posições, ☑ Derivativos USDC para opções. Deixe Saque desligado." },
        StepCopy { title: "Restrinja por IP (recomendado)", body: "A Bybit permite até 4 IPs por chave. Adicione os IPs de saída da EpochalQuant exibidos na tela Conectar do dashboard." },
        StepCopy { title: "Salve Key + Secret na EpochalQuant", body: "A Bybit só mostra a Secret uma vez. Cole as duas em Dashboard → \"Conectar exchange\" → Bybit. Salve e está pronto." },
    ],
};

const OKX_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Okx,
    label: "OKX",
    section_title: "OKX — chave de API (3 campos obrigatórios)",
    summary: "A OKX exige três credenciais: API Key, Secret e uma Passphrase escolhida na criação. Guarde as três juntas.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.okx.com/account/my-api",
    steps: &[
        StepCopy { title: "Abra OKX → Conta → API", body: "No menu do usuário (canto superior direito) escolha \"API\". Confirme os pedidos de 2FA / e-mail antes de continuar." },
        StepCopy { title: "Crie uma chave V5", body: "Clique em \"Criar API Key V5\". Use um rótulo como \"EpochalQuant\" e escolha uma Passphrase — NÃO é a senha da conta; anote, a OKX não mostra de novo." },
        StepCopy { title: "Permissões: Leitura + Trade", body: "Habilite: ☑ Read, ☑ Trade. Desabilite: ☐ Withdraw. Trade cobre spot, margem, perpétuos e opções na mesma chave." },
        StepCopy { title: "Opcional: allowlist de IP", body: "A OKX permite até 20 IPs por chave. Cole os IPs de saída da EpochalQuant mostrados na tela Conectar." },
        StepCopy { title: "Salve na EpochalQuant", body: "Dashboard → \"Conectar exchange\" → OKX → cole API Key, Secret e Passphrase. Os três são obrigatórios ou a autenticação falha." },
    ],
};

const COINBASE_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Coinbase,
    label: "Coinbase Advanced",
    section_title: "Coinbase Advanced Trade — chave de API",
    summary: "A antiga API \"Coinbase Pro\" virou \"Advanced Trade\". Você precisará de API Key, Secret e uma Passphrase.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.coinbase.com/settings/api",
    steps: &[
        StepCopy { title: "Entre em coinbase.com", body: "Se você usava o antigo \"Coinbase Pro\", a API agora vive dentro de \"Advanced Trade\"." },
        StepCopy { title: "Configurações → API", body: "Clique em \"+ Nova chave de API\". Talvez seja necessário confirmar por e-mail e 2FA." },
        StepCopy { title: "Escolha um portfólio", body: "Selecione o portfólio do qual o bot operará. Usar um portfólio dedicado limita a exposição." },
        StepCopy { title: "Defina permissões", body: "Habilite: ☑ View, ☑ Trade. Desabilite: ☐ Transfer. Restrinja por IP sempre que possível." },
        StepCopy { title: "Salve os 3 campos", body: "Você recebe API Key, Secret e Passphrase. Cole os três na tela de conexão da EpochalQuant." },
    ],
};

const KRAKEN_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Kraken,
    label: "Kraken",
    section_title: "Kraken Spot — chave de API",
    summary: "A Kraken Spot usa duas credenciais. O \"Private key\" é o que outras exchanges chamam de Secret.",
    needs: &["API Key", "Private Key"],
    docs_url: "https://www.kraken.com/u/security/api",
    steps: &[
        StepCopy { title: "Entre em kraken.com", body: "Confirme que sua conta foi verificada no nível necessário para o ativo que pretende operar." },
        StepCopy { title: "Configurações → API", body: "Clique em \"Adicionar chave\". Use uma descrição como \"EpochalQuant\"." },
        StepCopy { title: "Permissões da chave", body: "Habilite: ☑ Query Funds, ☑ Query Open/Closed Orders, ☑ Create & Modify Orders, ☑ Cancel Orders. Desabilite: ☐ Withdraw Funds." },
        StepCopy { title: "Opcional — janela de nonce + IP", body: "Configure a janela de nonce (proteção anti-replay). Adicione allowlist de IP se tiver IP estático." },
        StepCopy { title: "Copie API key + Private key", body: "Os dois são strings longas. Cole na tela de conexão da EpochalQuant → Kraken." },
    ],
};

const KRAKEN_FUTURES_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::KrakenFutures,
    label: "Kraken Futuros",
    section_title: "Kraken Futuros — chave de API",
    summary: "Os futuros da Kraken vivem em um domínio separado. Entre lá com a mesma conta Kraken vinculada.",
    needs: &["API Key", "Private Key"],
    docs_url: "https://futures.kraken.com/trade/api-keys",
    steps: &[
        StepCopy { title: "Abra futures.kraken.com", body: "Entre com a mesma conta Kraken (ou a conta de futuros vinculada)." },
        StepCopy { title: "Configurações → API Keys", body: "Clique em \"Gerar API Keys\"." },
        StepCopy { title: "Permissões", body: "Habilite: ☑ Read, ☑ Trade. Desabilite: ☐ Withdraw." },
        StepCopy { title: "Salve Key + Secret", body: "Você recebe uma public key e uma private key — cole as duas na tela de conexão da EpochalQuant → Kraken Futuros." },
        StepCopy { title: "Atenção ao tamanho do contrato", body: "Contratos de futuros podem liquidar em BTC ou em USD. Confirme se o contrato escolhido no formulário do bot bate com o ativo desejado." },
    ],
};

const KUCOIN_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::KuCoin,
    label: "KuCoin",
    section_title: "KuCoin — chave de API (3 campos obrigatórios)",
    summary: "A KuCoin também exige uma Passphrase definida na criação da chave. Ela NÃO é a senha do login.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.kucoin.com/account/api",
    steps: &[
        StepCopy { title: "Entre em kucoin.com", body: "Conclua o KYC no nível necessário para os mercados que pretende operar." },
        StepCopy { title: "Gestão de API", body: "Ícone do perfil → \"API Management\" → \"Create API\". Passe pelos checks de 2FA / e-mail." },
        StepCopy { title: "API Trading + Passphrase", body: "Defina nome e Passphrase (anote — a KuCoin não mostra de novo). Habilite: ☑ General, ☑ Trade. Desabilite: ☐ Transfer." },
        StepCopy { title: "Opcional: allowlist de IP", body: "A KuCoin recomenda restringir a uma lista curta de IPs. Use os IPs de saída da EpochalQuant exibidos na tela Conectar." },
        StepCopy { title: "Salve os 3 campos", body: "Cole API Key, Secret e Passphrase em Dashboard → \"Conectar exchange\" → KuCoin." },
    ],
};

const MEXC_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Mexc,
    label: "MEXC",
    section_title: "MEXC — chave de API Spot",
    summary: "A MEXC oferece liquidez profunda em altcoins. A mesma chave cobre spot e futuros.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.mexc.com/user/openapi",
    steps: &[
        StepCopy { title: "Entre em mexc.com", body: "Conclua a verificação de identidade pelo menos no KYC1 — sem isso a API recusa as ordens." },
        StepCopy { title: "Conta → Gestão de API", body: "Avatar (canto superior direito) → \"API Management\" → \"Create API\"." },
        StepCopy { title: "Permissões: Leitura + Trade", body: "Habilite: ☑ Read, ☑ Spot Account Trade (e ☑ Futures Trade se quiser perpétuos). Desabilite: ☐ Withdraw." },
        StepCopy { title: "Bind de IP (obrigatório)", body: "A MEXC exige pelo menos um IP. Use os IPs de saída da EpochalQuant exibidos na tela Conectar." },
        StepCopy { title: "Salve na EpochalQuant", body: "A MEXC só mostra a Secret uma vez. Cole Key + Secret em Dashboard → \"Conectar exchange\" → MEXC." },
    ],
};

const BITGET_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Bitget,
    label: "Bitget",
    section_title: "Bitget — chave de API (3 campos obrigatórios)",
    summary: "As chaves da Bitget têm Passphrase escolhida na criação. A mesma chave serve para spot e contratos.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.bitget.com/account/newapi",
    steps: &[
        StepCopy { title: "Entre em bitget.com", body: "Cumpra o nível de KYC exigido para os mercados que pretende operar." },
        StepCopy { title: "Gestão de API → Criar", body: "Avatar → \"API Management\" → \"Create\" → escolha \"System-generated\"." },
        StepCopy { title: "Permissões + Passphrase", body: "Defina a Passphrase (a Bitget só mostra uma vez). Habilite: ☑ Read-only, ☑ Spot Trade, ☑ Contract Trade quando necessário. Desabilite: ☐ Withdraw." },
        StepCopy { title: "Opcional: allowlist de IP", body: "Altamente recomendada. Cole os IPs de saída da EpochalQuant exibidos na tela Conectar." },
        StepCopy { title: "Salve na EpochalQuant", body: "Cole API Key, Secret e Passphrase em Dashboard → \"Conectar exchange\" → Bitget." },
    ],
};

const COINEX_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::CoinEx,
    label: "CoinEx",
    section_title: "CoinEx — chave de API Spot",
    summary: "A CoinEx Spot usa duas credenciais simples. Boa exchange de entrada com bons pares mid-cap.",
    needs: &["Access ID", "Secret Key"],
    docs_url: "https://www.coinex.com/apikey",
    steps: &[
        StepCopy { title: "Entre em coinex.com", body: "Garanta que a verificação de identidade está completa — exigida antes da API enviar ordens." },
        StepCopy { title: "Conta → API", body: "Clique em \"Create API\". Use um rótulo como \"EpochalQuant\"." },
        StepCopy { title: "Permissões", body: "Habilite: ☑ Read, ☑ Trade. Desabilite: ☐ Withdraw. A CoinEx não permite editar permissões depois da criação — recrie a chave se precisar mudar." },
        StepCopy { title: "Defina uma allowlist de IP", body: "A CoinEx exige pelo menos um IP. Use os IPs de saída da EpochalQuant exibidos na tela Conectar." },
        StepCopy { title: "Salve na EpochalQuant", body: "Cole o Access ID (API Key) e a Secret Key em Dashboard → \"Conectar exchange\" → CoinEx." },
    ],
};

const ONCHAIN_PT: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Onchain,
    label: "Carteira on-chain",
    section_title: "Carteira on-chain (EVM)",
    summary: "Opere direto pela sua carteira em redes EVM. Sem custódia: você assina uma aprovação por token e nós roteamos os swaps.",
    needs: &["Carteira (ex.: MetaMask)", "Token nativo (gas)", "USDC / USDT"],
    docs_url: "https://revoke.cash/",
    steps: &[
        StepCopy { title: "Escolha a rede", body: "A EpochalQuant suporta Polygon e outras redes EVM. Para começar, prefira uma rede com gas baixo — Polygon é uma ótima opção inicial." },
        StepCopy { title: "Use uma carteira dedicada ao bot", body: "Crie uma carteira nova (ex.: outra conta na MetaMask). NÃO use a carteira principal — a carteira do bot deve ter apenas o capital de trade." },
        StepCopy { title: "Financie a carteira", body: "Envie uma pequena quantidade do token nativo da rede (para gas) e o capital de trade em USDC/USDT." },
        StepCopy { title: "Conecte via WalletConnect", body: "No dashboard → \"Conectar exchange\" → \"On-chain\" → escolha a rede → escaneie o QR do WalletConnect com a carteira e aprove a sessão." },
        StepCopy { title: "Aprove o gasto do token (uma vez por token)", body: "O bot pede uma allowance ERC-20 única por token. Você pode revogar a qualquer momento em revoke.cash." },
    ],
};

const SECURITY_ITEMS_PT: &[&str] = &[
    "Nunca habilite a permissão de Saque — só Leitura e Trade.",
    "Configure allowlist de IP se a exchange permitir; nossos IPs de saída aparecem na tela Conectar.",
    "Use uma subconta ou portfólio dedicado para o bot quando a exchange suportar. Limita o impacto de erros.",
    "Rotacione chaves a cada 60–90 dias. Revogue na hora se um dispositivo for perdido ou comprometido.",
    "Armazenamos as chaves criptografadas (AES-256-GCM). Sua Secret nunca é logada nem mostrada de novo depois de salva.",
];

const PAGE_PT_BR: PageCopy = PageCopy {
    eyebrow: "Configuração de corretora",
    title: "Conecte sua exchange (chaves de API)",
    lede: "Para rodar um bot ou copiar um líder, a plataforma precisa de uma chave de API com permissão de leitura e trade na sua exchange. Não vemos sua senha e não conseguimos sacar fundos.",
    why_title: "Por que chaves de API?",
    why_body: "Uma chave de API é uma string longa e aleatória que permite que um aplicativo envie ordens por você — mas só as ações que você autorizar. Sempre desligue a permissão de saque e, idealmente, configure uma allowlist de IP.",
    sidebar_title: "Escolha sua exchange",
    summary_label: "Resumo",
    needs_label: "O que você vai precisar",
    steps_label: "Passo a passo",
    docs_label: "Abrir documentação oficial",
    security_title: "Checklist de segurança",
    security_items: SECURITY_ITEMS_PT,
    footer_intro: "Pronto?",
    footer_dashboard_label: "Adicione sua chave no dashboard",
    footer_separator: "·",
    footer_copy_label: "ou escolha um líder para copiar",
    brokers: &[
        &BINANCE_SPOT_PT,
        &BINANCE_FUTURES_PT,
        &BYBIT_PT,
        &OKX_PT,
        &COINBASE_PT,
        &KRAKEN_PT,
        &KRAKEN_FUTURES_PT,
        &KUCOIN_PT,
        &MEXC_PT,
        &BITGET_PT,
        &COINEX_PT,
        &ONCHAIN_PT,
    ],
};

// ----------------- Content (Español) -----------------

const BINANCE_SPOT_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::BinanceSpot,
    label: "Binance Spot",
    section_title: "Binance Spot — clave de API en 5 pasos",
    summary: "Trading al contado en el exchange más grande del mundo. Combina una clave generada por el sistema con una lista de IPs para el setup más seguro.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.binance.com/es/support/faq/360002502072",
    steps: &[
        StepCopy { title: "Inicia sesión en binance.com", body: "Usa la cuenta desde la que el bot va a operar. Para pruebas, crea primero una subcuenta en \"Cuenta → Subcuentas\"." },
        StepCopy { title: "Ve a Gestión de API", body: "Icono de perfil (arriba a la derecha) → \"Gestión de API\". Aprueba los chequeos de 2FA / email que pida Binance." },
        StepCopy { title: "Crea una nueva clave", body: "Elige \"Generada por el sistema\". Pon una etiqueta como \"EpochalQuant\". Guarda la API Key y la Secret — la Secret solo se muestra una vez." },
        StepCopy { title: "Permisos", body: "Activa: ☑ \"Permitir lectura\" y ☑ \"Permitir trading Spot y Margen\". Desactiva: ☐ \"Permitir retiros\". Recomendado: añade una lista blanca de IP." },
        StepCopy { title: "Pega en EpochalQuant", body: "En el dashboard → \"Conectar exchange\" → Binance Spot → pega API Key y Secret. Guarda. Listo." },
    ],
};

const BINANCE_FUTURES_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::BinanceFutures,
    label: "Binance Futuros",
    section_title: "Binance USDⓈ-M Futuros — clave de API",
    summary: "Perpetuos con hasta 125x de apalancamiento. Empieza con margen aislado y una subcuenta para limitar el alcance de errores.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.binance.com/es/support/faq/360002502072",
    steps: &[
        StepCopy { title: "Activa o fondea tu wallet de futuros", body: "En binance.com ve a \"Derivados → USDⓈ-M Futuros\" y activa la wallet de futuros (necesitas aceptar los términos una vez)." },
        StepCopy { title: "Gestión de API", body: "Icono de perfil → \"Gestión de API\". Crea una clave generada por el sistema con etiqueta \"EpochalQuant futuros\"." },
        StepCopy { title: "Guarda Key + Secret", body: "Copia la API Key y la Secret de inmediato — Binance solo muestra la Secret una vez." },
        StepCopy { title: "Permisos de futuros", body: "Activa: ☑ \"Permitir lectura\" y ☑ \"Permitir futuros\". Deja \"Permitir retiros\" OFF. Lista blanca de IP es muy recomendada en futuros." },
        StepCopy { title: "Pega en EpochalQuant", body: "Dashboard → \"Conectar exchange\" → \"Binance Futuros\" → pega las credenciales. Elige margen aislado o cruzado en el formulario (aislado es más seguro)." },
    ],
};

const BYBIT_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Bybit,
    label: "Bybit",
    section_title: "Bybit — clave de Unified Trading Account",
    summary: "La cuenta unificada de Bybit cubre spot, perpetuos y opciones con una sola clave. Soportamos leer y enviar órdenes sin permiso de retiro.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.bybit.com/app/user/api-management",
    steps: &[
        StepCopy { title: "Inicia sesión en bybit.com", body: "Asegúrate de completar el KYC al nivel necesario para los productos que vas a operar." },
        StepCopy { title: "Abre Gestión de API", body: "Icono de perfil (arriba a la derecha) → \"API\" → \"Crear nueva clave\" → \"Claves generadas por el sistema\" → \"Transacción API\"." },
        StepCopy { title: "Alcance: Unified Trading", body: "En \"Permisos\" elige Unified Trading → activa: ☑ Órdenes, ☑ Posiciones, ☑ Derivados USDC si quieres opciones. Deja Retiro OFF." },
        StepCopy { title: "Restringe por IP (recomendado)", body: "Bybit permite hasta 4 IPs por clave. Añade las IP de salida de EpochalQuant que se muestran en la pantalla Conectar del dashboard." },
        StepCopy { title: "Guarda Key + Secret en EpochalQuant", body: "Bybit solo muestra la Secret una vez. Pega ambas en Dashboard → \"Conectar exchange\" → Bybit. Guarda y queda activo." },
    ],
};

const OKX_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Okx,
    label: "OKX",
    section_title: "OKX — clave de API (3 campos obligatorios)",
    summary: "OKX requiere tres credenciales: API Key, Secret y una Passphrase que eliges al crearla. Guarda las tres juntas.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.okx.com/account/my-api",
    steps: &[
        StepCopy { title: "Abre OKX → Cuenta → API", body: "Desde el menú de usuario (arriba a la derecha) elige \"API\". Confirma los chequeos de 2FA / email antes de seguir." },
        StepCopy { title: "Crea una clave V5", body: "Pulsa \"Crear API Key V5\". Usa una etiqueta como \"EpochalQuant\" y elige una Passphrase — NO es la contraseña de la cuenta; anótala, OKX no la muestra de nuevo." },
        StepCopy { title: "Permisos: Read + Trade", body: "Activa: ☑ Read, ☑ Trade. Desactiva: ☐ Withdraw. Trade cubre spot, margen, perpetuos y opciones con la misma clave." },
        StepCopy { title: "Opcional: lista blanca de IP", body: "OKX permite hasta 20 IPs por clave. Pega las IP de salida de EpochalQuant que ves en la pantalla Conectar." },
        StepCopy { title: "Guarda en EpochalQuant", body: "Dashboard → \"Conectar exchange\" → OKX → pega API Key, Secret y Passphrase. Las tres son obligatorias o la autenticación falla." },
    ],
};

const COINBASE_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Coinbase,
    label: "Coinbase Advanced",
    section_title: "Coinbase Advanced Trade — clave de API",
    summary: "La antigua API \"Coinbase Pro\" ahora vive bajo \"Advanced Trade\". Necesitarás API Key, Secret y Passphrase.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.coinbase.com/settings/api",
    steps: &[
        StepCopy { title: "Inicia sesión en coinbase.com", body: "Si usabas el viejo \"Coinbase Pro\", la API vive ahora dentro de \"Advanced Trade\"." },
        StepCopy { title: "Ajustes → API", body: "Pulsa \"+ Nueva clave de API\". Puede pedirte confirmar por email y 2FA." },
        StepCopy { title: "Elige un portafolio", body: "Selecciona el portafolio desde el que el bot operará. Usar un portafolio dedicado limita la exposición." },
        StepCopy { title: "Permisos", body: "Activa: ☑ View, ☑ Trade. Desactiva: ☐ Transfer. Restringe por IP siempre que puedas." },
        StepCopy { title: "Guarda los 3 campos", body: "Te darán API Key, Secret y Passphrase. Pega los tres en la pantalla de conexión de EpochalQuant." },
    ],
};

const KRAKEN_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Kraken,
    label: "Kraken",
    section_title: "Kraken Spot — clave de API",
    summary: "Kraken Spot usa dos credenciales. La \"Private key\" es lo que otros exchanges llaman Secret.",
    needs: &["API Key", "Private Key"],
    docs_url: "https://www.kraken.com/u/security/api",
    steps: &[
        StepCopy { title: "Inicia sesión en kraken.com", body: "Confirma que tu cuenta tiene la verificación al nivel necesario para el activo que vas a operar." },
        StepCopy { title: "Ajustes → API", body: "Pulsa \"Añadir clave\". Pon una descripción como \"EpochalQuant\"." },
        StepCopy { title: "Permisos de la clave", body: "Activa: ☑ Query Funds, ☑ Query Open/Closed Orders, ☑ Create & Modify Orders, ☑ Cancel Orders. Desactiva: ☐ Withdraw Funds." },
        StepCopy { title: "Opcional — ventana nonce + IP", body: "Configura la ventana nonce (anti-replay) y añade lista blanca de IP si tienes IP estática." },
        StepCopy { title: "Copia API key + Private key", body: "Ambas son cadenas largas. Pégalas en la pantalla de conexión de EpochalQuant → Kraken." },
    ],
};

const KRAKEN_FUTURES_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::KrakenFutures,
    label: "Kraken Futuros",
    section_title: "Kraken Futuros — clave de API",
    summary: "Los futuros de Kraken viven en otro dominio. Entra ahí con tu cuenta Kraken vinculada.",
    needs: &["API Key", "Private Key"],
    docs_url: "https://futures.kraken.com/trade/api-keys",
    steps: &[
        StepCopy { title: "Abre futures.kraken.com", body: "Entra con la misma cuenta Kraken (o la cuenta de futuros vinculada)." },
        StepCopy { title: "Ajustes → API Keys", body: "Pulsa \"Generate API Keys\"." },
        StepCopy { title: "Permisos", body: "Activa: ☑ Read, ☑ Trade. Desactiva: ☐ Withdraw." },
        StepCopy { title: "Guarda Key + Secret", body: "Recibes una public key y una private key — pega ambas en la pantalla de conexión de EpochalQuant → Kraken Futuros." },
        StepCopy { title: "Atento al tamaño del contrato", body: "Los contratos pueden liquidar en BTC o USD. Confirma que el contrato elegido en el formulario coincide con el activo deseado." },
    ],
};

const KUCOIN_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::KuCoin,
    label: "KuCoin",
    section_title: "KuCoin — clave de API (3 campos obligatorios)",
    summary: "KuCoin también requiere una Passphrase definida al crear la clave. NO es la contraseña de tu cuenta.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.kucoin.com/account/api",
    steps: &[
        StepCopy { title: "Inicia sesión en kucoin.com", body: "Completa el KYC al nivel necesario para los mercados que vas a operar." },
        StepCopy { title: "Gestión de API", body: "Icono de perfil → \"API Management\" → \"Create API\". Aprueba los chequeos de 2FA / email." },
        StepCopy { title: "API Trading + Passphrase", body: "Pon un nombre y una Passphrase (anótala — KuCoin no la muestra de nuevo). Activa: ☑ General, ☑ Trade. Desactiva: ☐ Transfer." },
        StepCopy { title: "Opcional: lista blanca de IP", body: "KuCoin recomienda restringir a una lista corta de IPs. Usa las IPs de salida de EpochalQuant en la pantalla Conectar." },
        StepCopy { title: "Guarda los 3 campos", body: "Pega API Key, Secret y Passphrase en Dashboard → \"Conectar exchange\" → KuCoin." },
    ],
};

const MEXC_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Mexc,
    label: "MEXC",
    section_title: "MEXC — clave de API Spot",
    summary: "MEXC ofrece liquidez profunda en altcoins. La misma clave cubre spot y futuros.",
    needs: &["API Key", "Secret Key"],
    docs_url: "https://www.mexc.com/user/openapi",
    steps: &[
        StepCopy { title: "Inicia sesión en mexc.com", body: "Completa la verificación de identidad al menos a KYC1 — sin eso la API rechaza las órdenes." },
        StepCopy { title: "Cuenta → Gestión de API", body: "Avatar arriba a la derecha → \"API Management\" → \"Create API\"." },
        StepCopy { title: "Permisos: Read + Trade", body: "Activa: ☑ Read, ☑ Spot Account Trade (y ☑ Futures Trade si quieres perpetuos). Desactiva: ☐ Withdraw." },
        StepCopy { title: "Bind de IP (obligatorio)", body: "MEXC exige al menos una IP. Usa las IPs de salida de EpochalQuant en la pantalla Conectar." },
        StepCopy { title: "Guarda en EpochalQuant", body: "MEXC solo muestra la Secret una vez. Pega Key + Secret en Dashboard → \"Conectar exchange\" → MEXC." },
    ],
};

const BITGET_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Bitget,
    label: "Bitget",
    section_title: "Bitget — clave de API (3 campos obligatorios)",
    summary: "Las claves de Bitget llevan una Passphrase elegida al crearlas. La misma clave sirve para spot y contratos.",
    needs: &["API Key", "Secret Key", "Passphrase"],
    docs_url: "https://www.bitget.com/account/newapi",
    steps: &[
        StepCopy { title: "Inicia sesión en bitget.com", body: "Cumple el nivel de KYC necesario para los mercados que vas a operar." },
        StepCopy { title: "Gestión de API → Crear", body: "Avatar → \"API Management\" → \"Create\" → elige \"System-generated\"." },
        StepCopy { title: "Permisos y Passphrase", body: "Define la Passphrase (Bitget solo la muestra una vez). Activa: ☑ Read-only, ☑ Spot Trade, ☑ Contract Trade si lo necesitas. Desactiva: ☐ Withdraw." },
        StepCopy { title: "Opcional: lista blanca de IP", body: "Muy recomendada. Pega las IPs de salida de EpochalQuant que ves en la pantalla Conectar." },
        StepCopy { title: "Guarda en EpochalQuant", body: "Pega API Key, Secret y Passphrase en Dashboard → \"Conectar exchange\" → Bitget." },
    ],
};

const COINEX_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::CoinEx,
    label: "CoinEx",
    section_title: "CoinEx — clave de API Spot",
    summary: "CoinEx Spot usa dos credenciales sencillas. Buen exchange de entrada con buena profundidad en pares mid-cap.",
    needs: &["Access ID", "Secret Key"],
    docs_url: "https://www.coinex.com/apikey",
    steps: &[
        StepCopy { title: "Inicia sesión en coinex.com", body: "Asegúrate de tener la verificación completa — necesaria antes de que la API envíe órdenes." },
        StepCopy { title: "Cuenta → API", body: "Pulsa \"Create API\". Usa una etiqueta como \"EpochalQuant\"." },
        StepCopy { title: "Permisos", body: "Activa: ☑ Read, ☑ Trade. Desactiva: ☐ Withdraw. CoinEx no permite editar permisos tras la creación — recrea la clave si necesitas cambios." },
        StepCopy { title: "Pon una lista blanca de IP", body: "CoinEx exige al menos una IP. Usa las IPs de salida de EpochalQuant en la pantalla Conectar." },
        StepCopy { title: "Guarda en EpochalQuant", body: "Pega el Access ID (API Key) y la Secret Key en Dashboard → \"Conectar exchange\" → CoinEx." },
    ],
};

const ONCHAIN_ES: BrokerCopy = BrokerCopy {
    kind: BrokerKind::Onchain,
    label: "Wallet on-chain",
    section_title: "Wallet on-chain (EVM)",
    summary: "Opera directo desde tu propia wallet en redes EVM. Sin custodia: tú firmas aprobaciones por token y nosotros enrutamos los swaps.",
    needs: &["Wallet (ej. MetaMask)", "Token nativo (gas)", "USDC / USDT"],
    docs_url: "https://revoke.cash/",
    steps: &[
        StepCopy { title: "Elige una red", body: "EpochalQuant soporta Polygon y otras EVM. Si empiezas, prefiere una red con gas bajo — Polygon es una gran opción inicial." },
        StepCopy { title: "Usa una wallet dedicada al bot", body: "Crea una wallet nueva (ej. otra cuenta de MetaMask). NO uses tu wallet principal — la wallet del bot debe llevar solo capital de trade." },
        StepCopy { title: "Fondea la wallet", body: "Envía algo del token nativo de la red (para gas) y el capital de trade en USDC/USDT." },
        StepCopy { title: "Conecta vía WalletConnect", body: "En el dashboard → \"Conectar exchange\" → \"On-chain\" → elige red → escanea el QR de WalletConnect con tu wallet y aprueba la sesión." },
        StepCopy { title: "Aprueba el gasto del token (una vez por token)", body: "El bot pedirá una allowance ERC-20 única por token. Puedes revocar cuando quieras en revoke.cash." },
    ],
};

const SECURITY_ITEMS_ES: &[&str] = &[
    "Nunca actives el permiso de Retiro — solo Lectura y Trade.",
    "Configura lista blanca de IP si tu exchange lo permite; verás nuestras IPs de salida en la pantalla Conectar.",
    "Usa una subcuenta o portafolio dedicado al bot cuando el exchange lo soporte. Limita el alcance de errores.",
    "Rota las claves cada 60–90 días. Revócalas al instante si pierdes un dispositivo o sospechas de un compromiso.",
    "Guardamos las claves cifradas (AES-256-GCM). Tu Secret nunca se registra ni se muestra de nuevo tras guardarla.",
];

const PAGE_ES: PageCopy = PageCopy {
    eyebrow: "Configuración de exchange",
    title: "Conecta tu exchange (claves de API)",
    lede: "Para correr un bot o copiar un líder, la plataforma necesita una clave de API con permiso de lectura y trade en tu exchange. Nunca vemos tu contraseña y no podemos retirar fondos.",
    why_title: "¿Por qué claves de API?",
    why_body: "Una clave de API es una cadena larga y aleatoria que permite que una aplicación envíe órdenes por ti — pero solo las acciones que tú autorices. Desactiva siempre el permiso de retiro y, si puedes, configura lista blanca de IP.",
    sidebar_title: "Elige tu exchange",
    summary_label: "Resumen",
    needs_label: "Lo que vas a necesitar",
    steps_label: "Paso a paso",
    docs_label: "Abrir documentación oficial",
    security_title: "Checklist de seguridad",
    security_items: SECURITY_ITEMS_ES,
    footer_intro: "¿Listo?",
    footer_dashboard_label: "Añade tu clave en el dashboard",
    footer_separator: "·",
    footer_copy_label: "o elige un líder para copiar",
    brokers: &[
        &BINANCE_SPOT_ES,
        &BINANCE_FUTURES_ES,
        &BYBIT_ES,
        &OKX_ES,
        &COINBASE_ES,
        &KRAKEN_ES,
        &KRAKEN_FUTURES_ES,
        &KUCOIN_ES,
        &MEXC_ES,
        &BITGET_ES,
        &COINEX_ES,
        &ONCHAIN_ES,
    ],
};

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
    background: radial-gradient(circle, rgba(0,182,133,0.55), transparent 60%);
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
    border: 1px solid rgba(0,182,133,0.45);
    color: #9ef8c7;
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
    background: linear-gradient(90deg, #ffffff 0%, #9ef8c7 100%);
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
    background: rgba(0,182,133,0.08);
    color: #9ef8c7;
    border-left-color: rgba(0,182,133,0.55);
}
.bag-sidebar-item-active {
    background: rgba(0,182,133,0.14);
    color: #9ef8c7;
    border-left-color: #00b685;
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
    background: #00b685;
    color: #02110b;
    border-color: #00b685;
}

.bag-section {
    padding: 1.5rem;
    border: 1px solid rgba(148,163,184,0.18);
    border-radius: 16px;
    background:
        linear-gradient(180deg, rgba(0,182,133,0.06) 0%, rgba(15,23,42,0.55) 60%);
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
    background: rgba(0,182,133,0.14);
    border: 1px solid rgba(0,182,133,0.35);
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
    color: #9ef8c7;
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
    border: 1px solid rgba(0,182,133,0.35);
    background: rgba(0,182,133,0.10);
    color: #9ef8c7;
    text-decoration: none;
    font-size: 0.85rem;
    font-weight: 600;
    transition: background 0.15s ease, border-color 0.15s ease;
}
.bag-docs-link:hover {
    background: rgba(0,182,133,0.18);
    border-color: rgba(0,182,133,0.6);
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
    border-color: rgba(0,182,133,0.35);
    background: rgba(0,182,133,0.05);
}
.bag-step-number {
    width: 2.2rem;
    height: 2.2rem;
    border-radius: 999px;
    background: linear-gradient(135deg, #00b685, #5eead4);
    color: #02110b;
    font-weight: 800;
    font-size: 1rem;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 8px 18px rgba(0,182,133,0.28);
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
    color: #9ef8c7;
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
