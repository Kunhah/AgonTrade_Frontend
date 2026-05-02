#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::beginner_explain::{BeginnerCallout, BeginnerExplain};
use crate::components::metrics_glossary::{GlossaryButton, MetricsGlossaryModal};
use crate::i18n::Language;
use crate::utils::beginner_mode::{set_beginner_mode, use_beginner_mode};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LeaderTab {
    Top,
    Conservative,
    HighGrowth,
}

#[derive(Clone, Copy, PartialEq)]
struct Leader {
    handle: &'static str,
    style: &'static str,
    monthly_return_pct: f64,
    max_drawdown_pct: f64,
    win_rate_pct: f64,
    sharpe: f64,
    followers: u32,
    risk_band: RiskBand,
}

#[derive(Clone, Copy, PartialEq)]
enum RiskBand {
    Low,
    Medium,
    High,
}

const LEADERS: &[Leader] = &[
    Leader {
        handle: "@steady_eddy",
        style: "Spot DCA + trend filter",
        monthly_return_pct: 4.2,
        max_drawdown_pct: 6.5,
        win_rate_pct: 62.0,
        sharpe: 1.9,
        followers: 1284,
        risk_band: RiskBand::Low,
    },
    Leader {
        handle: "@momentum_lab",
        style: "Multi-pair swing",
        monthly_return_pct: 9.8,
        max_drawdown_pct: 14.0,
        win_rate_pct: 54.0,
        sharpe: 1.5,
        followers: 942,
        risk_band: RiskBand::Medium,
    },
    Leader {
        handle: "@alt_hunter",
        style: "Aggressive altcoin scalper",
        monthly_return_pct: 22.4,
        max_drawdown_pct: 38.0,
        win_rate_pct: 47.0,
        sharpe: 1.1,
        followers: 421,
        risk_band: RiskBand::High,
    },
    Leader {
        handle: "@delta_neutral",
        style: "Funding-rate arbitrage",
        monthly_return_pct: 2.8,
        max_drawdown_pct: 3.0,
        win_rate_pct: 81.0,
        sharpe: 2.6,
        followers: 2103,
        risk_band: RiskBand::Low,
    },
    Leader {
        handle: "@trend_machine",
        style: "BTC/ETH trend follow",
        monthly_return_pct: 6.5,
        max_drawdown_pct: 11.0,
        win_rate_pct: 51.0,
        sharpe: 1.7,
        followers: 1567,
        risk_band: RiskBand::Medium,
    },
    Leader {
        handle: "@futures_pro",
        style: "Leveraged perp swing",
        monthly_return_pct: 15.1,
        max_drawdown_pct: 24.0,
        win_rate_pct: 49.0,
        sharpe: 1.3,
        followers: 612,
        risk_band: RiskBand::High,
    },
];

