//! # Landing-page instrument visuals
//!
//! The small, precise diagrams the marketing page uses to *show* what the
//! platform does rather than assert it. These follow the same rules the
//! [`crate::components::validation_engine`] hero visual established, because
//! those rules turned out to be the right ones for this page:
//!
//! * **Inline SVG, animated with CSS only.** No canvas, no WebGL, no chart
//!   library. The wasm bundle is already the page's biggest load problem, and
//!   an SVG cannot fail to initialise — there is no fallback path to maintain.
//! * **Fixed, hand-authored geometry.** Every coordinate below is a constant.
//!   Nothing is random and nothing is fetched, so the static-site generator
//!   emits byte-identical markup on every build and the page cannot regress
//!   into an empty state when the backend is down.
//! * **Labels live in HTML, not in `<text>`.** SVG text does not wrap, and
//!   pt-br/es strings run 20–40% longer than the en-us ones. Anything a
//!   translator touches is positioned with CSS so it can reflow; the SVG
//!   carries only geometry. (`validation_engine` predates this rule and keeps
//!   its stage labels in `<text>` — they are single short words there.)
//!
//! ## These are illustrations, not results
//!
//! None of the curves here are measured output. They are schematic drawings of
//! the *shape* of each stage, and every section that mounts one prints a
//! caption saying so. That is not legal throat-clearing: the whole product
//! argument is that we do not dress up unvalidated numbers, and a landing page
//! that fakes an equity curve would be doing exactly that.

use dioxus::prelude::*;

use crate::components::icon::Icon;

// ============================================================================
// Pipeline stage minis
// ============================================================================

/// Which stage of the validation pipeline a [`StageViz`] should draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Rules replayed over history — an equity curve with a real drawdown in it.
    Backtest,
    /// Trade order reshuffled — a fan of alternate equity paths.
    MonteCarlo,
    /// Rolling train/test windows marching forward in time.
    WalkForward,
    /// Simulated execution — rows of an order log.
    Paper,
    /// Controlled go-live — allocation ramping up underneath the price.
    Live,
}

/// Shared drawing surface for every stage mini. Keeping one viewBox for all
/// five means the cards line up optically even though the contents differ.
const MINI_W: f32 = 280.0;
const MINI_H: f32 = 96.0;

/// Equity curve for the backtest mini, sampled at 25 even steps.
///
/// Deliberately *not* a clean diagonal. It rises, gives back a third of the
/// gain around index 13–15, then makes a new high. A backtest card showing a
/// straight line to the top right would be advertising the exact failure mode
/// the next four gates exist to catch.
const BACKTEST_YS: [f32; 25] = [
    74.0, 72.0, 68.0, 70.0, 64.0, 60.0, 62.0, 55.0, 50.0, 52.0, 46.0, 42.0, 38.0, 44.0, 50.0,
    47.0, 40.0, 36.0, 31.0, 33.0, 27.0, 24.0, 22.0, 18.0, 16.0,
];

/// Terminal y for each path in the Monte Carlo fan. Nine reshuffles of the same
/// trade set, spreading from a common origin. The middle entry is drawn as the
/// median and gets the accent stroke.
const MC_ENDS: [f32; 9] = [16.0, 26.0, 35.0, 44.0, 52.0, 61.0, 70.0, 78.0, 86.0];

/// Index into [`MC_ENDS`] that is drawn as the median path.
const MC_MEDIAN: usize = 4;

/// Origin every Monte Carlo path leaves from.
const MC_ORIGIN: (f32, f32) = (8.0, 76.0);

/// Build the backtest polyline as an SVG path string.
fn backtest_path(close: bool) -> String {
    let step = (MINI_W - 16.0) / (BACKTEST_YS.len() - 1) as f32;
    let mut d = String::new();
    for (i, y) in BACKTEST_YS.iter().enumerate() {
        let x = 8.0 + i as f32 * step;
        if i == 0 {
            d.push_str(&format!("M {x:.1} {y:.1}"));
        } else {
            d.push_str(&format!(" L {x:.1} {y:.1}"));
        }
    }
    // The filled variant drops to the baseline and back, so the same geometry
    // serves as both the stroke and the area underneath it.
    if close {
        d.push_str(&format!(" L {:.1} 88 L 8 88 Z", MINI_W - 8.0));
    }
    d
}

