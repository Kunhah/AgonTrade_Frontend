use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::data::pricing_data::pricing_tiers;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, pricing_seo};

struct PricingFaq {
    question: &'static str,
    answer: &'static str,
}

fn pricing_faqs(lang: Language) -> Vec<PricingFaq> {
    vec![
        PricingFaq {
            question: t(lang, "pricing.faq.q1"),
            answer: t(lang, "pricing.faq.a1"),
        },
        PricingFaq {
            question: t(lang, "pricing.faq.q2"),
            answer: t(lang, "pricing.faq.a2"),
        },
        PricingFaq {
            question: t(lang, "pricing.faq.q3"),
            answer: t(lang, "pricing.faq.a3"),
        },
        PricingFaq {
            question: t(lang, "pricing.faq.q4"),
            answer: t(lang, "pricing.faq.a4"),
        },
    ]
}

#[component]
pub fn PricingPage(lang: Language) -> Element {
    let language = lang;
    let tiers = pricing_tiers();
    let faqs = pricing_faqs(language);
    let seo_content = pricing_seo(language);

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
                        i { class: "fa fa-tags" }
                        { t(language, "pricing.badge") }
                    }
                    h1 { class: "legal-title", { t(language, "pricing.title") } }
                    p { class: "legal-subtitle", { t(language, "pricing.subtitle") } }
                    div { class: "legal-notice", { t(language, "pricing.billing_note") } }
                }

                div {
                    style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 1.1rem; margin-top: 2rem;",
                    for tier in tiers.clone() {
                        div {
                            class: "glass-card",
                            style: format!(
                                "position: relative; display: flex; flex-direction: column; gap: 0.65rem; padding: 1.5rem; border-radius: 18px; border: 1px solid {}; background: {};",
                                tier.accent,
                                if tier.featured {
                                    format!("linear-gradient(155deg, {}, rgba(7, 18, 21, 0.96))", tier.accent.replace("0.72", "0.28"))
                                } else {
                                    "rgba(255,255,255,0.03)".to_string()
                                },
                            ),
                            if tier.featured {
                                span {
                                    style: "position: absolute; top: 1rem; right: 1rem; padding: 0.2rem 0.6rem; border-radius: 999px; font-size: 0.7rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em; color: #052e22; background: var(--accent-green);",
                                    { t(language, "pricing.featured") }
                                }
                            }
                            strong { style: "font-size: 1.1rem; color: var(--text-light); padding-right: 4rem;", { t(language, tier.name_key) } }
                            div { style: "font-size: 1.4rem; font-weight: 800; color: var(--text-light);", { t(language, tier.price_key) } }
                            div { style: "font-size: 0.9rem; color: var(--text-muted); line-height: 1.5; min-height: 2.4rem;", { t(language, tier.summary_key) } }
                            ul { style: "list-style: none; padding: 0; margin: 0.4rem 0 0; display: flex; flex-direction: column; gap: 0.5rem;",
                                for bullet_key in tier.bullet_keys {
                                    li { style: "display: flex; gap: 0.5rem; align-items: flex-start; color: var(--text-muted); font-size: 0.88rem; line-height: 1.45;",
                                        i { class: "fa fa-check", style: "color: var(--accent-green); margin-top: 0.2rem;" }
                                        span { { t(language, bullet_key) } }
                                    }
                                }
                            }
                            if tier.contact_sales {
                                Link {
                                    class: "btn btn-primary-custom",
                                    style: "margin-top: auto;",
                                    to: Route::BusinessRequestRoute { lang: language },
                                    { t(language, "pricing.cta.contact_sales") }
                                }
                            } else {
                                Link {
                                    class: if tier.featured { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                    style: "margin-top: auto;",
                                    to: Route::RegisterRoute { lang: language },
                                    { t(language, "pricing.cta.start") }
                                }
                            }
                        }
                    }
                }

                div { class: "legal-sections", style: "margin-top: 2.6rem;",
                    h2 { class: "legal-section-title", style: "margin-bottom: 1rem;", { t(language, "pricing.faq.title") } }
                    for faq in faqs.iter() {
                        article { class: "glass-card legal-section-card",
                            h3 { class: "legal-section-title", "{faq.question}" }
                            p { style: "margin: 0.4rem 0 0; color: var(--text-muted); line-height: 1.6;", "{faq.answer}" }
                        }
                    }
                }

                div { style: "margin-top: 2.4rem; text-align: center; display: flex; gap: 0.9rem; justify-content: center; flex-wrap: wrap;",
                    Link {
                        class: "btn btn-primary-custom btn-lg",
                        to: Route::RegisterRoute { lang: language },
                        { t(language, "pricing.cta.primary") }
                    }
                    Link {
                        class: "btn btn-outline-custom btn-lg",
                        to: Route::SupportRoute { lang: language },
                        { t(language, "pricing.cta.support") }
                    }
                }
            }
        }
    }
}