#[component]
pub fn CopyTradingPage(lang: Language) -> Element {
    let _ = lang;
    let mut beginner = use_beginner_mode();
    let mut glossary_open = use_signal(|| false);
    let mut tab = use_signal(|| LeaderTab::Top);
    let mut follow_target = use_signal(|| Option::<&'static str>::None);
    let beginner_on = *beginner.read();
    let active_tab = *tab.read();

    let visible: Vec<Leader> = LEADERS
        .iter()
        .copied()
        .filter(|l| match active_tab {
            LeaderTab::Top => true,
            LeaderTab::Conservative => l.risk_band == RiskBand::Low,
            LeaderTab::HighGrowth => matches!(l.risk_band, RiskBand::High),
        })
        .collect();

    rsx! {
        main { style: "max-width: 1200px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            MetricsGlossaryModal { open: glossary_open }

            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 1rem; flex-wrap: wrap; margin-bottom: 1.25rem;",
                div {
                    span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0,182,133,0.45); color: #9ef8c7; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                        "Copy trading"
                    }
                    h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", "Follow proven traders, automatically" }
                    p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;",
                        "Mirror trades from public leaders into your own account. Pick someone whose risk profile matches you, set how much to allocate, and the bot handles the rest."
                    }
                }
                div { style: "display: flex; flex-direction: column; gap: 0.5rem; align-items: flex-end;",
                    GlossaryButton { open: glossary_open }
                    label { style: "display: flex; align-items: center; gap: 0.5rem; font-size: 0.85rem; color: var(--text-muted);",
                        input {
                            r#type: "checkbox",
                            checked: beginner_on,
                            onchange: move |_| {
                                let cur = *beginner.read();
                                set_beginner_mode(&mut beginner, !cur);
                            },
                        }
                        "Beginner mode"
                    }
                }
            }

            if beginner_on {
                BeginnerCallout {
                    title: "Not sure who to follow?".to_string(),
                    body: "Take the 1-minute beginner quiz and we'll recommend a leader that fits your risk and goals. You can change it anytime.".to_string(),
                }
                div { style: "margin-bottom: 1rem;",
                    a {
                        href: "/beginner-guide",
                        style: "display: inline-block; padding: 0.55rem 1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; text-decoration: none; font-size: 0.9rem;",
                        "Take the 1-minute quiz →"
                    }
                }
            }

            div { style: "display: flex; gap: 0.5rem; margin: 1rem 0; flex-wrap: wrap;",
                TabButton { label: "Top performers", active: active_tab == LeaderTab::Top, on_click: move |_| tab.set(LeaderTab::Top) }
                TabButton { label: "Conservative", active: active_tab == LeaderTab::Conservative, on_click: move |_| tab.set(LeaderTab::Conservative) }
                TabButton { label: "High growth", active: active_tab == LeaderTab::HighGrowth, on_click: move |_| tab.set(LeaderTab::HighGrowth) }
            }

            section { style: "display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));",
                for leader in visible.iter() {
                    LeaderCard {
                        leader: *leader,
                        beginner_on,
                        on_follow: {
                            let handle = leader.handle;
                            move |_| follow_target.set(Some(handle))
                        }
                    }
                }
            }

            if let Some(handle) = *follow_target.read() {
                FollowDialog {
                    handle: handle.to_string(),
                    beginner_on,
                    on_close: move |_| follow_target.set(None)
                }
            }

            section { style: "margin-top: 2.5rem; padding: 1.25rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45);",
                h2 { style: "margin: 0 0 0.75rem; font-size: 1.15rem;", "How copy trading works here" }
                if beginner_on {
                    BeginnerExplain {
                        label: "1. Pick a leader".to_string(),
                        body: "Browse the cards above. Numbers come from the leader's verified live performance over the last 90 days.".to_string(),
                        start_open: true,
                    }
                    BeginnerExplain {
                        label: "2. Set your allocation".to_string(),
                        body: "Choose how many dollars (or what % of your account) should follow this leader. Your funds stay in your own exchange account — we never custody money.".to_string(),
                        start_open: true,
                    }
                    BeginnerExplain {
                        label: "3. Auto-protection kicks in".to_string(),
                        body: "Beginner mode adds a default stop-loss at -10% on the followed allocation. If the leader's drawdown crosses this line, the copy session pauses automatically.".to_string(),
                        start_open: true,
                    }
                    BeginnerExplain {
                        label: "4. Pause or unfollow anytime".to_string(),
                        body: "From the dashboard you can pause copying, change allocation, or stop entirely. Open positions stay yours to manage.".to_string(),
                        start_open: true,
                    }
                } else {
                    p { style: "margin: 0; font-size: 0.92rem; color: var(--text-secondary); line-height: 1.6;",
                        "Trades are mirrored proportionally based on your allocation. Configurable filters: max drawdown halt, min Sharpe, allowed symbols, max leverage, fee model. See API docs for the underlying contract."
                    }
                }
            }
        }
    }
}

#[component]
fn TabButton(label: String, active: bool, on_click: EventHandler<MouseEvent>) -> Element {
    let bg = if active { "#00b685" } else { "transparent" };
    let color = if active { "#02110b" } else { "var(--text-primary)" };
    let border = if active { "#00b685" } else { "rgba(148,163,184,0.35)" };
    rsx! {
        button {
            r#type: "button",
            style: "appearance: none; cursor: pointer; padding: 0.5rem 1rem; border-radius: 999px; background: {bg}; color: {color}; border: 1px solid {border}; font-weight: 600; font-size: 0.88rem;",
            onclick: move |evt| on_click.call(evt),
            "{label}"
        }
    }
}

#[component]
fn LeaderCard(leader: Leader, beginner_on: bool, on_follow: EventHandler<MouseEvent>) -> Element {
    let (risk_label, risk_color) = match leader.risk_band {
        RiskBand::Low => ("Low risk", "#9ef8c7"),
        RiskBand::Medium => ("Medium risk", "#fde68a"),
        RiskBand::High => ("High risk", "#fca5a5"),
    };
    rsx! {
        div { style: "display: flex; flex-direction: column; gap: 0.65rem; padding: 1.1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
            div { style: "display: flex; align-items: center; justify-content: space-between;",
                strong { style: "font-size: 1.05rem;", "{leader.handle}" }
                span { style: "font-size: 0.72rem; padding: 0.15rem 0.55rem; border-radius: 999px; border: 1px solid {risk_color}; color: {risk_color};",
                    "{risk_label}"
                }
            }
            p { style: "margin: 0; font-size: 0.85rem; color: var(--text-muted);", "{leader.style}" }
            div { style: "display: grid; grid-template-columns: 1fr 1fr; gap: 0.45rem; padding: 0.6rem 0; border-top: 1px solid rgba(148,163,184,0.12); border-bottom: 1px solid rgba(148,163,184,0.12);",
                Stat { label: "Monthly return", value: format!("{:.1}%", leader.monthly_return_pct), positive: true }
                Stat { label: "Max drawdown", value: format!("{:.1}%", leader.max_drawdown_pct), positive: false }
                Stat { label: "Win rate", value: format!("{:.0}%", leader.win_rate_pct), positive: true }
                Stat { label: "Sharpe", value: format!("{:.2}", leader.sharpe), positive: leader.sharpe >= 1.0 }
            }
            div { style: "display: flex; align-items: center; justify-content: space-between; font-size: 0.78rem; color: var(--text-muted);",
                span { "{leader.followers} followers" }
                if beginner_on && leader.risk_band == RiskBand::High {
                    span { style: "color: #fca5a5;", "⚠ Higher swings" }
                }
            }
            button {
                r#type: "button",
                style: "appearance: none; cursor: pointer; margin-top: auto; padding: 0.55rem 0.85rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; border: none; font-size: 0.88rem;",
                onclick: move |evt| on_follow.call(evt),
                "Follow with $"
            }
        }
    }
}

