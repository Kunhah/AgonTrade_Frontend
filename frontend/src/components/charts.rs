#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
//! Reusable, self-contained inline-SVG chart components.
//!
//! Pure `rsx!` SVG (no external charting crate). All geometry is computed in
//! plain f64 with guards against div-by-zero, NaN, single-point and all-equal
//! series. Each component renders a complete standalone `<svg>` that is
//! responsive via `viewBox` + `width: 100%`, with a graceful empty state.
//!
//! Theme: dark background, green `#16c784` / red `#ea3943` for positive /
//! negative, muted grid `#2a2d35`, text `#9aa0aa`.
use dioxus::prelude::*;

// ---------------------------------------------------------------------------
// Theme constants
// ---------------------------------------------------------------------------
const POS: &str = "#16c784";
const NEG: &str = "#ea3943";
const GRID: &str = "#2a2d35";
const TEXT: &str = "#9aa0aa";
const TEXT_LIGHT: &str = "#e6eaf0";
const BG: &str = "#0f141b";
const VALUE_FONT: &str =
    "\"IBM Plex Mono\", \"SFMono-Regular\", Consolas, \"Liberation Mono\", monospace";
const LABEL_FONT: &str = "\"Space Grotesk\", \"Inter\", \"Segoe UI\", sans-serif";

/// Default categorical palette used when a slice / series does not specify a color.
const PALETTE: [&str; 6] = [
    "#16c784", "#3b82f6", "#f59e0b", "#a855f7", "#ec4899", "#06b6d4",
];

// ---------------------------------------------------------------------------
// Small numeric helpers (pure)
// ---------------------------------------------------------------------------

/// Format a number with a sensible, compact precision for axis / value labels.
fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "--".to_string();
    }
    let a = v.abs();
    if a >= 1_000_000_000.0 {
        format!("{:.2}B", v / 1_000_000_000.0)
    } else if a >= 1_000_000.0 {
        format!("{:.2}M", v / 1_000_000.0)
    } else if a >= 10_000.0 {
        format!("{:.1}K", v / 1_000.0)
    } else if a >= 100.0 {
        format!("{:.0}", v)
    } else if a >= 1.0 {
        format!("{:.2}", v)
    } else if a == 0.0 {
        "0".to_string()
    } else {
        format!("{:.4}", v)
    }
}

/// Format a percentage value (already in percent units, e.g. -12.5 => "-12.5%").
fn fmt_pct(v: f64) -> String {
    if !v.is_finite() {
        return "--".to_string();
    }
    format!("{:.1}%", v)
}

/// Min / max over an iterator of f64, ignoring non-finite values.
/// Returns `None` if there are no finite values.
fn finite_min_max<I: IntoIterator<Item = f64>>(it: I) -> Option<(f64, f64)> {
    let mut mn = f64::INFINITY;
    let mut mx = f64::NEG_INFINITY;
    let mut any = false;
    for v in it {
        if v.is_finite() {
            any = true;
            if v < mn {
                mn = v;
            }
            if v > mx {
                mx = v;
            }
        }
    }
    if any {
        Some((mn, mx))
    } else {
        None
    }
}

/// Shared empty-state box rendered when a series is empty / unusable.
fn empty_state(height: u32, title: Option<&str>) -> Element {
    rsx! {
        div {
            class: "card",
            style: format!(
                "background: {}; border-radius: 16px; border: 1px solid rgba(148,163,184,0.12); overflow: hidden;",
                BG
            ),
            if let Some(tt) = title {
                if !tt.is_empty() {
                    div {
                        style: format!(
                            "padding: 0.7rem 0.9rem 0; color: {}; font-size: 0.85rem; font-weight: 700; font-family: {};",
                            TEXT_LIGHT, LABEL_FONT
                        ),
                        "{tt}"
                    }
                }
            }
            div {
                style: format!(
                    "height: {}px; display: grid; place-items: center; color: {}; font-size: 0.85rem; font-family: {};",
                    height, TEXT, LABEL_FONT
                ),
                "No data yet"
            }
        }
    }
}

