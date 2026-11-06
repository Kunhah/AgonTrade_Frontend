//! `/tools/portfolio-backtest` — buy and hold, measured.
//!
//! Pick a handful of coins, pick weights, pick how far back to start: the tool
//! replays daily closes and reports what holding would have returned and what
//! it cost in drawdown along the way. It is the boring benchmark every active
//! strategy has to beat, and most do not.
//!
//! # What it is honest about
//!
//! * Daily closes only. Nothing intraday, so a stop that would have triggered
//!   mid-day is invisible — which is fine, because holding has no stop.
//! * Rebalancing is charged. A monthly rebalance is trades, and trades pay
//!   fees; a backtest that rebalances for free reports a strategy nobody can
//!   run.
//! * Survivorship is not corrected. The symbols are the ones you type, and
//!   you are typing them knowing they still exist today. That flatters every
//!   basket of alts and the page says so.
//!
//! Prices come from Binance's public daily klines, fetched by the browser
//! directly. Nothing about the portfolio reaches our servers.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::free_tool_gate::{fetch_quota, AccountWall, QuotaBadge, ToolQuota};
// The run is spent from inside the browser-only path; on a native build
// (SSG prerender, tests) nothing here calls the meter.
#[cfg(target_arch = "wasm32")]
use crate::components::free_tool_gate::{spend, Spend};
use crate::i18n::Language;
use crate::pages::tools::{tools_text, OtherTools, ToolFaq, PORTFOLIO_BACKTEST};
use crate::seo::{apply_seo, portfolio_tool_seo};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