/// One Monte Carlo path: a cubic from the shared origin out to `end_y`, bowed
/// so the family opens like a cone instead of a bundle of straight rays.
fn mc_path(end_y: f32) -> String {
    let (x0, y0) = MC_ORIGIN;
    let x1 = MINI_W - 8.0;
    let span = x1 - x0;
    format!(
        "M {x0:.1} {y0:.1} C {:.1} {:.1}, {:.1} {:.1}, {x1:.1} {end_y:.1}",
        x0 + span * 0.38,
        y0 - (y0 - end_y) * 0.12,
        x0 + span * 0.66,
        end_y + (y0 - end_y) * 0.22,
    )
}

/// Geometry of the rolling walk-forward windows: `(train_x, train_w, test_w)`
/// per row, each row stepping 40 units to the right of the one above it. This
/// is the picture of "fit here, test on what comes next, roll forward".
const WF_ROWS: usize = 4;
const WF_STEP: f32 = 40.0;
const WF_TRAIN_W: f32 = 90.0;
const WF_TEST_W: f32 = 38.0;

/// Column layout of the paper-trading log mini: `(x, width)` per cell.
/// Reads left to right as timestamp, side, price, size, outcome.
const PAPER_COLS: [(f32, f32); 5] = [
    (8.0, 44.0),
    (60.0, 30.0),
    (98.0, 52.0),
    (158.0, 40.0),
    (206.0, 66.0),
];

/// Allocation ramp for the live mini. Bar heights grow left to right because
/// going live is staged — capital is added as the strategy keeps clearing its
/// checks, not switched on all at once.
const LIVE_BARS: [f32; 8] = [8.0, 12.0, 15.0, 20.0, 24.0, 27.0, 32.0, 36.0];

/// Price line above the allocation ramp, sampled at 9 even steps.
const LIVE_LINE_YS: [f32; 9] = [42.0, 38.0, 40.0, 33.0, 30.0, 32.0, 26.0, 23.0, 20.0];