/// Optional chart title row rendered above the SVG inside a card.
fn title_row(title: &Option<String>) -> Element {
    match title {
        Some(t) if !t.is_empty() => rsx! {
            div {
                style: format!(
                    "padding: 0.7rem 0.9rem 0.1rem; color: {}; font-size: 0.85rem; font-weight: 700; font-family: {};",
                    TEXT_LIGHT, LABEL_FONT
                ),
                "{t}"
            }
        },
        _ => rsx! {},
    }
}

// ===========================================================================
// 1. LineChartSvg
// ===========================================================================

#[component]
pub fn LineChartSvg(
    points: Vec<(f64, f64)>,
    title: Option<String>,
    color: Option<String>,
    height: Option<u32>,
    fill_area: Option<bool>,
) -> Element {
    let h = height.unwrap_or(220);
    let stroke = color.clone().unwrap_or_else(|| POS.to_string());
    let do_fill = fill_area.unwrap_or(false);

    let pts: Vec<(f64, f64)> = points
        .into_iter()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();

    if pts.is_empty() {
        return empty_state(h, title.as_deref());
    }

    // viewBox layout
    let vw = 600.0_f64;
    let vh = h as f64;
    let pad_l = 12.0;
    let pad_r = 56.0;
    let pad_t = 14.0;
    let pad_b = 16.0;
    let plot_w = (vw - pad_l - pad_r).max(1.0);
    let plot_h = (vh - pad_t - pad_b).max(1.0);

    let (x_min, x_max) = finite_min_max(pts.iter().map(|p| p.0)).unwrap_or((0.0, 1.0));
    let (mut y_min, mut y_max) = finite_min_max(pts.iter().map(|p| p.1)).unwrap_or((0.0, 1.0));
    // all-equal series -> flat line at mid-height
    if (y_max - y_min).abs() < f64::EPSILON {
        y_min -= 1.0;
        y_max += 1.0;
    }
    let x_span = if (x_max - x_min).abs() < f64::EPSILON {
        1.0
    } else {
        x_max - x_min
    };
    let y_span = (y_max - y_min).max(f64::EPSILON);

    let sx = |x: f64| pad_l + (x - x_min) / x_span * plot_w;
    let sy = |y: f64| pad_t + (y_max - y) / y_span * plot_h;

    // single point -> draw a centered dot via a tiny segment
    let coords: Vec<(f64, f64)> = if pts.len() == 1 {
        let (_, y) = pts[0];
        let yy = sy(y);
        vec![(pad_l, yy), (vw - pad_r, yy)]
    } else {
        pts.iter().map(|(x, y)| (sx(*x), sy(*y))).collect()
    };

    let line_pts = coords
        .iter()
        .map(|(x, y)| format!("{x:.2},{y:.2}"))
        .collect::<Vec<_>>()
        .join(" ");

    let area_pts = {
        let base = sy(y_min.min(0.0).max(y_min)); // baseline at y_min within plot
        let baseline = if y_min <= 0.0 && y_max >= 0.0 {
            sy(0.0)
        } else {
            pad_t + plot_h
        };
        let _ = base;
        let mut s = String::new();
        if let Some((fx, fy)) = coords.first() {
            s.push_str(&format!("{:.2},{:.2} ", fx, baseline));
            s.push_str(&format!("{fx:.2},{fy:.2} "));
        }
        for (x, y) in coords.iter().skip(1) {
            s.push_str(&format!("{x:.2},{y:.2} "));
        }
        if let Some((lx, _)) = coords.last() {
            s.push_str(&format!("{:.2},{:.2}", lx, baseline));
        }
        s
    };

    let last_val = pts.last().map(|p| p.1).unwrap_or(0.0);
    let last_y = sy(last_val);

    let grid_steps = 4usize;

    rsx! {
        div {
            class: "card",
            style: format!(
                "background: {}; border-radius: 16px; border: 1px solid rgba(148,163,184,0.12); overflow: hidden;",
                BG
            ),
            {title_row(&title)}
            svg {
                width: "100%",
                height: format!("{h}px"),
                view_box: format!("0 0 {vw} {vh}"),
                style: "display: block;",
                // y grid + labels
                for step in 0..=grid_steps {
                    {
                        let gy = pad_t + plot_h * step as f64 / grid_steps as f64;
                        let val = y_max - y_span * step as f64 / grid_steps as f64;
                        rsx! {
                            g {
                                line {
                                    x1: pad_l, x2: vw - pad_r, y1: gy, y2: gy,
                                    stroke: GRID, "stroke-width": "1", "stroke-dasharray": "3 5",
                                }
                                text {
                                    x: vw - pad_r + 4.0, y: gy + 3.5,
                                    fill: TEXT, "text-anchor": "start",
                                    "font-size": "10px", "font-family": VALUE_FONT,
                                    {fmt_num(val)}
                                }
                            }
                        }
                    }
                }
                // area fill
                if do_fill {
                    polygon {
                        points: area_pts,
                        fill: stroke.clone(),
                        "fill-opacity": "0.12",
                        stroke: "none",
                    }
                }
                // line
                polyline {
                    points: line_pts,
                    fill: "none",
                    stroke: stroke.clone(),
                    "stroke-width": "2",
                    "stroke-linejoin": "round",
                    "stroke-linecap": "round",
                }
                // last value marker + label
                circle { cx: vw - pad_r, cy: last_y, r: 3.0, fill: stroke.clone() }
                line {
                    x1: pad_l, x2: vw - pad_r, y1: last_y, y2: last_y,
                    stroke: stroke.clone(), "stroke-width": "1",
                    "stroke-dasharray": "4 4", "stroke-opacity": "0.5",
                }
                text {
                    x: vw - pad_r + 4.0, y: last_y - 5.0,
                    fill: TEXT_LIGHT, "text-anchor": "start",
                    "font-size": "10px", "font-weight": "700", "font-family": VALUE_FONT,
                    {fmt_num(last_val)}
                }
            }
        }
    }
}