/// How often the basket is dragged back to its target weights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rebalance {
    /// True buy and hold: winners are allowed to take over the portfolio.
    Never,
    /// Every 30 bars, charged at the fee rate.
    Monthly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssetResult {
    pub symbol: String,
    pub weight: f64,
    /// The asset's own return over the window, independent of the weighting.
    pub return_percent: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PortfolioResult {
    pub days: usize,
    pub final_value: f64,
    pub total_return_percent: f64,
    /// Annualised from the actual window length, so a 90-day test is not
    /// quoted as if it ran a year.
    pub cagr_percent: f64,
    pub max_drawdown_percent: f64,
    pub annual_volatility_percent: f64,
    pub best_day_percent: f64,
    pub worst_day_percent: f64,
    /// What rebalancing cost in fees, in currency. Zero when never rebalanced.
    pub fees_paid: f64,
    pub assets: Vec<AssetResult>,
    /// Daily equity, for the chart.
    pub equity: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PortfolioError {
    NoAssets,
    BadWeights,
    TooShort,
}

/// One series per asset, each a run of daily closes, oldest first.
///
/// Series are aligned on their tails: an asset listed later than the others
/// has a shorter history, and the honest window is the one every asset was
/// trading in. Padding the short one would invent a price.
pub fn backtest(
    series: &[Vec<f64>],
    weights: &[f64],
    capital: f64,
    rebalance: Rebalance,
    fee_percent: f64,
) -> Result<PortfolioResult, PortfolioError> {
    if series.is_empty() || series.len() != weights.len() {
        return Err(PortfolioError::NoAssets);
    }
    let total_weight: f64 = weights.iter().sum();
    if !total_weight.is_finite()
        || total_weight <= 0.0
        || weights.iter().any(|weight| *weight < 0.0)
        || capital <= 0.0
        || !capital.is_finite()
        || fee_percent < 0.0
        || !fee_percent.is_finite()
    {
        return Err(PortfolioError::BadWeights);
    }
    let length = series.iter().map(|prices| prices.len()).min().unwrap_or(0);
    if length < 2 {
        return Err(PortfolioError::TooShort);
    }
    if series
        .iter()
        .any(|prices| prices[prices.len() - length..].iter().any(|p| !(*p > 0.0)))
    {
        return Err(PortfolioError::TooShort);
    }

    let aligned: Vec<&[f64]> = series
        .iter()
        .map(|prices| &prices[prices.len() - length..])
        .collect();
    let normalised: Vec<f64> = weights.iter().map(|w| w / total_weight).collect();

    let mut units: Vec<f64> = aligned
        .iter()
        .zip(&normalised)
        .map(|(prices, weight)| capital * weight / prices[0])
        .collect();
    let mut equity = Vec::with_capacity(length);
    let mut fees_paid = 0.0;

    for index in 0..length {
        let mut value = 0.0;
        for (asset, prices) in aligned.iter().enumerate() {
            value += units[asset] * prices[index];
        }

        // Rebalance on the close, after the day's value is known, so the
        // reported equity is what the portfolio was worth before the trades
        // and the fee lands on the following day like a real settlement.
        if rebalance == Rebalance::Monthly && index > 0 && index % 30 == 0 && value > 0.0 {
            let mut turnover = 0.0;
            for (asset, prices) in aligned.iter().enumerate() {
                let held = units[asset] * prices[index];
                let target = value * normalised[asset];
                turnover += (target - held).abs();
            }
            // Every unit of drift is one sale and one purchase; the fee is
            // charged once per side, so half the gross drift is the traded
            // notional.
            let cost = turnover / 2.0 * fee_percent / 100.0;
            fees_paid += cost;
            let after = value - cost;
            for (asset, prices) in aligned.iter().enumerate() {
                units[asset] = after * normalised[asset] / prices[index];
            }
        }

        equity.push(value);
    }

    let final_value = *equity.last().unwrap_or(&capital);
    let total_return = (final_value / capital - 1.0) * 100.0;
    let years = (length - 1) as f64 / 365.0;
    let cagr = if years > 0.0 && final_value > 0.0 {
        ((final_value / capital).powf(1.0 / years) - 1.0) * 100.0
    } else {
        0.0
    };

    let mut peak = equity[0];
    let mut max_drawdown = 0.0_f64;
    for value in &equity {
        peak = peak.max(*value);
        if peak > 0.0 {
            max_drawdown = max_drawdown.max((peak - value) / peak * 100.0);
        }
    }

    let daily: Vec<f64> = equity
        .windows(2)
        .map(|pair| pair[1] / pair[0] - 1.0)
        .collect();
    let mean = daily.iter().sum::<f64>() / daily.len().max(1) as f64;
    let variance = daily
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / daily.len().max(1) as f64;
    let annual_volatility = variance.sqrt() * (365.0_f64).sqrt() * 100.0;

    Ok(PortfolioResult {
        days: length,
        final_value,
        total_return_percent: total_return,
        cagr_percent: cagr,
        max_drawdown_percent: max_drawdown,
        annual_volatility_percent: annual_volatility,
        best_day_percent: daily.iter().copied().fold(f64::NEG_INFINITY, f64::max) * 100.0,
        worst_day_percent: daily.iter().copied().fold(f64::INFINITY, f64::min) * 100.0,
        fees_paid,
        assets: Vec::new(),
        equity,
    })
}

fn number(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    format!("{value:.2}")
}

fn percent(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    format!("{value:+.2}%")
}

/// Daily closes for one symbol, newest last.
#[cfg(target_arch = "wasm32")]
async fn fetch_closes(symbol: &str, days: usize) -> Result<Vec<f64>, String> {
    use serde_json::Value;
    let url = format!(
        "https://api.binance.com/api/v3/klines?symbol={}&interval=1d&limit={}",
        symbol.to_uppercase(),
        days.clamp(2, 1000)
    );
    let window = web_sys::window().ok_or("No window")?;
    let response = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(&url))
        .await
        .map_err(|_| format!("{symbol}: the price feed did not answer"))?;
    let response: web_sys::Response = response
        .dyn_into()
        .map_err(|_| format!("{symbol}: unreadable reply"))?;
    if !response.ok() {
        // 400 from Binance means the pair does not exist, which is the only
        // failure a user can act on, so it is named rather than logged.
        return Err(format!("{symbol}: no such pair on Binance"));
    }
    let json = wasm_bindgen_futures::JsFuture::from(
        response.json().map_err(|_| format!("{symbol}: unreadable reply"))?,
    )
    .await
    .map_err(|_| format!("{symbol}: unreadable reply"))?;
    let value: Value = serde_wasm_bindgen::from_value(json)
        .map_err(|_| format!("{symbol}: unreadable reply"))?;
    let rows = value
        .as_array()
        .ok_or_else(|| format!("{symbol}: unreadable reply"))?;
    let closes: Vec<f64> = rows
        .iter()
        .filter_map(|row| row.as_array()?.get(4)?.as_str()?.parse::<f64>().ok())
        .collect();
    if closes.len() < 2 {
        return Err(format!("{symbol}: not enough history"));
    }
    Ok(closes)
}

fn portfolio_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "title" => "What would holding have done?",
            "subtitle" => "Pick a basket, pick a window, and see the return, the drawdown and the volatility of simply holding it. This is the benchmark an active strategy has to beat — and the one most of them quietly lose to.",
            "assets" => "Basket",
            "symbol" => "Pair",
            "weight" => "Weight",
            "add" => "Add an asset",
            "remove" => "Remove",
            "capital" => "Starting capital",
            "window" => "Window",
            "rebalance" => "Rebalancing",
            "rebalance.never" => "None — pure buy and hold",
            "rebalance.monthly" => "Monthly, back to target weights",
            "fees" => "Fee per trade (%)",
            "run" => "Run the backtest",
            "running" => "Fetching daily closes…",
            "error.weights" => "Give every asset a positive weight, and a starting capital above zero.",
            "error.short" => "Not enough overlapping history for that basket. Try a shorter window or drop the newest listing.",
            "days.90" => "90 days",
            "days.180" => "180 days",
            "days.365" => "1 year",
            "days.730" => "2 years",
            "days.1000" => "1000 days",
            "out.final" => "Final value",
            "out.return" => "Total return",
            "out.cagr" => "Annualised return",
            "out.drawdown" => "Maximum drawdown",
            "out.vol" => "Annualised volatility",
            "out.best" => "Best day",
            "out.worst" => "Worst day",
            "out.fees" => "Paid in rebalancing fees",
            "out.days" => "Days tested",
            "out.assets" => "Each asset over the window",
            "note" => "Daily closes from Binance, aligned to the shortest history in the basket. You picked these pairs knowing they survived — a basket chosen today always looks better than one chosen in the past, and no backtest can give that back.",
            _ => key,
        },
        Language::PtBr => match key {
            "title" => "O que teria dado so segurar?",
            "subtitle" => "Escolha uma cesta, escolha uma janela e veja retorno, drawdown e volatilidade de simplesmente segurar. Esse e o benchmark que uma estrategia ativa precisa bater — e o que a maioria perde em silencio.",
            "assets" => "Cesta",
            "symbol" => "Par",
            "weight" => "Peso",
            "add" => "Adicionar ativo",
            "remove" => "Remover",
            "capital" => "Capital inicial",
            "window" => "Janela",
            "rebalance" => "Rebalanceamento",
            "rebalance.never" => "Nenhum — comprar e segurar",
            "rebalance.monthly" => "Mensal, de volta aos pesos alvo",
            "fees" => "Taxa por trade (%)",
            "run" => "Rodar o backtest",
            "running" => "Buscando fechamentos diarios…",
            "error.weights" => "De um peso positivo a cada ativo e um capital inicial acima de zero.",
            "error.short" => "Historico em comum insuficiente para essa cesta. Tente uma janela menor ou remova a listagem mais recente.",
            "days.90" => "90 dias",
            "days.180" => "180 dias",
            "days.365" => "1 ano",
            "days.730" => "2 anos",
            "days.1000" => "1000 dias",
            "out.final" => "Valor final",
            "out.return" => "Retorno total",
            "out.cagr" => "Retorno anualizado",
            "out.drawdown" => "Drawdown maximo",
            "out.vol" => "Volatilidade anualizada",
            "out.best" => "Melhor dia",
            "out.worst" => "Pior dia",
            "out.fees" => "Pago em taxas de rebalanceamento",
            "out.days" => "Dias testados",
            "out.assets" => "Cada ativo na janela",
            "note" => "Fechamentos diarios da Binance, alinhados ao historico mais curto da cesta. Voce escolheu esses pares sabendo que sobreviveram — uma cesta escolhida hoje sempre parece melhor que uma escolhida no passado, e nenhum backtest devolve isso.",
            _ => portfolio_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "title" => "Que habria dado solo mantener?",
            "subtitle" => "Elige una cesta, elige una ventana y mira el retorno, el drawdown y la volatilidad de simplemente mantenerla. Este es el benchmark que una estrategia activa debe batir — y al que la mayoria pierde en silencio.",
            "assets" => "Cesta",
            "symbol" => "Par",
            "weight" => "Peso",
            "add" => "Anadir activo",
            "remove" => "Quitar",
            "capital" => "Capital inicial",
            "window" => "Ventana",
            "rebalance" => "Rebalanceo",
            "rebalance.never" => "Ninguno — comprar y mantener",
            "rebalance.monthly" => "Mensual, de vuelta a los pesos objetivo",
            "fees" => "Comision por operacion (%)",
            "run" => "Ejecutar el backtest",
            "running" => "Descargando cierres diarios…",
            "error.weights" => "Da un peso positivo a cada activo y un capital inicial mayor que cero.",
            "error.short" => "No hay suficiente historial comun para esa cesta. Prueba una ventana mas corta o quita el listado mas reciente.",
            "days.90" => "90 dias",
            "days.180" => "180 dias",
            "days.365" => "1 ano",
            "days.730" => "2 anos",
            "days.1000" => "1000 dias",
            "out.final" => "Valor final",
            "out.return" => "Retorno total",
            "out.cagr" => "Retorno anualizado",
            "out.drawdown" => "Drawdown maximo",
            "out.vol" => "Volatilidad anualizada",
            "out.best" => "Mejor dia",
            "out.worst" => "Peor dia",
            "out.fees" => "Pagado en comisiones de rebalanceo",
            "out.days" => "Dias analizados",
            "out.assets" => "Cada activo en la ventana",
            "note" => "Cierres diarios de Binance, alineados al historial mas corto de la cesta. Elegiste estos pares sabiendo que sobrevivieron — una cesta elegida hoy siempre se ve mejor que una elegida en el pasado, y ningun backtest devuelve eso.",
            _ => portfolio_text(Language::EnUs, key),
        },
    }
}

