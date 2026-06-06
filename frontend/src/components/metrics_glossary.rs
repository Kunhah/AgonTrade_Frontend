use dioxus::prelude::*;

#[derive(Clone, Copy)]
struct GlossaryItem {
    term: &'static str,
    short: &'static str,
    body: &'static str,
}

const ITEMS: &[GlossaryItem] = &[
    GlossaryItem {
        term: "Return (P&L)",
        short: "Total profit or loss.",
        body: "How much money the bot or strategy made or lost over the period, in your account currency. Positive is profit, negative is loss.",
    },
    GlossaryItem {
        term: "Win rate",
        short: "% of trades that closed profitably.",
        body: "Out of every 100 closed trades, how many ended in profit. A high win rate is nice but a strategy with a 40% win rate can still be very profitable if winners are much bigger than losers.",
    },
    GlossaryItem {
        term: "Average trade",
        short: "Mean profit per closed trade.",
        body: "Total profit divided by the number of closed trades. Tells you the typical size of a trade outcome — useful for sanity-checking whether wins outweigh fees.",
    },
    GlossaryItem {
        term: "Max drawdown",
        short: "Worst drop from peak to trough.",
        body: "The biggest percentage decline from a high point to a later low point in the equity curve. This is the loss you would have lived through if you had bought at the worst time. Lower is safer.",
    },
    GlossaryItem {
        term: "Sharpe ratio",
        short: "Return per unit of risk.",
        body: "Compares your average return to how much it bounces around. Above 1 is decent, above 2 is good, above 3 is excellent. Negative means risk is not being rewarded.",
    },
    GlossaryItem {
        term: "Sortino ratio",
        short: "Sharpe but only penalising losses.",
        body: "Like the Sharpe ratio but it ignores upside volatility — only downside swings count as risk. Useful when you don't want big winners to be treated as 'risk'.",
    },
    GlossaryItem {
        term: "Calmar ratio",
        short: "Annual return ÷ max drawdown.",
        body: "How much return you get per unit of pain. A Calmar of 2 means you earned 2× your worst drawdown over a year. Higher is better.",
    },
    GlossaryItem {
        term: "Profit factor",
        short: "Gross wins ÷ gross losses.",
        body: "Above 1.0 means winners exceeded losers; above 1.5 is solid; above 2.0 is strong. Below 1.0 means the strategy lost money overall.",
    },
    GlossaryItem {
        term: "Equity curve",
        short: "Account value over time.",
        body: "A chart showing what your balance would have looked like day by day. A smooth upward curve is what you want; a jagged one with deep dips is risky.",
    },
    GlossaryItem {
        term: "Monte Carlo simulation",
        short: "Stress-test by reshuffling trades.",
        body: "Re-runs your trade history many times in random order to estimate a range of likely outcomes. Helps you see whether good results were skill or luck.",
    },
    GlossaryItem {
        term: "Slippage",
        short: "Difference between expected and filled price.",
        body: "When the market moves between sending an order and getting filled. Backtests with realistic slippage are closer to live trading.",
    },
    GlossaryItem {
        term: "Leverage",
        short: "Borrowed exposure multiplier.",
        body: "10× leverage means a 1% market move becomes a 10% account move — both ways. High leverage can liquidate you fast.",
    },
    GlossaryItem {
        term: "Stop loss",
        short: "Automatic exit on losses.",
        body: "A pre-set price where the bot closes a losing trade to cap further damage. Always have one if you're new.",
    },
    GlossaryItem {
        term: "Take profit",
        short: "Automatic exit on gains.",
        body: "A pre-set price where the bot books profit instead of waiting and risking a reversal.",
    },
];

#[component]
pub fn MetricsGlossaryModal(open: Signal<bool>) -> Element {
    let visible = *open.read();
    if !visible {
        return rsx! { div {} };
    }
    rsx! {
        div {
            style: "position: fixed; inset: 0; background: rgba(2,6,14,0.78); z-index: 9000; display: flex; align-items: center; justify-content: center; padding: 1.5rem;",
            onclick: move |_| open.set(false),
            div {
                style: "max-width: 720px; width: 100%; max-height: 86vh; overflow-y: auto; background: #0b1220; border: 1px solid rgba(0,182,133,0.35); border-radius: 12px; padding: 1.5rem;",
                onclick: move |evt| { evt.stop_propagation(); },
                div { style: "display: flex; align-items: center; justify-content: space-between; margin-bottom: 1rem;",
                    h2 { style: "margin: 0; color: #9ef8c7; font-size: 1.25rem;", "Metrics glossary" }
                    button {
                        r#type: "button",
                        style: "appearance: none; border: 1px solid rgba(148,163,184,0.4); background: transparent; color: var(--text-primary); padding: 0.35rem 0.75rem; border-radius: 8px; cursor: pointer;",
                        onclick: move |_| open.set(false),
                        "Close"
                    }
                }
                p { style: "margin: 0 0 1rem; color: var(--text-muted); font-size: 0.9rem;",
                    "Quick definitions for the numbers you'll see across backtests, trading presets and your dashboard."
                }
                div { style: "display: flex; flex-direction: column; gap: 0.6rem;",
                    for item in ITEMS.iter() {
                        details {
                            style: "border: 1px solid rgba(148,163,184,0.18); border-radius: 8px; padding: 0.6rem 0.85rem; background: rgba(15,23,42,0.55);",
                            summary { style: "cursor: pointer; font-weight: 600; color: var(--text-primary);",
                                "{item.term} "
                                span { style: "font-weight: 400; color: var(--text-muted); font-size: 0.85rem;", " — {item.short}" }
                            }
                            p { style: "margin: 0.5rem 0 0; font-size: 0.88rem; line-height: 1.55; color: var(--text-secondary);",
                                "{item.body}"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn GlossaryButton(open: Signal<bool>) -> Element {
    rsx! {
        button {
            r#type: "button",
            style: "appearance: none; border: 1px solid rgba(0,182,133,0.45); background: rgba(0,182,133,0.10); color: #9ef8c7; padding: 0.45rem 0.85rem; border-radius: 8px; cursor: pointer; font-weight: 600; font-size: 0.85rem;",
            onclick: move |_| {
                let cur = *open.read();
                open.set(!cur);
            },
            "📖 Metrics glossary"
        }
    }
}
