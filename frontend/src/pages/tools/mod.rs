//! The free online tools.
//!
//! Four tools that work on the site itself, with no account and no download:
//! a position sizer, a trade-journal analyzer, a buy-and-hold portfolio
//! backtest, and the chart reader. They are the online half of what
//! `/freebies` hands out as files — the same jobs, without asking anyone to
//! unzip anything first.
//!
//! Each one is metered per day and asks for a (free, permanent) account when
//! the allowance runs out; the meter itself lives in
//! `components::free_tool_gate` and in the backend's `free_tools` module.
//!
//! # Why three of the four compute in the browser
//!
//! The sizer, the journal analyzer and the portfolio backtest never send the
//! user's numbers anywhere: account equity, a trade history and a portfolio
//! are the three most sensitive things a trader has, and a tool that promises
//! privacy is worth more here than a tool that promises precision. Only the
//! chart reader needs the server, because the reading is a vision model.

pub mod chart_reader;
pub mod hub;
pub mod journal_analyzer;
pub mod portfolio_backtest;
pub mod risk_card;

use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;

/// Tool ids, matching `FREE_TOOLS` in the backend. A mismatch here is a tool
/// that meters nothing, so the names are written once and shared.
pub const RISK_CARD: &str = "risk-card";
pub const JOURNAL_ANALYZER: &str = "journal-analyzer";
pub const PORTFOLIO_BACKTEST: &str = "portfolio-backtest";
pub const CHART_READER: &str = "chart-reader";

/// One entry in the hub grid and in the cross-links at the foot of each tool.
pub struct ToolCard {
    pub id: &'static str,
    pub icon: &'static str,
    /// Key prefix into `tools_text`: `<prefix>.name` and `<prefix>.blurb`.
    pub key: &'static str,
}

pub const TOOL_CARDS: &[ToolCard] = &[
    ToolCard { id: RISK_CARD, icon: "fa-calculator", key: "risk" },
    ToolCard { id: JOURNAL_ANALYZER, icon: "fa-table", key: "journal" },
    ToolCard { id: PORTFOLIO_BACKTEST, icon: "fa-chart-line", key: "portfolio" },
    ToolCard { id: CHART_READER, icon: "fa-camera", key: "reader" },
];

pub fn route_for(id: &str, lang: Language) -> Route {
    match id {
        JOURNAL_ANALYZER => Route::JournalAnalyzerToolRoute { lang },
        PORTFOLIO_BACKTEST => Route::PortfolioBacktestToolRoute { lang },
        CHART_READER => Route::ChartReaderToolRoute { lang },
        _ => Route::RiskCardToolRoute { lang },
    }
}

/// Copy shared by the hub and by every tool's header and footer.
pub fn tools_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "hub.eyebrow" => "Free tools · no account, no download",
            "hub.title" => "Four tools that answer before you commit capital.",
            "hub.subtitle" => "Four free trading tools that run in your browser: a position sizer, a trade journal analyzer, a buy-and-hold portfolio backtest and a chart reader. Three of them never send your numbers anywhere — your equity, your trade history and your portfolio stay in the browser. Each is free every day; past the daily allowance a free account keeps them open.",
            "hub.offline" => "Prefer them offline? The sizer and the journal analyzer are also downloadable files on the freebies page.",
            "hub.offline_cta" => "See the downloads",
            "hub.open" => "Open the tool",
            "risk.name" => "Position sizer",
            "risk.blurb" => "Turn account size, entry, stop and a risk limit into a position size, the exact loss it risks, and the payoff at your target.",
            "journal.name" => "Trade journal analyzer",
            "journal.blurb" => "Drop in a CSV of closed trades and read what a win rate hides: profit factor, expectancy, maximum drawdown, and the worst streak.",
            "portfolio.name" => "Buy-and-hold backtest",
            "portfolio.blurb" => "Test a portfolio the boring way. Pick weights, pick a start date, and see what holding would have returned — with the drawdown it took to get there.",
            "reader.name" => "Chart reader",
            "reader.blurb" => "Upload a screenshot of any chart. It measures the candles, recovers the price series, and runs the platform's own indicators over it.",
            "footer.more" => "Other free tools",
            "shell.free" => "Free · no account needed",
            "shell.private" => "Runs in your browser · nothing is uploaded",
            "shell.server" => "Runs on our server · the image is never stored",
            "faq.title" => "Questions about this tool",
            _ => key,
        },
        Language::PtBr => match key {
            "hub.eyebrow" => "Ferramentas gratuitas · sem conta, sem download",
            "hub.title" => "Quatro ferramentas que respondem antes de voce arriscar capital.",
            "hub.subtitle" => "Quatro ferramentas gratuitas de trading que rodam no seu navegador: um calculador de tamanho de posicao, um analisador de diario de trades, um backtest de carteira buy-and-hold e um leitor de graficos. Tres delas nunca enviam seus numeros a lugar nenhum — patrimonio, historico de trades e carteira ficam no navegador. Todas sao gratuitas todo dia; passado o limite diario, uma conta gratuita mantem o acesso.",
            "hub.offline" => "Prefere offline? O calculador de tamanho e o analisador de diario tambem sao arquivos para baixar na pagina de materiais gratuitos.",
            "hub.offline_cta" => "Ver os downloads",
            "hub.open" => "Abrir a ferramenta",
            "risk.name" => "Calculador de tamanho de posicao",
            "risk.blurb" => "Transforme patrimonio, entrada, stop e limite de risco em tamanho de posicao, a perda exata assumida e o retorno no alvo.",
            "journal.name" => "Analisador de diario de trades",
            "journal.blurb" => "Envie um CSV de trades encerrados e veja o que a taxa de acerto esconde: fator de lucro, expectancia, drawdown maximo e a pior sequencia.",
            "portfolio.name" => "Backtest de comprar e segurar",
            "portfolio.blurb" => "Teste uma carteira do jeito chato. Escolha pesos e data inicial e veja o retorno de simplesmente segurar — com o drawdown que isso custou.",
            "reader.name" => "Leitor de graficos",
            "reader.blurb" => "Envie um print de qualquer grafico. Ele mede os candles, reconstroi a serie de precos e roda os indicadores da propria plataforma.",
            "footer.more" => "Outras ferramentas gratuitas",
            "shell.free" => "Gratuito · sem precisar de conta",
            "shell.private" => "Roda no seu navegador · nada e enviado",
            "shell.server" => "Roda no nosso servidor · a imagem nunca e armazenada",
            "faq.title" => "Perguntas sobre esta ferramenta",
            _ => tools_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "hub.eyebrow" => "Herramientas gratuitas · sin cuenta, sin descarga",
            "hub.title" => "Cuatro herramientas que responden antes de arriesgar capital.",
            "hub.subtitle" => "Cuatro herramientas gratuitas de trading que funcionan en tu navegador: un calculador de tamano de posicion, un analizador de diario de trades, un backtest de cartera buy-and-hold y un lector de graficos. Tres de ellas nunca envian tus numeros a ningun sitio — tu capital, tu historial y tu cartera se quedan en el navegador. Todas son gratuitas cada dia; pasado el limite diario, una cuenta gratuita las mantiene abiertas.",
            "hub.offline" => "Prefieres offline? El calculador de tamano y el analizador de diario tambien son archivos descargables en la pagina de recursos gratuitos.",
            "hub.offline_cta" => "Ver las descargas",
            "hub.open" => "Abrir la herramienta",
            "risk.name" => "Calculador de tamano de posicion",
            "risk.blurb" => "Convierte capital, entrada, stop y limite de riesgo en un tamano de posicion, la perdida exacta que asume y el resultado en tu objetivo.",
            "journal.name" => "Analizador de diario de operaciones",
            "journal.blurb" => "Carga un CSV de operaciones cerradas y lee lo que oculta el porcentaje de aciertos: factor de beneficio, expectativa, drawdown maximo y la peor racha.",
            "portfolio.name" => "Backtest de comprar y mantener",
            "portfolio.blurb" => "Prueba una cartera de la forma aburrida. Elige pesos y fecha de inicio y mira lo que habria rendido mantener — con el drawdown que costo.",
            "reader.name" => "Lector de graficos",
            "reader.blurb" => "Sube una captura de cualquier grafico. Mide las velas, reconstruye la serie de precios y ejecuta los indicadores de la plataforma.",
            "footer.more" => "Otras herramientas gratuitas",
            "shell.free" => "Gratis · sin cuenta",
            "shell.private" => "Se ejecuta en tu navegador · no se sube nada",
            "shell.server" => "Se ejecuta en nuestro servidor · la imagen nunca se guarda",
            "faq.title" => "Preguntas sobre esta herramienta",
            _ => tools_text(Language::EnUs, key),
        },
    }
}