// ===========================================================================
// 2. DrawdownChartSvg
// ===========================================================================

#[component]
pub fn DrawdownChartSvg(
    points: Vec<(f64, f64)>,
    title: Option<String>,
    height: Option<u32>,
) -> Element {
    let h = height.unwrap_or(200);

    let pts: Vec<(f64, f64)> = points
        .into_iter()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        // drawdown is <= 0; clamp any positive noise to 0
        .map(|(x, y)| (x, y.min(0.0)))
        .collect();

    if pts.is_empty() {
        return empty_state(h, title.as_deref());
    }

    let vw = 600.0_f64;
    let vh = h as f64;
    let pad_l = 12.0;
    let pad_r = 56.0;
    let pad_t = 14.0;
    let pad_b = 16.0;
    let plot_w = (vw - pad_l - pad_r).max(1.0);
    let plot_h = (vh - pad_t - pad_b).max(1.0);

    let (x_min, x_max) = finite_min_max(pts.iter().map(|p| p.0)).unwrap_or((0.0, 1.0));
    // y range: 0 (top) down to the worst (most negative) drawdown
    let worst = finite_min_max(pts.iter().map(|p| p.1))
        .map(|(mn, _)| mn)
        .unwrap_or(0.0)
        .min(0.0);
    let mut y_min = worst;
    let y_max = 0.0;
    if (y_max - y_min).abs() < f64::EPSILON {
        y_min = -1.0; // all-zero -> flat line at top
    }
    let x_span = if (x_max - x_min).abs() < f64::EPSILON {
        1.0
    } else {
        x_max - x_min
    };
    let y_span = (y_max - y_min).max(f64::EPSILON);

    let sx = |x: f64| pad_l + (x - x_min) / x_span * plot_w;
    let sy = |y: f64| pad_t + (y_max - y) / y_span * plot_h;

    let coords: Vec<(f64, f64)> = if pts.len() == 1 {
        let (_, y) = pts[0];
        let yy = sy(y);
        vec![(pad_l, yy), (vw - pad_r, yy)]
    } else {
        pts.iter().map(|(x, y)| (sx(*x), sy(*y))).collect()
    };

    let line_pts = coords
        .iter()
        .map(|(x, y)| format!("{x:.2},{y:.2}"))
        .collect::<Vec<_>>()
        .join(" ");

    // underwater area: filled from y=0 (top baseline) down to the curve
    let top_y = sy(0.0);
    let area_pts = {
        let mut s = String::new();
        if let Some((fx, _)) = coords.first() {
            s.push_str(&format!("{:.2},{:.2} ", fx, top_y));
        }
        for (x, y) in coords.iter() {
            s.push_str(&format!("{x:.2},{y:.2} "));
        }
        if let Some((lx, _)) = coords.last() {
            s.push_str(&format!("{:.2},{:.2}", lx, top_y));
        }
        s
    };

    let grid_steps = 3usize;

    rsx! {
        div {
            class: "card",
            style: format!(
                "background: {}; border-radius: 16px; border: 1px solid rgba(148,163,184,0.12); overflow: hidden;",
                BG
            ),
            {title_row(&title)}
            svg {
                width: "100%",
                height: format!("{h}px"),
                view_box: format!("0 0 {vw} {vh}"),
                style: "display: block;",
                for step in 0..=grid_steps {
                    {
                        let gy = pad_t + plot_h * step as f64 / grid_steps as f64;
                        let val = y_max - y_span * step as f64 / grid_steps as f64;
                        rsx! {
                            g {
                                line {
                                    x1: pad_l, x2: vw - pad_r, y1: gy, y2: gy,
                                    stroke: GRID, "stroke-width": "1", "stroke-dasharray": "3 5",
                                }
                                text {
                                    x: vw - pad_r + 4.0, y: gy + 3.5,
                                    fill: TEXT, "text-anchor": "start",
                                    "font-size": "10px", "font-family": VALUE_FONT,
                                    {fmt_pct(val)}
                                }
                            }
                        }
                    }
                }
                polygon {
                    points: area_pts,
                    fill: NEG,
                    "fill-opacity": "0.18",
                    stroke: "none",
                }
                polyline {
                    points: line_pts,
                    fill: "none",
                    stroke: NEG,
                    "stroke-width": "1.8",
                    "stroke-linejoin": "round",
                    "stroke-linecap": "round",
                }
                // zero baseline
                line {
                    x1: pad_l, x2: vw - pad_r, y1: top_y, y2: top_y,
                    stroke: TEXT, "stroke-width": "1", "stroke-opacity": "0.4",
                }
            }
        }
    }
}

