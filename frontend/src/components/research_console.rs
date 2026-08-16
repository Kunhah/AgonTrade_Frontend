//! # The research console
//!
//! A composed still of the actual working surface: build a strategy, run it,
//! read the parameter sweep, read the paper log, get a verdict, and only then
//! reach the execution controls. It exists because "we have a research
//! platform" is a claim, and a picture of the panes is evidence.
//!
//! ## It is a drawing of the UI, not a screenshot of a run
//!
//! Every figure below is fixed markup. Nothing here is a measured result, and
//! the section that mounts this prints that caption underneath — the same rule
//! [`crate::components::landing_visuals`] follows. Screenshots of a real run
//! would age badly, would leak whatever pair happened to be open, and would
//! need re-capturing in three languages; hand-built panes translate, stay
//! sharp at any zoom, and cost nothing to keep current.
//!
//! ## Why the mode selector shows LIVE
//!
//! The verdict pane above it reads APPROVED, and live execution is only
//! reachable *after* an approving verdict — so LIVE selected here is the
//! honest end of the story the whole page tells. The allocation meter beside
//! it is deliberately small: earning live does not mean going in at full size.

use dioxus::prelude::*;

use crate::components::icon::Icon;

use crate::components::landing_visuals::{Stage, StageViz};
use crate::i18n::{t, Language};

/// Parameter-sweep rows: `(name key, value, from, to, step)`.
///
/// The numbers stay untranslated on purpose — they are figures, and a
/// translator who "localises" a step size has introduced a bug in a picture.
const PARAM_ROWS: [(&str, &str, &str, &str, &str); 4] = [
    ("home.console.params.rsi", "14", "7", "28", "1"),
    ("home.console.params.ma", "30", "10", "60", "5"),
    ("home.console.params.stop", "2.0", "1.0", "3.0", "0.5"),
    ("home.console.params.take", "3.0", "1.0", "5.0", "0.5"),
];

/// Paper-log rows: `(timestamp, pair, side, price, result)`.
///
/// Timestamps are ISO-ish and side is BUY/SELL — both are venue vocabulary
/// that stays in English on every exchange UI these traders already use.
const LOG_ROWS: [(&str, &str, &str, &str, &str); 5] = [
    ("2026-05-12 09:41", "BTC/USDT", "BUY", "64 812.40", "+0.62%"),
    ("2026-05-12 11:04", "BTC/USDT", "SELL", "65 214.05", "+0.31%"),
    ("2026-05-13 08:22", "ETH/USDT", "BUY", "3 118.72", "-0.18%"),
    ("2026-05-13 14:57", "ETH/USDT", "SELL", "3 090.11", "-0.24%"),
    ("2026-05-14 10:35", "SOL/USDT", "BUY", "171.88", "+1.04%"),
];

/// Verdict metric rows: `(label key, value key)`.
const VERDICT_ROWS: [(&str, &str); 3] = [
    ("home.console.verdict.robustness", "home.console.verdict.robustness_value"),
    ("home.console.verdict.stability", "home.console.verdict.stability_value"),
    ("home.console.verdict.execution", "home.console.verdict.execution_value"),
];

