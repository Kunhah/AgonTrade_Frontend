#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use std::collections::BTreeSet;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

use crate::{
    i18n::{t, Language},
    seo::{apply_seo, blog_post_seo, blog_seo},
};

const BLOG_CSS: &str = r#"
    .eq-blog-shell {
        position: relative;
    }

    .eq-blog-shell::before {
        content: '';
        position: absolute;
        inset: 0;
        background:
            radial-gradient(circle at top right, rgba(0, 182, 133, 0.12), transparent 28%),
            radial-gradient(circle at 15% 15%, rgba(255,255,255,0.06), transparent 22%);
        pointer-events: none;
        opacity: 0.9;
    }

    .eq-blog-shell::after {
        content: '';
        position: absolute;
        inset: 2rem 0 auto;
        height: 1px;
        background: linear-gradient(90deg, transparent, rgba(0, 182, 133, 0.35), transparent);
        pointer-events: none;
    }

    .eq-blog-grid {
        position: relative;
        z-index: 1;
    }

    .eq-blog-hero {
        display: grid;
        grid-template-columns: minmax(0, 1.35fr) minmax(280px, 0.65fr);
        gap: 1.4rem;
        align-items: stretch;
        margin-bottom: 1.25rem;
    }

    .eq-blog-panel {
        position: relative;
        overflow: hidden;
        border: 1px solid var(--glass-border);
        border-radius: 22px;
        background: linear-gradient(180deg, rgba(255,255,255,0.04), rgba(255,255,255,0.02));
        box-shadow: 0 18px 48px rgba(0, 0, 0, 0.24);
    }

    .eq-blog-panel.hero-main {
        padding: 2.4rem;
    }

    .eq-blog-panel.hero-side {
        padding: 1.4rem;
        display: flex;
        flex-direction: column;
        justify-content: space-between;
        gap: 1.25rem;
    }

    .eq-blog-kicker {
        display: inline-flex;
        align-items: center;
        gap: 0.45rem;
        color: var(--accent-green);
        background: rgba(0, 182, 133, 0.08);
        border: 1px solid rgba(0, 182, 133, 0.24);
        padding: 0.42rem 0.85rem;
        border-radius: 999px;
        font-size: 0.74rem;
        font-weight: 700;
        letter-spacing: 0.08em;
        text-transform: uppercase;
    }

    .eq-blog-title {
        color: var(--text-light);
        font-size: clamp(2.6rem, 4vw, 4.4rem);
        font-weight: 800;
        line-height: 0.98;
        letter-spacing: -0.045em;
        max-width: 11ch;
        margin: 1rem 0 1rem;
    }

    .eq-blog-copy {
        color: var(--text-muted);
        font-size: 1.04rem;
        line-height: 1.72;
        max-width: 42rem;
        margin: 0 0 1.4rem;
    }

    .eq-blog-pill-row {
        display: flex;
        flex-wrap: wrap;
        gap: 0.7rem;
    }

    .eq-blog-pill {
        display: inline-flex;
        align-items: center;
        gap: 0.45rem;
        color: var(--text-light);
        background: rgba(255,255,255,0.04);
        border: 1px solid var(--glass-border);
        border-radius: 12px;
        padding: 0.62rem 0.9rem;
        font-size: 0.88rem;
    }

    .eq-blog-side-label {
        color: rgba(255,255,255,0.65);
        font-size: 0.72rem;
        font-weight: 700;
        letter-spacing: 0.14em;
        text-transform: uppercase;
    }

    .eq-blog-side-title {
        color: var(--text-light);
        font-size: 1.25rem;
        font-weight: 700;
        line-height: 1.2;
        margin-top: 0.4rem;
    }

    .eq-blog-side-copy {
        color: var(--text-muted);
        line-height: 1.65;
        margin-top: 0.6rem;
    }

    .eq-blog-metrics {
        display: grid;
        grid-template-columns: repeat(3, minmax(0, 1fr));
        gap: 0.9rem;
        margin-bottom: 1.5rem;
    }

    .eq-blog-metric {
        border: 1px solid var(--glass-border);
        border-radius: 16px;
        padding: 1rem 1.05rem;
        background: rgba(255,255,255,0.03);
    }

    .eq-blog-metric-value {
        color: var(--text-light);
        font-family: "IBM Plex Mono", monospace;
        font-size: 1.35rem;
        font-weight: 700;
        letter-spacing: -0.04em;
    }

    .eq-blog-metric-label {
        color: rgba(255,255,255,0.62);
        font-size: 0.7rem;
        font-weight: 700;
        text-transform: uppercase;
        letter-spacing: 0.12em;
        margin-top: 0.22rem;
    }

    .eq-blog-feature {
        display: grid;
        grid-template-columns: minmax(220px, 0.46fr) minmax(0, 1fr) minmax(260px, 0.8fr);
        gap: 1.4rem;
        margin-bottom: 1.75rem;
        padding: 1.5rem;
    }

    .eq-blog-feature-rail {
        border-right: 1px solid rgba(255,255,255,0.08);
        padding-right: 1.2rem;
    }

    .eq-blog-feature-rail-item + .eq-blog-feature-rail-item {
        margin-top: 1.15rem;
    }

    .eq-blog-feature-rail-label {
        color: rgba(255,255,255,0.55);
        font-size: 0.68rem;
        font-weight: 700;
        text-transform: uppercase;
        letter-spacing: 0.12em;
    }

    .eq-blog-feature-rail-value {
        color: var(--text-light);
        font-size: 1rem;
        line-height: 1.45;
        margin-top: 0.3rem;
    }

    .eq-blog-feature-body {
        padding-right: 0.3rem;
    }

    .eq-blog-feature-badge {
        display: inline-flex;
        align-items: center;
        gap: 0.4rem;
        color: var(--primary-dark);
        background: var(--accent-green);
        border-radius: 999px;
        padding: 0.4rem 0.8rem;
        font-size: 0.78rem;
        font-weight: 800;
        letter-spacing: 0.06em;
        text-transform: uppercase;
    }

    .eq-blog-feature-title {
        color: var(--text-light);
        font-size: clamp(1.75rem, 2.4vw, 2.7rem);
        font-weight: 800;
        line-height: 1.06;
        letter-spacing: -0.04em;
        margin: 1rem 0 0.8rem;
    }

    .eq-blog-feature-copy {
        color: var(--text-muted);
        line-height: 1.7;
        margin: 0 0 1.2rem;
    }

    .eq-blog-feature-meta {
        display: flex;
        flex-wrap: wrap;
        gap: 0.9rem;
        color: rgba(255,255,255,0.72);
        font-size: 0.9rem;
    }

    .eq-blog-feature-visual {
        min-height: 280px;
        border-radius: 18px;
        overflow: hidden;
        border: 1px solid var(--glass-border);
        background: linear-gradient(135deg, rgba(0, 182, 133, 0.22), rgba(7, 14, 30, 0.55));
    }

    .eq-blog-feature-visual img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        display: block;
    }

    .eq-blog-section-head {
        display: flex;
        align-items: end;
        justify-content: space-between;
        gap: 1rem;
        margin-bottom: 1.15rem;
    }

    .eq-blog-section-kicker {
        color: rgba(255,255,255,0.58);
        font-size: 0.72rem;
        font-weight: 700;
        text-transform: uppercase;
        letter-spacing: 0.14em;
    }

    .eq-blog-section-title {
        color: var(--text-light);
        font-size: 1.9rem;
        font-weight: 800;
        letter-spacing: -0.03em;
        margin-top: 0.3rem;
    }

    .eq-blog-section-copy {
        color: var(--text-muted);
        max-width: 34rem;
        line-height: 1.65;
    }

    .eq-blog-post-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
        gap: 1rem;
    }

    .eq-blog-post-card {
        display: flex;
        flex-direction: column;
        height: 100%;
        padding: 1rem;
        border-radius: 18px;
        border: 1px solid var(--glass-border);
        background: linear-gradient(180deg, rgba(255,255,255,0.035), rgba(255,255,255,0.02));
        transition: transform 160ms ease, border-color 160ms ease, box-shadow 160ms ease;
    }

    .eq-blog-post-card:hover {
        transform: translateY(-3px);
        border-color: rgba(0, 182, 133, 0.28);
        box-shadow: 0 16px 36px rgba(0, 0, 0, 0.22);
    }

    .eq-blog-post-visual {
        width: 100%;
        height: 200px;
        border-radius: 14px;
        overflow: hidden;
        border: 1px solid var(--glass-border);
        background: linear-gradient(135deg, rgba(0, 182, 133, 0.22), rgba(7, 14, 30, 0.55));
        margin-bottom: 1rem;
    }

    .eq-blog-post-visual img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        display: block;
    }

    .eq-blog-post-meta {
        display: flex;
        justify-content: space-between;
        gap: 0.8rem;
        align-items: flex-start;
        margin-bottom: 0.8rem;
    }

    .eq-blog-tag-row {
        display: flex;
        flex-wrap: wrap;
        gap: 0.45rem;
    }

    .eq-blog-tag {
        color: var(--accent-green);
        background: rgba(0, 182, 133, 0.1);
        border: 1px solid rgba(0, 182, 133, 0.28);
        border-radius: 999px;
        padding: 0.25rem 0.62rem;
        font-size: 0.76rem;
        font-weight: 600;
    }

    .eq-blog-post-date {
        color: rgba(255,255,255,0.56);
        font-size: 0.78rem;
        letter-spacing: 0.05em;
        text-transform: uppercase;
        white-space: nowrap;
    }

    .eq-blog-post-title {
        color: var(--text-light);
        font-size: 1.18rem;
        font-weight: 700;
        line-height: 1.3;
        margin-bottom: 0.55rem;
    }

    .eq-blog-post-copy {
        color: var(--text-muted);
        line-height: 1.65;
        flex: 1;
        margin-bottom: 1rem;
    }

    .eq-blog-post-footer {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 0.8rem;
        margin-top: auto;
    }

    .eq-blog-post-read {
        color: var(--accent-green);
        font-size: 0.85rem;
        font-weight: 600;
    }

    .eq-blog-link {
        color: var(--accent-green);
        text-decoration: none;
        font-weight: 700;
        display: inline-flex;
        align-items: center;
        gap: 0.4rem;
    }

    .eq-blog-newsletter {
        margin-top: 3.5rem;
        padding: 1.35rem;
    }

    .eq-blog-newsletter-grid {
        display: grid;
        grid-template-columns: minmax(0, 1fr) minmax(250px, 0.7fr);
        gap: 1rem;
        align-items: center;
    }

    .eq-blog-newsletter-copy {
        color: var(--text-muted);
        line-height: 1.7;
        max-width: 34rem;
        margin-top: 0.6rem;
    }

    .eq-blog-newsletter-form {
        display: flex;
        gap: 0.75rem;
        flex-wrap: wrap;
        justify-content: flex-end;
    }

    .eq-blog-input {
        flex: 1;
        min-width: 220px;
        padding: 0.9rem 1rem;
        border-radius: 12px;
        border: 1px solid var(--glass-border);
        background: rgba(255,255,255,0.04);
        color: var(--text-light);
    }

    .eq-blog-article {
        padding: 2rem;
        max-width: 960px;
        margin: 0 auto;
    }

    .eq-blog-article-meta {
        display: flex;
        flex-wrap: wrap;
        gap: 0.8rem;
        color: var(--text-muted);
        font-size: 0.92rem;
        margin: 1rem 0 1.5rem;
    }

    @media (max-width: 980px) {
        .eq-blog-hero,
        .eq-blog-feature,
        .eq-blog-newsletter-grid {
            grid-template-columns: 1fr;
        }

        .eq-blog-feature-rail {
            border-right: none;
            border-bottom: 1px solid rgba(255,255,255,0.08);
            padding-right: 0;
            padding-bottom: 1rem;
        }
    }

    @media (max-width: 720px) {
        .eq-blog-panel.hero-main,
        .eq-blog-feature,
        .eq-blog-article {
            padding: 1.3rem;
        }

        .eq-blog-metrics {
            grid-template-columns: 1fr;
        }

        .eq-blog-section-head,
        .eq-blog-post-meta,
        .eq-blog-post-footer {
            flex-direction: column;
            align-items: flex-start;
        }
    }
