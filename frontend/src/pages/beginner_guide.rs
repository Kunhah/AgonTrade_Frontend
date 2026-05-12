#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::beginner_explain::BeginnerCallout;
use crate::components::metrics_glossary::{GlossaryButton, MetricsGlossaryModal};
use crate::i18n::Language;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RiskAns {
    None,
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GoalAns {
    None,
    Yield,
    Growth,
    Learn,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HorizonAns {
    None,
    Short,
    Medium,
    Long,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CapitalAns {
    None,
    Small,
    Mid,
    Large,
}

#[derive(Clone, Copy, PartialEq)]
struct Recommendation {
    handle: &'static str,
    style: &'static str,
    why: &'static str,
    suggested_alloc_usd: u32,
    risk_label: &'static str,
}

fn recommend(risk: RiskAns, goal: GoalAns, horizon: HorizonAns, capital: CapitalAns) -> Recommendation {
    let aggressive = matches!(risk, RiskAns::High)
        || matches!(goal, GoalAns::Growth) && matches!(horizon, HorizonAns::Long);
    let conservative = matches!(risk, RiskAns::Low)
        || matches!(goal, GoalAns::Yield)
        || matches!(horizon, HorizonAns::Short);

    let alloc = match capital {
        CapitalAns::Small => 100,
        CapitalAns::Mid => 500,
        CapitalAns::Large => 2500,
        CapitalAns::None => 250,
    };

    if aggressive && !conservative {
        Recommendation {
            handle: "@momentum_lab",
            style: "Multi-pair swing",
            why: "You're comfortable with bigger swings and aiming for growth — momentum strategies can outperform but expect 15%+ drawdowns.",
            suggested_alloc_usd: alloc / 2,
            risk_label: "Medium-high risk",
        }
    } else if conservative {
        Recommendation {
            handle: "@delta_neutral",
            style: "Funding-rate arbitrage",
            why: "You prefer steady, low-volatility returns. Delta-neutral strategies aim for small consistent gains rather than big swings.",
            suggested_alloc_usd: alloc,
            risk_label: "Low risk",
        }
    } else {
        Recommendation {
            handle: "@trend_machine",
            style: "BTC/ETH trend follow",
            why: "A balanced trend follower on majors — gives you exposure to crypto upside while keeping drawdowns moderate.",
            suggested_alloc_usd: alloc * 3 / 4,
            risk_label: "Medium risk",
        }
    }
}

#[component]
pub fn BeginnerGuidePage(lang: Language) -> Element {
    let mut step = use_signal(|| 1usize);
    let mut risk = use_signal(|| RiskAns::None);
    let mut goal = use_signal(|| GoalAns::None);
    let mut horizon = use_signal(|| HorizonAns::None);
    let mut capital = use_signal(|| CapitalAns::None);
    let mut glossary_open = use_signal(|| false);

    let current = *step.read();
    let r = *risk.read();
    let g = *goal.read();
    let h = *horizon.read();
    let c = *capital.read();

    let can_advance = match current {
        1 => r != RiskAns::None,
        2 => g != GoalAns::None,
        3 => h != HorizonAns::None,
        4 => c != CapitalAns::None,
        _ => true,
    };

    rsx! {
        main { style: "max-width: 880px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            MetricsGlossaryModal { open: glossary_open }

            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 1rem; flex-wrap: wrap;",
                div {
                    span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0,182,133,0.45); color: #9ef8c7; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                        "Beginner guide"
                    }
                    h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", "Find a copy-trade bot in 1 minute" }
                    p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;",
                        "Answer 4 questions and we'll suggest a leader to copy. Nothing is committed until you confirm on the next page."
                    }
                }
                GlossaryButton { open: glossary_open }
            }

            BeginnerCallout {
                title: "How copy trading works".to_string(),
                body: "You connect your exchange account, pick a leader, and set how much to allocate. The bot mirrors their trades into your account proportionally. You can pause or unfollow anytime — funds stay in your exchange.".to_string(),
            }

            div { style: "display: flex; gap: 0.4rem; margin: 1.25rem 0;",
                for i in 1..=5 {
                    div { style: format!("flex: 1; height: 6px; border-radius: 999px; background: {};", if i <= current { "#00b685" } else { "rgba(148,163,184,0.25)" }) }
                }
            }

            div { style: "padding: 1.25rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
                if current == 1 {
                    QuestionBlock {
                        title: "1 of 4 — How would a 20% temporary loss feel?".to_string(),
                        hint: "This is your risk tolerance. There are no wrong answers.".to_string(),
                        options: vec![
                            ("I'd panic / sell everything".to_string(), r == RiskAns::Low),
                            ("Uncomfortable but I'd hold".to_string(), r == RiskAns::Medium),
                            ("Fine — drawdowns are part of trading".to_string(), r == RiskAns::High),
                        ],
                        on_pick: move |idx: usize| {
                            risk.set(match idx { 0 => RiskAns::Low, 1 => RiskAns::Medium, _ => RiskAns::High });
                        }
                    }
                } else if current == 2 {
                    QuestionBlock {
                        title: "2 of 4 — What are you here for?".to_string(),
                        hint: "Different goals point to very different strategies.".to_string(),
                        options: vec![
                            ("Steady yield on idle capital".to_string(), g == GoalAns::Yield),
                            ("Growth — beat market returns".to_string(), g == GoalAns::Growth),
                            ("Mostly to learn how this works".to_string(), g == GoalAns::Learn),
                        ],
                        on_pick: move |idx: usize| {
                            goal.set(match idx { 0 => GoalAns::Yield, 1 => GoalAns::Growth, _ => GoalAns::Learn });
                        }
                    }
                } else if current == 3 {
                    QuestionBlock {
                        title: "3 of 4 — How long do you plan to keep funds copying?".to_string(),
                        hint: "Short horizons need lower-volatility strategies.".to_string(),
                        options: vec![
                            ("Weeks — I want to test it out".to_string(), h == HorizonAns::Short),
                            ("A few months".to_string(), h == HorizonAns::Medium),
                            ("Long term (6+ months)".to_string(), h == HorizonAns::Long),
                        ],
                        on_pick: move |idx: usize| {
                            horizon.set(match idx { 0 => HorizonAns::Short, 1 => HorizonAns::Medium, _ => HorizonAns::Long });
                        }
                    }
                } else if current == 4 {
                    QuestionBlock {
                        title: "4 of 4 — How much capital are you starting with?".to_string(),
                        hint: "We use this to suggest a sensible allocation, not to gate features.".to_string(),
                        options: vec![
                            ("Under $250".to_string(), c == CapitalAns::Small),
                            ("$250 – $2,000".to_string(), c == CapitalAns::Mid),
                            ("Over $2,000".to_string(), c == CapitalAns::Large),
                        ],
                        on_pick: move |idx: usize| {
                            capital.set(match idx { 0 => CapitalAns::Small, 1 => CapitalAns::Mid, _ => CapitalAns::Large });
                        }
                    }
                } else {
                    RecommendationBlock {
                        rec: recommend(r, g, h, c),
                        lang,
                    }
                }

                if current <= 4 {
                    div { style: "display: flex; justify-content: space-between; margin-top: 1rem; gap: 0.5rem;",
                        button {
                            r#type: "button",
                            disabled: current == 1,
                            style: format!("appearance: none; cursor: {}; padding: 0.55rem 1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4); opacity: {};", if current == 1 { "not-allowed" } else { "pointer" }, if current == 1 { "0.4" } else { "1" }),
                            onclick: move |_| {
                                let cur = *step.read();
                                if cur > 1 { step.set(cur - 1); }
                            },
                            "Back"
                        }
                        button {
                            r#type: "button",
                            disabled: !can_advance,
                            style: format!("appearance: none; cursor: {}; padding: 0.55rem 1.1rem; border-radius: 8px; background: {}; color: #02110b; font-weight: 700; border: none; opacity: {};", if can_advance { "pointer" } else { "not-allowed" }, if can_advance { "#00b685" } else { "rgba(0,182,133,0.4)" }, if can_advance { "1" } else { "0.6" }),
                            onclick: move |_| {
                                if can_advance { let cur = *step.read(); step.set(cur + 1); }
                            },
                            { if current == 4 { "See my recommendation" } else { "Next" } }
                        }
                    }
                }
            }

            div { style: "margin-top: 1.5rem; padding: 1rem; border: 1px dashed rgba(148,163,184,0.25); border-radius: 12px; color: var(--text-muted); font-size: 0.85rem; line-height: 1.55;",
                "Want to skip the quiz? "
                a { href: format!("/{}/copy-trading", lang.as_path()), style: "color: #9ef8c7;", "Browse all leaders" }
                " · "
                // Language-prefixed path so users land on the live route directly
                // instead of going through the auto-redirect (which intermittently
                // bounced to the homepage).
                a { href: format!("/{}/broker-api-guide", lang.as_path()), style: "color: #9ef8c7;", "How to connect your exchange (API setup)" }
                " · "
                a { href: format!("/{}/backtest", lang.as_path()), style: "color: #9ef8c7;", "Try a backtest first" }
            }
        }
    }
}

