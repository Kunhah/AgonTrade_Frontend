use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, privacy_seo};

struct PolicySection {
    title: &'static str,
    bullets: Vec<&'static str>,
}

struct PolicyCopy {
    title: &'static str,
    subtitle: &'static str,
    last_updated: &'static str,
    ai_notice: &'static str,
    sections: Vec<PolicySection>,
}

fn privacy_copy(lang: Language) -> PolicyCopy {
    PolicyCopy {
        title: t(lang, "privacy.title"),
        subtitle: t(lang, "privacy.subtitle"),
        last_updated: t(lang, "privacy.last_updated"),
        ai_notice: t(lang, "privacy.ai_notice"),
        sections: vec![
            PolicySection {
                title: t(lang, "privacy.section.summary.heading"),
                bullets: vec![
                    t(lang, "privacy.section.summary.p1"),
                    t(lang, "privacy.section.summary.p2"),
                    t(lang, "privacy.section.summary.p3"),
                    t(lang, "privacy.section.summary.p4"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.data.heading"),
                bullets: vec![
                    t(lang, "privacy.section.data.p1"),
                    t(lang, "privacy.section.data.p2"),
                    t(lang, "privacy.section.data.p3"),
                    t(lang, "privacy.section.data.p4"),
                    t(lang, "privacy.section.data.p5"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.sources.heading"),
                bullets: vec![
                    t(lang, "privacy.section.sources.p1"),
                    t(lang, "privacy.section.sources.p2"),
                    t(lang, "privacy.section.sources.p3"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.use.heading"),
                bullets: vec![
                    t(lang, "privacy.section.use.p1"),
                    t(lang, "privacy.section.use.p2"),
                    t(lang, "privacy.section.use.p3"),
                    t(lang, "privacy.section.use.p4"),
                    t(lang, "privacy.section.use.p5"),
                    t(lang, "privacy.section.use.p6"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.legal.heading"),
                bullets: vec![
                    t(lang, "privacy.section.legal.p1"),
                    t(lang, "privacy.section.legal.p2"),
                    t(lang, "privacy.section.legal.p3"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.sharing.heading"),
                bullets: vec![
                    t(lang, "privacy.section.sharing.p1"),
                    t(lang, "privacy.section.sharing.p2"),
                    t(lang, "privacy.section.sharing.p3"),
                    t(lang, "privacy.section.sharing.p4"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.cookies.heading"),
                bullets: vec![
                    t(lang, "privacy.section.cookies.p1"),
                    t(lang, "privacy.section.cookies.p2"),
                    t(lang, "privacy.section.cookies.p3"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.sensitive.heading"),
                bullets: vec![
                    t(lang, "privacy.section.sensitive.p1"),
                    t(lang, "privacy.section.sensitive.p2"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.transfers.heading"),
                bullets: vec![
                    t(lang, "privacy.section.transfers.p1"),
                    t(lang, "privacy.section.transfers.p2"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.security.heading"),
                bullets: vec![
                    t(lang, "privacy.section.security.p1"),
                    t(lang, "privacy.section.security.p2"),
                    t(lang, "privacy.section.security.p3"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.retention.heading"),
                bullets: vec![
                    t(lang, "privacy.section.retention.p1"),
                    t(lang, "privacy.section.retention.p2"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.rights.heading"),
                bullets: vec![
                    t(lang, "privacy.section.rights.p1"),
                    t(lang, "privacy.section.rights.p2"),
                    t(lang, "privacy.section.rights.p3"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.thirdparty.heading"),
                bullets: vec![
                    t(lang, "privacy.section.thirdparty.p1"),
                    t(lang, "privacy.section.thirdparty.p2"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.updates.heading"),
                bullets: vec![
                    t(lang, "privacy.section.updates.p1"),
                    t(lang, "privacy.section.updates.p2"),
                ],
            },
            PolicySection {
                title: t(lang, "privacy.section.contact.heading"),
                bullets: vec![
                    t(lang, "privacy.section.contact.p1"),
                ],
            },
        ],
    }
}

#[component]
pub fn PrivacyPage(lang: Language) -> Element {
    let language = lang;
    let copy = privacy_copy(language);
    let seo_content = privacy_seo(language);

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
                        i { class: "fa fa-shield" }
                        { t(language, "privacy.badge") }
                    }
                    h1 { class: "legal-title", "{copy.title}" }
                    p { class: "legal-subtitle", "{copy.subtitle}" }
                    div { class: "legal-meta-grid",
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", { t(language, "privacy.meta.updated") } }
                            p { class: "legal-meta-value", "{copy.last_updated}" }
                        }
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", { t(language, "privacy.meta.coverage") } }
                            p { class: "legal-meta-value", { format!("{} {}", copy.sections.len(), t(language, "privacy.meta.sections")) } }
                        }
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", { t(language, "privacy.meta.related") } }
                            Link { class: "legal-meta-link", to: Route::TermsRoute { lang: language }, { t(language, "privacy.meta.terms_link") } }
                        }
                    }
                    div { class: "legal-notice legal-notice-warning", "{copy.ai_notice}" }
                }

                div { class: "legal-content-grid",
                    aside { class: "glass-card legal-sidebar",
                        h2 { class: "legal-sidebar-title", { t(language, "privacy.on_this_page") } }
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
