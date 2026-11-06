//! # Icon system
//!
//! One inline-SVG icon set for the public surface (landing, guides page, the
//! shared shell). Every glyph is drawn on the same 24×24 grid, unfilled, with a
//! 1.8px `currentColor` stroke and round caps — so icons inherit text colour,
//! scale without blurring, and look like one family rather than a font dump.
//!
//! ## Why this exists
//!
//! The app ships Font Awesome **4.7** but is written against the FA5/FA6 class
//! API. Two things were broken:
//!
//! 1. FA4 defines only `.fa` — no `.fas`/`.far`/`.fab` — so `fas fa-*` icons
//!    never received `font-family: FontAwesome` and rendered as tofu. There is
//!    a compatibility shim for this in `landing.css`.
//! 2. Fourteen icon names in use do not exist in 4.7 at all. The shim maps them
//!    onto the nearest 4.7 glyph, which means they render *something* but the
//!    wrong thing: `fa-robot` is a pair of cogs, `fa-discord` is a speech
//!    bubble, `fa-wave-square` is an area chart.
//!
//! This component fixes (2) properly for the pages a visitor sees first. The
//! shim stays for the authenticated app, which has hundreds of icon call sites
//! and is a separate migration.
//!
//! ## Brand marks
//!
//! WhatsApp, Telegram and Discord are deliberately **not** reproduced as brand
//! logos here. Redrawing a trademark from memory produces a subtly wrong mark,
//! which looks worse than not attempting it. They use neutral channel icons
//! (`phone`, `send`, `message`) and the visible text label carries the
//! recognition — the founder cards already print "WhatsApp", "Telegram",
//! "Discord" next to them.
//!
//! ## Usage
//!
//! ```ignore
//! Icon { name: "flask" }                       // 20px, inherits colour
//! Icon { name: "arrow-right", size: 14 }
//! Icon { name: "loader", class: "is-spinning" }
//! ```
//!
//! An unknown name renders nothing rather than panicking or drawing a
//! placeholder box — a missing icon should be invisible, not a visual bug.

use dioxus::prelude::*;

/// Inline SVG icon, stroked in `currentColor`.
///
/// `decorative` (the default) marks the icon `aria-hidden`, which is correct
/// whenever it sits next to a text label. Pass `label` instead when the icon is
/// the only content of a control, so it gets an accessible name.
#[component]
pub fn Icon(
    name: &'static str,
    #[props(default = 20)] size: u32,
    #[props(default = String::new())] class: String,
    #[props(default = None)] label: Option<String>,
) -> Element {
    let body = icon_body(name);
    // Unknown name: render nothing at all.
    if body.is_none() {
        return VNode::empty();
    }

    let class_attr = if class.is_empty() {
        "eq-icon".to_string()
    } else {
        format!("eq-icon {class}")
    };
    let has_label = label.is_some();

    rsx! {
        svg {
            class: "{class_attr}",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.8",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            role: if has_label { "img" } else { "presentation" },
            // Raw-attribute syntax: `aria-hidden` is a global attribute and is
            // not part of Dioxus's `svg` element namespace, so the usual
            // `aria_hidden:` form does not resolve here.
            "aria-hidden": if has_label { "false" } else { "true" },
            if let Some(text) = label {
                title { "{text}" }
            }
            {body}
        }
    }
}

