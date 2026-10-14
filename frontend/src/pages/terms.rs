use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, terms_seo};

struct TermsSection {
    title: &'static str,
    bullets: Vec<&'static str>,
}

struct TermsCopy {
    title: &'static str,
    subtitle: &'static str,
    last_updated: &'static str,
    ai_notice: &'static str,
    sections: Vec<TermsSection>,
}

fn terms_copy(lang: Language) -> TermsCopy {
    TermsCopy {
        title: t(lang, "terms.title"),
        subtitle: t(lang, "terms.subtitle"),
        last_updated: t(lang, "terms.last_updated"),
        ai_notice: t(lang, "terms.ai_notice"),
        sections: vec![
            TermsSection {
                title: t(lang, "terms.section.acceptance.heading"),
                bullets: vec![
                    t(lang, "terms.section.acceptance.p1"),
                    t(lang, "terms.section.acceptance.p2"),
                    t(lang, "terms.section.acceptance.p3"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.eligibility.heading"),
                bullets: vec![
                    t(lang, "terms.section.eligibility.p1"),
                    t(lang, "terms.section.eligibility.p2"),
                    t(lang, "terms.section.eligibility.p3"),
                    t(lang, "terms.section.eligibility.p4"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.age.heading"),
                bullets: vec![
                    t(lang, "terms.section.age.p1"),
                    t(lang, "terms.section.age.p2"),
                    t(lang, "terms.section.age.p3"),
                    t(lang, "terms.section.age.p4"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.permitted.heading"),
                bullets: vec![
                    t(lang, "terms.section.permitted.p1"),
                    t(lang, "terms.section.permitted.p2"),
                    t(lang, "terms.section.permitted.p3"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.content.heading"),
                bullets: vec![
                    t(lang, "terms.section.content.p1"),
                    t(lang, "terms.section.content.p2"),
                    t(lang, "terms.section.content.p3"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.risks.heading"),
                bullets: vec![
                    t(lang, "terms.section.risks.p1"),
                    t(lang, "terms.section.risks.p2"),
                    t(lang, "terms.section.risks.p3"),
                    t(lang, "terms.section.risks.p4"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.payments.heading"),
                bullets: vec![
                    t(lang, "terms.section.payments.p1"),
                    t(lang, "terms.section.payments.p2"),
                    t(lang, "terms.section.payments.p3"),
                    t(lang, "terms.section.payments.p4"),
                    t(lang, "terms.section.payments.p5"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.thirdparty.heading"),
                bullets: vec![
                    t(lang, "terms.section.thirdparty.p1"),
                    t(lang, "terms.section.thirdparty.p2"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.marketplace.heading"),
                bullets: vec![
                    t(lang, "terms.section.marketplace.p1"),
                    t(lang, "terms.section.marketplace.p2"),
                    t(lang, "terms.section.marketplace.p3"),
                    t(lang, "terms.section.marketplace.p4"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.affiliates.heading"),
                bullets: vec![
                    t(lang, "terms.section.affiliates.p1"),
                    t(lang, "terms.section.affiliates.p2"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.availability.heading"),
                bullets: vec![
                    t(lang, "terms.section.availability.p1"),
                    t(lang, "terms.section.availability.p2"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.ip.heading"),
                bullets: vec![
                    t(lang, "terms.section.ip.p1"),
                    t(lang, "terms.section.ip.p2"),
                    t(lang, "terms.section.ip.p3"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.suspension.heading"),
                bullets: vec![
                    t(lang, "terms.section.suspension.p1"),
                    t(lang, "terms.section.suspension.p2"),
                    t(lang, "terms.section.suspension.p3"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.liability.heading"),
                bullets: vec![
                    t(lang, "terms.section.liability.p1"),
                    t(lang, "terms.section.liability.p2"),
                    t(lang, "terms.section.liability.p3"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.indemnification.heading"),
                bullets: vec![
                    t(lang, "terms.section.indemnification.p1"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.changes.heading"),
                bullets: vec![
                    t(lang, "terms.section.changes.p1"),
                    t(lang, "terms.section.changes.p2"),
                ],
            },
            TermsSection {
                title: t(lang, "terms.section.contact.heading"),
                bullets: vec![
                    t(lang, "terms.section.contact.p1"),
                ],
            },
        ],
    }
}

#[component]
pub fn TermsPage(lang: Language) -> Element {
    let language = lang;
    let copy = terms_copy(language);
    let seo_content = terms_seo(language);

    use_effect(move || {
        apply_seo(&seo_content);
    });

    rsx! {
        section { class: "gradient-bg legal-page",
            div { class: "legal-bg-orb legal-bg-orb-left" }
            div { class: "legal-bg-orb legal-bg-orb-right" }
            div { class: "container legal-shell",
                header { class: "legal-hero",
                    span { class: "legal-badge",
                        i { class: "fa fa-balance-scale" }
                        { t(language, "terms.badge") }
                    }
                    h1 { class: "legal-title", "{copy.title}" }
                    p { class: "legal-subtitle", "{copy.subtitle}" }
                    div { class: "legal-meta-grid",
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", { t(language, "terms.meta.updated") } }
                            p { class: "legal-meta-value", "{copy.last_updated}" }
                        }
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", { t(language, "terms.meta.coverage") } }
                            p { class: "legal-meta-value", { format!("{} {}", copy.sections.len(), t(language, "terms.meta.sections")) } }
                        }
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", { t(language, "terms.meta.related") } }
                            Link { class: "legal-meta-link", to: Route::PrivacyRoute { lang: language }, { t(language, "terms.meta.privacy_link") } }
                        }
                    }
                    div { class: "legal-notice legal-notice-warning", "{copy.ai_notice}" }
                }

                div { class: "legal-content-grid",
                    aside { class: "glass-card legal-sidebar",
                        h2 { class: "legal-sidebar-title", { t(language, "terms.on_this_page") } }
                        ul { class: "legal-toc-list",
                            for (index, section) in copy.sections.iter().enumerate() {
                                li {
                                    span { class: "legal-toc-index", "{index + 1}" }
                                    span { "{section.title}" }
                                }
                            }
                        }
                    }

                    div { class: "legal-sections",
                        for (index, section) in copy.sections.iter().enumerate() {
                            article { class: "glass-card legal-section-card",
                                div { class: "legal-section-title-row",
                                    span { class: "legal-section-index", "{index + 1}" }
                                    h3 { class: "legal-section-title", "{section.title}" }
                                }
                                ul { class: "legal-section-list",
                                    for bullet in section.bullets.iter() {
                                        li { "{bullet}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
