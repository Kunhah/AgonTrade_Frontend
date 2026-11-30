#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use std::collections::BTreeSet;

use dioxus::prelude::*;

use crate::components::icon::Icon;
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

use crate::{
    i18n::{t, Language},
    seo::{apply_seo, blog_post_seo, blog_seo},
};

/// Cover art.
///
/// Every post in the catalogue ships with `image_url: None`, so the index used
/// to render as thirteen empty gradient rectangles — a featured well plus one
/// per card. Stock photography is the usual answer and the wrong one here:
/// a picture of a trading floor says nothing about a locked holdout.
///
/// Instead each post draws its own cover. Four motifs from the work itself —
/// an equity curve, a return distribution, a correlation grid, an orderbook
/// ladder — with the motif and every coordinate in it derived from the post's
/// slug. The mapping is a pure function, so a cover is identical on the server
/// and in the browser, in every language, on every render; a returning reader
/// recognises an article by its shape before reading the title. Colour is not
/// part of the variation: all four sit in the product's mint so the grid reads
/// as one system rather than four.
///
/// A real `image_url`, when a post has one, always wins over the generated art.
mod cover {
    /// The cover's coordinate space. A 16:9 box, matching the card well.
    pub const W: f64 = 320.0;
    pub const H: f64 = 180.0;