"#;

#[component]
pub fn BlogPage(lang: Language) -> Element {
    let language = lang;
    let blog_posts = use_signal(|| get_blog_posts());

    let seo_content = blog_seo(language);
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
                        blog_posts.set(posts);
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
        let featured_date = if post.date.is_empty() {
            t(language, "blog.date_recent").to_string()
        } else {
            post.date.clone()
        };
        let featured_read = if post.read_time > 0 {
            format!("• {} {}", post.read_time, t(language, "blog.min_read"))
        } else {
            "".to_string()
        };
        (post, featured_date, featured_read)
    });

    rsx! {
        div { class: "gradient-bg eq-blog-shell",
            style: "position: relative; overflow: hidden; padding: 6.5rem 0 5rem;",
            style { {BLOG_CSS} }
            div { class: "container",
                div { class: "eq-blog-grid",
                    div { class: "eq-blog-hero",
                        div { class: "eq-blog-panel hero-main",
                            span { class: "eq-blog-kicker",
                                i { class: "fa fa-line-chart" }
                                { t(language, "blog.insights_kicker") }
                            }
                            h1 { class: "eq-blog-title", { t(language, "blog.title") } }
                            p { class: "eq-blog-copy", { t(language, "blog.subtitle") } }
                            div { class: "eq-blog-pill-row",
                                span { class: "eq-blog-pill",
                                    i { class: "fa fa-rocket", style: "color: var(--accent-green);" }
                                    { t(language, "blog.pill.automation") }
                                }
                                span { class: "eq-blog-pill",
                                    i { class: "fa fa-shield", style: "color: var(--accent-green);" }
                                    { t(language, "blog.pill.risk") }
                                }
                                span { class: "eq-blog-pill",
                                    i { class: "fa fa-area-chart", style: "color: var(--accent-green);" }
                                    { t(language, "blog.pill.field_notes") }
                                }
                            }
                        }
                        div { class: "eq-blog-panel hero-side",
                            div {
                                div { class: "eq-blog-side-label", { t(language, "blog.side.editorial_label") } }
                                div { class: "eq-blog-side-title", { t(language, "blog.side.editorial_title") } }
                                p { class: "eq-blog-side-copy",
                                    { t(language, "blog.side.editorial_copy") }
                                }
                            }
                            div {
                                div { class: "eq-blog-side-label", { t(language, "blog.side.next_label") } }
                                div { class: "eq-blog-side-title", { t(language, "blog.side.next_title") } }
                                p { class: "eq-blog-side-copy",
                                    { t(language, "blog.side.next_copy") }
                                }
                            }
                            a {
                                href: format!("/{}/blog/advanced-trading-strategies", language.as_path()),
                                class: "btn-primary",
                                style: "padding: 0.8rem 1.1rem; border-radius: 12px; align-self: flex-start;",
                                { t(language, "blog.post.read_more") }
                            }
                        }
                    }

                    div { class: "eq-blog-metrics",
                        div { class: "eq-blog-metric",
                            div { class: "eq-blog-metric-value", "{total_posts}" }
                            div { class: "eq-blog-metric-label", { t(language, "blog.metric.published") } }
                        }
                        div { class: "eq-blog-metric",
                            div { class: "eq-blog-metric-value", "{unique_tags}" }
                            div { class: "eq-blog-metric-label", { t(language, "blog.metric.tracks") } }
                        }
                        div { class: "eq-blog-metric",
                            div { class: "eq-blog-metric-value", { t(language, "blog.metric.cadence_value") } }
                            div { class: "eq-blog-metric-label", { t(language, "blog.metric.cadence_label") } }
                        }
                    }

                    div { class: "eq-blog-panel eq-blog-feature",
                        if let Some((post, featured_date, featured_read)) = featured_snapshot.clone() {
                            div { class: "eq-blog-feature-rail",
                                div { class: "eq-blog-feature-rail-item",
                                    div { class: "eq-blog-feature-rail-label", { t(language, "blog.feature.lead_label") } }
                                    div { class: "eq-blog-feature-rail-value", { t(language, "blog.feature.lead_value") } }
                                }
                                div { class: "eq-blog-feature-rail-item",
                                    div { class: "eq-blog-feature-rail-label", { t(language, "blog.feature.date_label") } }
                                    div { class: "eq-blog-feature-rail-value", "{featured_date}" }
                                }
                                div { class: "eq-blog-feature-rail-item",
                                    div { class: "eq-blog-feature-rail-label", { t(language, "blog.feature.read_label") } }
                                    div { class: "eq-blog-feature-rail-value",
                                        if post.read_time > 0 { {format!("{} {}", post.read_time, t(language, "blog.min"))} } else { {t(language, "blog.feature.fresh")} }
                                    }
                                }
                                if !post.tags.is_empty() {
                                    div { class: "eq-blog-feature-rail-item",
                                        div { class: "eq-blog-feature-rail-label", { t(language, "blog.feature.themes_label") } }
                                        div { class: "eq-blog-tag-row",
                                            for tag in post.tags.iter().take(3) {
                                                span { class: "eq-blog-tag", "{tag}" }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "eq-blog-feature-body",
                                span { class: "eq-blog-feature-badge",
                                    i { class: "fa fa-star" }
                                    { t(language, "blog.featured.badge") }
                                }
                                h2 { class: "eq-blog-feature-title", "{post.title}" }
                                p { class: "eq-blog-feature-copy", "{post.excerpt}" }
                                div { class: "eq-blog-feature-meta",
                                    span { "{featured_date}" }
                                    if !featured_read.is_empty() {
                                        span { style: "color: var(--accent-green);", "{featured_read}" }
                                    }
                                }
                                div { style: "margin-top: 1.25rem; display: flex; gap: 0.75rem; flex-wrap: wrap;",
                                    a {
                                        href: format!("/{}/blog/{}", language.as_path(), post.slug),
                                        class: "btn-primary",
                                        style: "padding: 0.75rem 1.2rem; border-radius: 12px;",
                                        { t(language, "blog.featured.cta") }
                                    }
                                    a {
                                        href: format!("/{}/blog/{}", language.as_path(), post.slug),
                                        class: "eq-blog-link",
                                        { t(language, "blog.feature.see_notes") }
                                        i { class: "fa fa-arrow-right" }
                                    }
                                }
                            }
                            div { class: "eq-blog-feature-visual",
                                if let Some(image) = post.image_url.clone() {
                                    img { src: "{image}", alt: "{post.title}" }
                                }
                            }
                        } else {
                            div { class: "eq-blog-feature-rail",
                                div { class: "eq-blog-feature-rail-item",
                                    div { class: "eq-blog-feature-rail-label", { t(language, "blog.feature.lead_label") } }
                                    div { class: "eq-blog-feature-rail-value", { t(language, "blog.feature.fallback_title") } }
                                }
                            }
                            div { class: "eq-blog-feature-body",
                                span { class: "eq-blog-feature-badge",
                                    i { class: "fa fa-star" }
                                    { t(language, "blog.featured.badge") }
                                }
                                h2 { class: "eq-blog-feature-title", { t(language, "blog.feature.fallback_title") } }
                                p { class: "eq-blog-feature-copy",
                                    { t(language, "blog.feature.fallback_copy") }
                                }
                            }
                            div { class: "eq-blog-feature-visual" }
                        }
                    }

                    div { class: "eq-blog-section-head",
                        div {
                            div { class: "eq-blog-section-kicker", { t(language, "blog.section.kicker") } }
                            div { class: "eq-blog-section-title", { t(language, "blog.section.title") } }
                        }
                        p { class: "eq-blog-section-copy",
                            { t(language, "blog.section.copy") }
                        }
                    }

                    div { class: "eq-blog-post-grid",
                        {blog_posts.read().iter().map(|post| {
                            let date_label = if post.date.is_empty() {
                                t(language, "blog.date_recent").to_string()
                            } else {
                                post.date.clone()
                            };
                            let read_label = if post.read_time > 0 {
                                format!("{} {}", post.read_time, t(language, "blog.min_read"))
                            } else {
                                t(language, "blog.feature.fresh").to_string()
                            };
                            rsx!(
                                article { class: "eq-blog-post-card",
                                    div { class: "eq-blog-post-visual",
                                        if let Some(image) = post.image_url.clone() {
                                            img { src: "{image}", alt: "{post.title}" }
                                        }
                                    }
                                    div { class: "eq-blog-post-meta",
                                        div { class: "eq-blog-tag-row",
                                            for tag in post.tags.iter().take(2) {
                                                span { class: "eq-blog-tag", "{tag}" }
                                            }
                                        }
                                        div { class: "eq-blog-post-date", "{date_label}" }
                                    }
                                    h3 { class: "eq-blog-post-title", "{post.title}" }
                                    p { class: "eq-blog-post-copy", "{post.excerpt}" }
                                    div { class: "eq-blog-post-footer",
                                        div { class: "eq-blog-post-read", "{read_label}" }
                                        a {
                                            href: format!("/{}/blog/{}", language.as_path(), post.slug),
                                            class: "eq-blog-link",
                                            { t(language, "blog.post.read_more") }
                                            i { class: "fa fa-arrow-right" }
                                        }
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
}

#[component]
pub fn BlogPostPage(lang: Language, slug: String) -> Element {
    let language = lang;
    let post = use_signal(|| find_post_by_slug(&get_blog_posts(), &slug));
    let post_value = post.read().clone();
    let seo_content = post_value
        .as_ref()
        .map(|post| {
            blog_post_seo(
                language,
                &post.slug,
                &post.title,
                &post.excerpt,
                post.image_url.as_deref(),
            )
        })
        .unwrap_or_else(|| blog_seo(language));
    use_effect(move || {
        apply_seo(&seo_content);
    });

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![post, slug];
            move || {
                let slug = slug.clone();
                spawn_local(async move {
                    if let Ok(posts) = fetch_blog_posts().await {
                        post.set(find_post_by_slug(&posts, &slug));
                    }
                });
            }
        });
    }

    rsx! {
        div { class: "gradient-bg eq-blog-shell",
            style: "position: relative; overflow: hidden; padding: 6.5rem 0 5rem;",
            style { {BLOG_CSS} }
            div { class: "container", style: "position: relative; z-index: 1;",
                match post_value {
                    Some(post) => rsx! {
                        article { class: "eq-blog-panel eq-blog-article",
                            h1 { style: "color: var(--text-light); font-size: clamp(2.2rem, 3vw, 3rem); font-weight: 800; margin-bottom: 0.75rem;",
                                "{post.title}"
                            }
                            div { class: "eq-blog-article-meta",
                                span { "EpochalQuant Research Team" }
                                if !post.date.is_empty() {
                                    span { "{post.date}" }
                                }
                                if post.read_time > 0 {
                                    span { {format!("• {} {}", post.read_time, t(language, "blog.min_read"))} }
                                }
                            }
                            if let Some(image_url) = post.image_url.clone() {
                                img {
                                    src: "{image_url}",
                                    alt: "{post.title}",
                                    style: "width: 100%; border-radius: 14px; margin-bottom: 1.5rem; border: 1px solid rgba(255,255,255,0.08);"
                                }
                            }
                            div { class: "blog-content",
                                style: "color: var(--text-light); line-height: 1.75; font-size: 1.02rem;",
                                dangerous_inner_html: "{post.content}"
                            }
                            if !post.tags.is_empty() {
                                div { style: "display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 2rem;",
                                    {post.tags.iter().map(|tag| rsx! {
                                        span { style: "color: var(--text-light); background: rgba(255,255,255,0.06); border: 1px solid var(--glass-border); padding: 0.35rem 0.7rem; border-radius: 999px; font-size: 0.8rem;",
                                            "{tag}"
                                        }
                                    })}
                                }
                            }
                            NewsletterSignup { language }
                            div { style: "margin-top: 2.5rem;",
                                a { class: "btn btn-outline-light", href: format!("/{}/blog", language.as_path()),
                                    { t(language, "blog.back") }
                                }
                            }
                        }
                    },
                    None => rsx! {
                        div { class: "eq-blog-panel eq-blog-article", style: "text-align: center;",
                            h2 { style: "color: var(--text-light); margin-bottom: 0.75rem;", { t(language, "blog.not_found.title") } }
                            p { style: "color: var(--text-muted);", { t(language, "blog.not_found.copy") } }
                            a { class: "btn btn-outline-light", href: format!("/{}/blog", language.as_path()),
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

    let subscribe = move |_| {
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
        section { class: "eq-blog-panel eq-blog-newsletter", style: "margin-top: 2.25rem;",
            div { class: "eq-blog-newsletter-grid",
                div {
                    div { class: "eq-blog-section-kicker", { t(language, "blog.newsletter.kicker") } }
                    h2 { class: "eq-blog-section-title", { t(language, "blog.newsletter.title") } }
                    p { class: "eq-blog-newsletter-copy", { t(language, "blog.newsletter.copy") } }
                }
                div {
                    div { class: "eq-blog-newsletter-form",
                        input {
                            r#type: "email",
                            autocomplete: "email",
                            value: "{email}",
                            placeholder: t(language, "blog.newsletter.placeholder"),
                            class: "eq-blog-input",
                            oninput: move |event| email.set(event.value()),
                        }
                        button {
                            r#type: "button",
                            class: "btn-primary",
                            disabled: *pending.read(),
                            onclick: subscribe,
                            style: "white-space: nowrap; padding: 0.9rem 1.25rem; border-radius: 12px;",
                            if *pending.read() { "Subscribing…" } else { { t(language, "blog.newsletter.cta") } }
                        }
                    }
                    if let Some(message) = status.read().clone() {
                        p { style: "color: var(--text-muted); font-size: 0.88rem; margin: 0.7rem 0 0;", "{message}" }
                    }
                }
            }
        }
    }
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

pub fn get_blog_posts() -> Vec<BlogPost> {
    #[cfg(all(feature = "ssg", not(target_arch = "wasm32")))]
    {
        if let Ok(posts) = fetch_blog_posts_ssg() {
            return posts;
        }
    }
    default_blog_posts()
}

fn default_blog_posts() -> Vec<BlogPost> {
    let posts: &[(&str, &str, &str, &[&str], &str)] = &[
        ("3-5-million-crypto-backtests", "We Tested 3.5 Million Crypto Strategies. Here Is What Actually Survived", "Our GPU search found impressive backtests—and a locked holdout showed why most of them were noise.", &["Quantitative Trading", "Backtesting"], include_str!("../../../../marketing/blog-posts/3-5-million-crypto-backtests.html")),
        ("locked-holdout-backtesting", "The Biggest Backtesting Mistake: Looking at Your Holdout Twice", "Why a test period becomes unreliable the moment it influences strategy selection.", &["Backtesting", "Overfitting"], include_str!("../../../../marketing/blog-posts/locked-holdout-backtesting.html")),
        ("deflated-sharpe-ratio", "Deflated Sharpe Ratio: Why a Great Backtest Score Can Mean Nothing", "A practical explanation of multiple testing and the statistic that discounts lucky winners.", &["Quantitative Trading", "Statistics"], include_str!("../../../../marketing/blog-posts/deflated-sharpe-ratio.html")),
        ("why-crypto-indicators-fail", "Why Most Crypto Trading Indicators Do Not Survive Honest Testing", "What our locked-holdout research found about RSI, MACD, Bollinger Bands, and price-derived signals.", &["Trading Strategies", "Research"], include_str!("../../../../marketing/blog-posts/why-crypto-indicators-fail.html")),
        ("overfitting-algorithmic-trading", "What Is Overfitting in Algorithmic Trading?", "How attractive historical results turn into fragile strategies—and the safeguards that expose them.", &["Algorithmic Trading", "Overfitting"], include_str!("../../../../marketing/blog-posts/overfitting-algorithmic-trading.html")),
        ("funding-rates-explained", "Funding Rates Explained: What Perpetual Futures Crowding Can Tell You", "A beginner-friendly guide to perpetual funding rates, crowding, and cost-aware research.", &["Perpetual Futures", "Market Structure"], include_str!("../../../../marketing/blog-posts/funding-rates-explained.html")),
        ("order-flow-imbalance-explained", "Order Flow Imbalance Explained: Reading Aggressive Crypto Trading", "What OFI measures, why it differs from a price indicator, and why a feature is not automatically a trade.", &["Market Structure", "Order Flow"], include_str!("../../../../marketing/blog-posts/order-flow-imbalance-explained.html")),
        ("risk-management-beats-prediction", "Why Risk Management Beats Prediction in Crypto Trading", "Our strongest result was a defensive overlay that reduced drawdowns across an 18-coin study.", &["Risk Management", "Drawdown"], include_str!("../../../../marketing/blog-posts/risk-management-beats-prediction.html")),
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
            date: String::new(),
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

#[cfg(all(feature = "ssg", not(target_arch = "wasm32")))]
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
        .map(|post| BlogPost {
            title: post.title,
            excerpt: post.excerpt,
            slug: post.slug,
            date: format_post_date(post.created_at.as_deref()),
            updated_date: format_post_date(post.updated_at.as_deref()),
            read_time: estimate_read_time(&post.content),
            tags: post.tags,
            image_url: post.image_url,
            content: post.content,
            published: post.published,
        })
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

#[cfg(target_arch = "wasm32")]
async fn fetch_blog_posts() -> Result<Vec<BlogPost>, String> {
    grpc_json("GET", "/api/blog/posts", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_blog_posts() -> Result<Vec<BlogPost>, String> {
    Err("Blog fetch only supported in web build.".into())
}