/// Path geometry per icon name. Kept in one match so the whole set is legible
/// in one place and every glyph is visibly drawn on the same grid.
fn icon_body(name: &'static str) -> Option<Element> {
    let body = match name {
        // -- Shell / navigation -------------------------------------------
        "menu" => rsx! {
            line { x1: "4", y1: "7", x2: "20", y2: "7" }
            line { x1: "4", y1: "12", x2: "20", y2: "12" }
            line { x1: "4", y1: "17", x2: "20", y2: "17" }
        },
        "globe" => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            line { x1: "3", y1: "12", x2: "21", y2: "12" }
            path { d: "M12 3a13 13 0 0 1 0 18a13 13 0 0 1 0-18z" }
        },
        "settings" => rsx! {
            circle { cx: "12", cy: "12", r: "3.2" }
            path { d: "M12 2.5v3M12 18.5v3M21.5 12h-3M5.5 12h-3M18.7 5.3l-2.1 2.1M7.4 16.6l-2.1 2.1M18.7 18.7l-2.1-2.1M7.4 7.4L5.3 5.3" }
        },
        "log-out" => rsx! {
            path { d: "M15 4h3a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-3" }
            polyline { points: "10 17 15 12 10 7" }
            line { x1: "15", y1: "12", x2: "3", y2: "12" }
        },

        // -- Validation / research ----------------------------------------
        "flask" => rsx! {
            path { d: "M9.5 3v6.2L4.6 18a2 2 0 0 0 1.8 3h11.2a2 2 0 0 0 1.8-3l-4.9-8.8V3" }
            line { x1: "8", y1: "3", x2: "16", y2: "3" }
            line { x1: "7.2", y1: "14.5", x2: "16.8", y2: "14.5" }
        },
        "activity" => rsx! {
            polyline { points: "3 13 7.5 13 10.5 5 14 19 16.5 11 21 11" }
        },
        "trending-up" => rsx! {
            polyline { points: "3 17 9 11 13 15 21 7" }
            polyline { points: "15 7 21 7 21 13" }
        },
        "wave" => rsx! {
            polyline { points: "3 17 3 8 9 8 9 16 15 16 15 8 21 8" }
        },
        "sliders" => rsx! {
            line { x1: "4", y1: "7", x2: "20", y2: "7" }
            line { x1: "4", y1: "12", x2: "20", y2: "12" }
            line { x1: "4", y1: "17", x2: "20", y2: "17" }
            circle { cx: "9", cy: "7", r: "2.1" }
            circle { cx: "15.5", cy: "12", r: "2.1" }
            circle { cx: "8", cy: "17", r: "2.1" }
        },
        "compass" => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            polygon { points: "15.6 8.4 13.2 13.2 8.4 15.6 10.8 10.8" }
        },

        // -- Trading / market ---------------------------------------------
        "repeat" => rsx! {
            polyline { points: "17 2.5 21 6.5 17 10.5" }
            path { d: "M3 12.5v-2a4 4 0 0 1 4-4h14" }
            polyline { points: "7 21.5 3 17.5 7 13.5" }
            path { d: "M21 11.5v2a4 4 0 0 1-4 4H3" }
        },
        "coins" => rsx! {
            ellipse { cx: "12", cy: "6.5", rx: "7.5", ry: "3.3" }
            path { d: "M4.5 6.5v5c0 1.8 3.4 3.3 7.5 3.3s7.5-1.5 7.5-3.3v-5" }
            path { d: "M4.5 11.5v5c0 1.8 3.4 3.3 7.5 3.3s7.5-1.5 7.5-3.3v-5" }
        },
        "bot" => rsx! {
            rect { x: "3.5", y: "8", width: "17", height: "12", rx: "2.5" }
            circle { cx: "9", cy: "13.5", r: "1.2", fill: "currentColor", stroke: "none" }
            circle { cx: "15", cy: "13.5", r: "1.2", fill: "currentColor", stroke: "none" }
            line { x1: "12", y1: "4.5", x2: "12", y2: "8" }
            circle { cx: "12", cy: "3.2", r: "1.4" }
            line { x1: "1.5", y1: "12.5", x2: "1.5", y2: "15.5" }
            line { x1: "22.5", y1: "12.5", x2: "22.5", y2: "15.5" }
        },
        "chevron-up" => rsx! {
            polyline { points: "6 14.5 12 8.5 18 14.5" }
        },
        "chevron-down" => rsx! {
            polyline { points: "6 9.5 12 15.5 18 9.5" }
        },
        "arrow-right" => rsx! {
            line { x1: "4", y1: "12", x2: "19", y2: "12" }
            polyline { points: "13 6 19 12 13 18" }
        },
        // The mirror of arrow-right, same stroke and same terminals — a "back"
        // link asked for this name and got the set's silent-miss fallback,
        // which is to say nothing at all.
        "arrow-left" => rsx! {
            line { x1: "20", y1: "12", x2: "5", y2: "12" }
            polyline { points: "11 6 5 12 11 18" }
        },

        // -- Security / controls ------------------------------------------
        "shield" => rsx! {
            path { d: "M12 2.8l7.2 3v6c0 4.3-3 7.7-7.2 9.4C7.8 19.5 4.8 16.1 4.8 11.8v-6z" }
        },
        "shield-check" => rsx! {
            path { d: "M12 2.8l7.2 3v6c0 4.3-3 7.7-7.2 9.4C7.8 19.5 4.8 16.1 4.8 11.8v-6z" }
            polyline { points: "9 11.8 11.3 14.1 15.4 10" }
        },
        "lock" => rsx! {
            rect { x: "4.5", y: "10.5", width: "15", height: "9.5", rx: "2" }
            path { d: "M8.2 10.5V7.2a3.8 3.8 0 0 1 7.6 0v3.3" }
        },
        "unlock" => rsx! {
            rect { x: "4.5", y: "10.5", width: "15", height: "9.5", rx: "2" }
            path { d: "M8.2 10.5V7.2a3.8 3.8 0 0 1 7-2" }
        },
        "key" => rsx! {
            circle { cx: "7.8", cy: "15.6", r: "4.3" }
            line { x1: "10.9", y1: "12.5", x2: "20.5", y2: "2.9" }
            line { x1: "17.4", y1: "6", x2: "20.1", y2: "8.7" }
            line { x1: "14.6", y1: "8.8", x2: "17", y2: "11.2" }
        },

        // -- Content / comms ------------------------------------------------
        "book-open" => rsx! {
            path { d: "M12 6.6C10.4 5 7.9 4.4 3.8 5v13.2c4.1-.6 6.6 0 8.2 1.6 1.6-1.6 4.1-2.2 8.2-1.6V5c-4.1-.6-6.6 0-8.2 1.6z" }
            line { x1: "12", y1: "6.6", x2: "12", y2: "19.8" }
        },
        "layers" => rsx! {
            polygon { points: "12 2.8 21 7.6 12 12.4 3 7.6" }
            polyline { points: "3 12.2 12 17 21 12.2" }
            polyline { points: "3 16.4 12 21.2 21 16.4" }
        },
        "code" => rsx! {
            polyline { points: "8.5 6 3 12 8.5 18" }
            polyline { points: "15.5 6 21 12 15.5 18" }
        },
        "mail" => rsx! {
            rect { x: "3", y: "5", width: "18", height: "14", rx: "2.2" }
            polyline { points: "3.6 7 12 13 20.4 7" }
        },
        "mail-open" => rsx! {
            path { d: "M3 10.2l9-6 9 6V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" }
            polyline { points: "3 10.2 12 16.2 21 10.2" }
        },
        "send" => rsx! {
            path { d: "M21.2 2.8L3 10.2l7.4 3.2 3.2 7.4z" }
            line { x1: "10.4", y1: "13.4", x2: "21.2", y2: "2.8" }
        },
        "newspaper" => rsx! {
            path { d: "M3 6.5a1.5 1.5 0 0 1 1.5-1.5h11A1.5 1.5 0 0 1 17 6.5V19a2 2 0 0 0 2 2H5a2 2 0 0 1-2-2z" }
            path { d: "M17 9h2.5A1.5 1.5 0 0 1 21 10.5V19a2 2 0 0 1-2 2" }
            line { x1: "6.2", y1: "9", x2: "13.8", y2: "9" }
            line { x1: "6.2", y1: "12.5", x2: "13.8", y2: "12.5" }
            line { x1: "6.2", y1: "16", x2: "11", y2: "16" }
        },
        "users" => rsx! {
            circle { cx: "9", cy: "8", r: "3.5" }
            path { d: "M2.6 20a6.4 6.4 0 0 1 12.8 0" }
            path { d: "M16.2 5.4a3.5 3.5 0 0 1 0 5.2" }
            path { d: "M17.6 14.5a6.4 6.4 0 0 1 3.8 5.5" }
        },
        "user-plus" => rsx! {
            circle { cx: "9.5", cy: "8", r: "3.5" }
            path { d: "M3 20a6.5 6.5 0 0 1 13 0" }
            line { x1: "19", y1: "7.5", x2: "19", y2: "13.5" }
            line { x1: "16", y1: "10.5", x2: "22", y2: "10.5" }
        },
        "phone" => rsx! {
            path { d: "M6.4 3h3.1l1.5 3.9-2 1.5a12.4 12.4 0 0 0 6.6 6.6l1.5-2 3.9 1.5v3.1a2 2 0 0 1-2.1 2A17.2 17.2 0 0 1 4.4 5.1 2 2 0 0 1 6.4 3z" }
        },
        "message" => rsx! {
            path { d: "M20.6 11.6a8 8 0 0 1-11.5 7.1L4 20.4l1.7-5A8 8 0 1 1 20.6 11.6z" }
        },
        "heart" => rsx! {
            path { d: "M12 20.3s-7.3-4.6-7.3-9.8A4.2 4.2 0 0 1 12 7.3a4.2 4.2 0 0 1 7.3 3.2c0 5.2-7.3 9.8-7.3 9.8z" }
        },

        // -- Architecture map / risk controls -------------------------------
        "shuffle" => rsx! {
            polyline { points: "17 3.5 21 3.5 21 7.5" }
            line { x1: "21", y1: "3.5", x2: "13.5", y2: "11" }
            polyline { points: "17 20.5 21 20.5 21 16.5" }
            line { x1: "21", y1: "20.5", x2: "3", y2: "3.5" }
            line { x1: "3", y1: "20.5", x2: "8.5", y2: "15" }
        },
        "list" => rsx! {
            line { x1: "3.5", y1: "6.5", x2: "20.5", y2: "6.5" }
            line { x1: "6.5", y1: "12", x2: "20.5", y2: "12" }
            line { x1: "3.5", y1: "17.5", x2: "20.5", y2: "17.5" }
            line { x1: "9.5", y1: "12", x2: "3.5", y2: "12" }
        },
        "grid" => rsx! {
            rect { x: "3.5", y: "3.5", width: "7", height: "7", rx: "1.4" }
            rect { x: "13.5", y: "3.5", width: "7", height: "7", rx: "1.4" }
            rect { x: "3.5", y: "13.5", width: "7", height: "7", rx: "1.4" }
            rect { x: "13.5", y: "13.5", width: "7", height: "7", rx: "1.4" }
        },
        "cube" => rsx! {
            path { d: "M12 2.8l8.2 4.4v9.6L12 21.2 3.8 16.8V7.2z" }
            polyline { points: "3.8 7.2 12 11.8 20.2 7.2" }
            line { x1: "12", y1: "11.8", x2: "12", y2: "21.2" }
        },
        "hand" => rsx! {
            path { d: "M8.5 11V5.4a1.6 1.6 0 0 1 3.2 0V11" }
            path { d: "M11.7 10.6V4.3a1.6 1.6 0 0 1 3.2 0v6.3" }
            path { d: "M14.9 11V6a1.6 1.6 0 0 1 3.2 0v7.6c0 4-2.8 7.4-6.8 7.4-3.4 0-5-1.8-6.6-4.6l-1.5-2.7a1.6 1.6 0 0 1 2.7-1.7l1.6 2.2" }
        },
        "target" => rsx! {
            circle { cx: "12", cy: "12", r: "8.6" }
            circle { cx: "12", cy: "12", r: "4.8" }
            circle { cx: "12", cy: "12", r: "1.3", fill: "currentColor", stroke: "none" }
        },
        "move-horizontal" => rsx! {
            polyline { points: "6.5 8.5 3 12 6.5 15.5" }
            polyline { points: "17.5 8.5 21 12 17.5 15.5" }
            line { x1: "3", y1: "12", x2: "21", y2: "12" }
        },
        "percent" => rsx! {
            line { x1: "19", y1: "5", x2: "5", y2: "19" }
            circle { cx: "7.8", cy: "7.8", r: "2.8" }
            circle { cx: "16.2", cy: "16.2", r: "2.8" }
        },
        "clock" => rsx! {
            circle { cx: "12", cy: "12", r: "8.8" }
            polyline { points: "12 6.8 12 12 15.8 14.2" }
        },

        // -- Status ---------------------------------------------------------
        "zap" => rsx! {
            polygon { points: "13 2.4 4.2 13.6 11 13.6 10.2 21.6 19.8 10.4 13 10.4" }
        },
        "check" => rsx! {
            polyline { points: "4.5 12.5 9.5 17.5 19.5 6.5" }
        },
        "info" => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            line { x1: "12", y1: "11", x2: "12", y2: "16.5" }
            circle { cx: "12", cy: "7.8", r: "1.1", fill: "currentColor", stroke: "none" }
        },
        "loader" => rsx! {
            path { d: "M12 3a9 9 0 1 0 9 9" }
        },

        // -- Files and capture ---------------------------------------------
        "download" => rsx! {
            path { d: "M4 15.5v2.5a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2.5" }
            polyline { points: "7.5 10.5 12 15 16.5 10.5" }
            line { x1: "12", y1: "15", x2: "12", y2: "3.5" }
        },
        "upload" => rsx! {
            path { d: "M4 15.5v2.5a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2.5" }
            polyline { points: "16.5 8 12 3.5 7.5 8" }
            line { x1: "12", y1: "3.5", x2: "12", y2: "15" }
        },
        "camera" => rsx! {
            path { d: "M3.5 8.5a2 2 0 0 1 2-2h2.2l1.6-2.5h5.4l1.6 2.5h2.2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" }
            circle { cx: "12", cy: "12.8", r: "3.6" }
        },
        "search" => rsx! {
            circle { cx: "10.8", cy: "10.8", r: "6.8" }
            line { x1: "15.8", y1: "15.8", x2: "20.5", y2: "20.5" }
        },

        // -- Actions (app) ---------------------------------------------------
        "plus" => rsx! {
            line { x1: "12", y1: "5", x2: "12", y2: "19" }
            line { x1: "5", y1: "12", x2: "19", y2: "12" }
        },
        "x" => rsx! {
            line { x1: "6", y1: "6", x2: "18", y2: "18" }
            line { x1: "18", y1: "6", x2: "6", y2: "18" }
        },
        "trash" => rsx! {
            line { x1: "4", y1: "7", x2: "20", y2: "7" }
            path { d: "M9.5 7V4.5h5V7" }
            path { d: "M6.5 7l.9 12.2a2 2 0 0 0 2 1.8h5.2a2 2 0 0 0 2-1.8L17.5 7" }
            line { x1: "10", y1: "11", x2: "10", y2: "17" }
            line { x1: "14", y1: "11", x2: "14", y2: "17" }
        },
        "pencil" => rsx! {
            path { d: "M15.5 4.5l4 4L8.5 19.5l-5 1 1-5z" }
            line { x1: "13.5", y1: "6.5", x2: "17.5", y2: "10.5" }
        },
        "eye" => rsx! {
            path { d: "M2.5 12s3.5-6.5 9.5-6.5S21.5 12 21.5 12s-3.5 6.5-9.5 6.5S2.5 12 2.5 12z" }
            circle { cx: "12", cy: "12", r: "3" }
        },
        "eye-off" => rsx! {
            path { d: "M10.6 5.6A9.6 9.6 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a17 17 0 0 1-2.6 3.4" }
            path { d: "M6.6 6.7C3.9 8.4 2.5 12 2.5 12s3.5 6.5 9.5 6.5a9.3 9.3 0 0 0 4.5-1.2" }
            path { d: "M9.9 9.9a3 3 0 0 0 4.2 4.2" }
            line { x1: "3", y1: "3", x2: "21", y2: "21" }
        },
        "refresh" => rsx! {
            path { d: "M20 11.5A8 8 0 0 0 6.3 6.3L4 8.5" }
            polyline { points: "4 3.5 4 8.5 9 8.5" }
            path { d: "M4 12.5a8 8 0 0 0 13.7 5.2l2.3-2.2" }
            polyline { points: "20 20.5 20 15.5 15 15.5" }
        },
        "play" => rsx! {
            polygon { points: "7 4.5 19 12 7 19.5" }
        },
        "arrow-down" => rsx! {
            line { x1: "12", y1: "5", x2: "12", y2: "19" }
            polyline { points: "6.5 13.5 12 19 17.5 13.5" }
        },
        "arrow-up" => rsx! {
            line { x1: "12", y1: "19", x2: "12", y2: "5" }
            polyline { points: "6.5 10.5 12 5 17.5 10.5" }
        },

        // -- Money and accounts (app) -----------------------------------------
        "wallet" => rsx! {
            path { d: "M4 7.5a2 2 0 0 1 2-2h11.5v3" }
            path { d: "M4 7.5v10a2 2 0 0 0 2 2h13a1 1 0 0 0 1-1v-9a1 1 0 0 0-1-1H6a2 2 0 0 1-2-2" }
            circle { cx: "16", cy: "14", r: "1.1", fill: "currentColor", stroke: "none" }
        },
        "landmark" => rsx! {
            polyline { points: "3.5 9 12 4 20.5 9" }
            line { x1: "4", y1: "9.5", x2: "20", y2: "9.5" }
            line { x1: "6.5", y1: "12.5", x2: "6.5", y2: "17" }
            line { x1: "10.5", y1: "12.5", x2: "10.5", y2: "17" }
            line { x1: "13.5", y1: "12.5", x2: "13.5", y2: "17" }
            line { x1: "17.5", y1: "12.5", x2: "17.5", y2: "17" }
            line { x1: "3.5", y1: "20", x2: "20.5", y2: "20" }
        },
        "pie-chart" => rsx! {
            path { d: "M21 12A9 9 0 1 1 12 3" }
            path { d: "M12 3a9 9 0 0 1 9 9h-9z" }
        },

        // -- Status (app) ------------------------------------------------------
        "alert" => rsx! {
            path { d: "M10.3 4.2L2.8 17.5a2 2 0 0 0 1.7 3h15a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z" }
            line { x1: "12", y1: "9.5", x2: "12", y2: "13.5" }
            circle { cx: "12", cy: "16.8", r: "1.1", fill: "currentColor", stroke: "none" }
        },
        "check-circle" => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            polyline { points: "8 12.3 11 15.2 16.2 9.2" }
        },
        "x-circle" => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            line { x1: "9", y1: "9", x2: "15", y2: "15" }
            line { x1: "15", y1: "9", x2: "9", y2: "15" }
        },
        _ => return None,
    };
    Some(body)
}
