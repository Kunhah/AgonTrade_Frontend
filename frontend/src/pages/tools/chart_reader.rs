//! `/tools/chart-reader` — the chart reader, without an account.
//!
//! The only tool of the four with real work behind it, so it is the only one
//! whose meter cannot be argued with: the backend spends the run in the same
//! request that does the reading. The panel itself is the one the signed-in
//! workspace uses, pointed at the public endpoint.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::chart_reader_panel::ChartReaderPanel;
use crate::components::free_tool_gate::{fetch_quota, AccountWall, QuotaBadge, ToolQuota};
use crate::i18n::Language;
use crate::pages::tools::{tools_text, OtherTools, CHART_READER};
use crate::seo::{apply_seo, chart_reader_tool_seo};

/// Where the anonymous reader posts. The authenticated route is metered per
/// tier and would reject a visitor with no token.
const PUBLIC_ENDPOINT: &str = "/api/free-tools/chart-reader/analyze";

fn reader_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "title" => "One chart in. Evidence out.",
            "subtitle" => "Upload a screenshot or a photo of any candlestick chart. The reader measures the candles, reconstructs the price series, and runs the same indicators and setup detectors the platform uses on live market data.",
            "privacy" => "The image is decoded in memory and dropped when the request finishes. It is not stored, not logged, and not used to train anything.",
            "honesty" => "A reading is a measurement of the picture you uploaded — not a signal, not a forecast, and not a tested edge. Pixel measurement introduces error. Anything you find here has to survive a backtest and a walk-forward test on real data before it is worth trading.",
            _ => key,
        },
        Language::PtBr => match key {
            "title" => "Um grafico entra. Evidencia sai.",
            "subtitle" => "Envie um print ou uma foto de qualquer grafico de candles. O leitor mede os candles, reconstroi a serie de precos e roda os mesmos indicadores e detectores de setup que a plataforma usa em dados reais.",
            "privacy" => "A imagem e decodificada em memoria e descartada quando a requisicao termina. Nao e armazenada, nao vai para log e nao treina nada.",
            "honesty" => "Uma leitura e a medicao da imagem enviada — nao e sinal, nao e previsao e nao e vantagem testada. Medir pixels introduz erro. O que voce encontrar aqui precisa sobreviver a um backtest e a um teste walk-forward em dados reais antes de valer um trade.",
            _ => reader_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "title" => "Entra un grafico. Sale evidencia.",
            "subtitle" => "Sube una captura o una foto de cualquier grafico de velas. El lector mide las velas, reconstruye la serie de precios y ejecuta los mismos indicadores y detectores de setup que la plataforma usa con datos reales.",
            "privacy" => "La imagen se decodifica en memoria y se descarta al terminar la peticion. No se guarda, no se registra y no entrena nada.",
            "honesty" => "Una lectura es una medicion de la imagen que subiste — no es una senal, ni un pronostico, ni una ventaja probada. Medir pixeles introduce error. Lo que encuentres aqui debe sobrevivir a un backtest y a un test walk-forward con datos reales antes de operarlo.",
            _ => reader_text(Language::EnUs, key),
        },
    }
}

#[component]
pub fn ChartReaderToolPage(lang: Language) -> Element {
    let seo_content = chart_reader_tool_seo(lang);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut quota = use_signal(|| ToolQuota::unmetered(CHART_READER));
    let mut walled = use_signal(|| false);

    use_future(move || async move {
        let current = fetch_quota(CHART_READER).await;
        walled.set(current.metered && current.requires_account);
        quota.set(current);
    });

    // The reader spends its run server-side, so the badge is refreshed from
    // the server after each attempt rather than predicted here.
    let refresh = move |_| {
        spawn(async move {
            let current = fetch_quota(CHART_READER).await;
            walled.set(current.metered && current.requires_account);
            quota.set(current);
        });
    };

    rsx! {
        div { class: "tools-page gradient-bg",
            section { class: "tool-hero",
                div { class: "container",
                    p { class: "agon-kicker", { tools_text(lang, "shell.server") } }
                    h1 { class: "tools-title", { reader_text(lang, "title") } }
                    p { class: "tools-subtitle", { reader_text(lang, "subtitle") } }
                    QuotaBadge { lang, quota: quota.read().clone() }
                }
            }
            section { class: "container tool-body",
                if *walled.read() {
                    AccountWall { lang }
                } else {
                    ChartReaderPanel {
                        endpoint: PUBLIC_ENDPOINT.to_string(),
                        on_finished: refresh,
                    }
                    p { class: "tool-note", { reader_text(lang, "privacy") } }
                    p { class: "tool-note tool-note--warn", { reader_text(lang, "honesty") } }
                }
            }
            OtherTools { lang, current: CHART_READER.to_string() }
        }
    }
}
