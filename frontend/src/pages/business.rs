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
            section { class: "biz-hero",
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

            section { class: "biz-section biz-signal",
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

            section { class: "biz-section biz-stack",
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

            section { class: "biz-section biz-usecases",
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

            section { class: "biz-section biz-integrations",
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

            section { class: "biz-section biz-pricing",
                div { class: "container",
                    h2 { class: "biz-section-title", { t(language, "business.pricing.title") } }
                    p { class: "biz-section-lede",
                        { t(language, "business.pricing.lede") }
                    }
                    div { class: "biz-grid biz-grid-4",
                        div { class: "biz-card biz-price-card biz-reveal",
                            span { class: "biz-price-label", { t(language, "business.pricing.card1.label") } }
                            h3 { { t(language, "business.pricing.card1.title") } }
                            p { { t(language, "business.pricing.card1.body") } }
                            ul { class: "biz-list",
                                li { { t(language, "business.pricing.card1.list1") } }
                                li { { t(language, "business.pricing.card1.list2") } }
                                li { { t(language, "business.pricing.card1.list3") } }
                            }
                        }
                        div { class: "biz-card biz-price-card biz-reveal", style: "animation-delay: 60ms;",
                            span { class: "biz-price-label", { t(language, "business.pricing.card2.label") } }
                            h3 { { t(language, "business.pricing.card2.title") } }
                            p { { t(language, "business.pricing.card2.body") } }
                            ul { class: "biz-list",
                                li { { t(language, "business.pricing.card2.list1") } }
                                li { { t(language, "business.pricing.card2.list2") } }
                                li { { t(language, "business.pricing.card2.list3") } }
                            }
                        }
                        div { class: "biz-card biz-price-card biz-highlight biz-reveal", style: "animation-delay: 120ms;",
                            span { class: "biz-price-label", { t(language, "business.pricing.card3.label") } }
                            h3 { { t(language, "business.pricing.card3.title") } }
                            p { { t(language, "business.pricing.card3.body") } }
                            ul { class: "biz-list",
                                li { { t(language, "business.pricing.card3.list1") } }
                                li { { t(language, "business.pricing.card3.list2") } }
                                li { { t(language, "business.pricing.card3.list3") } }
                            }
                            a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), { t(language, "business.pricing.card3.cta") } }
                        }
                        div { class: "biz-card biz-price-card biz-reveal", style: "animation-delay: 180ms;",
                            span { class: "biz-price-label", { t(language, "business.pricing.card4.label") } }
                            h3 { { t(language, "business.pricing.card4.title") } }
                            p { { t(language, "business.pricing.card4.body") } }
                            ul { class: "biz-list",
                                li { { t(language, "business.pricing.card4.list1") } }
                                li { { t(language, "business.pricing.card4.list2") } }
                                li { { t(language, "business.pricing.card4.list3") } }
                            }
                        }
                    }
                }
            }

            section { class: "biz-section biz-deploy",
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

            section { class: "biz-cta",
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