/// Cross-links at the foot of a tool page: the other three, never itself.
#[component]
pub fn OtherTools(lang: Language, current: String) -> Element {
    rsx! {
        section { class: "tool-more container",
            h2 { class: "tool-more-title", { tools_text(lang, "footer.more") } }
            div { class: "tool-more-grid",
                for card in TOOL_CARDS.iter().filter(|card| card.id != current) {
                    Link { class: "tool-more-card", to: route_for(card.id, lang),
                        i { class: "fas {card.icon}" }
                        span { class: "tool-more-name",
                            { tools_text(lang, leak_key(card.key, "name")) }
                        }
                        span { class: "tool-more-blurb",
                            { tools_text(lang, leak_key(card.key, "blurb")) }
                        }
                    }
                }
            }
        }
    }
}

/// The questions a tool page answers in prose, under the tool itself.
///
/// The form alone tells a crawler or an answer engine nothing: before this the
/// prerendered portfolio backtest was a list of inputs and a button. Each tool
/// that has one exposes `faqs(lang)`; the SSG builds the page's `FAQPage`
/// JSON-LD from the very same pairs, so the structured data can never say
/// something the page does not.
#[component]
pub fn ToolFaq(lang: Language, items: Vec<(&'static str, &'static str)>) -> Element {
    rsx! {
        section { class: "container tool-body tool-faq",
            h2 { class: "tool-more-title", { tools_text(lang, "faq.title") } }
            for (question, answer) in items.into_iter() {
                div { class: "tool-faq-item",
                    h3 { class: "tool-subhead", { question } }
                    p { class: "tool-note", { answer } }
                }
            }
        }
    }
}

/// `tools_text` takes `&'static str`, and the card keys are built by joining a
/// prefix with a suffix at runtime. Interning the handful of resulting strings
/// once is cheaper than duplicating the key list in every card.
pub fn leak_key(prefix: &'static str, suffix: &'static str) -> &'static str {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(&'static str, &'static str), &'static str>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache
        .entry((prefix, suffix))
        .or_insert_with(|| Box::leak(format!("{prefix}.{suffix}").into_boxed_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_has_a_name_and_a_blurb_in_every_language() {
        for lang in [Language::EnUs, Language::PtBr, Language::Es] {
            for card in TOOL_CARDS {
                for suffix in ["name", "blurb"] {
                    let key = leak_key(card.key, suffix);
                    assert_ne!(
                        tools_text(lang, key),
                        key,
                        "{key} falls through to the raw key for {lang:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn keys_are_interned_once_per_pair() {
        let first = leak_key("risk", "name");
        let second = leak_key("risk", "name");
        assert_eq!(first.as_ptr(), second.as_ptr());
        assert_eq!(first, "risk.name");
    }
}
