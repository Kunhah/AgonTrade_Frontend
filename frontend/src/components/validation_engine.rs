//! # The Validation Engine
//!
//! Agon Trade's signature visual: strategies entering as a noisy bundle of
//! candidate ideas, passing through the validation gates the platform actually
//! enforces, losing branches at each one, and leaving as a single clean signal
//! that is allowed to trade.
//!
//! ```text
//! IDEA → BACKTEST → MONTE CARLO → WALK-FORWARD → PAPER → LIVE
//! ```
//!
//! ## Why SVG and not WebGL
//!
//! This renders as one inline `<svg>` animated with CSS. That is deliberate:
//!
//! * It costs no extra bytes in the wasm bundle, which is already the app's
//!   biggest page-load problem.
//! * It cannot fail. There is no context loss, no driver blacklist, no
//!   "WebGL unavailable" fallback path to maintain — the fallback *is* the
//!   implementation.
//! * It is cheap enough that phones do not get warm. Every animated property
//!   is `opacity`, `transform` or `stroke-dashoffset`, so the compositor does
//!   the work and nothing triggers layout.
//! * `prefers-reduced-motion` collapses it to a clean static diagram that
//!   still communicates the whole pipeline (see `landing.css`).
//!
//! ## It never depends on backend data
//!
//! The hero previously led with a live bot panel that showed "Waiting for a
//! bot stream" whenever no bot was streaming — the first thing a new visitor
//! saw was an empty state. This component always renders the same, so the
//! composition holds with the backend down; live data enhances the page
//! elsewhere rather than being load-bearing for the first impression.
//!
//! Nothing here is presented as a performance figure. The geometry is fixed
//! and illustrative, and the caption says so.

use dioxus::prelude::*;

use crate::i18n::{t, Language};

/// Horizontal positions of the six pipeline stages inside the 860×280 viewBox.
const STAGE_X: [f32; 6] = [46.0, 196.0, 346.0, 496.0, 646.0, 806.0];

/// Vertical mid-line the surviving signal settles onto.
const MID_Y: f32 = 140.0;

/// A candidate strategy travelling through the pipeline.
struct Branch {
    /// Y position at each of the six stages.
    ys: [f32; 6],
    /// Index of the stage where this branch is culled. `5` means it survives
    /// the whole pipeline and goes live.
    dies_at: usize,
    /// Draw order weight — survivors are drawn last so they sit on top.
    survivor: bool,
}

/// The candidate set. Seven ideas enter; each gate removes the ones that fail
/// it; one reaches LIVE. The attrition shape (7→5→3→2→1) mirrors the real
/// lifecycle gate in `api/strategies.rs`, where Live is only reachable with
/// passing walk-forward evidence for the strategy's current config.
const BRANCHES: &[Branch] = &[
    Branch { ys: [104.0, 74.0, 52.0, 40.0, 34.0, 30.0], dies_at: 1, survivor: false },
    Branch { ys: [122.0, 100.0, 78.0, 62.0, 54.0, 48.0], dies_at: 2, survivor: false },
    Branch { ys: [132.0, 124.0, 112.0, 96.0, 84.0, 76.0], dies_at: 3, survivor: false },
    Branch { ys: [140.0, 140.0, 140.0, 140.0, 140.0, 140.0], dies_at: 5, survivor: true },
    Branch { ys: [148.0, 156.0, 168.0, 184.0, 196.0, 204.0], dies_at: 3, survivor: false },
    Branch { ys: [158.0, 180.0, 202.0, 218.0, 226.0, 232.0], dies_at: 2, survivor: false },
    Branch { ys: [176.0, 206.0, 228.0, 240.0, 246.0, 250.0], dies_at: 1, survivor: false },
];

/// Build a smooth cubic path through the stage points from stage 0 up to and
/// including `last_stage`. Control points sit halfway between stages so the
/// curve stays horizontal at each gate — the signal should look like it is
/// passing *through* a checkpoint, not bouncing off it.
fn branch_path(ys: &[f32; 6], last_stage: usize) -> String {
    let mut d = format!("M {:.1} {:.1}", STAGE_X[0], ys[0]);
    for stage in 1..=last_stage.min(5) {
        let (x0, y0) = (STAGE_X[stage - 1], ys[stage - 1]);
        let (x1, y1) = (STAGE_X[stage], ys[stage]);
        let cx = (x0 + x1) / 2.0;
        d.push_str(&format!(" C {cx:.1} {y0:.1}, {cx:.1} {y1:.1}, {x1:.1} {y1:.1}"));
    }
    d
}

/// The five gate labels, as i18n keys. LIVE is rendered separately because it
/// is an outcome rather than a gate.
const GATE_KEYS: [&str; 5] = [
    "home.engine.stage.idea",
    "home.engine.stage.backtest",
    "home.engine.stage.montecarlo",
    "home.engine.stage.walkforward",
    "home.engine.stage.paper",
];

