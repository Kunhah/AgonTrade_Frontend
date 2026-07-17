use dioxus::prelude::*;

use crate::i18n::Language;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BillingCycle {
    Monthly,
    AnnualUpfront,
    AnnualInstallments,
}

#[derive(Props, Clone, PartialEq)]
pub struct BillingCycleSelectorProps {
    pub lang: Language,
    pub selected: BillingCycle,
    pub on_change: EventHandler<BillingCycle>,
    pub title: &'static str,
    pub monthly_label: &'static str,
    pub annual_upfront_label: &'static str,
    pub annual_installments_label: &'static str,
    #[props(default)]
    pub helper_text: Option<&'static str>,
    /// Whether to render the "yearly upfront" (pay-once) option. Defaults to true.
    /// The landing page hides it so the default per-month annual price leads.
    #[props(default = true)]
    pub show_annual_upfront: bool,
}

#[component]
pub fn BillingCycleSelector(props: BillingCycleSelectorProps) -> Element {
    let _ = props.lang;
    let selected = props.selected;
    let on_change_monthly = {
        let on_change = props.on_change.clone();
        move |_| on_change.call(BillingCycle::Monthly)
    };
    let on_change_annual_upfront = {
        let on_change = props.on_change.clone();
        move |_| on_change.call(BillingCycle::AnnualUpfront)
    };
    let on_change_annual_installments = {
        let on_change = props.on_change.clone();
        move |_| on_change.call(BillingCycle::AnnualInstallments)
    };

    rsx! {
        p {
            class: "mb-2 text-uppercase",
            style: "letter-spacing: 1px; font-size: 0.85rem; color: rgba(255,255,255,0.7);",
            "{props.title}"
        }
        div { class: "d-flex", style: "gap: 0.5rem;",
            button {
                r#type: "button",
                class: format!("btn {}", if matches!(selected, BillingCycle::Monthly) { "btn-primary-custom" } else { "btn-outline-custom" }),
                style: "width: 118px; padding: 0.6rem 0.7rem; border-radius: 12px;",
                onclick: on_change_monthly,
                "{props.monthly_label}"
            }
            if props.show_annual_upfront {
                button {
                    r#type: "button",
                    class: format!("btn {}", if matches!(selected, BillingCycle::AnnualUpfront) { "btn-primary-custom" } else { "btn-outline-custom" }),
                    style: "width: 118px; padding: 0.6rem 0.7rem; border-radius: 12px;",
                    onclick: on_change_annual_upfront,
                    "{props.annual_upfront_label}"
                }
            }
            button {
                r#type: "button",
                class: format!("btn {}", if matches!(selected, BillingCycle::AnnualInstallments) { "btn-primary-custom" } else { "btn-outline-custom" }),
                style: "width: 150px; padding: 0.6rem 0.7rem; border-radius: 12px;",
                onclick: on_change_annual_installments,
                "{props.annual_installments_label}"
            }
        }
        if let Some(helper_text) = props.helper_text {
            p { class: "mt-2", style: "color: rgba(255,255,255,0.65); font-size: 0.9rem;", "{helper_text}" }
        }
    }
}