    /// FNV-1a over the slug. Not cryptographic — it needs to be stable and
    /// well-spread across a dozen short strings, and that is all.
    fn seed(slug: &str) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in slug.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        // A zero state would lock xorshift at zero forever.
        if hash == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            hash
        }
    }

    /// xorshift64. Enough spread for layout jitter, and no dependency.
    fn step(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }

    /// Next value in [0, 1).
    fn unit(state: &mut u64) -> f64 {
        (step(state) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Next value in [-1, 1), which is what most of the motifs actually want.
    fn signed(state: &mut u64) -> f64 {
        unit(state) * 2.0 - 1.0
    }

    /// One filled rectangle: x, y, width, height, opacity.
    pub type Cell = (f64, f64, f64, f64, f64);

    pub enum Motif {
        /// A cumulative-return path with the area beneath it filled.
        Curve { line: String, area: String, marker: (f64, f64) },
        /// A histogram of returns under a fitted normal, plus the zero rule.
        Distribution { bars: Vec<Cell>, fit: String, baseline: f64 },
        /// A correlation matrix — opacity carries the coefficient.
        Grid { cells: Vec<Cell> },
        /// Resting size on both sides of a mid price.
        Ladder { cells: Vec<Cell>, mid: f64 },
    }

    /// The motif a slug draws, and the geometry it draws it with.
    pub fn for_slug(slug: &str) -> Motif {
        let mut state = seed(slug);
        // Consume one value so the motif choice and the geometry are not
        // reading the same bits of the hash.
        let choice = step(&mut state) % 4;
        match choice {
            0 => curve(&mut state),
            1 => distribution(&mut state),
            2 => grid(&mut state),
            _ => ladder(&mut state),
        }
    }

    /// A cumulative-return path. The walk alone produced the same
    /// up-and-to-the-right silhouette every time — drift swamps the noise
    /// over thirty-four steps — so the series picks a regime first and the
    /// regime sets the drift per segment. Four regimes give four clearly
    /// different shapes: a steady climb, a climb through a real drawdown,
    /// a sideways chop, and a flat stretch that breaks out late.
    fn curve(state: &mut u64) -> Motif {
        const POINTS: usize = 34;
        let pad_x = 18.0;
        let pad_y = 24.0;
        let regime = step(state) % 4;
        let shock = 0.7 + unit(state) * 0.7;

        // Drift at position `t` through the series, by regime.
        let drift_at = |t: f64| -> f64 {
            match regime {
                0 => 0.9,
                1 => {
                    if t < 0.42 {
                        1.2
                    } else if t < 0.66 {
                        -2.4
                    } else {
                        1.5
                    }
                }
                2 => 0.06,
                _ => {
                    if t < 0.62 {
                        0.1
                    } else {
                        2.3
                    }
                }
            }
        };

        let mut value = 0.0_f64;
        let mut series = Vec::with_capacity(POINTS);
        for index in 0..POINTS {
            let t = index as f64 / (POINTS - 1) as f64;
            value += drift_at(t) + signed(state) * shock;
            series.push(value);
        }

        let low = series.iter().cloned().fold(f64::INFINITY, f64::min);
        let high = series.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let span = (high - low).max(0.001);
        let plot_w = W - pad_x * 2.0;
        let plot_h = H - pad_y * 2.0;

        let point = |index: usize, value: f64| -> (f64, f64) {
            let x = pad_x + plot_w * index as f64 / (POINTS - 1) as f64;
            let y = pad_y + plot_h * (1.0 - (value - low) / span);
            (x, y)
        };

        // Catmull-Rom through the samples, emitted as cubic béziers: the curve
        // passes through every point instead of merely near it, so the shape
        // stays an honest plot of the series rather than a decorative swoosh.
        let mut line = String::new();
        let (x0, y0) = point(0, series[0]);
        line.push_str(&format!("M {x0:.1} {y0:.1}"));
        for index in 0..POINTS - 1 {
            let (x1, y1) = point(index, series[index]);
            let (x2, y2) = point(index + 1, series[index + 1]);
            let (xp, yp) = point(index.saturating_sub(1), series[index.saturating_sub(1)]);
            let next = (index + 2).min(POINTS - 1);
            let (xn, yn) = point(next, series[next]);
            let c1x = x1 + (x2 - xp) / 6.0;
            let c1y = y1 + (y2 - yp) / 6.0;
            let c2x = x2 - (xn - x1) / 6.0;
            let c2y = y2 - (yn - y1) / 6.0;
            line.push_str(&format!(
                " C {c1x:.1} {c1y:.1}, {c2x:.1} {c2y:.1}, {x2:.1} {y2:.1}"
            ));
        }

        let area = format!("{line} L {:.1} {H} L {pad_x} {H} Z", W - pad_x);
        let marker = point(POINTS - 1, series[POINTS - 1]);
        Motif::Curve { line, area, marker }
    }

    /// A return histogram: a wide centre, thin tails, and a fatter left tail
    /// than right — which is the shape the posts keep arguing about.
    fn distribution(state: &mut u64) -> Motif {
        const BINS: usize = 23;
        let pad_x = 18.0;
        let baseline = H - 30.0;
        let plot_w = W - pad_x * 2.0;
        let plot_h = baseline - 30.0;
        let gap = 2.4;
        let bar_w = (plot_w - gap * (BINS - 1) as f64) / BINS as f64;
        // A narrow, sharp peak and a broad, flat one are the two readings
        // these posts keep arguing about, so the range spans both rather
        // than hovering around one shape.
        let width = 0.13 + unit(state) * 0.26;
        let skew = signed(state) * 0.34;

        let shape = |t: f64| -> f64 {
            // A normal with one tail carrying more mass than the other.
            let centred = t - 0.5 + skew * 0.1;
            let base = (-(centred * centred) / (2.0 * width * width)).exp();
            let tail = if skew >= 0.0 { centred.min(0.0) } else { -centred.max(0.0) };
            base * (1.0 - skew.abs() * tail * 3.0)
        };

        let mut bars = Vec::with_capacity(BINS);
        let mut fit = String::new();
        for index in 0..BINS {
            let t = index as f64 / (BINS - 1) as f64;
            let jitter = 1.0 + signed(state) * 0.13;
            let height = (shape(t) * jitter).clamp(0.04, 1.0) * plot_h;
            let x = pad_x + index as f64 * (bar_w + gap);
            // The centre bins are the reading, so they carry the most ink.
            let weight = 0.2 + shape(t) * 0.62;
            bars.push((x, baseline - height, bar_w, height, weight));

            let cx = x + bar_w / 2.0;
            let cy = baseline - shape(t) * plot_h;
            if index == 0 {
                fit.push_str(&format!("M {cx:.1} {cy:.1}"));
            } else {
                fit.push_str(&format!(" L {cx:.1} {cy:.1}"));
            }
        }

        Motif::Distribution { bars, fit, baseline }
    }

    /// A correlation matrix. The diagonal is 1 by construction and the matrix
    /// is symmetric, because a correlation grid that is neither is a texture
    /// wearing the costume of a measurement.
    fn grid(state: &mut u64) -> Motif {
        const N: usize = 7;
        let gap = 3.0;
        let plot = H - 44.0;
        let size = (plot - gap * (N - 1) as f64) / N as f64;
        let origin_x = (W - (size * N as f64 + gap * (N - 1) as f64)) / 2.0;
        let origin_y = 22.0;

        // Draw the upper triangle, then mirror it.
        let mut values = [[0.0_f64; N]; N];
        for row in 0..N {
            for col in row..N {
                let value = if row == col {
                    1.0
                } else {
                    let base = unit(state);
                    // Nearby assets correlate more than distant ones.
                    let proximity = 1.0 - (col - row) as f64 / N as f64;
                    (base * 0.55 + proximity * 0.45).clamp(0.06, 0.94)
                };
                values[row][col] = value;
                values[col][row] = value;
            }
        }

        let mut cells = Vec::with_capacity(N * N);
        for (row, values_row) in values.iter().enumerate() {
            for (col, value) in values_row.iter().enumerate() {
                cells.push((
                    origin_x + col as f64 * (size + gap),
                    origin_y + row as f64 * (size + gap),
                    size,
                    size,
                    0.07 + value * 0.75,
                ));
            }
        }

        Motif::Grid { cells }
    }

    /// A depth ladder. Price runs down the y-axis with the mid at the
    /// centre, resting size runs out to both sides — bids left, asks right.
    ///
    /// The first version decayed size monotonically from the top row down,
    /// which drew a symmetrical funnel: the wrong picture, and one that says
    /// nothing about a book. Size now grows with distance from the touch,
    /// which is how a real book is shaped and what makes the mid line read
    /// as the mid rather than as an axis someone drew through a triangle.
    fn ladder(state: &mut u64) -> Motif {
        const ROWS: usize = 13;
        let mid = W / 2.0;
        let gap = 2.6;
        let plot = H - 32.0;
        let row_h = (plot - gap * (ROWS - 1) as f64) / ROWS as f64;
        let reach = mid - 20.0;
        // How fast depth builds away from the touch, and which side is
        // heavier — a one-sided book is the interesting case.
        let build = 0.55 + unit(state) * 0.6;
        let imbalance = 0.72 + unit(state) * 0.6;
        let centre = (ROWS - 1) as f64 / 2.0;

        let mut cells = Vec::with_capacity(ROWS * 2);
        for index in 0..ROWS {
            let y = 16.0 + index as f64 * (row_h + gap);
            // 0 at the touch, 1 at the far end of the book.
            let distance = (index as f64 - centre).abs() / centre;
            let depth = 0.1 + distance.powf(0.8) * build;

            let bid = (depth * (0.75 + unit(state) * 0.5) * imbalance).clamp(0.05, 1.0) * reach;
            let ask = (depth * (0.75 + unit(state) * 0.5) / imbalance).clamp(0.05, 1.0) * reach;
            // The touch is where the reading is, so it carries the most ink.
            let ink = 0.66 - distance * 0.36;

            cells.push((mid - 3.0 - bid, y, bid, row_h, ink));
            cells.push((mid + 3.0, y, ask, row_h, ink));
        }

        Motif::Ladder { cells, mid }
    }
}

/// One published-date entry in a metadata row.
///
/// A real date is emitted as `<time datetime="YYYY-MM-DD">`, which is what a
/// crawler, a reader-mode extension and a screen reader's date announcement
/// all read. Where a post genuinely has no date — a database row with a null
/// `created_at` — the fallback word is plain text, because `datetime` has to
/// parse and "Recent" does not.
#[component]
fn PostDate(date: String, fallback: String) -> Element {
    if date.is_empty() {
        return rsx! { span { class: "eq-blog-meta-item", "{fallback}" } };
    }
    rsx! {
        time { class: "eq-blog-meta-item", datetime: "{date}", "{date}" }
    }
}

/// The well at the top of every post card and of the featured entry.
///
/// A real image wins when the post has one. Otherwise the slug's motif is
/// drawn. Either way the well keeps a 16:9 box, so a mixed grid of posts —
/// some illustrated, most not — still lines up row to row.
#[component]
fn PostCover(slug: String, title: String, image_url: Option<String>) -> Element {
    if let Some(source) = image_url {
        return rsx! {
            div { class: "eq-blog-cover",
                img { src: "{source}", alt: "{title}", loading: "lazy", decoding: "async" }
            }
        };
    }

    let motif = cover::for_slug(&slug);
    let (w, h) = (cover::W, cover::H);

    rsx! {
        div { class: "eq-blog-cover eq-blog-cover--drawn",
            svg {
                view_box: "0 0 {w} {h}",
                preserve_aspect_ratio: "none",
                // Decorative: the title next to it already names the post, so
                // announcing the drawing would only repeat it.
                "aria-hidden": "true",
                "focusable": "false",

                match motif {
                    cover::Motif::Curve { line, area, marker } => rsx! {
                        path { class: "eq-blog-cover-area", d: "{area}" }
                        path { class: "eq-blog-cover-line", d: "{line}" }
                        circle {
                            class: "eq-blog-cover-mark",
                            cx: "{marker.0:.1}",
                            cy: "{marker.1:.1}",
                            r: "3.4",
                        }
                    },
                    cover::Motif::Distribution { bars, fit, baseline } => rsx! {
                        for (index, (x, y, width, height, ink)) in bars.into_iter().enumerate() {
                            rect {
                                key: "{index}",
                                class: "eq-blog-cover-bar",
                                x: "{x:.1}",
                                y: "{y:.1}",
                                width: "{width:.1}",
                                height: "{height:.1}",
                                rx: "1.2",
                                opacity: "{ink:.3}",
                            }
                        }
                        path { class: "eq-blog-cover-fit", d: "{fit}" }
                        line {
                            class: "eq-blog-cover-rule",
                            x1: "14",
                            y1: "{baseline:.1}",
                            x2: "{w - 14.0:.1}",
                            y2: "{baseline:.1}",
                        }
                    },
                    cover::Motif::Grid { cells } => rsx! {
                        for (index, (x, y, width, height, ink)) in cells.into_iter().enumerate() {
                            rect {
                                key: "{index}",
                                class: "eq-blog-cover-cell",
                                x: "{x:.1}",
                                y: "{y:.1}",
                                width: "{width:.1}",
                                height: "{height:.1}",
                                rx: "2",
                                opacity: "{ink:.3}",
                            }
                        }
                    },
                    cover::Motif::Ladder { cells, mid } => rsx! {
                        for (index, (x, y, width, height, ink)) in cells.into_iter().enumerate() {
                            rect {
                                key: "{index}",
                                class: "eq-blog-cover-bar",
                                x: "{x:.1}",
                                y: "{y:.1}",
                                width: "{width:.1}",
                                height: "{height:.1}",
                                rx: "1",
                                opacity: "{ink:.3}",
                            }
                        }
                        line {
                            class: "eq-blog-cover-rule",
                            x1: "{mid:.1}",
                            y1: "14",
                            x2: "{mid:.1}",
                            y2: "{h - 14.0:.1}",
                        }
                    },
                }
            }
        }
    }
}

/// i18n key for a section's copy: `blog.title` / `answers.title`.
fn section_key(kind: PostKind, field: &str) -> &'static str {
    match (kind, field) {
        (PostKind::Blog, "title") => "blog.title",
        (PostKind::Blog, _) => "blog.subtitle",
        (PostKind::Answers, "title") => "answers.title",
        (PostKind::Answers, _) => "answers.subtitle",
    }
}