// ===========================================================================
// 3. BarChartSvg
// ===========================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct BarDatum {
    pub label: String,
    pub value: f64,
}

#[component]
pub fn BarChartSvg(
    bars: Vec<BarDatum>,
    title: Option<String>,
    height: Option<u32>,
) -> Element {
    let h = height.unwrap_or(220);

    let bars: Vec<BarDatum> = bars
        .into_iter()
        .filter(|b| b.value.is_finite())
        .collect();

    if bars.is_empty() {
        return empty_state(h, title.as_deref());
    }

    let vw = 600.0_f64;
    let vh = h as f64;
    let pad_l = 12.0;
    let pad_r = 12.0;
    let pad_t = 16.0;
    let pad_b = 26.0; // room for category labels
    let plot_w = (vw - pad_l - pad_r).max(1.0);
    let plot_h = (vh - pad_t - pad_b).max(1.0);

    let (mut v_min, mut v_max) =
        finite_min_max(bars.iter().map(|b| b.value)).unwrap_or((0.0, 1.0));
    // baseline must include zero
    v_min = v_min.min(0.0);
    v_max = v_max.max(0.0);
    if (v_max - v_min).abs() < f64::EPSILON {
        v_max = 1.0;
        v_min = -1.0;
    }
    let v_span = (v_max - v_min).max(f64::EPSILON);
    let sy = |v: f64| pad_t + (v_max - v) / v_span * plot_h;
    let zero_y = sy(0.0);

    let n = bars.len();
    let slot = plot_w / n as f64;
    let bar_w = (slot * 0.62).clamp(2.0, 48.0);

    rsx! {
        div {
            class: "card",
            style: format!(
                "background: {}; border-radius: 16px; border: 1px solid rgba(148,163,184,0.12); overflow: hidden;",
                BG
            ),
            {title_row(&title)}
            svg {
                width: "100%",
                height: format!("{h}px"),
                view_box: format!("0 0 {vw} {vh}"),
                style: "display: block;",
                // zero baseline
                line {
                    x1: pad_l, x2: vw - pad_r, y1: zero_y, y2: zero_y,
                    stroke: GRID, "stroke-width": "1",
                }
                for (i, b) in bars.iter().enumerate() {
                    {
                        let cx = pad_l + slot * i as f64 + slot / 2.0;
                        let pos = b.value >= 0.0;
                        let vy = sy(b.value);
                        let (rect_y, rect_h) = if pos {
                            (vy, (zero_y - vy).max(1.0))
                        } else {
                            (zero_y, (vy - zero_y).max(1.0))
                        };
                        let color = if pos { POS } else { NEG };
                        let val_y = if pos { vy - 4.0 } else { vy + 11.0 };
                        rsx! {
                            g {
                                rect {
                                    x: cx - bar_w / 2.0, y: rect_y,
                                    width: bar_w, height: rect_h, rx: 2.5,
                                    fill: color, "fill-opacity": "0.85",
                                }
                                text {
                                    x: cx, y: val_y,
                                    fill: TEXT_LIGHT, "text-anchor": "middle",
                                    "font-size": "9px", "font-family": VALUE_FONT,
                                    {fmt_num(b.value)}
                                }
                                text {
                                    x: cx, y: vh - 8.0,
                                    fill: TEXT, "text-anchor": "middle",
                                    "font-size": "9px", "font-family": LABEL_FONT,
                                    {b.label.clone()}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ===========================================================================
// 4. HeatmapSvg
// ===========================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct HeatCell {
    pub x: u32,
    pub y: u32,
    pub value: f64,
    pub label: Option<String>,
}

/// Interpolate red -> neutral -> green across a normalized t in [0,1]
/// where 0.5 is neutral. Returns an `rgb(...)` string.
fn heat_color(t: f64) -> String {
    let t = t.clamp(0.0, 1.0);
    // endpoints: red (234,57,67) -> neutral (42,45,53) -> green (22,199,132)
    let (r, g, b) = if t < 0.5 {
        let k = t / 0.5; // 0..1 from red to neutral
        (
            234.0 + (42.0 - 234.0) * k,
            57.0 + (45.0 - 57.0) * k,
            67.0 + (53.0 - 67.0) * k,
        )
    } else {
        let k = (t - 0.5) / 0.5; // 0..1 from neutral to green
        (
            42.0 + (22.0 - 42.0) * k,
            45.0 + (199.0 - 45.0) * k,
            53.0 + (132.0 - 53.0) * k,
        )
    };
    format!("rgb({},{},{})", r.round() as i32, g.round() as i32, b.round() as i32)
}

#[component]
pub fn HeatmapSvg(
    cells: Vec<HeatCell>,
    x_labels: Vec<String>,
    y_labels: Vec<String>,
    title: Option<String>,
    height: Option<u32>,
) -> Element {
    let cells: Vec<HeatCell> = cells
        .into_iter()
        .filter(|c| c.value.is_finite())
        .collect();

    // grid dimensions: prefer label counts, fall back to max cell index + 1
    let cols = x_labels
        .len()
        .max(cells.iter().map(|c| c.x as usize + 1).max().unwrap_or(0));
    let rows = y_labels
        .len()
        .max(cells.iter().map(|c| c.y as usize + 1).max().unwrap_or(0));

    let h_default = (rows.max(1) as u32 * 26 + 56).clamp(120, 520);
    let h = height.unwrap_or(h_default);

    if cells.is_empty() || cols == 0 || rows == 0 {
        return empty_state(h, title.as_deref());
    }

    let vw = 600.0_f64;
    let vh = h as f64;
    let pad_l = 46.0; // y labels
    let pad_r = 10.0;
    let pad_t = 12.0;
    let pad_b = 22.0; // x labels
    let plot_w = (vw - pad_l - pad_r).max(1.0);
    let plot_h = (vh - pad_t - pad_b).max(1.0);

    let cell_w = plot_w / cols as f64;
    let cell_h = plot_h / rows as f64;

    let (v_min, v_max) =
        finite_min_max(cells.iter().map(|c| c.value)).unwrap_or((0.0, 1.0));
    let v_span = if (v_max - v_min).abs() < f64::EPSILON {
        1.0
    } else {
        v_max - v_min
    };

    rsx! {
        div {
            class: "card",
            style: format!(
                "background: {}; border-radius: 16px; border: 1px solid rgba(148,163,184,0.12); overflow: hidden;",
                BG
            ),
            {title_row(&title)}
            svg {
                width: "100%",
                height: format!("{h}px"),
                view_box: format!("0 0 {vw} {vh}"),
                style: "display: block;",
                // cells
                for c in cells.iter() {
                    {
                        if (c.x as usize) >= cols || (c.y as usize) >= rows {
                            rsx! {}
                        } else {
                            let x = pad_l + cell_w * c.x as f64;
                            let y = pad_t + cell_h * c.y as f64;
                            let t = (c.value - v_min) / v_span;
                            let fill = heat_color(t);
                            let label = c.label.clone().unwrap_or_else(|| fmt_num(c.value));
                            rsx! {
                                g {
                                    rect {
                                        x: x + 1.0, y: y + 1.0,
                                        width: (cell_w - 2.0).max(1.0),
                                        height: (cell_h - 2.0).max(1.0),
                                        rx: 3.0, fill: fill,
                                    }
                                    if cell_w >= 28.0 && cell_h >= 16.0 {
                                        text {
                                            x: x + cell_w / 2.0, y: y + cell_h / 2.0 + 3.0,
                                            fill: TEXT_LIGHT, "text-anchor": "middle",
                                            "font-size": "9px", "font-family": VALUE_FONT,
                                            {label}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                // x labels
                for (i, lbl) in x_labels.iter().enumerate() {
                    {
                        if i >= cols {
                            rsx! {}
                        } else {
                            let cx = pad_l + cell_w * i as f64 + cell_w / 2.0;
                            rsx! {
                                text {
                                    x: cx, y: vh - 7.0,
                                    fill: TEXT, "text-anchor": "middle",
                                    "font-size": "9px", "font-family": LABEL_FONT,
                                    {lbl.clone()}
                                }
                            }
                        }
                    }
                }
                // y labels
                for (i, lbl) in y_labels.iter().enumerate() {
                    {
                        if i >= rows {
                            rsx! {}
                        } else {
                            let cy = pad_t + cell_h * i as f64 + cell_h / 2.0 + 3.0;
                            rsx! {
                                text {
                                    x: pad_l - 6.0, y: cy,
                                    fill: TEXT, "text-anchor": "end",
                                    "font-size": "9px", "font-family": LABEL_FONT,
                                    {lbl.clone()}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ===========================================================================
// 5. DonutChartSvg
// ===========================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct DonutSlice {
    pub label: String,
    pub value: f64,
    pub color: Option<String>,
}

#[component]
pub fn DonutChartSvg(
    slices: Vec<DonutSlice>,
    title: Option<String>,
    center_label: Option<String>,
    height: Option<u32>,
) -> Element {
    let h = height.unwrap_or(220);

    let slices: Vec<DonutSlice> = slices
        .into_iter()
        .filter(|s| s.value.is_finite() && s.value > 0.0)
        .collect();

    let total: f64 = slices.iter().map(|s| s.value).sum();

    if slices.is_empty() || total <= 0.0 {
        return empty_state(h, title.as_deref());
    }

    let vw = 600.0_f64;
    let vh = h as f64;
    let cx = 110.0;
    let cy = vh / 2.0;
    let r_outer = (vh / 2.0 - 16.0).max(20.0);
    let r_inner = r_outer * 0.6;

    // build arc segments (donut as stroked circle segments via path)
    let mut start = -std::f64::consts::FRAC_PI_2; // start at top
    let mut segs: Vec<(String, f64)> = Vec::new(); // (path d, mid for nothing) - store path + color separately
    let mut paths: Vec<(String, String)> = Vec::new(); // (d, color)

    for (i, s) in slices.iter().enumerate() {
        let frac = s.value / total;
        let sweep = frac * std::f64::consts::TAU;
        let end = start + sweep;
        let color = s
            .color
            .clone()
            .unwrap_or_else(|| PALETTE[i % PALETTE.len()].to_string());

        // outer arc points
        let (x0o, y0o) = (cx + r_outer * start.cos(), cy + r_outer * start.sin());
        let (x1o, y1o) = (cx + r_outer * end.cos(), cy + r_outer * end.sin());
        let (x0i, y0i) = (cx + r_inner * start.cos(), cy + r_inner * start.sin());
        let (x1i, y1i) = (cx + r_inner * end.cos(), cy + r_inner * end.sin());
        let large = if sweep > std::f64::consts::PI { 1 } else { 0 };

        // Full-circle guard: a single 100% slice can't be one arc; nudge end slightly.
        let (x1o, y1o, x1i, y1i) = if (frac - 1.0).abs() < 1e-9 {
            let e = end - 1e-3;
            (
                cx + r_outer * e.cos(),
                cy + r_outer * e.sin(),
                cx + r_inner * e.cos(),
                cy + r_inner * e.sin(),
            )
        } else {
            (x1o, y1o, x1i, y1i)
        };

        let d = format!(
            "M {x0o:.2} {y0o:.2} A {r_outer:.2} {r_outer:.2} 0 {large} 1 {x1o:.2} {y1o:.2} \
             L {x1i:.2} {y1i:.2} A {r_inner:.2} {r_inner:.2} 0 {large} 0 {x0i:.2} {y0i:.2} Z"
        );
        paths.push((d, color));
        segs.push((String::new(), 0.0));
        start = end;
    }

    let legend_x = 2.0 * cx + 6.0; // right of donut

    rsx! {
        div {
            class: "card",
            style: format!(
                "background: {}; border-radius: 16px; border: 1px solid rgba(148,163,184,0.12); overflow: hidden;",
                BG
            ),
            {title_row(&title)}
            svg {
                width: "100%",
                height: format!("{h}px"),
                view_box: format!("0 0 {vw} {vh}"),
                style: "display: block;",
                for (d, color) in paths.iter() {
                    path {
                        d: d.clone(),
                        fill: color.clone(),
                        "fill-opacity": "0.9",
                        stroke: BG,
                        "stroke-width": "1.5",
                    }
                }
                // center label
                if let Some(cl) = center_label.clone() {
                    text {
                        x: cx, y: cy + 4.0,
                        fill: TEXT_LIGHT, "text-anchor": "middle",
                        "font-size": "14px", "font-weight": "700", "font-family": VALUE_FONT,
                        "{cl}"
                    }
                }
                // legend
                for (i, s) in slices.iter().enumerate() {
                    {
                        let ly = 22.0 + i as f64 * 20.0;
                        let color = s
                            .color
                            .clone()
                            .unwrap_or_else(|| PALETTE[i % PALETTE.len()].to_string());
                        let pct = s.value / total * 100.0;
                        let txt = format!("{}  {} ({:.1}%)", s.label, fmt_num(s.value), pct);
                        rsx! {
                            g {
                                rect {
                                    x: legend_x, y: ly - 8.0, width: 10.0, height: 10.0,
                                    rx: 2.0, fill: color,
                                }
                                text {
                                    x: legend_x + 16.0, y: ly + 1.0,
                                    fill: TEXT, "text-anchor": "start",
                                    "font-size": "11px", "font-family": LABEL_FONT,
                                    "{txt}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ===========================================================================
// 6. FunnelSvg
// ===========================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct FunnelStage {
    pub label: String,
    pub value: f64,
}

#[component]
pub fn FunnelSvg(
    stages: Vec<FunnelStage>,
    title: Option<String>,
    height: Option<u32>,
) -> Element {
    let stages: Vec<FunnelStage> = stages
        .into_iter()
        .filter(|s| s.value.is_finite())
        .collect();

    let n = stages.len();
    let h_default = (n.max(1) as u32 * 46 + 24).clamp(120, 520);
    let h = height.unwrap_or(h_default);

    if stages.is_empty() {
        return empty_state(h, title.as_deref());
    }

    let vw = 600.0_f64;
    let vh = h as f64;
    let pad_l = 12.0;
    let pad_r = 12.0;
    let pad_t = 12.0;
    let pad_b = 12.0;
    let plot_w = (vw - pad_l - pad_r).max(1.0);
    let plot_h = (vh - pad_t - pad_b).max(1.0);

    let max_v = finite_min_max(stages.iter().map(|s| s.value.max(0.0)))
        .map(|(_, mx)| mx)
        .unwrap_or(1.0)
        .max(f64::EPSILON);

    let row_h = plot_h / n as f64;
    let bar_h = (row_h * 0.6).clamp(8.0, 40.0);

    rsx! {
        div {
            class: "card",
            style: format!(
                "background: {}; border-radius: 16px; border: 1px solid rgba(148,163,184,0.12); overflow: hidden;",
                BG
            ),
            {title_row(&title)}
            svg {
                width: "100%",
                height: format!("{h}px"),
                view_box: format!("0 0 {vw} {vh}"),
                style: "display: block;",
                for (i, s) in stages.iter().enumerate() {
                    {
                        let v = s.value.max(0.0);
                        let bw = (v / max_v * plot_w).max(1.0);
                        let ry = pad_t + row_h * i as f64 + (row_h - bar_h) / 2.0;
                        let bx = pad_l + (plot_w - bw) / 2.0; // centered, funnel-like
                        let color = PALETTE[i % PALETTE.len()];
                        // step conversion vs previous stage
                        let conv = if i == 0 {
                            "100%".to_string()
                        } else {
                            let prev = stages[i - 1].value;
                            if prev.abs() > f64::EPSILON && prev.is_finite() {
                                format!("{:.1}%", v / prev * 100.0)
                            } else {
                                "--".to_string()
                            }
                        };
                        let label = format!("{}  {}", s.label, fmt_num(s.value));
                        rsx! {
                            g {
                                rect {
                                    x: bx, y: ry, width: bw, height: bar_h, rx: 4.0,
                                    fill: color, "fill-opacity": "0.85",
                                }
                                text {
                                    x: pad_l + plot_w / 2.0, y: ry + bar_h / 2.0 + 3.5,
                                    fill: "#06121a", "text-anchor": "middle",
                                    "font-size": "11px", "font-weight": "700",
                                    "font-family": LABEL_FONT,
                                    "{label}"
                                }
                                text {
                                    x: vw - pad_r, y: ry + bar_h / 2.0 + 3.5,
                                    fill: TEXT, "text-anchor": "end",
                                    "font-size": "10px", "font-family": VALUE_FONT,
                                    "{conv}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