/// The six-pane console still.
#[component]
pub fn ResearchConsole(lang: Language) -> Element {
    rsx! {
        div { class: "console", role: "img", aria_label: t(lang, "home.console.alt"),

            // -- Window chrome. One title bar for the whole composition ties
            //    the six panes together as a single application rather than
            //    six floating cards.
            div { class: "console__chrome",
                span { class: "console__dots",
                    span {} span {} span {}
                }
                span { class: "console__title", { t(lang, "home.console.chrome_title") } }
                span { class: "console__chrome-spacer" }
                span { class: "console__badge", { t(lang, "home.console.chrome_mode") } }
            }

            div { class: "console__grid",

                // ---- Strategy builder -------------------------------------
                section { class: "console-pane console-pane--builder",
                    header { class: "console-pane__head",
                        span { class: "console-pane__title", { t(lang, "home.console.builder.title") } }
                    }
                    div { class: "console-flow",
                        for (i, key) in [
                            "home.console.builder.node_feed",
                            "home.console.builder.node_ema",
                            "home.console.builder.node_rsi",
                            "home.console.builder.node_rule",
                        ].into_iter().enumerate() {
                            div {
                                class: if i == 3 { "console-flow__node console-flow__node--terminal" } else { "console-flow__node" },
                                span { class: "console-flow__dot" }
                                { t(lang, key) }
                            }
                        }
                    }
                }

                // ---- Backtest simulation ----------------------------------
                section { class: "console-pane console-pane--sim",
                    header { class: "console-pane__head",
                        span { class: "console-pane__title", { t(lang, "home.console.sim.title") } }
                        nav { class: "console-tabs",
                            for (i, key) in [
                                "home.console.sim.tab_equity",
                                "home.console.sim.tab_drawdown",
                                "home.console.sim.tab_returns",
                                "home.console.sim.tab_rolling",
                            ].into_iter().enumerate() {
                                span {
                                    class: if i == 0 { "console-tab console-tab--active" } else { "console-tab" },
                                    { t(lang, key) }
                                }
                            }
                        }
                    }
                    div { class: "console-pane__chart",
                        StageViz { stage: Stage::Backtest }
                    }
                }

                // ---- Parameter sweep --------------------------------------
                section { class: "console-pane console-pane--params",
                    header { class: "console-pane__head",
                        span { class: "console-pane__title", { t(lang, "home.console.params.title") } }
                    }
                    table { class: "console-table",
                        thead {
                            tr {
                                for key in [
                                    "home.console.params.col_param",
                                    "home.console.params.col_value",
                                    "home.console.params.col_from",
                                    "home.console.params.col_to",
                                    "home.console.params.col_step",
                                ] {
                                    th { { t(lang, key) } }
                                }
                            }
                        }
                        tbody {
                            for (name_key, value, from, to, step) in PARAM_ROWS {
                                tr {
                                    td { class: "console-table__name", { t(lang, name_key) } }
                                    td { class: "console-table__num console-table__num--live", "{value}" }
                                    td { class: "console-table__num", "{from}" }
                                    td { class: "console-table__num", "{to}" }
                                    td { class: "console-table__num", "{step}" }
                                }
                            }
                        }
                    }
                }

                // ---- Paper execution log ----------------------------------
                section { class: "console-pane console-pane--log",
                    header { class: "console-pane__head",
                        span { class: "console-pane__title", { t(lang, "home.console.log.title") } }
                        span { class: "console-pane__meta", { t(lang, "home.console.log.meta") } }
                    }
                    table { class: "console-table console-table--log",
                        thead {
                            tr {
                                for key in [
                                    "home.console.log.col_time",
                                    "home.console.log.col_pair",
                                    "home.console.log.col_side",
                                    "home.console.log.col_price",
                                    "home.console.log.col_result",
                                ] {
                                    th { { t(lang, key) } }
                                }
                            }
                        }
                        tbody {
                            for (time, pair, side, price, result) in LOG_ROWS {
                                tr {
                                    td { class: "console-table__num", "{time}" }
                                    td { class: "console-table__name", "{pair}" }
                                    td {
                                        span {
                                            class: if side == "BUY" { "console-side console-side--buy" } else { "console-side console-side--sell" },
                                            "{side}"
                                        }
                                    }
                                    td { class: "console-table__num", "{price}" }
                                    td {
                                        class: if result.starts_with('+') {
                                            "console-table__num console-table__num--up"
                                        } else {
                                            "console-table__num console-table__num--down"
                                        },
                                        "{result}"
                                    }
                                }
                            }
                        }
                    }
                }

                // ---- Verdict ----------------------------------------------
                section { class: "console-pane console-pane--verdict",
                    header { class: "console-pane__head",
                        span { class: "console-pane__title", { t(lang, "home.console.verdict.title") } }
                    }
                    div { class: "console-verdict",
                        span { class: "console-verdict__seal",
                            Icon { name: "check", size: 12 }
                        }
                        span { class: "console-verdict__word", { t(lang, "home.engine.verdict.approved") } }
                    }
                    dl { class: "console-metrics",
                        for (label_key, value_key) in VERDICT_ROWS {
                            div { class: "console-metric",
                                dt { { t(lang, label_key) } }
                                dd { { t(lang, value_key) } }
                            }
                        }
                    }
                    span { class: "console-ghost-btn", { t(lang, "home.console.verdict.cta") } }
                }

                // ---- Execution controls -----------------------------------
                section { class: "console-pane console-pane--controls",
                    header { class: "console-pane__head",
                        span { class: "console-pane__title", { t(lang, "home.console.controls.title") } }
                    }
                    span { class: "console-pane__label", { t(lang, "home.console.controls.mode") } }
                    div { class: "console-segment",
                        span { class: "console-segment__opt", { t(lang, "home.console.controls.paper") } }
                        span { class: "console-segment__opt console-segment__opt--on",
                            span { class: "console-segment__led" }
                            { t(lang, "home.console.controls.live") }
                        }
                    }
                    for (label_key, value, pct) in [
                        ("home.console.controls.allocation", "15%", 15.0_f32),
                        ("home.console.controls.risk", "2.0%", 20.0_f32),
                    ] {
                        div { class: "console-meter",
                            div { class: "console-meter__row",
                                span { { t(lang, label_key) } }
                                strong { "{value}" }
                            }
                            div { class: "console-meter__track",
                                span { class: "console-meter__fill", style: "width: {pct}%;" }
                            }
                        }
                    }
                    div { class: "console-status",
                        span { class: "console-status__led" }
                        { t(lang, "home.console.controls.status") }
                        strong { { t(lang, "home.console.controls.status_value") } }
                    }
                }
            }
        }
    }
}