#[component]
pub fn BlogPage(lang: Language, kind: PostKind) -> Element {
    let language = lang;
    let blog_posts = use_signal(|| posts_of(get_blog_posts(), kind));

    let seo_content = blog_seo(language, kind);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![blog_posts];
            move || {
                spawn_local(async move {
                    if let Ok(posts) = fetch_blog_posts().await {
                        blog_posts.set(posts_of(posts, kind));
                    }
                });
            }
        });
    }

    let featured_post = blog_posts.read().first().cloned();
    let total_posts = blog_posts.read().len();
    let unique_tags = blog_posts
        .read()
        .iter()
        .flat_map(|post| post.tags.iter().cloned())
        .collect::<BTreeSet<_>>()
        .len();
    let featured_snapshot = featured_post.clone().map(|post| {
        let featured_read = if post.read_time > 0 {
            // No leading bullet: the meta row draws its own separator between
            // items, and the two together read as a typo.
            format!("{} {}", post.read_time, t(language, "blog.min_read"))
        } else {
            String::new()
        };
        (post, featured_read)
    });

    rsx! {
        div { class: "gradient-bg eq-blog-shell",
            div { class: "container eq-blog-container",

                // Masthead. The lede column carries the publication's name and
                // what it is; the desk column carries the two standing notes
                // and the counts. Neither is a card — the rule between them is
                // what separates them, which keeps the top of the page flat and
                // lets the lead article below be the first real object.
                header { class: "eq-blog-masthead",
                    div { class: "eq-blog-masthead-lede",
                        h1 { class: "eq-blog-title", { t(language, section_key(kind, "title")) } }
                        p { class: "eq-blog-copy", { t(language, section_key(kind, "subtitle")) } }
                        ul { class: "eq-blog-topics",
                            li { class: "eq-blog-topic",
                                Icon { name: "zap", size: 15 }
                                { t(language, "blog.pill.automation") }
                            }
                            li { class: "eq-blog-topic",
                                Icon { name: "shield-check", size: 15 }
                                { t(language, "blog.pill.risk") }
                            }
                            li { class: "eq-blog-topic",
                                Icon { name: "wave", size: 15 }
                                { t(language, "blog.pill.field_notes") }
                            }
                        }
                    }

                    aside { class: "eq-blog-desk", aria_label: t(language, "blog.side.editorial_label"),
                        div { class: "eq-blog-desk-note",
                            h2 { class: "eq-blog-desk-title", { t(language, "blog.side.editorial_title") } }
                            p { class: "eq-blog-desk-copy", { t(language, "blog.side.editorial_copy") } }
                        }
                        div { class: "eq-blog-desk-note",
                            h2 { class: "eq-blog-desk-title", { t(language, "blog.side.next_title") } }
                            p { class: "eq-blog-desk-copy", { t(language, "blog.side.next_copy") } }
                        }
                        // Counts, not achievements: three facts about the
                        // archive, sized as metadata rather than as a scoreboard.
                        dl { class: "eq-blog-counts",
                            div { class: "eq-blog-count",
                                dt { { t(language, "blog.metric.published") } }
                                dd { "{total_posts}" }
                            }
                            div { class: "eq-blog-count",
                                dt { { t(language, "blog.metric.tracks") } }
                                dd { "{unique_tags}" }
                            }
                            div { class: "eq-blog-count",
                                dt { { t(language, "blog.metric.cadence_label") } }
                                dd { { t(language, "blog.metric.cadence_value") } }
                            }
                        }
                    }
                }

                if let Some((post, featured_read)) = featured_snapshot.clone() {
                    // The lead. Its cover runs at twice the area of a grid
                    // cover and its title at display size, so the hierarchy
                    // between "the one to read" and "the archive" is carried by
                    // scale rather than by a badge.
                    article { class: "eq-blog-lead",
                        div { class: "eq-blog-lead-media",
                            PostCover {
                                slug: post.slug.clone(),
                                title: post.title.clone(),
                                image_url: post.image_url.clone(),
                            }
                        }
                        div { class: "eq-blog-lead-body",
                            if !post.tags.is_empty() {
                                ul { class: "eq-blog-tag-row",
                                    for tag in post.tags.iter().take(3) {
                                        li { key: "{tag}", class: "eq-blog-tag", "{tag}" }
                                    }
                                }
                            }
                            h2 { class: "eq-blog-lead-title",
                                a { class: "eq-blog-cover-link",
                                    href: post.path(),
                                    "{post.title}"
                                }
                            }
                            p { class: "eq-blog-lead-copy", "{post.excerpt}" }
                            p { class: "eq-blog-lead-note", { t(language, "blog.feature.lead_value") } }
                            div { class: "eq-blog-meta",
                                PostDate {
                                    date: post.date.clone(),
                                    fallback: t(language, "blog.date_recent").to_string(),
                                }
                                if !featured_read.is_empty() {
                                    span { class: "eq-blog-meta-item eq-blog-meta-item--accent", "{featured_read}" }
                                }
                            }
                        }
                    }
                } else {
                    // Empty archive. Says what the blog is rather than showing
                    // the frame of an article that is not there.
                    div { class: "eq-blog-empty",
                        h2 { class: "eq-blog-lead-title", { t(language, "blog.feature.fallback_title") } }
                        p { class: "eq-blog-lead-copy", { t(language, "blog.feature.fallback_copy") } }
                    }
                }

                div { class: "eq-blog-section-head",
                    h2 { class: "eq-blog-section-title", { t(language, "blog.section.title") } }
                    p { class: "eq-blog-section-copy", { t(language, "blog.section.copy") } }
                }

                div { class: "eq-blog-post-grid",
                    {blog_posts.read().iter().map(|post| {
                        let read_label = if post.read_time > 0 {
                            format!("{} {}", post.read_time, t(language, "blog.min_read"))
                        } else {
                            t(language, "blog.feature.fresh").to_string()
                        };
                        rsx!(
                            article { key: "{post.slug}", class: "eq-blog-post-card",
                                PostCover {
                                    slug: post.slug.clone(),
                                    title: post.title.clone(),
                                    image_url: post.image_url.clone(),
                                }
                                div { class: "eq-blog-post-text",
                                    if !post.tags.is_empty() {
                                        ul { class: "eq-blog-tag-row",
                                            for tag in post.tags.iter().take(2) {
                                                li { key: "{tag}", class: "eq-blog-tag", "{tag}" }
                                            }
                                        }
                                    }
                                    // One link per card rather than a card-wide
                                    // wrapper: the anchor stretches over the
                                    // whole card visually (see .eq-blog-cover-link
                                    // ::after) so the click target is the card,
                                    // while a screen reader still hears exactly
                                    // one link, named by the post's title.
                                    h3 { class: "eq-blog-post-title",
                                        a { class: "eq-blog-cover-link",
                                            href: post.path(),
                                            "{post.title}"
                                        }
                                    }
                                    p { class: "eq-blog-post-copy", "{post.excerpt}" }
                                }
                                div { class: "eq-blog-meta eq-blog-post-footer",
                                    PostDate {
                                        date: post.date.clone(),
                                        fallback: t(language, "blog.date_recent").to_string(),
                                    }
                                    span { class: "eq-blog-meta-item eq-blog-meta-item--accent", "{read_label}" }
                                }
                            }
                        )
                    })}
                }

                NewsletterSignup { language }
            }
        }
    }
}

