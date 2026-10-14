//! Price, billing period and renewal rule, shown right next to every
//! subscribe / checkout button (CDC art. 6 III and 31; Decreto 7.962/2013
//! art. 2 and 4). The renewal notice it promises is sent by the backend's
//! `renewal_notices` worker.
//!
//! Self-serve checkout is switched off for now (PRICING-DISABLED), so the only
//! user is the dormant pricing page. Any checkout button that comes back must
//! render this next to it.
#![allow(dead_code)]

use dioxus::prelude::*;

use crate::i18n::{t, Language};

#[component]
pub fn SubscriptionTerms(
    lang: Language,
    /// Display price for one billing period, e.g. "$34,70".
    price: String,
    /// `monthly`, `annual` or `annual_installments`.
    billing_period: String,
    /// `card` renews automatically; `pix` / `crypto` / `boleto` do not.
    payment_method: String,
) -> Element {
    let annual = billing_period == "annual";
    let period = t(
        lang,
        if annual {
            "subscription.terms.period.annual"
        } else {
            "subscription.terms.period.monthly"
        },
    );
    let renewal = t(
        lang,
        match (payment_method.as_str(), annual) {
            ("card", true) => "subscription.terms.renewal.card_annual",
            ("card", false) => "subscription.terms.renewal.card_monthly",
            _ => "subscription.terms.renewal.manual",
        },
    );
    rsx! {
        div { class: "eq-subscription-terms", style: "margin-top: 0.5rem; font-size: 0.82rem; line-height: 1.5; color: var(--text-muted);",
            p { style: "margin: 0; color: var(--text-light); font-weight: 600;",
                "{price} · {period}"
            }
            p { style: "margin: 0.2rem 0 0;", "{renewal}" }
            p { style: "margin: 0.2rem 0 0;", { t(lang, "subscription.terms.taxes") } }
        }
    }
}