/// A single pipeline-stage illustration, sized to sit in the header of a stage
/// card. Carries no text, so it needs no language.
#[component]
pub fn StageViz(stage: Stage) -> Element {
    // Several of these render on one page (the same stage can appear twice);
    // gradient ids must be unique per instance, not just per stage.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = use_hook(|| NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let tag = format!("{}-{n}", format!("{stage:?}").to_lowercase());
    let area_id = format!("eqStageArea-{tag}");
    let fan_id = format!("eqStageFan-{tag}");
    rsx! {
        svg {
            class: "stage-viz",
            view_box: "0 0 {MINI_W} {MINI_H}",
            preserve_aspect_ratio: "none",
            "aria-hidden": "true",
            "focusable": "false",

            defs {
                linearGradient { id: "{area_id}", x1: "0", y1: "0", x2: "0", y2: "1",
                    stop { offset: "0%", stop_color: "#00b2fc", stop_opacity: "0.26" }
                    stop { offset: "100%", stop_color: "#00b2fc", stop_opacity: "0" }
                }
                linearGradient { id: "{fan_id}", x1: "0", y1: "0", x2: "1", y2: "0",
                    stop { offset: "0%", stop_color: "#7fd3ff", stop_opacity: "0.5" }
                    stop { offset: "100%", stop_color: "#7fd3ff", stop_opacity: "0.08" }
                }
            }

            // Shared graticule so all five minis share a floor.
            g { class: "stage-viz__grid",
                for i in 0..4 {
                    line {
                        x1: "8", y1: "{20.0 + i as f32 * 22.0}",
                        x2: "{MINI_W - 8.0}", y2: "{20.0 + i as f32 * 22.0}",
                    }
                }
            }

            match stage {
                Stage::Backtest => rsx! {
                    path { class: "stage-viz__area", d: backtest_path(true), fill: "url(#{area_id})" }
                    path { class: "stage-viz__line", d: backtest_path(false) }
                },

                Stage::MonteCarlo => rsx! {
                    for (i, end) in MC_ENDS.iter().enumerate() {
                        path {
                            class: if i == MC_MEDIAN { "stage-viz__mc stage-viz__mc--median" } else { "stage-viz__mc" },
                            d: mc_path(*end),
                            stroke: if i == MC_MEDIAN { "#7fd3ff".to_string() } else { format!("url(#{fan_id})") },
                            style: "animation-delay: {i as f32 * 0.06}s;",
                        }
                    }
                },

                Stage::WalkForward => rsx! {
                    for row in 0..WF_ROWS {
                        g { class: "stage-viz__wf-row", style: "animation-delay: {row as f32 * 0.12}s;",
                            rect {
                                class: "stage-viz__wf-train",
                                x: "{8.0 + row as f32 * WF_STEP}",
                                y: "{14.0 + row as f32 * 19.0}",
                                width: "{WF_TRAIN_W}", height: "11", rx: "3",
                            }
                            rect {
                                class: "stage-viz__wf-test",
                                x: "{8.0 + row as f32 * WF_STEP + WF_TRAIN_W + 2.0}",
                                y: "{14.0 + row as f32 * 19.0}",
                                width: "{WF_TEST_W}", height: "11", rx: "3",
                            }
                        }
                    }
                },

                Stage::Paper => rsx! {
                    for row in 0..4 {
                        g { class: "stage-viz__log-row", style: "animation-delay: {row as f32 * 0.1}s;",
                            for (col, (x, w)) in PAPER_COLS.iter().enumerate() {
                                rect {
                                    class: if col == PAPER_COLS.len() - 1 {
                                        "stage-viz__log-cell stage-viz__log-cell--result"
                                    } else {
                                        "stage-viz__log-cell"
                                    },
                                    x: "{x}", y: "{12.0 + row as f32 * 18.0}",
                                    width: "{w}", height: "11", rx: "2.5",
                                }
                            }
                        }
                    }
                },

                Stage::Live => rsx! {
                    for (i, h) in LIVE_BARS.iter().enumerate() {
                        rect {
                            class: "stage-viz__alloc",
                            x: "{8.0 + i as f32 * 33.0}",
                            y: "{88.0 - h}",
                            width: "26", height: "{h}", rx: "2.5",
                            style: "animation-delay: {i as f32 * 0.07}s;",
                        }
                    }
                    polyline {
                        class: "stage-viz__line",
                        points: LIVE_LINE_YS
                            .iter()
                            .enumerate()
                            .map(|(i, y)| format!("{:.1},{:.1}", 12.0 + i as f32 * 32.0, y))
                            .collect::<Vec<_>>()
                            .join(" "),
                    }
                },
            }
        }
    }
}

// ============================================================================
// Architecture map
// ============================================================================

/// A node on one side of the [`ArchitectureMap`].
///
/// `Clone + PartialEq` are required because this crosses a `#[component]`
/// boundary as a prop — Dioxus diffs props by equality to decide whether a
/// subtree needs re-rendering.
#[derive(Clone, PartialEq)]
pub struct ArchNode {
    /// Icon name from `components::icon`, e.g. `"flask"`.
    pub icon: &'static str,
    /// Already-translated label.
    pub label: String,
    /// Already-translated one-line detail.
    pub detail: String,
}

