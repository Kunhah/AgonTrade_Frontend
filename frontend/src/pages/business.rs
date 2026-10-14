use dioxus::prelude::*;

use crate::i18n::{t, Language};
use crate::seo::{apply_json_ld, apply_seo, business_seo, faq_page_json_ld};

/// The FAQ rendered near the foot of the page, and the source for the page's
/// `FAQPage` structured data — both the block this page injects at runtime and
/// the one the static-site generator bakes into the prerendered HTML. Keeping
/// one list means the markup and the schema.org block can never drift apart.
// PRICING-DISABLED: the array length was 8 before the pricing FAQ (q5) was commented out.
pub const FAQ_KEYS: [(&str, &str); 7] = [
    ("business.faq.q1.q", "business.faq.q1.a"),
    ("business.faq.q2.q", "business.faq.q2.a"),
    ("business.faq.q3.q", "business.faq.q3.a"),
    ("business.faq.q4.q", "business.faq.q4.a"),
    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // ("business.faq.q5.q", "business.faq.q5.a"),
    ("business.faq.q6.q", "business.faq.q6.a"),
    ("business.faq.q7.q", "business.faq.q7.a"),
    ("business.faq.q8.q", "business.faq.q8.a"),
];

/// One "in every engagement" capability block: four scannable headlines with
/// the full technical specification tucked behind a disclosure. The long-form
/// spec is what a CTO asks for and what a founder skips, so it ships on the
/// page without standing between the reader and the next section.
fn capability_block(
    language: Language,
    title_key: &'static str,
    item_keys: [&'static str; 4],
    detail_key: &'static str,
    delay_ms: u32,
) -> Element {
    rsx! {
        div { class: "biz-cap-card biz-reveal", style: "animation-delay: {delay_ms}ms;",
            h4 { class: "biz-cap-title", { t(language, title_key) } }
            ul { class: "biz-price-list",
                for item_key in item_keys {
                    li { key: "{item_key}", { t(language, item_key) } }
                }
            }
            details { class: "biz-cap-detail",
                summary { { t(language, "business.pricing.included.detail") } }
                p { { t(language, detail_key) } }
            }
        }
    }
}

/// One row of the build-vs-buy table. The section is laid out with CSS grid
/// rather than a `<table>`, so the ARIA roles are what carry the row/column
/// relationship to a screen reader.
fn compare_row(
    language: Language,
    dimension_key: &'static str,
    build_key: &'static str,
    buy_key: &'static str,
) -> Element {
    rsx! {
        div { class: "biz-compare-row", role: "row",
            div { class: "biz-compare-cell biz-compare-dimension", role: "rowheader", { t(language, dimension_key) } }
            // `data-label` carries the column's name onto the cell itself.
            // Below 1080px the header row is not shown — three columns of
            // prose do not fit — and without this the two answers stacked
            // as unlabelled paragraphs, so on a phone the reader could not
            // tell which one described building it and which described
            // buying it. The CSS prints the label above the cell there.
            div {
                class: "biz-compare-cell biz-compare-build",
                role: "cell",
                "data-label": t(language, "business.compare.col.build"),
                { t(language, build_key) }
            }
            div {
                class: "biz-compare-cell biz-compare-buy",
                role: "cell",
                "data-label": t(language, "business.compare.col.buy"),
                { t(language, buy_key) }
            }
        }
    }
}

#[component]
pub fn BusinessPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = business_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
        let entries: Vec<(&str, &str)> = FAQ_KEYS
            .iter()
            .map(|(question, answer)| (t(language, question), t(language, answer)))
            .collect();
        apply_json_ld("business-faq-jsonld", &faq_page_json_ld(&entries));
    });

    rsx! {
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { class: "biz-landing",
            section { class: "biz-hero reveal-on-scroll", aria_labelledby: "biz-hero-title",
                div { class: "biz-hero-bg", aria_hidden: "true" }
                div { class: "container biz-hero-grid",
                    div { class: "biz-hero-copy biz-reveal",
                        span { class: "biz-badge", { t(language, "business.badge") } }
                        h1 { id: "biz-hero-title", { t(language, "business.hero.title") } }
                        p { class: "biz-lede",
                            { t(language, "business.hero.lede") }
                        }
                        div { class: "biz-hero-actions",
                            a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), { t(language, "business.hero.cta.primary") } }
                            // Anchors into the capability list rather than
                            // /dashboard, which is a login wall for a prospect
                            // who does not have an account yet.
                            a { class: "btn btn-outline-custom", href: "#business-included", { t(language, "business.hero.cta.secondary") } }
                        }
                        div { class: "biz-hero-meta",
                            div { class: "biz-meta-card",
                                span { class: "biz-meta-label", { t(language, "business.hero.meta.execution.label") } }
                                span { class: "biz-meta-value", { t(language, "business.hero.meta.execution.value") } }
                            }
                            div { class: "biz-meta-card",
                                span { class: "biz-meta-label", { t(language, "business.hero.meta.security.label") } }
                                span { class: "biz-meta-value", { t(language, "business.hero.meta.security.value") } }
                            }
                            div { class: "biz-meta-card",
                                span { class: "biz-meta-label", { t(language, "business.hero.meta.compliance.label") } }
                                span { class: "biz-meta-value", { t(language, "business.hero.meta.compliance.value") } }
                            }
                        }
                    }

                    div { class: "biz-hero-panel biz-reveal", style: "animation-delay: 120ms;",
                        div { class: "biz-panel-header",
                            span { { t(language, "business.panel.header") } }
                            span { class: "biz-pill", { t(language, "business.panel.pill") } }
                        }
                        div { class: "biz-panel-body",
                            // The two quantitative rows carry a utilisation bar;
                            // the two state rows below them do not, because a
                            // percentage under "Armed" or "capped at 3x" would be
                            // a reading of nothing. Like every number in this
                            // panel the fills are illustrative — the disclaimer at
                            // the foot of the panel covers them.
                            div { class: "biz-panel-row", "data-eq-gauge": "", style: "--eq-gauge: 0.34;",
                                span { { t(language, "business.panel.row.max_daily_loss.label") } }
                                span { class: "biz-panel-value", { t(language, "business.panel.row.max_daily_loss.value") } }
                            }
                            div { class: "biz-panel-row", "data-eq-gauge": "", style: "--eq-gauge: 0.58;",
                                span { { t(language, "business.panel.row.exposure.label") } }
                                span { class: "biz-panel-value", { t(language, "business.panel.row.exposure.value") } }
                            }
                            div { class: "biz-panel-row",
                                span { { t(language, "business.panel.row.kill_switch.label") } }
                                span { class: "biz-panel-value", { t(language, "business.panel.row.kill_switch.value") } }
                            }
                            div { class: "biz-panel-row",
                                span { { t(language, "business.panel.row.leverage.label") } }
                                span { class: "biz-panel-value", { t(language, "business.panel.row.leverage.value") } }
                            }
                        }
                        div { class: "biz-panel-footer",
                            p { { t(language, "business.panel.footer") } }
                        }
                        // The numbers above are a mock, and saying so costs
                        // nothing next to being caught overstating them.
                        p { class: "biz-panel-disclaimer", { t(language, "business.panel.disclaimer") } }
                    }
                }
            }

            section { class: "biz-stats reveal-on-scroll", aria_label: "Platform facts",
                div { class: "container biz-stats-grid",
                    div { class: "biz-stat biz-reveal",
                        span { class: "biz-stat-value", { t(language, "business.stats.exchanges.value") } }
                        span { class: "biz-stat-label", { t(language, "business.stats.exchanges.label") } }
                    }
                    div { class: "biz-stat biz-reveal", style: "animation-delay: 60ms;",
                        span { class: "biz-stat-value", { t(language, "business.stats.uptime.value") } }
                        span { class: "biz-stat-label", { t(language, "business.stats.uptime.label") } }
                    }
                    div { class: "biz-stat biz-reveal", style: "animation-delay: 120ms;",
                        span { class: "biz-stat-value", { t(language, "business.stats.latency.value") } }
                        span { class: "biz-stat-label", { t(language, "business.stats.latency.label") } }
                    }
                    div { class: "biz-stat biz-reveal", style: "animation-delay: 180ms;",
                        span { class: "biz-stat-value", { t(language, "business.stats.audit.value") } }
                        span { class: "biz-stat-label", { t(language, "business.stats.audit.label") } }
                    }
                }
            }

            section { class: "biz-section biz-signal reveal-on-scroll", aria_labelledby: "biz-signal-title",
                div { class: "container",
                    h2 { id: "biz-signal-title", class: "biz-section-title", { t(language, "business.signal.title") } }
                    p { class: "biz-section-lede",
                        { t(language, "business.signal.lede") }
                    }
                    div { class: "biz-grid",
                        div { class: "biz-card biz-reveal",
                            h3 { { t(language, "business.signal.card1.title") } }
                            p { { t(language, "business.signal.card1.body") } }
                        }
                        div { class: "biz-card biz-reveal", style: "animation-delay: 90ms;",
                            h3 { { t(language, "business.signal.card2.title") } }
                            p { { t(language, "business.signal.card2.body") } }
                        }
                        div { class: "biz-card biz-reveal", style: "animation-delay: 180ms;",
                            h3 { { t(language, "business.signal.card3.title") } }
                            p { { t(language, "business.signal.card3.body") } }
                        }
                    }
                }
            }

            section { class: "biz-section biz-band biz-gain reveal-on-scroll", aria_labelledby: "biz-gain-title",
                div { class: "container",
                    h2 { id: "biz-gain-title", class: "biz-section-title", { t(language, "business.gain.title") } }
                    p { class: "biz-section-lede", { t(language, "business.gain.lede") } }
                    div { class: "biz-grid biz-grid-4",
                        div { class: "biz-card biz-gain-card biz-reveal",
                            span { class: "biz-gain-metric", { t(language, "business.gain.card1.metric") } }
                            h3 { { t(language, "business.gain.card1.title") } }
                            p { { t(language, "business.gain.card1.body") } }
                        }
                        div { class: "biz-card biz-gain-card biz-reveal", style: "animation-delay: 60ms;",
                            span { class: "biz-gain-metric", { t(language, "business.gain.card2.metric") } }
                            h3 { { t(language, "business.gain.card2.title") } }
                            p { { t(language, "business.gain.card2.body") } }
                        }
                        div { class: "biz-card biz-gain-card biz-reveal", style: "animation-delay: 120ms;",
                            span { class: "biz-gain-metric", { t(language, "business.gain.card3.metric") } }
                            h3 { { t(language, "business.gain.card3.title") } }
                            p { { t(language, "business.gain.card3.body") } }
                        }
                        div { class: "biz-card biz-gain-card biz-reveal", style: "animation-delay: 180ms;",
                            span { class: "biz-gain-metric", { t(language, "business.gain.card4.metric") } }
                            h3 { { t(language, "business.gain.card4.title") } }
                            p { { t(language, "business.gain.card4.body") } }
                        }
                    }
                    // These four numbers are projections, not customer results.
                    p { class: "biz-footnote", { t(language, "business.gain.disclaimer") } }
                }
            }

            section { class: "biz-section biz-stack reveal-on-scroll", aria_labelledby: "biz-stack-title",
                div { class: "container",
                    div { class: "biz-stack-grid",
                        div { class: "biz-stack-copy biz-reveal",
                            h2 { id: "biz-stack-title", { t(language, "business.stack.title") } }
                            p { { t(language, "business.stack.body") } }
                            ul { class: "biz-list",
                                li { { t(language, "business.stack.list1") } }
                                li { { t(language, "business.stack.list2") } }
                                li { { t(language, "business.stack.list3") } }
                                li { { t(language, "business.stack.list4") } }
                            }
                        }
                        div { class: "biz-stack-cards",
                            div { class: "biz-tile biz-reveal", style: "animation-delay: 60ms;",
                                span { class: "biz-tile-label", { t(language, "business.stack.tile1.label") } }
                                h4 { { t(language, "business.stack.tile1.title") } }
                                p { { t(language, "business.stack.tile1.body") } }
                            }
                            div { class: "biz-tile biz-reveal", style: "animation-delay: 120ms;",
                                span { class: "biz-tile-label", { t(language, "business.stack.tile2.label") } }
                                h4 { { t(language, "business.stack.tile2.title") } }
                                p { { t(language, "business.stack.tile2.body") } }
                            }
                            div { class: "biz-tile biz-reveal", style: "animation-delay: 180ms;",
                                span { class: "biz-tile-label", { t(language, "business.stack.tile3.label") } }
                                h4 { { t(language, "business.stack.tile3.title") } }
                                p { { t(language, "business.stack.tile3.body") } }
                            }
                        }
                    }
                }
            }

            section { class: "biz-section biz-section--tight biz-usecases reveal-on-scroll", aria_labelledby: "biz-usecases-title",
                div { class: "container",
                    h2 { id: "biz-usecases-title", class: "biz-section-title", { t(language, "business.usecases.title") } }
                    div { class: "biz-items biz-items--accent",
                        div { class: "biz-item biz-reveal",
                            h3 { { t(language, "business.usecases.card1.title") } }
                            p { { t(language, "business.usecases.card1.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 60ms;",
                            h3 { { t(language, "business.usecases.card2.title") } }
                            p { { t(language, "business.usecases.card2.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 120ms;",
                            h3 { { t(language, "business.usecases.card3.title") } }
                            p { { t(language, "business.usecases.card3.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 180ms;",
                            h3 { { t(language, "business.usecases.card4.title") } }
                            p { { t(language, "business.usecases.card4.body") } }
                        }
                    }
                }
            }

            // Multi-client / fund management. Deepens the "Crypto Funds" use
            // case directly above it: the shipped Fund Manager product is the
            // answer to "how do I run other people's money on this?", and its
            // load-bearing claim is the negative one — we never take custody.
            // Every card below describes behaviour that exists in the engine
            // today; the footnote states plainly what the validated set is and
            // is not, because overselling it here is exactly the failure mode
            // the platform's research standard exists to avoid.
            section { class: "biz-section biz-band biz-funds reveal-on-scroll", aria_labelledby: "biz-funds-title",
                div { class: "container",
                    h2 { id: "biz-funds-title", class: "biz-section-title", { t(language, "business.funds.title") } }
                    p { class: "biz-section-lede", { t(language, "business.funds.lede") } }
                    div { class: "biz-items biz-items--accent",
                        div { class: "biz-item biz-reveal",
                            h3 { { t(language, "business.funds.card1.title") } }
                            p { { t(language, "business.funds.card1.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 60ms;",
                            h3 { { t(language, "business.funds.card2.title") } }
                            p { { t(language, "business.funds.card2.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 120ms;",
                            h3 { { t(language, "business.funds.card3.title") } }
                            p { { t(language, "business.funds.card3.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 180ms;",
                            h3 { { t(language, "business.funds.card4.title") } }
                            p { { t(language, "business.funds.card4.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 240ms;",
                            h3 { { t(language, "business.funds.card5.title") } }
                            p { { t(language, "business.funds.card5.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 300ms;",
                            h3 { { t(language, "business.funds.card6.title") } }
                            p { { t(language, "business.funds.card6.body") } }
                        }
                        div { class: "biz-item biz-reveal", style: "animation-delay: 360ms;",
                            h3 { { t(language, "business.funds.card7.title") } }
                            p { { t(language, "business.funds.card7.body") } }
                        }
                    }
                    // The deployable set is small on purpose, and saying why is
                    // more persuasive to this buyer than pretending it is large.
                    p { class: "biz-footnote", { t(language, "business.funds.footnote") } }
                }
            }

            section { class: "biz-section biz-compare reveal-on-scroll", aria_labelledby: "biz-compare-title",
                div { class: "container",
                    h2 { id: "biz-compare-title", class: "biz-section-title", { t(language, "business.compare.title") } }
                    p { class: "biz-section-lede", { t(language, "business.compare.lede") } }
                    div { class: "biz-compare-table biz-reveal", role: "table", aria_labelledby: "biz-compare-title",
                        div { class: "biz-compare-row biz-compare-head", role: "row",
                            div { class: "biz-compare-cell biz-compare-dimension", role: "columnheader", { t(language, "business.compare.col.dimension") } }
                            div { class: "biz-compare-cell biz-compare-build", role: "columnheader", { t(language, "business.compare.col.build") } }
                            div { class: "biz-compare-cell biz-compare-buy", role: "columnheader", { t(language, "business.compare.col.buy") } }
                        }
                        { compare_row(language, "business.compare.row1.dimension", "business.compare.row1.build", "business.compare.row1.buy") }
                        { compare_row(language, "business.compare.row2.dimension", "business.compare.row2.build", "business.compare.row2.buy") }
                        { compare_row(language, "business.compare.row3.dimension", "business.compare.row3.build", "business.compare.row3.buy") }
                        { compare_row(language, "business.compare.row4.dimension", "business.compare.row4.build", "business.compare.row4.buy") }
                        { compare_row(language, "business.compare.row5.dimension", "business.compare.row5.build", "business.compare.row5.buy") }
                    }
                }
            }

            section { class: "biz-section biz-band biz-integrations reveal-on-scroll", aria_labelledby: "biz-integrations-title",
                div { class: "container biz-integrations-grid",
                    div { class: "biz-integrations-copy biz-reveal",
                        h2 { id: "biz-integrations-title", { t(language, "business.integrations.title") } }
                        p { { t(language, "business.integrations.body") } }
                        div { class: "biz-code",
                            code { { t(language, "business.integrations.code") } }
                        }
                    }
                    div { class: "biz-sdk-list biz-reveal", style: "animation-delay: 120ms;",
                        div { class: "biz-sdk-card",
                            span { { t(language, "business.integrations.sdk.label") } }
                            h4 { { t(language, "business.integrations.sdk1.title") } }
                            p { { t(language, "business.integrations.sdk1.body") } }
                        }
                        div { class: "biz-sdk-card",
                            span { { t(language, "business.integrations.sdk.label") } }
                            h4 { { t(language, "business.integrations.sdk2.title") } }
                            p { { t(language, "business.integrations.sdk2.body") } }
                        }
                        div { class: "biz-sdk-card",
                            span { { t(language, "business.integrations.sdk.label") } }
                            h4 { { t(language, "business.integrations.sdk3.title") } }
                            p { { t(language, "business.integrations.sdk3.body") } }
                        }
                    }
                }
            }

            section { id: "business-included", class: "biz-section biz-pricing reveal-on-scroll", aria_labelledby: "biz-pricing-title",
                div { class: "container",
                    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                    // h2 { id: "biz-pricing-title", class: "biz-section-title", { t(language, "business.pricing.title") } }
                    // p { class: "biz-section-lede", { t(language, "business.pricing.lede") } }

                    // Block A — what ships in every engagement, grouped so the
                    // list is scannable and the deep spec stays one click away.
                    div { class: "biz-offer-block",
                        span { class: "biz-offer-label", { t(language, "business.pricing.included.label") } }
                        p { class: "biz-offer-note", { t(language, "business.pricing.included.note") } }
                        div { class: "biz-cap-grid",
                            { capability_block(language, "business.pricing.cap1.title",
                                ["business.pricing.cap1.item1", "business.pricing.cap1.item2", "business.pricing.cap1.item3", "business.pricing.cap1.item4"],
                                "business.pricing.cap1.detail", 0) }
                            { capability_block(language, "business.pricing.cap2.title",
                                ["business.pricing.cap2.item1", "business.pricing.cap2.item2", "business.pricing.cap2.item3", "business.pricing.cap2.item4"],
                                "business.pricing.cap2.detail", 60) }
                            { capability_block(language, "business.pricing.cap3.title",
                                ["business.pricing.cap3.item1", "business.pricing.cap3.item2", "business.pricing.cap3.item3", "business.pricing.cap3.item4"],
                                "business.pricing.cap3.detail", 120) }
                            { capability_block(language, "business.pricing.cap4.title",
                                ["business.pricing.cap4.item1", "business.pricing.cap4.item2", "business.pricing.cap4.item3", "business.pricing.cap4.item4"],
                                "business.pricing.cap4.detail", 180) }
                        }
                    }

                    // Block B — what genuinely varies between contracts. Items
                    // that ship as standard belong in Block A, not here; that
                    // split is what keeps this list short and believable.
                    div { class: "biz-offer-block",
                        span { class: "biz-offer-label biz-offer-label--gold", { t(language, "business.pricing.tailored.label") } }
                        p { class: "biz-offer-note", { t(language, "business.pricing.tailored.note") } }
                        div { class: "biz-tailored-grid",
                            div { class: "biz-tailored-card",
                                h4 { { t(language, "business.pricing.tailored.item1.title") } }
                                p { { t(language, "business.pricing.tailored.item1.body") } }
                            }
                            div { class: "biz-tailored-card",
                                h4 { { t(language, "business.pricing.tailored.item2.title") } }
                                p { { t(language, "business.pricing.tailored.item2.body") } }
                            }
                            div { class: "biz-tailored-card",
                                h4 { { t(language, "business.pricing.tailored.item3.title") } }
                                p { { t(language, "business.pricing.tailored.item3.body") } }
                            }
                            div { class: "biz-tailored-card",
                                h4 { { t(language, "business.pricing.tailored.item4.title") } }
                                p { { t(language, "business.pricing.tailored.item4.body") } }
                            }
                            div { class: "biz-tailored-card",
                                h4 { { t(language, "business.pricing.tailored.item9.title") } }
                                p { { t(language, "business.pricing.tailored.item9.body") } }
                            }
                            div { class: "biz-tailored-card",
                                h4 { { t(language, "business.pricing.tailored.item10.title") } }
                                p { { t(language, "business.pricing.tailored.item10.body") } }
                            }
                        }
                    }

                    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                    // // Block C — how we price (the four cost drivers)
                    // div { class: "biz-drivers biz-reveal", style: "animation-delay: 80ms;",
                        // span { class: "biz-offer-label", { t(language, "business.pricing.drivers.label") } }
                        // div { class: "biz-drivers-grid",
                            // div { class: "biz-driver-card",
                                // h4 { { t(language, "business.pricing.drivers.item1.title") } }
                                // p { { t(language, "business.pricing.drivers.item1.body") } }
                            // }
                            // div { class: "biz-driver-card",
                                // h4 { { t(language, "business.pricing.drivers.item2.title") } }
                                // p { { t(language, "business.pricing.drivers.item2.body") } }
                            // }
                            // div { class: "biz-driver-card",
                                // h4 { { t(language, "business.pricing.drivers.item3.title") } }
                                // p { { t(language, "business.pricing.drivers.item3.body") } }
                            // }
                            // div { class: "biz-driver-card",
                                // h4 { { t(language, "business.pricing.drivers.item4.title") } }
                                // p { { t(language, "business.pricing.drivers.item4.body") } }
                            // }
                        // }
                    // }

                    // div { class: "biz-pricing-final biz-reveal", style: "animation-delay: 160ms;",
                        // p { class: "biz-pricing-note", { t(language, "business.pricing.footnote") } }
                        // a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), { t(language, "business.pricing.cta") } }
                    // }
                }
            }

            section { class: "biz-section biz-section--tight biz-deploy reveal-on-scroll", aria_label: "Deployment options",
                div { class: "container biz-grid biz-deploy-grid",
                    div { class: "biz-card biz-reveal",
                        h3 { { t(language, "business.deploy.card1.title") } }
                        p { { t(language, "business.deploy.card1.body") } }
                    }
                    div { class: "biz-card biz-reveal", style: "animation-delay: 90ms;",
                        h3 { { t(language, "business.deploy.card2.title") } }
                        p { { t(language, "business.deploy.card2.body") } }
                    }
                    div { class: "biz-card biz-reveal", style: "animation-delay: 180ms;",
                        h3 { { t(language, "business.deploy.card3.title") } }
                        p { { t(language, "business.deploy.card3.body") } }
                    }
                }
            }

            section { class: "biz-section biz-band biz-timeline reveal-on-scroll", aria_labelledby: "biz-timeline-title",
                div { class: "container",
                    h2 { id: "biz-timeline-title", class: "biz-section-title", { t(language, "business.timeline.title") } }
                    p { class: "biz-section-lede", { t(language, "business.timeline.lede") } }
                    div { class: "biz-timeline-grid",
                        div { class: "biz-timeline-step biz-reveal",
                            span { class: "biz-timeline-week", { t(language, "business.timeline.step1.week") } }
                            h4 { { t(language, "business.timeline.step1.title") } }
                            p { { t(language, "business.timeline.step1.body") } }
                        }
                        div { class: "biz-timeline-step biz-reveal", style: "animation-delay: 80ms;",
                            span { class: "biz-timeline-week", { t(language, "business.timeline.step2.week") } }
                            h4 { { t(language, "business.timeline.step2.title") } }
                            p { { t(language, "business.timeline.step2.body") } }
                        }
                        div { class: "biz-timeline-step biz-reveal", style: "animation-delay: 160ms;",
                            span { class: "biz-timeline-week", { t(language, "business.timeline.step3.week") } }
                            h4 { { t(language, "business.timeline.step3.title") } }
                            p { { t(language, "business.timeline.step3.body") } }
                        }
                        div { class: "biz-timeline-step biz-reveal", style: "animation-delay: 240ms;",
                            span { class: "biz-timeline-week", { t(language, "business.timeline.step4.week") } }
                            h4 { { t(language, "business.timeline.step4.title") } }
                            p { { t(language, "business.timeline.step4.body") } }
                        }
                    }
                }
            }

            section { class: "biz-section biz-faq reveal-on-scroll", aria_labelledby: "biz-faq-title",
                div { class: "container",
                    h2 { id: "biz-faq-title", class: "biz-section-title", { t(language, "business.faq.title") } }
                    div { class: "biz-faq-grid",
                        for (index, (question_key, answer_key)) in FAQ_KEYS.iter().enumerate() {
                            details {
                                key: "{question_key}",
                                class: "biz-faq-item biz-reveal",
                                style: "animation-delay: {index * 60}ms;",
                                summary { { t(language, question_key) } }
                                p { { t(language, answer_key) } }
                            }
                        }
                    }
                }
            }

            section { class: "biz-cta reveal-on-scroll", aria_labelledby: "biz-cta-title",
                div { class: "container biz-cta-inner",
                    div { class: "biz-cta-copy",
                        h2 { id: "biz-cta-title", { t(language, "business.cta.title") } }
                        p { { t(language, "business.cta.body") } }
                    }
                    div { class: "biz-cta-actions",
                        a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), { t(language, "business.cta.primary") } }
                        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                        // a { class: "btn btn-outline-custom", href: format!("/{}/pricing", language.as_path()), { t(language, "business.cta.secondary") } }
                    }
                }
            }
        }
    }
}