const WINDOWS: [(usize, &str); 5] = [
    (90, "days.90"),
    (180, "days.180"),
    (365, "days.365"),
    (730, "days.730"),
    (1000, "days.1000"),
];

#[component]
pub fn PortfolioBacktestToolPage(lang: Language) -> Element {
    let seo_content = portfolio_tool_seo(lang);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut holdings = use_signal(|| {
        vec![
            ("BTCUSDT".to_string(), "50".to_string()),
            ("ETHUSDT".to_string(), "30".to_string()),
            ("SOLUSDT".to_string(), "20".to_string()),
        ]
    });
    let mut capital = use_signal(|| "10000".to_string());
    let mut window_days = use_signal(|| 365_usize);
    let mut rebalance = use_signal(|| Rebalance::Never);
    let mut fees = use_signal(|| "0.1".to_string());

    let mut result = use_signal(|| None::<PortfolioResult>);
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut quota = use_signal(|| ToolQuota::unmetered(PORTFOLIO_BACKTEST));
    let mut walled = use_signal(|| false);

    use_future(move || async move {
        let current = fetch_quota(PORTFOLIO_BACKTEST).await;
        walled.set(current.metered && current.requires_account);
        quota.set(current);
    });

    let run = move |_| {
        let rows: Vec<(String, f64)> = holdings
            .read()
            .iter()
            .filter_map(|(symbol, weight)| {
                let symbol = symbol.trim().to_uppercase();
                let weight = weight.trim().replace(',', ".").parse::<f64>().ok()?;
                (!symbol.is_empty() && weight > 0.0).then_some((symbol, weight))
            })
            .collect();
        let starting = capital.read().trim().replace(',', "").parse::<f64>().unwrap_or(f64::NAN);
        let fee = fees.read().trim().replace(',', ".").parse::<f64>().unwrap_or(f64::NAN);
        if rows.is_empty() || !(starting > 0.0) || !(fee >= 0.0) {
            result.set(None);
            error.set(portfolio_text(lang, "error.weights").to_string());
            return;
        }

        let days = *window_days.read();
        let mode = *rebalance.read();
        error.set(String::new());
        busy.set(true);

        spawn(async move {
            #[cfg(target_arch = "wasm32")]
            {
                // Prices first. A pair that does not exist, or a feed that is
                // down, should cost the visitor a message — not a run.
                let mut series: Vec<Vec<f64>> = Vec::with_capacity(rows.len());
                for (symbol, _) in &rows {
                    match fetch_closes(symbol, days + 1).await {
                        Ok(closes) => series.push(closes),
                        Err(problem) => {
                            error.set(problem);
                            busy.set(false);
                            return;
                        }
                    }
                }

                let weights: Vec<f64> = rows.iter().map(|(_, weight)| *weight).collect();
                match backtest(&series, &weights, starting, mode, fee) {
                    Err(_) => {
                        result.set(None);
                        error.set(portfolio_text(lang, "error.short").to_string());
                    }
                    Ok(mut report) => {
                        let length = report.days;
                        report.assets = rows
                            .iter()
                            .zip(&series)
                            .map(|((symbol, weight), closes)| {
                                let window = &closes[closes.len() - length..];
                                AssetResult {
                                    symbol: symbol.clone(),
                                    weight: *weight,
                                    return_percent: (window[window.len() - 1] / window[0] - 1.0)
                                        * 100.0,
                                }
                            })
                            .collect();
                        match spend(PORTFOLIO_BACKTEST).await {
                            Spend::Allowed(current) => {
                                quota.set(current);
                                result.set(Some(report));
                            }
                            Spend::Exhausted(current) => {
                                quota.set(current);
                                walled.set(true);
                                result.set(None);
                            }
                        }
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (rows, starting, fee, days, mode);
            }
            busy.set(false);
        });
    };

    let report = result.read().clone();
    let is_walled = *walled.read();
    let rows = holdings.read().clone();

    rsx! {
        div { class: "tools-page gradient-bg",
            section { class: "tool-hero",
                div { class: "container",
                    p { class: "eq-kicker", { tools_text(lang, "shell.private") } }
                    h1 { class: "tools-title", { portfolio_text(lang, "title") } }
                    p { class: "tools-subtitle", { portfolio_text(lang, "subtitle") } }
                    QuotaBadge { lang, quota: quota.read().clone() }
                }
            }
            section { class: "container tool-body",
                if is_walled {
                    AccountWall { lang }
                } else {
                    div { class: "tool-form eq-panel",
                        label { class: "form-label", { portfolio_text(lang, "assets") } }
                        for (index, (symbol, weight)) in rows.iter().enumerate() {
                            div { class: "tool-holding-row", key: "{index}",
                                input {
                                    class: "form-input",
                                    r#type: "text",
                                    value: "{symbol}",
                                    placeholder: "BTCUSDT",
                                    oninput: move |event| {
                                        holdings.write()[index].0 = event.value();
                                    },
                                }
                                input {
                                    class: "form-input tool-weight",
                                    r#type: "text",
                                    inputmode: "decimal",
                                    value: "{weight}",
                                    placeholder: "50",
                                    oninput: move |event| {
                                        holdings.write()[index].1 = event.value();
                                    },
                                }
                                button {
                                    class: "tool-row-remove",
                                    r#type: "button",
                                    // The last row is never removable: a
                                    // basket with nothing in it has nothing to
                                    // test, and an empty form is a worse
                                    // explanation than a disabled button.
                                    disabled: rows.len() <= 1,
                                    onclick: move |_| {
                                        if holdings.read().len() > 1 {
                                            holdings.write().remove(index);
                                        }
                                    },
                                    { portfolio_text(lang, "remove") }
                                }
                            }
                        }
                        button {
                            class: "tool-row-add",
                            r#type: "button",
                            onclick: move |_| {
                                holdings.write().push((String::new(), "10".to_string()));
                            },
                            { portfolio_text(lang, "add") }
                        }

                        div { class: "tool-field",
                            label { class: "form-label", { portfolio_text(lang, "capital") } }
                            input {
                                class: "form-input",
                                r#type: "text",
                                inputmode: "decimal",
                                value: "{capital.read()}",
                                oninput: move |event| capital.set(event.value()),
                            }
                        }
                        div { class: "tool-field",
                            label { class: "form-label", { portfolio_text(lang, "window") } }
                            select {
                                class: "form-input",
                                onchange: move |event| {
                                    if let Ok(days) = event.value().parse::<usize>() {
                                        window_days.set(days);
                                    }
                                },
                                for (days, key) in WINDOWS {
                                    option {
                                        value: "{days}",
                                        selected: days == *window_days.read(),
                                        { portfolio_text(lang, key) }
                                    }
                                }
                            }
                        }
                        div { class: "tool-field",
                            label { class: "form-label", { portfolio_text(lang, "rebalance") } }
                            select {
                                class: "form-input",
                                onchange: move |event| {
                                    rebalance.set(if event.value() == "monthly" {
                                        Rebalance::Monthly
                                    } else {
                                        Rebalance::Never
                                    });
                                },
                                option { value: "never", { portfolio_text(lang, "rebalance.never") } }
                                option { value: "monthly", { portfolio_text(lang, "rebalance.monthly") } }
                            }
                        }
                        div { class: "tool-field",
                            label { class: "form-label", { portfolio_text(lang, "fees") } }
                            input {
                                class: "form-input",
                                r#type: "text",
                                inputmode: "decimal",
                                value: "{fees.read()}",
                                oninput: move |event| fees.set(event.value()),
                            }
                        }
                        button {
                            class: "btn btn-primary-custom tool-submit",
                            r#type: "button",
                            disabled: *busy.read(),
                            onclick: run,
                            if *busy.read() {
                                { portfolio_text(lang, "running") }
                            } else {
                                { portfolio_text(lang, "run") }
                            }
                        }
                        if !error.read().is_empty() {
                            p { class: "tool-error", "{error}" }
                        }
                    }

                    if let Some(report) = report {
                        div { class: "tool-results eq-panel",
                            PortfolioRow { label: portfolio_text(lang, "out.final"), value: number(report.final_value), emphasis: true }
                            PortfolioRow { label: portfolio_text(lang, "out.return"), value: percent(report.total_return_percent), emphasis: true }
                            PortfolioRow { label: portfolio_text(lang, "out.cagr"), value: percent(report.cagr_percent), emphasis: false }
                            PortfolioRow { label: portfolio_text(lang, "out.drawdown"), value: format!("-{}%", number(report.max_drawdown_percent)), emphasis: true }
                            PortfolioRow { label: portfolio_text(lang, "out.vol"), value: format!("{}%", number(report.annual_volatility_percent)), emphasis: false }
                            PortfolioRow { label: portfolio_text(lang, "out.best"), value: percent(report.best_day_percent), emphasis: false }
                            PortfolioRow { label: portfolio_text(lang, "out.worst"), value: percent(report.worst_day_percent), emphasis: false }
                            if report.fees_paid > 0.0 {
                                PortfolioRow { label: portfolio_text(lang, "out.fees"), value: number(report.fees_paid), emphasis: false }
                            }
                            PortfolioRow { label: portfolio_text(lang, "out.days"), value: report.days.to_string(), emphasis: false }

                            h3 { class: "tool-subhead", { portfolio_text(lang, "out.assets") } }
                            for asset in report.assets.iter() {
                                PortfolioRow {
                                    label: format!("{} ({}%)", asset.symbol, number(asset.weight)),
                                    value: percent(asset.return_percent),
                                    emphasis: false,
                                }
                            }
                            p { class: "tool-note", { portfolio_text(lang, "note") } }
                        }
                    }
                }
            }
            ToolFaq { lang, items: faqs(lang) }
            OtherTools { lang, current: PORTFOLIO_BACKTEST.to_string() }
        }
    }
}

/// What the page answers in prose, and what the SSG turns into `FAQPage`.
/// Every answer restates something this module does (see the module docs and
/// the tests below); nothing here is a claim the code does not back.
pub fn faqs(lang: Language) -> Vec<(&'static str, &'static str)> {
    match lang {
        Language::EnUs => vec![
            ("What does the buy-and-hold portfolio backtest calculate?",
             "It replays daily closing prices for the basket and weights you choose and reports what simply holding it would have done over the window: final value, total return, annualised return (CAGR) from the actual window length, maximum drawdown from the peak, annualised volatility, the best and worst day, and each asset's own return."),
            ("Does it charge fees when the portfolio is rebalanced?",
             "Yes. With monthly rebalancing the basket is brought back to its target weights every 30 days, and every rebalance is charged at the fee per trade you enter. Pure buy and hold never trades, so it pays no fees whatever the fee rate."),
            ("Where do the prices come from, and is my portfolio uploaded?",
             "Prices are Binance's public daily klines, fetched by your browser directly, and the calculation runs in your browser. Nothing about the portfolio reaches our servers."),
            ("What can this backtest not tell me?",
             "It uses daily closes only, so nothing that happened within a day is visible. Series are aligned to the shortest history in the basket. It does not correct for survivorship: you pick pairs knowing they still exist today, which flatters every basket of altcoins. The result is past, hypothetical performance, not a forecast."),
            ("Why compare a strategy against buy and hold?",
             "Holding the same assets over the same period is the benchmark an active strategy has to beat. On AgonTrade every bot result is shown next to buy-and-hold on the same pair and period."),
        ],
        Language::PtBr => vec![
            ("O que o backtest de carteira buy-and-hold calcula?",
             "Ele reproduz os fechamentos diarios da cesta e dos pesos que voce escolher e mostra o que simplesmente segurar teria feito na janela: valor final, retorno total, retorno anualizado (CAGR) pelo tamanho real da janela, drawdown maximo a partir do pico, volatilidade anualizada, o melhor e o pior dia, e o retorno de cada ativo."),
            ("Ele cobra taxas quando a carteira e rebalanceada?",
             "Sim. Com rebalanceamento mensal a cesta volta aos pesos-alvo a cada 30 dias, e cada rebalanceamento paga a taxa por operacao que voce informar. Buy and hold puro nunca opera, entao nao paga taxa, qualquer que seja a taxa."),
            ("De onde vem os precos, e minha carteira e enviada?",
             "Os precos sao os klines diarios publicos da Binance, buscados diretamente pelo seu navegador, e o calculo roda no navegador. Nada sobre a carteira chega aos nossos servidores."),
            ("O que este backtest nao consegue me dizer?",
             "Ele usa apenas fechamentos diarios, entao nada do que aconteceu dentro do dia aparece. As series sao alinhadas ao historico mais curto da cesta. Nao ha correcao de sobrevivencia: voce escolhe pares sabendo que ainda existem hoje, o que favorece qualquer cesta de altcoins. O resultado e desempenho passado e hipotetico, nao uma previsao."),
            ("Por que comparar uma estrategia com buy and hold?",
             "Segurar os mesmos ativos no mesmo periodo e o parametro que uma estrategia ativa precisa superar. Na AgonTrade todo resultado de bot aparece ao lado do buy-and-hold no mesmo par e periodo."),
        ],
        Language::Es => vec![
            ("Que calcula el backtest de cartera buy-and-hold?",
             "Reproduce los cierres diarios de la cesta y los pesos que elijas y muestra lo que simplemente mantenerla habria hecho en la ventana: valor final, rendimiento total, rendimiento anualizado (CAGR) segun la duracion real de la ventana, drawdown maximo desde el pico, volatilidad anualizada, el mejor y el peor dia, y el rendimiento de cada activo."),
            ("Cobra comisiones cuando se rebalancea la cartera?",
             "Si. Con rebalanceo mensual la cesta vuelve a sus pesos objetivo cada 30 dias, y cada rebalanceo paga la comision por operacion que indiques. El buy and hold puro nunca opera, asi que no paga comisiones, sea cual sea la tasa."),
            ("De donde salen los precios, y se sube mi cartera?",
             "Los precios son los klines diarios publicos de Binance, que tu navegador descarga directamente, y el calculo se ejecuta en tu navegador. Nada sobre la cartera llega a nuestros servidores."),
            ("Que no puede decirme este backtest?",
             "Usa solo cierres diarios, asi que nada de lo que paso dentro del dia es visible. Las series se alinean al historial mas corto de la cesta. No corrige el sesgo de supervivencia: eliges pares sabiendo que siguen existiendo hoy, lo que favorece a cualquier cesta de altcoins. El resultado es rendimiento pasado e hipotetico, no un pronostico."),
            ("Por que comparar una estrategia con buy and hold?",
             "Mantener los mismos activos en el mismo periodo es la referencia que una estrategia activa tiene que superar. En AgonTrade cada resultado de bot se muestra junto al buy-and-hold en el mismo par y periodo."),
        ],
    }
}

#[component]
fn PortfolioRow(label: String, value: String, emphasis: bool) -> Element {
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

    fn ramp(start: f64, end: f64, days: usize) -> Vec<f64> {
        (0..days)
            .map(|index| start + (end - start) * index as f64 / (days - 1) as f64)
            .collect()
    }

    #[test]
    fn a_single_asset_returns_exactly_what_it_did() {
        let result = backtest(&[ramp(100.0, 200.0, 101)], &[1.0], 1_000.0, Rebalance::Never, 0.0)
            .expect("valid");
        assert!((result.final_value - 2_000.0).abs() < 1e-6);
        assert!((result.total_return_percent - 100.0).abs() < 1e-6);
        assert_eq!(result.fees_paid, 0.0);
    }

    #[test]
    fn weights_are_normalised_so_they_need_not_sum_to_one() {
        let flat = vec![100.0; 50];
        let doubling = ramp(100.0, 200.0, 50);
        let as_percent = backtest(
            &[flat.clone(), doubling.clone()],
            &[50.0, 50.0],
            1_000.0,
            Rebalance::Never,
            0.0,
        )
        .expect("valid");
        let as_fraction =
            backtest(&[flat, doubling], &[0.5, 0.5], 1_000.0, Rebalance::Never, 0.0).expect("valid");
        assert!((as_percent.final_value - as_fraction.final_value).abs() < 1e-9);
        // Half held flat, half doubled: 500 + 1000.
        assert!((as_percent.final_value - 1_500.0).abs() < 1e-6);
    }

    #[test]
    fn series_are_aligned_on_their_tails_not_their_heads() {
        // The short series covers only the last 10 days; the window must
        // shrink to it rather than compare mismatched dates.
        let long = ramp(100.0, 200.0, 100);
        let short = ramp(50.0, 55.0, 10);
        let result =
            backtest(&[long, short], &[1.0, 1.0], 1_000.0, Rebalance::Never, 0.0).expect("valid");
        assert_eq!(result.days, 10);
    }

    #[test]
    fn rebalancing_is_charged_and_never_free() {
        let flat = vec![100.0; 200];
        let mut swinging = vec![100.0; 200];
        for (index, price) in swinging.iter_mut().enumerate() {
            *price = 100.0 + (index as f64 % 60.0) * 2.0;
        }
        let free = backtest(
            &[flat.clone(), swinging.clone()],
            &[1.0, 1.0],
            1_000.0,
            Rebalance::Monthly,
            0.0,
        )
        .expect("valid");
        let charged =
            backtest(&[flat, swinging], &[1.0, 1.0], 1_000.0, Rebalance::Monthly, 1.0).expect("valid");
        assert_eq!(free.fees_paid, 0.0);
        assert!(charged.fees_paid > 0.0, "a monthly rebalance has to pay fees");
        assert!(charged.final_value < free.final_value);
    }

    #[test]
    fn holding_pays_nothing_however_high_the_fee() {
        let prices = ramp(100.0, 150.0, 90);
        let result =
            backtest(&[prices], &[1.0], 1_000.0, Rebalance::Never, 5.0).expect("valid");
        assert_eq!(result.fees_paid, 0.0);
    }

    #[test]
    fn drawdown_is_measured_from_the_peak() {
        // 100 → 200 → 100: a 50% drawdown, and a flat total return.
        let prices: Vec<f64> = ramp(100.0, 200.0, 50)
            .into_iter()
            .chain(ramp(200.0, 100.0, 50))
            .collect();
        let result = backtest(&[prices], &[1.0], 1_000.0, Rebalance::Never, 0.0).expect("valid");
        assert!((result.max_drawdown_percent - 50.0).abs() < 1e-6);
        assert!(result.total_return_percent.abs() < 1e-6);
    }

    #[test]
    fn unusable_inputs_are_refused() {
        assert_eq!(backtest(&[], &[], 1_000.0, Rebalance::Never, 0.0), Err(PortfolioError::NoAssets));
        assert_eq!(
            backtest(&[vec![1.0, 2.0]], &[0.0], 1_000.0, Rebalance::Never, 0.0),
            Err(PortfolioError::BadWeights)
        );
        assert_eq!(
            backtest(&[vec![1.0, 2.0]], &[1.0], 0.0, Rebalance::Never, 0.0),
            Err(PortfolioError::BadWeights)
        );
        assert_eq!(
            backtest(&[vec![100.0]], &[1.0], 1_000.0, Rebalance::Never, 0.0),
            Err(PortfolioError::TooShort)
        );
        // A zero price would divide the portfolio by nothing.
        assert_eq!(
            backtest(&[vec![100.0, 0.0]], &[1.0], 1_000.0, Rebalance::Never, 0.0),
            Err(PortfolioError::TooShort)
        );
    }
}
