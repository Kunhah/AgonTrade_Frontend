use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::components::business_contact::BusinessContactLink;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, support_seo};

// Same team address as the home page and legal pages. agontrade.com is not our domain.
const SUPPORT_EMAIL: &str = "contato@agontrade.io";

struct SupportFaq {
    question: &'static str,
    answer: &'static str,
}

fn support_faqs(lang: Language) -> Vec<SupportFaq> {
    vec![
        SupportFaq { question: t(lang, "support.faq.q1"), answer: t(lang, "support.faq.a1") },
        SupportFaq { question: t(lang, "support.faq.q2"), answer: t(lang, "support.faq.a2") },
        SupportFaq { question: t(lang, "support.faq.q3"), answer: t(lang, "support.faq.a3") },
        SupportFaq { question: t(lang, "support.faq.q4"), answer: t(lang, "support.faq.a4") },
        SupportFaq { question: t(lang, "support.faq.q5"), answer: t(lang, "support.faq.a5") },
        SupportFaq { question: t(lang, "support.faq.q6"), answer: t(lang, "support.faq.a6") },
        SupportFaq { question: t(lang, "support.faq.q7"), answer: t(lang, "support.faq.a7") },
    ]
}

#[component]
pub fn SupportPage(lang: Language) -> Element {
    let language = lang;
    let faqs = support_faqs(language);
    let seo_content = support_seo(language);

    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mailto = format!("mailto:{}", SUPPORT_EMAIL);

    rsx! {
        section { class: "gradient-bg legal-page",
            div { class: "legal-bg-orb legal-bg-orb-left" }
            div { class: "legal-bg-orb legal-bg-orb-right" }
            div { class: "container legal-shell",
                header { class: "legal-hero",
                    span { class: "legal-badge",
                        i { class: "fa fa-life-ring" }
                        { t(language, "support.badge") }
                    }
                    h1 { class: "legal-title", { t(language, "support.title") } }
                    p { class: "legal-subtitle", { t(language, "support.subtitle") } }
                }

                div { class: "legal-sections",
                    h2 { class: "legal-section-title", style: "margin-bottom: 1rem;", { t(language, "support.faq.title") } }
                    for faq in faqs.iter() {
                        article { class: "glass-card legal-section-card",
                            h3 { class: "legal-section-title", "{faq.question}" }
                            p { style: "margin: 0.4rem 0 0; color: var(--text-muted); line-height: 1.6;", "{faq.answer}" }
                        }
                    }
                }

                div { class: "glass-card legal-section-card", style: "margin-top: 2rem;",
                    h2 { class: "legal-section-title", { t(language, "support.contact.title") } }
                    p { style: "margin: 0.5rem 0 1rem; color: var(--text-muted); line-height: 1.6;", { t(language, "support.contact.body") } }
                    div { style: "display: flex; gap: 0.9rem; flex-wrap: wrap; align-items: center;",
                        a { class: "btn btn-primary-custom", href: "{mailto}",
                            i { class: "fa fa-envelope", style: "margin-right: 0.45rem;" }
                            "{SUPPORT_EMAIL}"
                        }
                        BusinessContactLink {
                            lang: language,
                            class: "btn btn-outline-custom".to_string(),
                            style: None,
                            label: t(language, "support.contact.enterprise").to_string(),
                        }
                    }
                }
                // NOTE: A community section (Discord/Telegram) was intentionally
                // omitted — official invite links don't exist yet, and shipping
                // dead links on a live support page is worse than none. Add a
                // section here once real invites are available (the
                // `support.community.*` i18n keys are already in place).
            }
        }
    }
}
