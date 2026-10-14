//! `/tools/position-size` — the Trade Risk Card, online.
//!
//! The same arithmetic as the downloadable card in `static/downloads`, ported
//! to Rust so the two cannot drift: size from the stop, fees folded into the
//! per-unit risk, and a target quoted as a multiple of the risk actually taken.
//!
//! Nothing here touches the network except the meter. Account equity is the
//! most personal number a trader types, and this tool never learns it.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::free_tool_gate::{fetch_quota, spend, AccountWall, QuotaBadge, Spend, ToolQuota};
use crate::i18n::Language;
use crate::pages::tools::{tools_text, OtherTools, RISK_CARD};
use crate::seo::{apply_seo, risk_card_tool_seo};

/// One sizing, fully determined by the inputs.
#[derive(Clone, Debug, PartialEq)]
pub struct Sizing {
    /// Cash the trade risks if the stop fills.
    pub loss: f64,
    pub size: f64,
    pub notional: f64,
    /// Price distance between entry and stop.
    pub unit_risk: f64,
    pub fee_cost: f64,
    pub target: f64,
    pub reward: f64,
    /// Reward over risk *after* fees — the number that decides whether the
    /// trade is worth taking, and usually below the R multiple the user asked
    /// for.
    pub effective_rr: f64,
}

/// Inputs a user can get wrong, named so the page can say which.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SizingError {
    NotPositive,
    StopOnWrongSide { long: bool },
}

/// Size a trade from its stop.
///
/// Fees are charged per unit at entry and folded into the denominator rather
/// than subtracted afterwards: a position sized on the raw stop distance and
/// *then* charged fees loses more than the limit it was sized to respect.
pub fn size_trade(
    equity: f64,
    risk_percent: f64,
    entry: f64,
    stop: f64,
    multiple: f64,
    fee_percent: f64,
    long: bool,
) -> Result<Sizing, SizingError> {
    let finite = [equity, risk_percent, entry, stop, multiple, fee_percent]
        .iter()
        .all(|value| value.is_finite());
    if !finite
        || equity <= 0.0
        || risk_percent <= 0.0
        || entry <= 0.0
        || stop <= 0.0
        || multiple <= 0.0
        || fee_percent < 0.0
    {
        return Err(SizingError::NotPositive);
    }
    if (long && stop >= entry) || (!long && stop <= entry) {
        return Err(SizingError::StopOnWrongSide { long });
    }

    let loss = equity * risk_percent / 100.0;
    let unit_risk = (entry - stop).abs();
    let fee_per_unit = entry * fee_percent / 100.0;
    let size = loss / (unit_risk + fee_per_unit);
    let target = if long {
        entry + unit_risk * multiple
    } else {
        entry - unit_risk * multiple
    };
    let reward = size * (unit_risk * multiple - fee_per_unit);

    Ok(Sizing {
        loss,
        size,
        notional: size * entry,
        unit_risk,
        fee_cost: size * fee_per_unit,
        target,
        reward,
        effective_rr: reward / loss,
    })
}

fn parse(value: &str) -> f64 {
    value.trim().replace(',', "").parse::<f64>().unwrap_or(f64::NAN)
}

/// Two decimals, thousands separated — the card is read, not exported.
fn money(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    let negative = value < 0.0;
    let rounded = format!("{:.2}", value.abs());
    let (whole, fraction) = rounded.split_once('.').unwrap_or((rounded.as_str(), "00"));
    let mut grouped = String::new();
    for (index, character) in whole.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(character);
    }
    let whole: String = grouped.chars().rev().collect();
    format!("{}{whole}.{fraction}", if negative { "-" } else { "" })
}

