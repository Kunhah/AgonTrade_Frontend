#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::beginner_explain::BeginnerCallout;
use crate::i18n::Language;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Broker {
    BinanceSpot,
    BinanceFutures,
    Coinbase,
    Kraken,
    KrakenFutures,
    Onchain,
}

impl Broker {
    fn label(self) -> &'static str {
        match self {
            Self::BinanceSpot => "Binance Spot",
            Self::BinanceFutures => "Binance Futures",
            Self::Coinbase => "Coinbase Pro",
            Self::Kraken => "Kraken",
            Self::KrakenFutures => "Kraken Futures",
            Self::Onchain => "On-chain wallet",
        }
    }
}

const BROKERS: &[Broker] = &[
    Broker::BinanceSpot,
    Broker::BinanceFutures,
    Broker::Coinbase,
    Broker::Kraken,
    Broker::KrakenFutures,
    Broker::Onchain,
];

#[component]
pub fn BrokerApiGuidePage(lang: Language) -> Element {
    let _ = lang;
    let mut active = use_signal(|| Broker::BinanceSpot);
    let current = *active.read();

    rsx! {
        main { style: "max-width: 1080px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            div { style: "margin-bottom: 1.25rem;",
                span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0,182,133,0.45); color: #9ef8c7; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                    "Broker setup"
                }
                h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", "Connect your exchange (API keys)" }
                p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;",
                    "To run a bot or copy a leader, the platform needs a read+trade API key from your exchange. We never see your password and we cannot withdraw funds."
                }
            }

            BeginnerCallout {
                title: "Why API keys?".to_string(),
                body: "An API key is a long random string that lets one app place trades on your behalf — but only the actions you allow. Always disable withdrawal permission, and ideally set an IP allowlist.".to_string(),
            }

            div { style: "display: flex; gap: 0.4rem; margin: 1.25rem 0; flex-wrap: wrap;",
                for b in BROKERS.iter() {
                    {
                        let label = b.label();
                        let is_active = *b == current;
                        let bb = *b;
                        let bg = if is_active { "#00b685" } else { "transparent" };
                        let color = if is_active { "#02110b" } else { "var(--text-primary)" };
                        let border = if is_active { "#00b685" } else { "rgba(148,163,184,0.35)" };
                        rsx! {
                            button {
                                r#type: "button",
                                style: "appearance: none; cursor: pointer; padding: 0.5rem 0.9rem; border-radius: 999px; background: {bg}; color: {color}; border: 1px solid {border}; font-weight: 600; font-size: 0.86rem;",
                                onclick: move |_| active.set(bb),
                                "{label}"
                            }
                        }
                    }
                }
            }

            section { style: "padding: 1.5rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
                BrokerSection { broker: current }
            }

            section { style: "margin-top: 2rem; padding: 1.25rem; border: 1px solid rgba(252,165,165,0.35); background: rgba(252,165,165,0.06); border-radius: 12px;",
                h2 { style: "margin: 0 0 0.5rem; color: #fca5a5; font-size: 1.05rem;", "⚠ Security checklist" }
                ul { style: "margin: 0; padding-left: 1.25rem; color: var(--text-secondary); font-size: 0.9rem; line-height: 1.7;",
                    li { "Never enable ", strong { "withdraw" }, " permission for the API key — only enable read and trade." }
                    li { "Set an IP allowlist if your exchange supports it (you'll see our outbound IPs in the connection page)." }
                    li { "Use a dedicated sub-account for the bot if your exchange supports them. Limits blast radius." }
                    li { "Rotate keys every 60–90 days. Revoke immediately if a device is lost or compromised." }
                    li { "We store keys encrypted (AES-256-GCM); your secret is never logged or shown again after you save it." }
                }
            }

            div { style: "margin-top: 1.5rem; padding: 1rem; border: 1px dashed rgba(148,163,184,0.25); border-radius: 12px; color: var(--text-muted); font-size: 0.88rem; line-height: 1.55;",
                "Done? "
                a { href: "/dashboard", style: "color: #9ef8c7;", "Add your key on the dashboard" }
                " · or "
                a { href: "/copy-trading", style: "color: #9ef8c7;", "Pick a leader to copy" }
                "."
            }
        }
    }
}

