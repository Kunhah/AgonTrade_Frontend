//! Graveyard Test (`/{lang}/graveyard-test`): the Long Tail hackathon entry,
//! explained, with the live tool below. The explanation is written for the
//! hackathon's judges and is in English in every locale; the tool follows the
//! page language. Method and numbers: AgonTrade_Bot/docs/GRAVEYARD_TEST.md.

use dioxus::prelude::*;

use crate::components::graveyard_panel::GraveyardPanel;
use crate::i18n::Language;
use crate::seo::{apply_seo, SeoContent};

const CSS: &str = r#"
.gt { max-width: 1080px; margin: 0 auto; padding: 2.5rem 1.25rem 4rem; color: #edf7f4; }
.gt h1 { font-size: clamp(1.9rem, 4vw, 2.8rem); line-height: 1.1; margin: .4rem 0 .8rem; }
.gt h2 { font-size: 1.3rem; margin: 2.2rem 0 .6rem; }
.gt p, .gt li { color: rgba(237,247,244,.8); line-height: 1.6; }
.gt ul { padding-left: 1.2rem; }
.gt-kicker { font-size: .78rem; letter-spacing: .08em; text-transform: uppercase; color: #00b2fc; }
.gt-lead { font-size: 1.1rem; max-width: 760px; }
.gt-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(240px,100%), 1fr)); gap: .8rem; margin-top: .8rem; }
.gt-box { border: 1px solid rgba(255,255,255,.08); border-radius: 12px; padding: .9rem 1rem; background: rgba(255,255,255,.02); }
.gt-box strong { display: block; margin-bottom: .3rem; color: #edf7f4; }
.gt-box p { margin: 0; font-size: .9rem; }
.gt table { width: 100%; border-collapse: collapse; font-size: .88rem; }
.gt th, .gt td { text-align: left; padding: .4rem .5rem; border-bottom: 1px solid rgba(255,255,255,.06); vertical-align: top; }
.gt th { color: rgba(237,247,244,.6); font-weight: 600; }
.gt code { font-size: .82rem; background: rgba(255,255,255,.06); padding: .05rem .35rem; border-radius: 4px; }
.gt a { color: #00b2fc; }
"#;

const REPO: &str = "https://github.com/Kunhah/AgonTrade_Bot";

fn seo(lang: Language) -> SeoContent {
    SeoContent {
        title: "Graveyard Test: Solana backtests that keep the dead tokens | AgonTrade".to_string(),
        description: "A survivorship-free strategy test for Solana tokens, built on Coingecko onchain data: \
                      every pool in a window, dead ones included, after fees, price impact and a three-check gate."
            .to_string(),
        path: format!("/{}/graveyard-test", lang.as_path()),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: crate::seo::alternate_locales("graveyard-test"),
    }
}

#[component]
pub fn GraveyardTestPage(lang: Language) -> Element {
    let content = seo(lang);
    use_effect(move || apply_seo(&content));
    rsx! {
        style { {CSS} }
        main { class: "gt", id: "main-content",
            p { class: "gt-kicker", "Long Tail · Coingecko API hackathon on Solana · Trading & Financial Markets" }
            h1 { "The Graveyard Test" }
            p { class: "gt-lead",
                "Most backtests of Solana tokens only use the tokens that are still trading. The ones that went to zero are missing, so every strategy looks better than anyone could have done. "
                "The Graveyard Test keeps the dead pools, runs AgonTrade's strategies on them with realistic long-tail costs, and then asks whether a strategy really cuts losses or just got lucky."
            }

            h2 { "Try it" }
            p { "Paste a Solana wallet or token address, or connect Phantom. Nothing is signed and no funds move: the wallet is only used to read its address." }
            GraveyardPanel { lang }

            h2 { "What it shows" }
            div { class: "gt-grid",
                div { class: "gt-box", strong { "Survivors vs. everyone" }
                    p { "The same strategies on the pools still trading and on every pool in the set. The gap is the survivorship bias other backtests hide." } }
                div { class: "gt-box", strong { "How fast pools die" }
                    p { "The share of pools with too little trading left to sell a position, 1, 7, 30, 90 and 180 days after launch." } }
                div { class: "gt-box", strong { "The gate" }
                    p { "Three checks a strategy must pass before AgonTrade calls it a drawdown tool, including a test against random timing with a Bonferroni count." } }
                div { class: "gt-box", strong { "Test my wallet" }
                    p { "Reads the wallet's tokens from Solana, finds each token's main pool on Coingecko and runs the same rules with a per-token gate." } }
            }

            h2 { "How Coingecko data is used" }
            table {
                thead { tr { th { "Endpoint" } th { "Used for" } } }
                tbody {
                    tr { td { code { "/onchain/pools/megafilter" } } td { "The cohort: every Solana pool created in a time window, dead or alive, with no filter on today's volume (Analyst plan)" } }
                    tr { td { code { "/onchain/networks/solana/pools/{{pool}}/ohlcv/hour" } } td { "Hourly prices and USD volume from each pool's launch, paged back in time" } }
                    tr { td { code { "/onchain/networks/solana/tokens/{{mint}}/pools" } } td { "The main pool for each token in a wallet" } }
                    tr { td { code { "/onchain/networks/solana/pools/{{pool}}" } } td { "Pool details for address lists" } }
                }
            }
            p { "Solana RPC (" code { "getTokenAccountsByOwner" } ", " code { "getBalance" } ") reads the wallet's SPL and Token-2022 balances. Every price series is Solana DEX data: Raydium, Orca, Meteora, Pump.fun and others." }

            h2 { "Method, in short" }
            ul {
                li { strong { "Strategies: " } "AgonTrade's published Drawdown Shield (400-hour trend gate, 70% volatility target), Balanced Shield (800-hour average, 50% below it) and a 20-day breakout." }
                li { strong { "Fills: " } "only in hours that had real swaps. Each fill pays the pool fee (0.25%) plus price impact of 0.1 × √(order / 24h volume), for a $1,000 account." }
                li { strong { "Death: " } "a pool is dead when less than the account size traded over its last 7 days. A position still open then is valued at 0%." }
                li { strong { "Bad prints: " } "one-candle spikes that come straight back are dropped, so no rule trades at them." }
                li { strong { "No look-ahead: " } "every decision uses the bar's close and earlier data; a unit test checks that changing future prices never changes past results." }
                li { strong { "The gate: " } "G1 smaller worst drop than holding on ≥ 75% of tokens; G2 the same on ≥ 75% of token × period cells; G3 beats 1,000 random reshuffles of its own timing at Bonferroni-adjusted p < 0.10." }
            }
            p { "A pass means \"drawdown tool\", never \"beats holding\". The test can, and often does, report that a strategy fails." }

            h2 { "Honest limits" }
            ul {
                li { "Without the Analyst plan only the last 180 days are reachable and no cohort can be built; the report above then runs on a hand-picked development set, which is not an unbiased sample, and the page says which data it used." }
                li { "Price impact is estimated from volume, since historical pool reserves aren't available." }
                li { "A token's main pool is Coingecko's top pool today, which may not be where it traded in the past." }
                li { "A single token gets G2 and G3 only; G1 needs many tokens." }
            }

            h2 { "Code" }
            p {
                "Rust, inside AgonTrade's trading bot: "
                code { "src/graveyard/" } " (engine, gate, Coingecko client, study, wallet check), the "
                code { "graveyard" } " CLI and the " code { "/api/graveyard/*" } " routes. Write-up: "
                a { href: "{REPO}/blob/wip/2026-11-24/docs/GRAVEYARD_TEST.md", target: "_blank", rel: "noopener", "docs/GRAVEYARD_TEST.md" }
                ". Built from 1 December 2026 for this hackathon."
            }
        }
    }
}