fn card_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "title" => "Size the trade before you take it.",
            "subtitle" => "Your account size, an entry, a stop and the loss you accept. Out comes the position size that keeps the loss where you put it — fees included, because a size that ignores them breaks its own limit.",
            "side" => "Side",
            "long" => "Long",
            "short" => "Short",
            "equity" => "Account size",
            "risk" => "Risk per trade (%)",
            "entry" => "Entry price",
            "stop" => "Stop price",
            "multiple" => "Target (R multiple)",
            "fees" => "Round-trip fee (%)",
            "calculate" => "Calculate",
            "error.numbers" => "Enter positive numbers in every field. Fees may be zero.",
            "error.long_stop" => "For a long, the stop has to sit below the entry.",
            "error.short_stop" => "For a short, the stop has to sit above the entry.",
            "out.loss" => "Risked if stopped out",
            "out.size" => "Position size (units)",
            "out.notional" => "Notional at entry",
            "out.unit_risk" => "Entry to stop",
            "out.fees" => "Fees on this position",
            "out.target" => "Target price",
            "out.reward" => "Profit at target",
            "out.rr" => "Reward : risk after fees",
            "note" => "The loss figure assumes the stop fills at its price. In a gap or a thin book it will not, which is the argument for sizing below the maximum you can bear rather than at it.",
            _ => key,
        },
        Language::PtBr => match key {
            "title" => "Dimensione o trade antes de entrar.",
            "subtitle" => "Seu patrimonio, uma entrada, um stop e a perda que voce aceita. Sai o tamanho de posicao que mantem a perda onde voce definiu — com taxas, porque um tamanho que as ignora rompe o proprio limite.",
            "side" => "Direcao",
            "long" => "Compra",
            "short" => "Venda",
            "equity" => "Tamanho da conta",
            "risk" => "Risco por trade (%)",
            "entry" => "Preco de entrada",
            "stop" => "Preco do stop",
            "multiple" => "Alvo (multiplo de R)",
            "fees" => "Taxa ida e volta (%)",
            "calculate" => "Calcular",
            "error.numbers" => "Preencha todos os campos com numeros positivos. A taxa pode ser zero.",
            "error.long_stop" => "Em uma compra, o stop precisa ficar abaixo da entrada.",
            "error.short_stop" => "Em uma venda, o stop precisa ficar acima da entrada.",
            "out.loss" => "Risco se o stop for acionado",
            "out.size" => "Tamanho da posicao (unidades)",
            "out.notional" => "Nocional na entrada",
            "out.unit_risk" => "Da entrada ao stop",
            "out.fees" => "Taxas nesta posicao",
            "out.target" => "Preco alvo",
            "out.reward" => "Lucro no alvo",
            "out.rr" => "Retorno : risco apos taxas",
            "note" => "O valor de perda assume que o stop executa no preco. Em um gap ou livro fino isso nao acontece — motivo para dimensionar abaixo do maximo que voce suporta, e nao nele.",
            _ => card_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "title" => "Dimensiona la operacion antes de abrirla.",
            "subtitle" => "Tu capital, una entrada, un stop y la perdida que aceptas. Sale el tamano de posicion que mantiene la perdida donde la pusiste — con comisiones, porque un tamano que las ignora rompe su propio limite.",
            "side" => "Direccion",
            "long" => "Largo",
            "short" => "Corto",
            "equity" => "Tamano de la cuenta",
            "risk" => "Riesgo por operacion (%)",
            "entry" => "Precio de entrada",
            "stop" => "Precio del stop",
            "multiple" => "Objetivo (multiplo de R)",
            "fees" => "Comision ida y vuelta (%)",
            "calculate" => "Calcular",
            "error.numbers" => "Introduce numeros positivos en todos los campos. La comision puede ser cero.",
            "error.long_stop" => "En un largo, el stop debe quedar por debajo de la entrada.",
            "error.short_stop" => "En un corto, el stop debe quedar por encima de la entrada.",
            "out.loss" => "Riesgo si salta el stop",
            "out.size" => "Tamano de posicion (unidades)",
            "out.notional" => "Nocional en la entrada",
            "out.unit_risk" => "De la entrada al stop",
            "out.fees" => "Comisiones de esta posicion",
            "out.target" => "Precio objetivo",
            "out.reward" => "Beneficio en el objetivo",
            "out.rr" => "Beneficio : riesgo tras comisiones",
            "note" => "La cifra de perdida supone que el stop se ejecuta a su precio. En un hueco o un libro fino no lo hara, que es el argumento para dimensionar por debajo del maximo que puedes soportar.",
            _ => card_text(Language::EnUs, key),
        },
    }
}