#[component]
fn QuestionBlock(title: String, hint: String, options: Vec<(String, bool)>, on_pick: EventHandler<usize>) -> Element {
    rsx! {
        h2 { style: "margin: 0 0 0.25rem; font-size: 1.15rem;", "{title}" }
        p { style: "margin: 0 0 1rem; color: var(--text-muted); font-size: 0.88rem;", "{hint}" }
        div { style: "display: flex; flex-direction: column; gap: 0.5rem;",
            for (idx, (label, is_active)) in options.into_iter().enumerate() {
                {
                    let bg = if is_active { "rgba(0,182,133,0.18)" } else { "rgba(15,23,42,0.6)" };
                    let border = if is_active { "#00b685" } else { "rgba(148,163,184,0.25)" };
                    rsx! {
                        button {
                            r#type: "button",
                            style: "text-align: left; appearance: none; cursor: pointer; padding: 0.7rem 0.9rem; border-radius: 10px; background: {bg}; border: 1px solid {border}; color: var(--text-primary); font-size: 0.92rem;",
                            onclick: move |_| on_pick.call(idx),
                            "{label}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn RecommendationBlock(rec: Recommendation, lang: Language) -> Element {
    let copy_href = format!("/{}/copy-trading", lang.as_path());
    let api_guide_href = format!("/{}/broker-api-guide", lang.as_path());
    rsx! {
        div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
            h2 { style: "margin: 0; font-size: 1.25rem; color: #9ef8c7;", "Your match: {rec.handle}" }
            span { style: "padding: 0.2rem 0.65rem; border-radius: 999px; border: 1px solid rgba(148,163,184,0.35); color: var(--text-muted); font-size: 0.78rem;",
                "{rec.risk_label}"
            }
        }
        p { style: "margin: 0.5rem 0 1rem; color: var(--text-secondary); font-size: 0.95rem; line-height: 1.55;",
            "{rec.style}. {rec.why}"
        }
        div { style: "padding: 0.85rem 1rem; border-radius: 10px; background: rgba(0,182,133,0.08); border: 1px solid rgba(0,182,133,0.30); margin-bottom: 1rem;",
            div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em;", "Suggested allocation" }
            div { style: "font-size: 1.4rem; font-weight: 700; color: #9ef8c7;", "${rec.suggested_alloc_usd} USD" }
            p { style: "margin: 0.35rem 0 0; font-size: 0.82rem; color: var(--text-muted); line-height: 1.5;",
                "Based on your stated capital and risk. You can change this on the follow screen."
            }
        }
        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
            a { href: "{copy_href}", style: "padding: 0.6rem 1.1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; text-decoration: none;",
                "Go follow {rec.handle} →"
            }
            // Language-prefixed path so the API tutorial loads directly without
            // hitting the auto-redirect.
            a { href: "{api_guide_href}", style: "padding: 0.6rem 1.1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4); text-decoration: none;",
                "Set up exchange API first"
            }
        }
    }
}
