use dioxus::prelude::*;

use crate::i18n::{t, Language};
use crate::seo::{apply_seo, business_seo};

#[component]
pub fn BusinessPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = business_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    rsx! {
        main { class: "biz-landing",
            section { class: "biz-hero reveal-on-scroll",
                div { class: "biz-hero-bg" }
                div { class: "biz-hero-orbit orb-1" }
                div { class: "biz-hero-orbit orb-2" }
                div { class: "biz-hero-orbit orb-3" }
                div { class: "container biz-hero-grid",
                    div { class: "biz-hero-copy biz-reveal",
                        span { class: "biz-badge", { t(language, "business.badge") } }
                        h1 { { t(language, "business.hero.title") } }
                        p { class: "biz-lede",
                            { t(language, "business.hero.lede") }
                        }
                        div { class: "biz-hero-actions",
                            a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), { t(language, "business.hero.cta.primary") } }
                            a { class: "btn btn-outline-custom", href: format!("/{}/dashboard", language.as_path()), { t(language, "business.hero.cta.secondary") } }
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
                            div { class: "biz-panel-row",
                                span { { t(language, "business.panel.row.max_daily_loss.label") } }
                                span { class: "biz-panel-value", { t(language, "business.panel.row.max_daily_loss.value") } }
                            }
                            div { class: "biz-panel-row",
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
                            div { class: "biz-mini-chart" }
                            div {
                                p { { t(language, "business.panel.footer") } }
                            }
                        }
                    }
                }
            }

            section { class: "biz-stats reveal-on-scroll",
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

            section { class: "biz-section biz-signal reveal-on-scroll",
                div { class: "container",
                    h2 { class: "biz-section-title", { t(language, "business.signal.title") } }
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

            section { class: "biz-section biz-gain reveal-on-scroll",
                div { class: "container",
                    span { class: "biz-eyebrow", { t(language, "business.gain.eyebrow") } }
                    h2 { class: "biz-section-title", { t(language, "business.gain.title") } }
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
                }
            }

            section { class: "biz-section biz-stack reveal-on-scroll",
                div { class: "container",
                    div { class: "biz-stack-grid",
                        div { class: "biz-stack-copy biz-reveal",
                            h2 { { t(language, "business.stack.title") } }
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

            section { class: "biz-section biz-usecases reveal-on-scroll",
                div { class: "container",
                    h2 { class: "biz-section-title", { t(language, "business.usecases.title") } }
                    div { class: "biz-grid biz-grid-4",
                        div { class: "biz-card biz-reveal",
                            h3 { { t(language, "business.usecases.card1.title") } }
                            p { { t(language, "business.usecases.card1.body") } }
                        }
                        div { class: "biz-card biz-reveal", style: "animation-delay: 60ms;",
                            h3 { { t(language, "business.usecases.card2.title") } }
                            p { { t(language, "business.usecases.card2.body") } }
                        }
                        div { class: "biz-card biz-reveal", style: "animation-delay: 120ms;",
                            h3 { { t(language, "business.usecases.card3.title") } }
                            p { { t(language, "business.usecases.card3.body") } }
                        }
                        div { class: "biz-card biz-reveal", style: "animation-delay: 180ms;",
                            h3 { { t(language, "business.usecases.card4.title") } }
                            p { { t(language, "business.usecases.card4.body") } }
                        }
                    }
                }
            }

            section { class: "biz-section biz-compare reveal-on-scroll",
                div { class: "container",
                    span { class: "biz-eyebrow", { t(language, "business.compare.eyebrow") } }
                    h2 { class: "biz-section-title", { t(language, "business.compare.title") } }
                    p { class: "biz-section-lede", { t(language, "business.compare.lede") } }
                    div { class: "biz-compare-table biz-reveal",
                        div { class: "biz-compare-row biz-compare-head",
                            div { class: "biz-compare-cell biz-compare-dimension", { t(language, "business.compare.col.dimension") } }
                            div { class: "biz-compare-cell biz-compare-build", { t(language, "business.compare.col.build") } }
                            div { class: "biz-compare-cell biz-compare-buy", { t(language, "business.compare.col.buy") } }
                        }
                        div { class: "biz-compare-row",
                            div { class: "biz-compare-cell biz-compare-dimension", { t(language, "business.compare.row1.dimension") } }
                            div { class: "biz-compare-cell biz-compare-build", { t(language, "business.compare.row1.build") } }
                            div { class: "biz-compare-cell biz-compare-buy", { t(language, "business.compare.row1.buy") } }
                        }
                        div { class: "biz-compare-row",
                            div { class: "biz-compare-cell biz-compare-dimension", { t(language, "business.compare.row2.dimension") } }
                            div { class: "biz-compare-cell biz-compare-build", { t(language, "business.compare.row2.build") } }
                            div { class: "biz-compare-cell biz-compare-buy", { t(language, "business.compare.row2.buy") } }
                        }
                        div { class: "biz-compare-row",
                            div { class: "biz-compare-cell biz-compare-dimension", { t(language, "business.compare.row3.dimension") } }
                            div { class: "biz-compare-cell biz-compare-build", { t(language, "business.compare.row3.build") } }
                            div { class: "biz-compare-cell biz-compare-buy", { t(language, "business.compare.row3.buy") } }
                        }
                        div { class: "biz-compare-row",
                            div { class: "biz-compare-cell biz-compare-dimension", { t(language, "business.compare.row4.dimension") } }
                            div { class: "biz-compare-cell biz-compare-build", { t(language, "business.compare.row4.build") } }
                            div { class: "biz-compare-cell biz-compare-buy", { t(language, "business.compare.row4.buy") } }
                        }
                        div { class: "biz-compare-row",
                            div { class: "biz-compare-cell biz-compare-dimension", { t(language, "business.compare.row5.dimension") } }
                            div { class: "biz-compare-cell biz-compare-build", { t(language, "business.compare.row5.build") } }
                            div { class: "biz-compare-cell biz-compare-buy", { t(language, "business.compare.row5.buy") } }
                        }
                    }
                }
            }

            section { class: "biz-section biz-integrations reveal-on-scroll",
                div { class: "container biz-integrations-grid",
                    div { class: "biz-integrations-copy biz-reveal",
                        h2 { { t(language, "business.integrations.title") } }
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

            section { class: "biz-section biz-pricing reveal-on-scroll",
                div { class: "container",
                    h2 { class: "biz-section-title", { t(language, "business.pricing.title") } }
                    p { class: "biz-section-lede", { t(language, "business.pricing.lede") } }

                    // Block A — What's in every Business engagement (real, in-code features)
                    div { class: "biz-offer-grid biz-reveal",
                        div { class: "biz-offer-included",
                            span { class: "biz-eyebrow", { t(language, "business.pricing.included.label") } }
                            ul { class: "biz-price-list biz-included-list",
                                li { { t(language, "business.pricing.included.item1") } }
                                li { { t(language, "business.pricing.included.item2") } }
                                li { { t(language, "business.pricing.included.item3") } }
                                li { { t(language, "business.pricing.included.item4") } }
                                li { { t(language, "business.pricing.included.item5") } }
                                li { { t(language, "business.pricing.included.item6") } }
                                li { { t(language, "business.pricing.included.item7") } }
                                li { { t(language, "business.pricing.included.item8") } }
                                li { { t(language, "business.pricing.included.item9") } }
                                li { { t(language, "business.pricing.included.item10") } }
                                li { { t(language, "business.pricing.included.item11") } }
                                li { { t(language, "business.pricing.included.item12") } }
                                li { { t(language, "business.pricing.included.item13") } }
                                li { { t(language, "business.pricing.included.item14") } }
                                li { { t(language, "business.pricing.included.item15") } }
                                li { { t(language, "business.pricing.included.item16") } }
                            }
                        }
                        div { class: "biz-offer-tailored",
                            span { class: "biz-eyebrow biz-eyebrow-gold", { t(language, "business.pricing.tailored.label") } }
                            p { class: "biz-offer-note", { t(language, "business.pricing.tailored.note") } }
                            div { class: "biz-tailored-grid",
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item1.title") } }
                                    p { { t(language, "business.pricing.tailored.item1.body") } }
                                }
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item2.title") } }
                                    p { { t(language, "business.pricing.tailored.item2.body") } }
                                }
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item3.title") } }
                                    p { { t(language, "business.pricing.tailored.item3.body") } }
                                }
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item4.title") } }
                                    p { { t(language, "business.pricing.tailored.item4.body") } }
                                }
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item9.title") } }
                                    p { { t(language, "business.pricing.tailored.item9.body") } }
                                }
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item10.title") } }
                                    p { { t(language, "business.pricing.tailored.item10.body") } }
                                }
                                // Per-desk risk policies — promoted from Roadmap
                                // to Available when the desks module shipped.
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item7.title") } }
                                    p { { t(language, "business.pricing.tailored.item7.body") } }
                                }
                                // SAML SSO — promoted from Roadmap to Available
                                // when the handshake + JIT provisioning landed.
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item8.title") } }
                                    p { { t(language, "business.pricing.tailored.item8.body") } }
                                }
                                // Production SDKs — TypeScript shipped at
                                // @epochalquant/sdk; Python + Rust follow.
                                div { class: "biz-tailored-card",
                                    span { class: "biz-tag biz-tag-on", { t(language, "business.pricing.tag.available") } }
                                    h4 { { t(language, "business.pricing.tailored.item6.title") } }
                                    p { { t(language, "business.pricing.tailored.item6.body") } }
                                }
                            }
                        }
                    }

                    // Block B — How we price (the four cost drivers)
                    div { class: "biz-drivers biz-reveal", style: "animation-delay: 80ms;",
                        span { class: "biz-eyebrow", { t(language, "business.pricing.drivers.label") } }
                        div { class: "biz-drivers-grid",
                            div { class: "biz-driver-card",
                                span { class: "biz-driver-step", "01" }
                                h4 { { t(language, "business.pricing.drivers.item1.title") } }
                                p { { t(language, "business.pricing.drivers.item1.body") } }
                            }
                            div { class: "biz-driver-card",
                                span { class: "biz-driver-step", "02" }
                                h4 { { t(language, "business.pricing.drivers.item2.title") } }
                                p { { t(language, "business.pricing.drivers.item2.body") } }
                            }
                            div { class: "biz-driver-card",
                                span { class: "biz-driver-step", "03" }
                                h4 { { t(language, "business.pricing.drivers.item3.title") } }
                                p { { t(language, "business.pricing.drivers.item3.body") } }
                            }
                            div { class: "biz-driver-card",
                                span { class: "biz-driver-step", "04" }
                                h4 { { t(language, "business.pricing.drivers.item4.title") } }
                                p { { t(language, "business.pricing.drivers.item4.body") } }
                            }
                        }
                    }

                    div { class: "biz-pricing-final biz-reveal", style: "animation-delay: 160ms;",
                        p { class: "biz-pricing-note", { t(language, "business.pricing.footnote") } }
                        a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), { t(language, "business.pricing.cta") } }
                    }
                }
            }

            section { class: "biz-section biz-deploy reveal-on-scroll",
                div { class: "container biz-deploy-grid",
                    div { class: "biz-deploy-card biz-reveal",
                        h3 { { t(language, "business.deploy.card1.title") } }
                        p { { t(language, "business.deploy.card1.body") } }
                    }
                    div { class: "biz-deploy-card biz-reveal", style: "animation-delay: 90ms;",
                        h3 { { t(language, "business.deploy.card2.title") } }
                        p { { t(language, "business.deploy.card2.body") } }
                    }
                    div { class: "biz-deploy-card biz-reveal", style: "animation-delay: 180ms;",
                        h3 { { t(language, "business.deploy.card3.title") } }
                        p { { t(language, "business.deploy.card3.body") } }
                    }
                }
            }

            section { class: "biz-section biz-timeline reveal-on-scroll",
                div { class: "container",
                    span { class: "biz-eyebrow", { t(language, "business.timeline.eyebrow") } }
                    h2 { class: "biz-section-title", { t(language, "business.timeline.title") } }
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

            section { class: "biz-section biz-faq reveal-on-scroll",
                div { class: "container",
                    span { class: "biz-eyebrow", { t(language, "business.faq.eyebrow") } }
                    h2 { class: "biz-section-title", { t(language, "business.faq.title") } }
                    div { class: "biz-faq-grid",
                        details { class: "biz-faq-item biz-reveal",
                            summary { { t(language, "business.faq.q1.q") } }
                            p { { t(language, "business.faq.q1.a") } }
                        }
                        details { class: "biz-faq-item biz-reveal", style: "animation-delay: 60ms;",
                            summary { { t(language, "business.faq.q2.q") } }
                            p { { t(language, "business.faq.q2.a") } }
                        }
                        details { class: "biz-faq-item biz-reveal", style: "animation-delay: 120ms;",
                            summary { { t(language, "business.faq.q3.q") } }
                            p { { t(language, "business.faq.q3.a") } }
                        }
                        details { class: "biz-faq-item biz-reveal", style: "animation-delay: 180ms;",
                            summary { { t(language, "business.faq.q4.q") } }
                            p { { t(language, "business.faq.q4.a") } }
                        }
                        details { class: "biz-faq-item biz-reveal", style: "animation-delay: 240ms;",
                            summary { { t(language, "business.faq.q5.q") } }
                            p { { t(language, "business.faq.q5.a") } }
                        }
                        details { class: "biz-faq-item biz-reveal", style: "animation-delay: 300ms;",
                            summary { { t(language, "business.faq.q6.q") } }
                            p { { t(language, "business.faq.q6.a") } }
                        }
                    }
                }
            }

            section { class: "biz-cta reveal-on-scroll",
                div { class: "container biz-cta-inner",
                    div { class: "biz-cta-copy",
                        h2 { { t(language, "business.cta.title") } }
                        p { { t(language, "business.cta.body") } }
                    }
                    div { class: "biz-cta-actions",
                        a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), { t(language, "business.cta.primary") } }
                        a { class: "btn btn-outline-custom", href: format!("/{}/dashboard", language.as_path()), { t(language, "business.cta.secondary") } }
                    }
                }
            }
        }
    }
}