#[component]
pub fn RiskCardToolPage(lang: Language) -> Element {
    let seo_content = risk_card_tool_seo(lang);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut long = use_signal(|| true);
    let equity = use_signal(|| "10000".to_string());
    let risk = use_signal(|| "1".to_string());
    let entry = use_signal(String::new);
    let stop = use_signal(String::new);
    let multiple = use_signal(|| "2".to_string());
    let fees = use_signal(|| "0.1".to_string());

    let mut result = use_signal(|| None::<Sizing>);
    let mut error = use_signal(String::new);
    let mut quota = use_signal(|| ToolQuota::unmetered(RISK_CARD));
    let mut walled = use_signal(|| false);

    use_future(move || async move {
        let current = fetch_quota(RISK_CARD).await;
        walled.set(current.metered && current.requires_account);
        quota.set(current);
    });

    let calculate = move |_| {
        let inputs = (
            parse(&equity.read()),
            parse(&risk.read()),
            parse(&entry.read()),
            parse(&stop.read()),
            parse(&multiple.read()),
            parse(&fees.read()),
            *long.read(),
        );
        // Validate before spending a run: a typo should not cost an allowance.
        match size_trade(inputs.0, inputs.1, inputs.2, inputs.3, inputs.4, inputs.5, inputs.6) {
            Err(SizingError::NotPositive) => {
                result.set(None);
                error.set(card_text(lang, "error.numbers").to_string());
                return;
            }
            Err(SizingError::StopOnWrongSide { long }) => {
                result.set(None);
                error.set(
                    card_text(lang, if long { "error.long_stop" } else { "error.short_stop" })
                        .to_string(),
                );
                return;
            }
            Ok(sizing) => {
                error.set(String::new());
                spawn(async move {
                    match spend(RISK_CARD).await {
                        Spend::Allowed(current) => {
                            quota.set(current);
                            result.set(Some(sizing));
                        }
                        Spend::Exhausted(current) => {
                            quota.set(current);
                            walled.set(true);
                            result.set(None);
                        }
                    }
                });
            }
        }
    };

    let sizing = result.read().clone();
    let is_walled = *walled.read();

    rsx! {
        div { class: "tools-page gradient-bg",
            section { class: "tool-hero",
                div { class: "container",
                    p { class: "agon-kicker", { tools_text(lang, "shell.private") } }
                    h1 { class: "tools-title", { card_text(lang, "title") } }
                    p { class: "tools-subtitle", { card_text(lang, "subtitle") } }
                    QuotaBadge { lang, quota: quota.read().clone() }
                }
            }
            section { class: "container tool-body",
                if is_walled {
                    AccountWall { lang }
                } else {
                    div { class: "tool-form agon-panel",
                        div { class: "tool-field",
                            label { class: "form-label", { card_text(lang, "side") } }
                            select {
                                class: "form-input",
                                onchange: move |event| long.set(event.value() == "long"),
                                option { value: "long", { card_text(lang, "long") } }
                                option { value: "short", { card_text(lang, "short") } }
                            }
                        }
                        NumberField { label: card_text(lang, "equity"), value: equity, placeholder: "10000" }
                        NumberField { label: card_text(lang, "risk"), value: risk, placeholder: "1" }
                        NumberField { label: card_text(lang, "entry"), value: entry, placeholder: "64250" }
                        NumberField { label: card_text(lang, "stop"), value: stop, placeholder: "62800" }
                        NumberField { label: card_text(lang, "multiple"), value: multiple, placeholder: "2" }
                        NumberField { label: card_text(lang, "fees"), value: fees, placeholder: "0.1" }
                        button {
                            class: "btn btn-primary-custom tool-submit",
                            r#type: "button",
                            onclick: calculate,
                            { card_text(lang, "calculate") }
                        }
                        if !error.read().is_empty() {
                            p { class: "tool-error", "{error}" }
                        }
                    }

                    if let Some(sizing) = sizing {
                        div { class: "tool-results agon-panel",
                            ResultRow { label: card_text(lang, "out.loss"), value: money(sizing.loss), emphasis: true }
                            ResultRow { label: card_text(lang, "out.size"), value: money(sizing.size), emphasis: true }
                            ResultRow { label: card_text(lang, "out.notional"), value: money(sizing.notional), emphasis: false }
                            ResultRow { label: card_text(lang, "out.unit_risk"), value: money(sizing.unit_risk), emphasis: false }
                            ResultRow { label: card_text(lang, "out.fees"), value: money(sizing.fee_cost), emphasis: false }
                            ResultRow { label: card_text(lang, "out.target"), value: money(sizing.target), emphasis: false }
                            ResultRow { label: card_text(lang, "out.reward"), value: money(sizing.reward), emphasis: false }
                            ResultRow {
                                label: card_text(lang, "out.rr"),
                                value: if sizing.effective_rr.is_finite() { format!("{} : 1", money(sizing.effective_rr)) } else { "—".to_string() },
                                emphasis: true,
                            }
                            p { class: "tool-note", { card_text(lang, "note") } }
                        }
                    }
                }
            }
            OtherTools { lang, current: RISK_CARD.to_string() }
        }
    }
}