#[component]
fn BrokerSection(broker: Broker) -> Element {
    match broker {
        Broker::BinanceSpot => rsx! {
            h2 { style: "margin: 0 0 0.75rem; font-size: 1.2rem;", "Binance Spot — API key in 5 steps" }
            Steps { steps: vec![
                ("Log into binance.com".to_string(), "Use the account you want the bot to trade from. If this is for testing, create a sub-account first under \"Account → Sub Accounts\".".to_string()),
                ("Go to API Management".to_string(), "Profile icon (top right) → \"API Management\". Pass any 2FA / email checks Binance asks.".to_string()),
                ("Create a new API key".to_string(), "Choose \"System generated\". Give it a memorable label like \"EpochalQuant\". Save the API Key and Secret — the secret is only shown once.".to_string()),
                ("Set permissions".to_string(), "Enable: ☑ \"Enable Reading\" and ☑ \"Enable Spot & Margin Trading\". Disable: ☐ \"Enable Withdrawals\". Optional but recommended: add an IP allowlist.".to_string()),
                ("Paste into EpochalQuant".to_string(), "On the dashboard → \"Connect exchange\" → choose Binance Spot → paste the API Key and Secret. Save. You're done.".to_string()),
            ] }
        },
        Broker::BinanceFutures => rsx! {
            h2 { style: "margin: 0 0 0.75rem; font-size: 1.2rem;", "Binance Futures — API key in 5 steps" }
            Steps { steps: vec![
                ("Open or fund your futures wallet".to_string(), "On binance.com, go to \"Derivatives → USDⓈ-M Futures\" and ensure your futures wallet is enabled (you'll need to accept the futures terms once).".to_string()),
                ("Go to API Management".to_string(), "Profile icon (top right) → \"API Management\". Create a new system-generated key labelled \"EpochalQuant futures\".".to_string()),
                ("Save Key + Secret".to_string(), "Copy the API Key and Secret immediately — Binance shows the secret only once.".to_string()),
                ("Set futures permissions".to_string(), "Enable: ☑ \"Enable Reading\" and ☑ \"Enable Futures\". Leave \"Enable Withdrawals\" OFF. IP allowlist strongly recommended for futures.".to_string()),
                ("Paste into EpochalQuant".to_string(), "Dashboard → \"Connect exchange\" → \"Binance Futures\" → paste credentials. Pick isolated or cross margin in the bot form (isolated is safer).".to_string()),
            ] }
        },
        Broker::Coinbase => rsx! {
            h2 { style: "margin: 0 0 0.75rem; font-size: 1.2rem;", "Coinbase Pro / Advanced Trade — API key" }
            Steps { steps: vec![
                ("Sign in to coinbase.com".to_string(), "If you used \"Coinbase Pro\" before, the API now lives under \"Advanced Trade\".".to_string()),
                ("Go to Settings → API".to_string(), "Click \"+ New API Key\". You may need to confirm via email and 2FA.".to_string()),
                ("Pick a portfolio".to_string(), "Choose the portfolio you want the bot to trade from. Using a dedicated portfolio limits exposure.".to_string()),
                ("Set permissions".to_string(), "Enable: ☑ View, ☑ Trade. Disable: ☐ Transfer. Tighten the IP allowlist if possible.".to_string()),
                ("Save the 3 fields".to_string(), "You'll get an API Key, Secret, and a Passphrase. All three are needed — paste all three into EpochalQuant's connect screen.".to_string()),
            ] }
        },
        Broker::Kraken => rsx! {
            h2 { style: "margin: 0 0 0.75rem; font-size: 1.2rem;", "Kraken — API key" }
            Steps { steps: vec![
                ("Log into kraken.com".to_string(), "Make sure your account has been verified to the level needed for the asset you want to trade.".to_string()),
                ("Settings → API".to_string(), "Click \"Add key\". Give it a description like \"EpochalQuant\".".to_string()),
                ("Set key permissions".to_string(), "Enable: ☑ Query Funds, ☑ Query Open/Closed Orders, ☑ Create & Modify Orders, ☑ Cancel Orders. Disable: ☐ Withdraw Funds.".to_string()),
                ("Optional — restrict to nonce window + IP".to_string(), "Set a nonce window (Kraken's replay protection). Add an IP allowlist if you have a static IP.".to_string()),
                ("Copy API key + Private key".to_string(), "Both are long strings. Paste into EpochalQuant's connect screen → Kraken.".to_string()),
            ] }
        },
        Broker::KrakenFutures => rsx! {
            h2 { style: "margin: 0 0 0.75rem; font-size: 1.2rem;", "Kraken Futures — API key" }
            Steps { steps: vec![
                ("Open futures.kraken.com".to_string(), "Sign in with the same Kraken account or its linked futures account.".to_string()),
                ("Settings → API Keys".to_string(), "Click \"Generate API Keys\".".to_string()),
                ("Permissions".to_string(), "Enable: ☑ Read, ☑ Trade. Disable: ☐ Withdraw.".to_string()),
                ("Save Key + Secret".to_string(), "You'll get a public key and private key — paste both into EpochalQuant's Kraken Futures connect screen.".to_string()),
                ("Pick contract size carefully".to_string(), "Futures contracts can settle in BTC or USD. Confirm the contract you select in the bot form matches the asset you intended to trade.".to_string()),
            ] }
        },
        Broker::Onchain => rsx! {
            h2 { style: "margin: 0 0 0.75rem; font-size: 1.2rem;", "On-chain wallet (EVM)" }
            Steps { steps: vec![
                ("Choose a chain".to_string(), "EpochalQuant currently supports Polygon and other EVM chains. Pick one with low gas if you're new — Polygon is a good starting point.".to_string()),
                ("Use a dedicated bot wallet".to_string(), "Create a new wallet (e.g. fresh MetaMask account). Do NOT use your main wallet — bot wallets should hold only the funds you intend to trade.".to_string()),
                ("Fund it".to_string(), "Send a small amount of the chain's native token (for gas) plus the trading capital in USDC/USDT.".to_string()),
                ("Connect via WalletConnect".to_string(), "On the dashboard → \"Connect exchange\" → \"On-chain\" → choose chain → scan WalletConnect QR with your wallet, approve the session.".to_string()),
                ("Approve token spend (one time per token)".to_string(), "The bot will request a one-time ERC-20 allowance for each trading token. You can revoke at any time via revoke.cash if you stop using the bot.".to_string()),
            ] }
        },
    }
}

#[component]
fn Steps(steps: Vec<(String, String)>) -> Element {
    rsx! {
        ol { style: "margin: 0; padding: 0; list-style: none; counter-reset: step; display: flex; flex-direction: column; gap: 0.85rem;",
            for (i, (title, body)) in steps.into_iter().enumerate() {
                {
                    let n = i + 1;
                    rsx! {
                        li { style: "display: grid; grid-template-columns: 2rem 1fr; gap: 0.85rem; align-items: start;",
                            div { style: "display: flex; align-items: center; justify-content: center; width: 2rem; height: 2rem; border-radius: 999px; background: #00b685; color: #02110b; font-weight: 700;",
                                "{n}"
                            }
                            div {
                                strong { style: "display: block; color: var(--text-primary); font-size: 0.98rem;", "{title}" }
                                p { style: "margin: 0.25rem 0 0; color: var(--text-secondary); font-size: 0.88rem; line-height: 1.55;", "{body}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