#[component]
fn Stat(label: String, value: String, positive: bool) -> Element {
    let color = if positive { "#9ef8c7" } else { "#fca5a5" };
    rsx! {
        div { style: "display: flex; flex-direction: column;",
            span { style: "font-size: 0.72rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em;", "{label}" }
            span { style: "font-size: 0.95rem; font-weight: 600; color: {color};", "{value}" }
        }
    }
}

#[component]
fn FollowDialog(handle: String, beginner_on: bool, on_close: EventHandler<MouseEvent>) -> Element {
    let mut allocation = use_signal(|| "250".to_string());
    let mut stop_loss = use_signal(|| "10".to_string());
    let mut confirmed = use_signal(|| false);
    let confirmed_now = *confirmed.read();
    let handle_disp = handle.clone();
    let close_evt = on_close.clone();

    rsx! {
        div { style: "position: fixed; inset: 0; background: rgba(2,6,14,0.78); z-index: 9000; display: flex; align-items: center; justify-content: center; padding: 1.5rem;",
            onclick: move |evt| close_evt.call(evt),
            div { style: "max-width: 520px; width: 100%; background: #0b1220; border: 1px solid rgba(0,182,133,0.35); border-radius: 12px; padding: 1.5rem;",
                onclick: move |evt| { evt.stop_propagation(); },
                if confirmed_now {
                    h2 { style: "margin: 0 0 0.5rem; color: #9ef8c7; font-size: 1.2rem;", "Following {handle_disp}" }
                    p { style: "margin: 0 0 1rem; color: var(--text-secondary); font-size: 0.92rem; line-height: 1.55;",
                        "Allocation set. New trades from this leader will mirror to your selected exchange account starting from the next signal. You can pause or change allocation from the dashboard at any time."
                    }
                    a { href: "/dashboard", style: "display: inline-block; padding: 0.55rem 1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; text-decoration: none; margin-right: 0.5rem;",
                        "Open dashboard"
                    }
                    button { r#type: "button", style: "appearance: none; cursor: pointer; padding: 0.55rem 1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4);",
                        onclick: move |evt| on_close.call(evt),
                        "Close"
                    }
                } else {
                    h2 { style: "margin: 0 0 0.25rem; font-size: 1.2rem;", "Follow {handle_disp}" }
                    p { style: "margin: 0 0 1rem; color: var(--text-muted); font-size: 0.88rem;",
                        "Set how much to allocate. Your funds stay in your own exchange account."
                    }
                    label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.88rem;",
                        span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", "Allocation in USD" }
                        input {
                            r#type: "number",
                            value: "{allocation.read()}",
                            min: "10",
                            step: "10",
                            style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                            oninput: move |evt| allocation.set(evt.value()),
                        }
                    }
                    label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.88rem;",
                        span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", "Auto stop-loss (% of allocation)" }
                        input {
                            r#type: "number",
                            value: "{stop_loss.read()}",
                            min: "1",
                            max: "50",
                            step: "1",
                            style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                            oninput: move |evt| stop_loss.set(evt.value()),
                        }
                    }
                    if beginner_on {
                        BeginnerExplain {
                            label: "Why a stop-loss?".to_string(),
                            body: "If the leader's allocation drops by this % from peak, copying pauses automatically. Default 10% caps your downside while you learn the leader's style.".to_string(),
                            start_open: true,
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem; margin-top: 1rem; justify-content: flex-end;",
                        button { r#type: "button", style: "appearance: none; cursor: pointer; padding: 0.55rem 1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4);",
                            onclick: move |evt| on_close.call(evt),
                            "Cancel"
                        }
                        button { r#type: "button", style: "appearance: none; cursor: pointer; padding: 0.55rem 1.1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; border: none;",
                            onclick: move |_| confirmed.set(true),
                            "Confirm follow"
                        }
                    }
                }
            }
        }
    }
}