#[component]
pub fn BlogPostPage(lang: Language, kind: PostKind, slug: String) -> Element {
    let language = lang;
    let post = use_signal(|| find_post_by_slug(&posts_of(get_blog_posts(), kind), &slug));
    // Most articles are not in the browser's bundle, only in the API. Until it
    // answers, a missing post means "still loading", not "not found".
    let fetched = use_signal(|| cfg!(not(target_arch = "wasm32")));
    let post_value = post.read().clone();
    // Reads the signals, so it runs again when the article arrives. While it is
    // loading, the prerendered title, description and canonical stay as they are.
    use_effect(move || {
        let seo_content = match post.read().as_ref() {
            Some(post) => blog_post_seo(
                language,
                kind,
                &post.slug,
                &post.title,
                &post.excerpt,
                post.image_url.as_deref(),
            ),
            None if *fetched.read() => blog_seo(language, kind),
            None => return,
        };
        apply_seo(&seo_content);
    });

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![post, fetched, slug];
            move || {
                let slug = slug.clone();
                spawn_local(async move {
                    if let Ok(posts) = fetch_blog_posts().await {
                        post.set(find_post_by_slug(&posts_of(posts, kind), &slug));
                    }
                    fetched.set(true);
                });
            }
        });
    }

    // Three more to read, chosen by shared tags and falling back to the rest
    // of the archive. An article that ends in a dead end is a page the reader
    // leaves; this is the cheapest thing that keeps them on the desk.
    let related: Vec<BlogPost> = post_value
        .as_ref()
        .map(|current| {
            let mut candidates: Vec<(usize, BlogPost)> = posts_of(get_blog_posts(), kind)
                .into_iter()
                .filter(|other| other.slug != current.slug)
                .map(|other| {
                    let shared = other
                        .tags
                        .iter()
                        .filter(|tag| current.tags.contains(tag))
                        .count();
                    (shared, other)
                })
                .collect();
            // Stable sort keeps catalogue order as the tie-break, so the list
            // is deterministic rather than dependent on iteration luck.
            candidates.sort_by(|left, right| right.0.cmp(&left.0));
            candidates.into_iter().take(3).map(|(_, post)| post).collect()
        })
        .unwrap_or_default();

    rsx! {
        div { class: "gradient-bg eq-blog-shell eq-blog-shell--read",
            div { class: "container eq-blog-container",
                match post_value {
                    Some(post) => rsx! {
                        // The reading surface is the page, not a card. A card
                        // around 2,000 words adds a frame the reader has to
                        // look past on every line.
                        article { class: "eq-blog-read",
                            header { class: "eq-blog-read-head",
                                a { class: "eq-blog-back",
                                    href: format!("/{}/{}", language.as_path(), kind.seg()),
                                    Icon { name: "arrow-left", size: 15 }
                                    { t(language, "blog.back") }
                                }
                                if !post.tags.is_empty() {
                                    ul { class: "eq-blog-tag-row",
                                        for tag in post.tags.iter() {
                                            li { key: "{tag}", class: "eq-blog-tag", "{tag}" }
                                        }
                                    }
                                }
                                h1 { class: "eq-blog-read-title", "{post.title}" }
                                p { class: "eq-blog-read-standfirst", "{post.excerpt}" }
                                div { class: "eq-blog-meta eq-blog-read-meta",
                                    span { class: "eq-blog-meta-item", "AgonTrade Research Team" }
                                    if !post.date.is_empty() {
                                        time { class: "eq-blog-meta-item", datetime: "{post.date}", "{post.date}" }
                                    }
                                    if post.read_time > 0 {
                                        span { class: "eq-blog-meta-item eq-blog-meta-item--accent",
                                            {format!("{} {}", post.read_time, t(language, "blog.min_read"))}
                                        }
                                    }
                                }
                            }

                            // The same motif the post carries in the index, so
                            // arriving from a card confirms you opened the one
                            // you clicked.
                            div { class: "eq-blog-read-media",
                                PostCover {
                                    slug: post.slug.clone(),
                                    title: post.title.clone(),
                                    image_url: post.image_url.clone(),
                                }
                            }

                            div { class: "blog-content eq-blog-article",
                                dangerous_inner_html: "{post.content}"
                            }
                        }

                        if !related.is_empty() {
                            section { class: "eq-blog-related", aria_labelledby: "eq-blog-related-title",
                                h2 { id: "eq-blog-related-title", class: "eq-blog-section-title",
                                    { t(language, "blog.section.title") }
                                }
                                div { class: "eq-blog-related-grid",
                                    for other in related.iter() {
                                        article { key: "{other.slug}", class: "eq-blog-post-card",
                                            PostCover {
                                                slug: other.slug.clone(),
                                                title: other.title.clone(),
                                                image_url: other.image_url.clone(),
                                            }
                                            div { class: "eq-blog-post-text",
                                                if !other.tags.is_empty() {
                                                    ul { class: "eq-blog-tag-row",
                                                        for tag in other.tags.iter().take(1) {
                                                            li { key: "{tag}", class: "eq-blog-tag", "{tag}" }
                                                        }
                                                    }
                                                }
                                                h3 { class: "eq-blog-post-title",
                                                    a { class: "eq-blog-cover-link",
                                                        href: other.path(),
                                                        "{other.title}"
                                                    }
                                                }
                                                p { class: "eq-blog-post-copy", "{other.excerpt}" }
                                            }
                                            div { class: "eq-blog-meta eq-blog-post-footer",
                                                span { class: "eq-blog-meta-item eq-blog-meta-item--accent",
                                                    if other.read_time > 0 {
                                                        {format!("{} {}", other.read_time, t(language, "blog.min_read"))}
                                                    } else {
                                                        {t(language, "blog.feature.fresh")}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        NewsletterSignup { language }
                    },
                    None if !*fetched.read() => rsx! {
                        div { class: "eq-blog-missing", aria_busy: "true" }
                    },
                    None => rsx! {
                        // A missing article is a dead end unless it offers the
                        // way out, so the recovery link is the loudest thing here.
                        div { class: "eq-blog-missing",
                            h1 { class: "eq-blog-lead-title", { t(language, "blog.not_found.title") } }
                            p { class: "eq-blog-lead-copy", { t(language, "blog.not_found.copy") } }
                            a { class: "btn btn-primary-custom", href: format!("/{}/{}", language.as_path(), kind.seg()),
                                { t(language, "blog.back") }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct NewsletterSubscribeResponse {
    message: String,
}

/// A shared CTA so the index and every article offer the same direct path to
/// the research newsletter. The endpoint is public and sends its own welcome
/// email, making this a real signup rather than a decorative button.
#[component]
fn NewsletterSignup(language: Language) -> Element {
    let mut email = use_signal(String::new);
    let mut status = use_signal(|| Option::<String>::None);
    let mut pending = use_signal(|| false);

    let subscribe = move |event: FormEvent| {
        // The form submits for real now, so the browser's own navigation has
        // to be called off before anything else happens.
        event.prevent_default();
        let address = email.read().trim().to_string();
        if !address.contains('@') {
            status.set(Some(
                "Enter a valid email address to subscribe.".to_string(),
            ));
            return;
        }

        pending.set(true);
        status.set(None);

        #[cfg(target_arch = "wasm32")]
        {
            to_owned![pending, status];
            spawn_local(async move {
                let body = serde_json::json!({ "email": address }).to_string();
                let result = grpc_json::<NewsletterSubscribeResponse>(
                    "POST",
                    "/api/newsletter/subscribe",
                    Some(body),
                )
                .await;
                pending.set(false);
                status.set(Some(match result {
                    Ok(response) => response.message,
                    Err(error) => error,
                }));
            });
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            pending.set(false);
            status.set(Some(
                "Subscribe after the page loads in your browser.".to_string(),
            ));
        }
    };

    rsx! {
        section { class: "eq-blog-newsletter", aria_labelledby: "eq-blog-newsletter-title",
            div { class: "eq-blog-newsletter-copyblock",
                h2 { id: "eq-blog-newsletter-title", class: "eq-blog-newsletter-title",
                    { t(language, "blog.newsletter.title") }
                }
                p { class: "eq-blog-newsletter-copy", { t(language, "blog.newsletter.copy") } }
            }
            div { class: "eq-blog-newsletter-action",
                // A real `form`, so Enter submits — the field looked submittable
                // and was not, which is the kind of dead end a visitor reads as
                // the product being broken rather than the form being wrong.
                form {
                    class: "eq-blog-newsletter-form",
                    onsubmit: subscribe,
                    // The placeholder was carrying the label, which disappears
                    // the moment the field has a value and is never announced
                    // as a name. The label is now real and visually hidden.
                    label { class: "eq-sr-only", r#for: "eq-blog-newsletter-email",
                        { t(language, "blog.newsletter.placeholder") }
                    }
                    input {
                        id: "eq-blog-newsletter-email",
                        name: "email",
                        r#type: "email",
                        autocomplete: "email",
                        value: "{email}",
                        placeholder: t(language, "blog.newsletter.placeholder"),
                        class: "eq-blog-input",
                        oninput: move |event| email.set(event.value()),
                    }
                    button {
                        r#type: "submit",
                        class: "btn btn-primary-custom eq-blog-newsletter-submit",
                        disabled: *pending.read(),
                        if *pending.read() {
                            { t(language, "blog.newsletter.pending") }
                        } else {
                            { t(language, "blog.newsletter.cta") }
                        }
                    }
                }
                // Announced when it arrives: the result of a submit is the one
                // thing on this page a screen-reader user cannot see happen.
                div { class: "eq-blog-newsletter-status", role: "status", aria_live: "polite",
                    if let Some(message) = status.read().clone() {
                        p { class: "eq-blog-newsletter-message", "{message}" }
                    }
                }
            }
        }
    }
}

pub use crate::seo::PostKind;

/// A post at least this many words long is long-form and lives under `/blog/`.
pub const LONG_FORM_WORDS: usize = 1200;

/// Words of visible text in an HTML body.
fn visible_words(html: &str) -> usize {
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.split_whitespace().count()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BlogPost {
    pub title: String,
    pub excerpt: String,
    pub slug: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub updated_date: String,
    #[serde(default)]
    pub read_time: i32,
    #[serde(default)]
    pub tags: Vec<String>,
    pub image_url: Option<String>,
    pub content: String,
    #[serde(default)]
    pub published: bool,
}

impl BlogPost {
    pub fn kind(&self) -> PostKind {
        if visible_words(&self.content) >= LONG_FORM_WORDS {
            PostKind::Blog
        } else {
            PostKind::Answers
        }
    }

    /// Site-relative path of this post, in the default (English) locale where
    /// articles live.
    pub fn path(&self) -> String {
        format!("/{}/{}/{}", Language::EnUs.as_path(), self.kind().seg(), self.slug)
    }
}

/// The posts of one section, in catalogue order.
pub fn posts_of(posts: Vec<BlogPost>, kind: PostKind) -> Vec<BlogPost> {
    posts.into_iter().filter(|post| post.kind() == kind).collect()
}

pub fn get_blog_posts() -> Vec<BlogPost> {
    #[cfg(all(feature = "ssg", not(target_arch = "wasm32")))]
    {
        if let Ok(posts) = fetch_blog_posts_ssg() {
            return posts;
        }
        let mut posts = default_blog_posts();
        posts.extend(prerendered_answers());
        return posts;
    }
    #[cfg(not(all(feature = "ssg", not(target_arch = "wasm32"))))]
    default_blog_posts()
}

/// Articles with a prerendered page that stay out of the browser bundle, to
/// keep its download small. See `blog_answers`.
#[cfg(all(feature = "ssg", not(target_arch = "wasm32")))]
fn prerendered_answers() -> impl Iterator<Item = BlogPost> {
    super::blog_answers::ANSWERS
        .iter()
        .map(|(slug, title, excerpt, tags, date, content)| BlogPost {
            title: (*title).to_string(),
            excerpt: (*excerpt).to_string(),
            slug: (*slug).to_string(),
            date: (*date).to_string(),
            updated_date: super::blog_answers::UPDATED.to_string(),
            read_time: estimate_read_time(content),
            tags: tags.iter().map(|tag| (*tag).to_string()).collect(),
            image_url: None,
            content: (*content).to_string(),
            published: true,
        })
}

/// The compiled-in catalogue.
///
/// This is the fallback: it ships in the bundle and is what renders when the
/// API is unreachable, and what the SSG uses when `BLOG_API_URL` is unset. In
/// production the posts come from the database, which carries a real
/// `created_at` per post.
///
/// The date below is the day the first twelve of these entered the repository
/// (`git log --diff-filter=A` on `marketing/blog-posts/`), which is the only
/// publication fact about them that can be verified from the source. They
/// share it because they were in fact published together; the per-post dates
/// live in the database.
const CATALOGUE_PUBLISHED: &str = "2026-08-07";

fn default_blog_posts() -> Vec<BlogPost> {
    let posts: &[(&str, &str, &str, &[&str], &str)] = &[
        ("3-5-million-crypto-backtests", "We Tested 3.5 Million Crypto Strategies. Here Is What Actually Survived", "Our GPU search found impressive backtests—and a locked holdout showed why most of them were noise.", &["Quantitative Trading", "Backtesting"], include_str!("../../../../marketing/blog-posts/3-5-million-crypto-backtests.html")),
        ("locked-holdout-backtesting", "The Biggest Backtesting Mistake: Looking at Your Holdout Twice", "Why a test period becomes unreliable the moment it influences strategy selection.", &["Backtesting", "Overfitting"], include_str!("../../../../marketing/blog-posts/locked-holdout-backtesting.html")),
        ("deflated-sharpe-ratio", "Deflated Sharpe Ratio: Why a Great Backtest Score Can Mean Nothing", "A practical explanation of multiple testing and the statistic that discounts lucky winners.", &["Quantitative Trading", "Statistics"], include_str!("../../../../marketing/blog-posts/deflated-sharpe-ratio.html")),
        ("why-crypto-indicators-fail", "Why Most Crypto Trading Indicators Do Not Survive Honest Testing", "What our locked-holdout research found about RSI, MACD, Bollinger Bands, and price-derived signals.", &["Trading Strategies", "Research"], include_str!("../../../../marketing/blog-posts/why-crypto-indicators-fail.html")),
        ("overfitting-algorithmic-trading", "7 Signs Your Trading Strategy Is Overfit (and How to Test for Each)", "The seven warning signs that a backtest learned its sample instead of the market, and the test that exposes each one.", &["Algorithmic Trading", "Overfitting"], include_str!("../../../../marketing/blog-posts/overfitting-algorithmic-trading.html")),
        ("funding-rates-explained", "Crypto Funding Rates Explained: How They Work and How to Read Them", "What funding rates are, how to normalise and compare them across exchanges, what extremes can tell you, and what funding arbitrage really costs.", &["Perpetual Futures", "Market Structure"], include_str!("../../../../marketing/blog-posts/funding-rates-explained.html")),
        ("walk-forward-optimization-explained", "How to Run a Walk-Forward Test on a Trading Strategy (Step by Step)", "Seven steps to a walk-forward test that trains only on the past, reports every fold, and keeps a final holdout.", &["Backtesting", "Quantitative Trading"], include_str!("../../../../marketing/blog-posts/walk-forward-optimization-explained.html")),
        ("monte-carlo-backtesting", "Monte Carlo Backtesting: What It Can and Cannot Validate (Step by Step)", "How to use trade reshuffling, bootstrap resampling and execution noise to size drawdown risk, and why none of them replaces unseen data.", &["Backtesting", "Statistics"], include_str!("../../../../marketing/blog-posts/monte-carlo-backtesting.html")),
        ("order-flow-imbalance-explained", "Order Flow Imbalance Explained: Reading Aggressive Crypto Trading", "What OFI measures, why it differs from a price indicator, and why a feature is not automatically a trade.", &["Market Structure", "Order Flow"], include_str!("../../../../marketing/blog-posts/order-flow-imbalance-explained.html")),
        ("risk-management-beats-prediction", "Why Risk Management Beats Prediction in Crypto Trading", "An older 18-coin study reduced drawdowns, but a replay of the live rule showed clear limits.", &["Risk Management", "Drawdown"], include_str!("../../../../marketing/blog-posts/risk-management-beats-prediction.html")),
        ("drawdown-more-important-than-win-rate", "Why Drawdown Matters More Than Win Rate", "A strategy can win often and still be uninvestable. Here is what to measure instead.", &["Risk Management", "Trading Psychology"], include_str!("../../../../marketing/blog-posts/drawdown-more-important-than-win-rate.html")),
        ("crypto-market-regimes", "Why Crypto Market Regimes Matter More Than Entry Signals", "Research across bull, bear, and range conditions shows where strategies are defensive—and where they fail.", &["Market Regimes", "Research"], include_str!("../../../../marketing/blog-posts/crypto-market-regimes.html")),
        ("grid-bots-bear-market-tool", "Grid Bots Are a Range and Bear-Market Tool, Not a Bull-Market Engine", "What a cross-regime test says about grid trading’s upside trade-off and drawdown behavior.", &["Grid Trading", "Market Regimes"], include_str!("../../../../marketing/blog-posts/grid-bots-bear-market-tool.html")),
        ("trend-following-crash-insurance", "Trend Following Is Crash Insurance, Not a Free Source of Alpha", "The real trade-off behind Donchian breakouts: smaller bear losses in exchange for bull lag and range whipsaws.", &["Trend Following", "Risk Management"], include_str!("../../../../marketing/blog-posts/trend-following-crash-insurance.html")),
    ];
    posts
        .iter()
        .map(|(slug, title, excerpt, tags, content)| BlogPost {
            title: (*title).to_string(),
            excerpt: (*excerpt).to_string(),
            slug: (*slug).to_string(),
            date: CATALOGUE_PUBLISHED.to_string(),
            updated_date: String::new(),
            read_time: estimate_read_time(content),
            tags: tags.iter().map(|tag| (*tag).to_string()).collect(),
            image_url: None,
            content: (*content).to_string(),
            published: true,
        })
        .collect()
}

fn find_post_by_slug(posts: &[BlogPost], slug: &str) -> Option<BlogPost> {
    posts.iter().find(|post| post.slug == slug).cloned()
}

/// The API's shape, which is not the page's shape — see `BlogPost::from_backend`.
#[derive(Clone, Debug, Deserialize)]
struct BackendBlogPost {
    pub title: String,
    pub excerpt: String,
    pub slug: String,
    pub image_url: Option<String>,
    pub content: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub published: bool,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

impl BlogPost {
    /// The one place the API's shape is translated into the page's shape.
    /// Both callers go through it; when they each had their own copy, only one
    /// of them was correct.
    fn from_backend(post: BackendBlogPost) -> Self {
        let read_time = estimate_read_time(&post.content);
        BlogPost {
            title: post.title,
            excerpt: post.excerpt,
            slug: post.slug,
            date: format_post_date(post.created_at.as_deref()),
            updated_date: format_post_date(post.updated_at.as_deref()),
            read_time,
            tags: post.tags,
            image_url: post.image_url,
            content: post.content,
            published: post.published,
        }
    }
}

#[cfg(all(feature = "ssg", not(target_arch = "wasm32")))]
fn fetch_blog_posts_ssg() -> Result<Vec<BlogPost>, String> {
    let base = std::env::var("BLOG_API_URL")
        .or_else(|_| std::env::var("SSG_BLOG_API_URL"))
        .map_err(|_| "Missing BLOG_API_URL".to_string())?;
    let url = format!("{}/api/blog/posts", base.trim_end_matches('/'));
    let response = reqwest::blocking::get(&url).map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Failed to fetch blog posts: {}", response.status()));
    }
    let backend_posts: Vec<BackendBlogPost> = response.json().map_err(|e| e.to_string())?;
    Ok(backend_posts
        .into_iter()
        .filter(|post| post.published)
        .map(BlogPost::from_backend)
        .collect())
}

fn format_post_date(raw: Option<&str>) -> String {
    let raw = match raw {
        Some(value) => value.trim(),
        None => return String::new(),
    };
    if raw.is_empty() {
        return String::new();
    }
    if let Some((date, _)) = raw.split_once('T') {
        return date.to_string();
    }
    raw.to_string()
}

fn estimate_read_time(content: &str) -> i32 {
    let words = content.split_whitespace().count() as i32;
    let minutes = (words + 199) / 200;
    minutes.max(1)
}

/// The browser's copy of the catalogue.
///
/// This used to deserialize the API response straight into `Vec<BlogPost>`.
/// The two shapes are not the same: the backend sends `created_at` and
/// `updated_at` and no read time, while `BlogPost` wants `date`,
/// `updated_date` and `read_time` — all three `#[serde(default)]`, so the
/// mismatch never produced an error, it just silently dropped every value.
/// The result was that the prerendered HTML carried real dates and read
/// times, and hydration then replaced them with "Recent" and "Fresh drop" on
/// every card. The SSG path (`fetch_blog_posts_ssg`) always did this mapping;
/// this is the same conversion, on the same struct, for the browser.
#[cfg(target_arch = "wasm32")]
async fn fetch_blog_posts() -> Result<Vec<BlogPost>, String> {
    let backend_posts: Vec<BackendBlogPost> =
        grpc_json("GET", "/api/blog/posts", None).await?;
    Ok(backend_posts
        .into_iter()
        .filter(|post| post.published)
        .map(BlogPost::from_backend)
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_blog_posts() -> Result<Vec<BlogPost>, String> {
    Err("Blog fetch only supported in web build.".into())
}