/// Hub-and-spoke diagram: validation tooling feeds the Rust execution engine,
/// which drives the bot types.
///
/// The layout is HTML (a three-column grid) rather than one big SVG, so every
/// label wraps and translates normally. Only the connective curves are SVG,
/// drawn into a `preserveAspectRatio="none"` layer behind the columns — they
/// are decorative, so letting them stretch with the container is correct and
/// avoids any coordinate maths that would have to track the grid.
#[component]
pub fn ArchitectureMap(
    inputs: Vec<ArchNode>,
    outputs: Vec<ArchNode>,
    hub_label: String,
    hub_detail: String,
    footnote: String,
) -> Element {
    rsx! {
        div { class: "arch-map",
            // The wires are positioned against this stage, not against the
            // whole map — the footnote below must stay out of their box, or
            // the curves aim at the caption instead of at the columns.
            div { class: "arch-map__stage",
                // -- Connector layer.
                svg {
                    class: "arch-map__wires",
                    view_box: "0 0 100 100",
                    preserve_aspect_ratio: "none",
                    "aria-hidden": "true",
                    "focusable": "false",

                    // Left column into the hub: four curves converging on 50,50.
                    for i in 0..4 {
                        path {
                            class: "arch-map__wire",
                            d: format!(
                                "M 0 {y:.1} C 26 {y:.1}, 30 50, 50 50",
                                y = 12.5 + i as f32 * 25.0,
                            ),
                            style: "animation-delay: {i as f32 * 0.14}s;",
                        }
                    }
                    // Hub out to the right column.
                    for i in 0..4 {
                        path {
                            class: "arch-map__wire arch-map__wire--out",
                            d: format!(
                                "M 50 50 C 70 50, 74 {y:.1}, 100 {y:.1}",
                                y = 12.5 + i as f32 * 25.0,
                            ),
                            style: "animation-delay: {0.5 + i as f32 * 0.14}s;",
                        }
                    }
                }

                div { class: "arch-map__col arch-map__col--in",
                    for node in inputs.iter() {
                        div { class: "arch-node reveal-item",
                            span { class: "arch-node__icon", Icon { name: node.icon } }
                            span { class: "arch-node__text",
                                span { class: "arch-node__label", "{node.label}" }
                                span { class: "arch-node__detail", "{node.detail}" }
                            }
                        }
                    }
                }

                div { class: "arch-map__hub reveal-item",
                    div { class: "arch-hub",
                        span { class: "arch-hub__ring" }
                        span { class: "arch-hub__mark", Icon { name: "cube" } }
                        span { class: "arch-hub__label", "{hub_label}" }
                        span { class: "arch-hub__detail", "{hub_detail}" }
                    }
                }

                div { class: "arch-map__col arch-map__col--out",
                    for node in outputs.iter() {
                        div { class: "arch-node reveal-item",
                            span { class: "arch-node__icon", Icon { name: node.icon } }
                            span { class: "arch-node__text",
                                span { class: "arch-node__label", "{node.label}" }
                                span { class: "arch-node__detail", "{node.detail}" }
                            }
                        }
                    }
                }
            }

            p { class: "arch-map__foot", "{footnote}" }
        }
    }
}

// ============================================================================
// Risk curve
// ============================================================================

/// Where the circuit breaker fires, in viewBox units. Both the dashed rule and
/// the point the two paths diverge from are derived from this, so they cannot
/// drift apart.
const RISK_BREAK_X: f32 = 330.0;

/// The run-up both scenarios share, up to the peak and into the decline.
const RISK_COMMON: &str = "M 24 150 C 70 138, 96 120, 132 116 S 196 96, 250 62 \
                           C 282 68, 306 88, 330 112";

/// What the same drawdown does with nothing stopping it.
const RISK_UNCONTROLLED: &str = "M 330 112 C 360 132, 392 144, 420 150 \
                                 S 500 176, 616 198";

/// What it does once the breaker cuts exposure: the loss stops compounding and
/// the curve is allowed to recover.
const RISK_CONTROLLED: &str = "M 330 112 C 356 118, 378 117, 400 116 \
                               S 500 100, 616 78";