#[component]
fn NumberField(label: String, value: Signal<String>, placeholder: String) -> Element {
    let mut value = value;
    rsx! {
        div { class: "tool-field",
            label { class: "form-label", "{label}" }
            input {
                class: "form-input",
                r#type: "text",
                inputmode: "decimal",
                value: "{value.read()}",
                placeholder: "{placeholder}",
                oninput: move |event| value.set(event.value()),
            }
        }
    }
}

#[component]
fn ResultRow(label: String, value: String, emphasis: bool) -> Element {
    rsx! {
        div { class: if emphasis { "tool-result tool-result--strong" } else { "tool-result" },
            span { class: "tool-result-label", "{label}" }
            span { class: "tool-result-value", "{value}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fees_come_out_of_the_size_not_the_limit() {
        // 1% of 10,000 is 100 at risk; entry to stop is 100, so a fee-free
        // size is exactly 1 unit. Charging 0.1% at entry (64.25 a unit here is
        // deliberately avoided — round numbers keep the assertion readable).
        let free = size_trade(10_000.0, 1.0, 1_000.0, 900.0, 2.0, 0.0, true).expect("valid");
        assert!((free.size - 1.0).abs() < 1e-9);
        assert!((free.loss - 100.0).abs() < 1e-9);

        let charged = size_trade(10_000.0, 1.0, 1_000.0, 900.0, 2.0, 1.0, true).expect("valid");
        // A 1% fee on a 1,000 entry is 10 a unit, so each unit now risks 110.
        assert!((charged.size - 100.0 / 110.0).abs() < 1e-9);
        assert!(
            charged.size < free.size,
            "fees must shrink the position, not the limit"
        );
        assert!((charged.loss - 100.0).abs() < 1e-9);
    }

    #[test]
    fn the_reward_ratio_is_quoted_after_fees() {
        let sizing = size_trade(10_000.0, 1.0, 1_000.0, 900.0, 2.0, 1.0, true).expect("valid");
        assert!(
            sizing.effective_rr < 2.0,
            "a 2R target cannot still be 2R once fees are paid"
        );
        assert!((sizing.target - 1_200.0).abs() < 1e-9);
    }

    #[test]
    fn a_short_targets_downward_and_rejects_a_stop_below_entry() {
        let sizing = size_trade(10_000.0, 1.0, 1_000.0, 1_100.0, 2.0, 0.0, false).expect("valid");
        assert!((sizing.target - 800.0).abs() < 1e-9);

        assert_eq!(
            size_trade(10_000.0, 1.0, 1_000.0, 900.0, 2.0, 0.0, false),
            Err(SizingError::StopOnWrongSide { long: false })
        );
        assert_eq!(
            size_trade(10_000.0, 1.0, 1_000.0, 1_100.0, 2.0, 0.0, true),
            Err(SizingError::StopOnWrongSide { long: true })
        );
    }

    #[test]
    fn nonsense_input_is_refused_rather_than_sized() {
        assert_eq!(
            size_trade(0.0, 1.0, 100.0, 90.0, 2.0, 0.0, true),
            Err(SizingError::NotPositive)
        );
        assert_eq!(
            size_trade(f64::NAN, 1.0, 100.0, 90.0, 2.0, 0.0, true),
            Err(SizingError::NotPositive)
        );
        assert_eq!(
            size_trade(10_000.0, 1.0, 100.0, 90.0, 2.0, -0.1, true),
            Err(SizingError::NotPositive)
        );
    }

    #[test]
    fn money_groups_thousands_and_survives_infinities() {
        assert_eq!(money(1_234_567.891), "1,234,567.89");
        assert_eq!(money(-42.5), "-42.50");
        assert_eq!(money(0.0), "0.00");
        assert_eq!(money(f64::INFINITY), "—");
    }
}