/// The signature pipeline diagram.
///
/// `compact` drops the stage captions and shortens the vertical extent, for
/// use in tighter slots than the hero.
#[component]
pub fn ValidationEngine(lang: Language, #[props(default = false)] compact: bool) -> Element {
    let root_class = if compact {
        "validation-engine validation-engine--compact"
    } else {
        "validation-engine"
    };

    rsx! {
        div { class: root_class,
            svg {
                class: "validation-engine__svg",
                view_box: "0 0 860 280",
                preserve_aspect_ratio: "xMidYMid meet",
                role: "img",

                // An SVG <title> is the accessible name for role="img" — and
                // unlike an aria-label attribute it is part of the SVG DOM, so
                // it survives serialisation by the static-site generator.
                title { { t(lang, "home.engine.alt") } }

                defs {
                    // Survivor gradient: the one path that clears every gate
                    // brightens as it moves right, so "earned" reads visually.
                    linearGradient { id: "agonSurvivor", x1: "0", y1: "0", x2: "1", y2: "0",
                        stop { offset: "0%", stop_color: "#5f7d72", stop_opacity: "0.55" }
                        stop { offset: "45%", stop_color: "#3fcf9b", stop_opacity: "0.9" }
                        stop { offset: "100%", stop_color: "#8de3bb", stop_opacity: "1" }
                    }
                    // Rejected branches fade toward a muted red as they die off.
                    linearGradient { id: "agonRejected", x1: "0", y1: "0", x2: "1", y2: "0",
                        stop { offset: "0%", stop_color: "#7d8894", stop_opacity: "0.5" }
                        stop { offset: "100%", stop_color: "#ff7a7a", stop_opacity: "0.16" }
                    }
                    // Soft halo behind the live node.
                    radialGradient { id: "agonLiveGlow",
                        stop { offset: "0%", stop_color: "#3fcf9b", stop_opacity: "0.5" }
                        stop { offset: "100%", stop_color: "#3fcf9b", stop_opacity: "0" }
                    }
                }

                // -- Depth grid. Very low contrast; it exists to give the
                //    signal field a floor, not to be read.
                g { class: "validation-engine__grid",
                    for i in 0..14 {
                        line {
                            x1: "{20.0 + i as f32 * 60.0}", y1: "18",
                            x2: "{20.0 + i as f32 * 60.0}", y2: "262",
                        }
                    }
                    for i in 0..5 {
                        line {
                            x1: "20", y1: "{40.0 + i as f32 * 50.0}",
                            x2: "840", y2: "{40.0 + i as f32 * 50.0}",
                        }
                    }
                }

                // -- Gate columns: the vertical rules each candidate must cross.
                g { class: "validation-engine__gates",
                    for stage in 1..5 {
                        line {
                            class: "validation-engine__gate-rule",
                            x1: "{STAGE_X[stage]}", y1: "34",
                            x2: "{STAGE_X[stage]}", y2: "246",
                            style: "animation-delay: {stage as f32 * 0.45}s;",
                        }
                    }
                }

                // -- Rejected candidates, drawn first so survivors sit on top.
                g { class: "validation-engine__rejected",
                    for (index, branch) in BRANCHES.iter().enumerate().filter(|(_, b)| !b.survivor) {
                        path {
                            class: "validation-engine__branch",
                            d: branch_path(&branch.ys, branch.dies_at),
                            style: "animation-delay: {index as f32 * 0.18}s;",
                        }
                    }
                    // Cull markers: an ✕ where each rejected branch stops.
                    for (index, branch) in BRANCHES.iter().enumerate().filter(|(_, b)| !b.survivor) {
                        g {
                            class: "validation-engine__cull",
                            style: "animation-delay: {0.9 + index as f32 * 0.18}s;",
                            transform: "translate({STAGE_X[branch.dies_at]} {branch.ys[branch.dies_at]})",
                            line { x1: "-4", y1: "-4", x2: "4", y2: "4" }
                            line { x1: "4", y1: "-4", x2: "-4", y2: "4" }
                        }
                    }
                }

                // -- The survivor.
                for branch in BRANCHES.iter().filter(|b| b.survivor) {
                    path {
                        class: "validation-engine__survivor",
                        d: branch_path(&branch.ys, 5),
                    }
                    // A pulse that runs the length of the survivor path, so the
                    // diagram reads as a flow rather than a static schematic.
                    path {
                        class: "validation-engine__pulse",
                        d: branch_path(&branch.ys, 5),
                    }
                }

                // -- Gate nodes and labels.
                g { class: "validation-engine__nodes",
                    for (stage, key) in GATE_KEYS.iter().enumerate() {
                        g {
                            class: "validation-engine__node",
                            style: "animation-delay: {stage as f32 * 0.45}s;",
                            circle {
                                class: "validation-engine__node-ring",
                                cx: "{STAGE_X[stage]}", cy: "{MID_Y}", r: "9",
                            }
                            circle {
                                class: "validation-engine__node-dot",
                                cx: "{STAGE_X[stage]}", cy: "{MID_Y}", r: "3.2",
                            }
                            if !compact {
                                text {
                                    class: "validation-engine__label",
                                    x: "{STAGE_X[stage]}", y: "{MID_Y + 34.0}",
                                    text_anchor: "middle",
                                    { t(lang, key) }
                                }
                            }
                        }
                    }

                    // -- LIVE: the outcome, not a gate. Haloed and brighter.
                    g { class: "validation-engine__live",
                        circle { cx: "{STAGE_X[5]}", cy: "{MID_Y}", r: "34", fill: "url(#agonLiveGlow)" }
                        circle {
                            class: "validation-engine__live-ring",
                            cx: "{STAGE_X[5]}", cy: "{MID_Y}", r: "12",
                        }
                        circle {
                            class: "validation-engine__live-dot",
                            cx: "{STAGE_X[5]}", cy: "{MID_Y}", r: "4.5",
                        }
                        if !compact {
                            text {
                                class: "validation-engine__label validation-engine__label--live",
                                x: "{STAGE_X[5]}", y: "{MID_Y + 34.0}",
                                text_anchor: "middle",
                                { t(lang, "home.engine.stage.live") }
                            }
                        }
                    }
                }
            }
        }
    }
}