/// Equity under an uncontrolled drawdown versus the same drawdown with the
/// account-level circuit breaker armed.
///
/// Schematic. The breaker itself is real (portfolio caps and tiered equity
/// drawdown breakers), but these two curves are drawn, not measured, and the
/// caption in the section says so.
#[component]
pub fn RiskCurve() -> Element {
    rsx! {
        svg {
            class: "risk-curve",
            view_box: "0 0 640 220",
            preserve_aspect_ratio: "xMidYMid meet",
            "aria-hidden": "true",
            "focusable": "false",

            defs {
                linearGradient { id: "eqRiskLoss", x1: "0", y1: "0", x2: "1", y2: "0",
                    stop { offset: "0%", stop_color: "#ff7a7a", stop_opacity: "0.85" }
                    stop { offset: "100%", stop_color: "#ff7a7a", stop_opacity: "0.35" }
                }
                linearGradient { id: "eqRiskSafe", x1: "0", y1: "0", x2: "1", y2: "0",
                    stop { offset: "0%", stop_color: "#00b2fc", stop_opacity: "0.55" }
                    stop { offset: "100%", stop_color: "#7fd3ff", stop_opacity: "1" }
                }
            }

            g { class: "risk-curve__grid",
                for i in 0..5 {
                    line { x1: "24", y1: "{36.0 + i as f32 * 40.0}", x2: "616", y2: "{36.0 + i as f32 * 40.0}" }
                }
            }

            // The zone past the breaker, tinted so the "protected" half of the
            // chart is legible at a glance without needing the legend.
            rect {
                class: "risk-curve__zone",
                x: "{RISK_BREAK_X}", y: "16",
                width: "{616.0 - RISK_BREAK_X}", height: "188",
            }

            path { class: "risk-curve__common", d: RISK_COMMON }
            path { class: "risk-curve__loss", d: RISK_UNCONTROLLED }
            path { class: "risk-curve__safe", d: RISK_CONTROLLED }

            // Breaker rule + trip marker.
            line {
                class: "risk-curve__break",
                x1: "{RISK_BREAK_X}", y1: "20", x2: "{RISK_BREAK_X}", y2: "202",
            }
            circle { class: "risk-curve__trip-halo", cx: "{RISK_BREAK_X}", cy: "112", r: "16" }
            circle { class: "risk-curve__trip", cx: "{RISK_BREAK_X}", cy: "112", r: "5" }
        }
    }
}

// ============================================================================
// Security shield
// ============================================================================

/// The crest at the centre of the key-custody section. Concentric arcs read as
/// layers of protection without needing a label on each one.
#[component]
pub fn SecurityCrest() -> Element {
    rsx! {
        svg {
            class: "security-crest",
            view_box: "0 0 200 220",
            preserve_aspect_ratio: "xMidYMid meet",
            "aria-hidden": "true",
            "focusable": "false",

            defs {
                radialGradient { id: "eqCrestGlow",
                    stop { offset: "0%", stop_color: "#00b2fc", stop_opacity: "0.34" }
                    stop { offset: "100%", stop_color: "#00b2fc", stop_opacity: "0" }
                }
            }

            circle { cx: "100", cy: "108", r: "92", fill: "url(#eqCrestGlow)" }

            // Three nested shield outlines, each a scaled copy of the same
            // silhouette, fading outward.
            for (i, scale) in [1.0_f32, 0.82, 0.64].iter().enumerate() {
                path {
                    class: "security-crest__shell",
                    d: "M 100 18 L 172 50 L 172 112 C 172 158, 138 188, 100 202 \
                        C 62 188, 28 158, 28 112 L 28 50 Z",
                    transform: "translate(100 110) scale({scale}) translate(-100 -110)",
                    style: "animation-delay: {i as f32 * 0.5}s; opacity: {0.9 - i as f32 * 0.26};",
                }
            }

            // Lock body.
            rect { class: "security-crest__lock", x: "80", y: "104", width: "40", height: "34", rx: "6" }
            path { class: "security-crest__shackle", d: "M 88 104 L 88 92 A 12 12 0 0 1 112 92 L 112 104" }
            circle { class: "security-crest__keyhole", cx: "100", cy: "119", r: "4" }
        }
    }
}
