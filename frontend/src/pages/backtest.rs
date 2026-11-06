#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::beginner_explain::{BeginnerCallout, BeginnerExplain};
use crate::components::metrics_glossary::{GlossaryButton, MetricsGlossaryModal};
use crate::i18n::Language;
use crate::seo::{apply_seo, backtest_seo};
use crate::utils::beginner_mode::{set_beginner_mode, use_beginner_mode};

fn backtest_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "hero.badge" => "Backtest",
            "hero.title" => "Test a strategy on past data",
            "hero.subtitle" => "A backtest replays a strategy across historical market data so you can see how it would have performed — without risking real money.",
            "beginner.toggle" => "Beginner mode",
            "beginner.callout.title" => "New to backtesting?",
            "beginner.callout.body" => "Pick a preset below, hit \"Send to bot creator\", and on the dashboard click \"Run Backtest\" — that's the existing one-click flow we already had. The Monte Carlo button next to it stress-tests the same parameters by reshuffling trades.",

            "preset.conservative.title" => "Conservative · BTC spot",
            "preset.conservative.summary" => "Slow timeframe, tight risk per trade, small drawdown profile.",
            "preset.conservative.risk" => "1% risk per trade, no leverage",
            "preset.conservative.timeframe" => "1h candles",
            "preset.conservative.horizon" => "Last 90 days",
            "preset.conservative.expected" => "Low trade frequency, smoother equity curve.",
            "preset.balanced.title" => "Balanced · ETH swing",
            "preset.balanced.summary" => "Mid-speed setup that aims for day-to-multi-day moves.",
            "preset.balanced.risk" => "2% risk per trade, optional 2× leverage",
            "preset.balanced.timeframe" => "15m candles",
            "preset.balanced.horizon" => "Last 90 days",
            "preset.balanced.expected" => "Moderate activity, balanced wins/losses.",
            "preset.aggressive.title" => "Aggressive · SOL scalping",
            "preset.aggressive.summary" => "Fast reactions on short candles with tighter exits.",
            "preset.aggressive.risk" => "3% risk per trade, leverage allowed",
            "preset.aggressive.timeframe" => "5m candles",
            "preset.aggressive.horizon" => "Last 30 days",
            "preset.aggressive.expected" => "Many trades, larger drawdown swings.",

            "preset.risk.label" => "Risk: ",
            "preset.timeframe.label" => "Timeframe: ",
            "preset.horizon.label" => "Horizon: ",
            "preset.expected.label" => "Expected: ",
            "preset.send" => "Send to bot creator →",

            "results.title" => "What you'll see in the results",
            "results.equity.label" => "Equity curve",
            "results.equity.body" => "A line chart of your account value over time. Smooth and rising = good. Jagged with deep dips = risky.",
            "results.drawdown.label" => "Max drawdown",
            "results.drawdown.body" => "The worst peak-to-trough drop. If max drawdown is 30%, your account would have temporarily lost 30% of its value at the worst point.",
            "results.sharpe.label" => "Sharpe ratio",
            "results.sharpe.body" => "Return divided by how much it bounces around. Above 1 is decent, above 2 is good. Negative means risk wasn't rewarded.",
            "results.winrate.label" => "Win rate vs. profit factor",
            "results.winrate.body" => "Win rate = % of trades that profited. Profit factor = total wins ÷ total losses. A 40% win rate with profit factor of 2.0 is better than 80% win rate with profit factor of 1.05.",
            "results.standard" => "Standard report fields: equity curve, daily returns, Sharpe / Sortino / Calmar, max drawdown, profit factor, average trade, win rate, trade count, fees paid, slippage applied.",
            "results.glossary" => "See definitions in the glossary →",

            "form.title" => "Already have a bot? Backtest from the form",
            "form.body" => "On the dashboard the create-bot form already has \"Run Backtest\" and \"Run Monte Carlo\" buttons — they run the parameters you've entered against the bot you've selected on the sidebar. Use this page when you want to start from a preset; use the dashboard when you've already built the bot.",
            "form.open_dashboard" => "Open dashboard",

            "advanced.title" => "Advanced: full config schema",
            "advanced.body" => "Power users can paste a full historical_test JSON into the bot form's advanced editor. Schema mirrors the backend backtest engine.",
            "advanced.show_schema" => "Show schema reference",
            _ => key,
        },
        Language::PtBr => match key {
            "hero.badge" => "Backtest",
            "hero.title" => "Teste uma estrategia em dados passados",
            "hero.subtitle" => "Um backtest reproduz uma estrategia em dados historicos de mercado para que voce veja como ela teria se saido — sem arriscar dinheiro real.",
            "beginner.toggle" => "Modo iniciante",
            "beginner.callout.title" => "Novo no backtesting?",
            "beginner.callout.body" => "Escolha um preset abaixo, clique em \"Enviar para o criador de bots\" e, no painel, clique em \"Rodar Backtest\" — esse e o fluxo de um clique que ja existia. O botao Monte Carlo ao lado testa o estresse dos mesmos parametros reembaralhando as operacoes.",

            "preset.conservative.title" => "Conservador · BTC a vista",
            "preset.conservative.summary" => "Timeframe lento, risco apertado por operacao, perfil de drawdown pequeno.",
            "preset.conservative.risk" => "1% de risco por operacao, sem alavancagem",
            "preset.conservative.timeframe" => "Candles de 1h",
            "preset.conservative.horizon" => "Ultimos 90 dias",
            "preset.conservative.expected" => "Baixa frequencia de operacoes, curva de capital mais suave.",
            "preset.balanced.title" => "Equilibrado · ETH swing",
            "preset.balanced.summary" => "Configuracao de velocidade media que busca movimentos de um a varios dias.",
            "preset.balanced.risk" => "2% de risco por operacao, alavancagem 2× opcional",
            "preset.balanced.timeframe" => "Candles de 15m",
            "preset.balanced.horizon" => "Ultimos 90 dias",
            "preset.balanced.expected" => "Atividade moderada, ganhos/perdas equilibrados.",
            "preset.aggressive.title" => "Agressivo · scalping de SOL",
            "preset.aggressive.summary" => "Reacoes rapidas em candles curtos com saidas mais apertadas.",
            "preset.aggressive.risk" => "3% de risco por operacao, alavancagem permitida",
            "preset.aggressive.timeframe" => "Candles de 5m",
            "preset.aggressive.horizon" => "Ultimos 30 dias",
            "preset.aggressive.expected" => "Muitas operacoes, oscilacoes de drawdown maiores.",

            "preset.risk.label" => "Risco: ",
            "preset.timeframe.label" => "Timeframe: ",
            "preset.horizon.label" => "Horizonte: ",
            "preset.expected.label" => "Esperado: ",
            "preset.send" => "Enviar para o criador de bots →",

            "results.title" => "O que voce vera nos resultados",
            "results.equity.label" => "Curva de capital",
            "results.equity.body" => "Um grafico de linha do valor da sua conta ao longo do tempo. Suave e subindo = bom. Irregular com quedas profundas = arriscado.",
            "results.drawdown.label" => "Drawdown maximo",
            "results.drawdown.body" => "A pior queda do topo ao fundo. Se o drawdown maximo for 30%, sua conta teria perdido temporariamente 30% do valor no pior momento.",
            "results.sharpe.label" => "Indice Sharpe",
            "results.sharpe.body" => "Retorno dividido por quanto ele oscila. Acima de 1 e razoavel, acima de 2 e bom. Negativo significa que o risco nao foi recompensado.",
            "results.winrate.label" => "Taxa de acerto vs. fator de lucro",
            "results.winrate.body" => "Taxa de acerto = % de operacoes lucrativas. Fator de lucro = total de ganhos ÷ total de perdas. Uma taxa de acerto de 40% com fator de lucro de 2,0 e melhor que 80% de acerto com fator de lucro de 1,05.",
            "results.standard" => "Campos padrao do relatorio: curva de capital, retornos diarios, Sharpe / Sortino / Calmar, drawdown maximo, fator de lucro, operacao media, taxa de acerto, numero de operacoes, taxas pagas, slippage aplicado.",
            "results.glossary" => "Veja as definicoes no glossario →",

            "form.title" => "Ja tem um bot? Faca backtest pelo formulario",
            "form.body" => "No painel, o formulario de criacao de bot ja tem os botoes \"Rodar Backtest\" e \"Rodar Monte Carlo\" — eles executam os parametros que voce inseriu contra o bot selecionado na barra lateral. Use esta pagina quando quiser comecar a partir de um preset; use o painel quando ja tiver montado o bot.",
            "form.open_dashboard" => "Abrir painel",

            "advanced.title" => "Avancado: schema completo de configuracao",
            "advanced.body" => "Usuarios avancados podem colar um JSON historical_test completo no editor avancado do formulario do bot. O schema espelha o motor de backtest do backend.",
            "advanced.show_schema" => "Mostrar referencia do schema",
            _ => backtest_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "hero.badge" => "Backtest",
            "hero.title" => "Prueba una estrategia con datos pasados",
            "hero.subtitle" => "Un backtest reproduce una estrategia sobre datos historicos del mercado para que veas como habria funcionado — sin arriesgar dinero real.",
            "beginner.toggle" => "Modo principiante",
            "beginner.callout.title" => "Nuevo en el backtesting?",
            "beginner.callout.body" => "Elige un preset abajo, pulsa \"Enviar al creador de bots\" y, en el panel, haz clic en \"Ejecutar Backtest\" — ese es el flujo de un clic que ya teniamos. El boton Monte Carlo al lado somete a estres los mismos parametros rebarajando las operaciones.",

            "preset.conservative.title" => "Conservador · BTC spot",
            "preset.conservative.summary" => "Timeframe lento, riesgo ajustado por operacion, perfil de drawdown pequeno.",
            "preset.conservative.risk" => "1% de riesgo por operacion, sin apalancamiento",
            "preset.conservative.timeframe" => "Velas de 1h",
            "preset.conservative.horizon" => "Ultimos 90 dias",
            "preset.conservative.expected" => "Baja frecuencia de operaciones, curva de capital mas suave.",
            "preset.balanced.title" => "Equilibrado · ETH swing",
            "preset.balanced.summary" => "Configuracion de velocidad media que busca movimientos de uno a varios dias.",
            "preset.balanced.risk" => "2% de riesgo por operacion, apalancamiento 2× opcional",
            "preset.balanced.timeframe" => "Velas de 15m",
            "preset.balanced.horizon" => "Ultimos 90 dias",
            "preset.balanced.expected" => "Actividad moderada, ganancias/perdidas equilibradas.",
            "preset.aggressive.title" => "Agresivo · scalping de SOL",
            "preset.aggressive.summary" => "Reacciones rapidas en velas cortas con salidas mas ajustadas.",
            "preset.aggressive.risk" => "3% de riesgo por operacion, apalancamiento permitido",
            "preset.aggressive.timeframe" => "Velas de 5m",
            "preset.aggressive.horizon" => "Ultimos 30 dias",
            "preset.aggressive.expected" => "Muchas operaciones, oscilaciones de drawdown mayores.",

            "preset.risk.label" => "Riesgo: ",
            "preset.timeframe.label" => "Timeframe: ",
            "preset.horizon.label" => "Horizonte: ",
            "preset.expected.label" => "Esperado: ",
            "preset.send" => "Enviar al creador de bots →",

            "results.title" => "Lo que veras en los resultados",
            "results.equity.label" => "Curva de capital",
            "results.equity.body" => "Un grafico de linea del valor de tu cuenta a lo largo del tiempo. Suave y en alza = bueno. Irregular con caidas profundas = arriesgado.",
            "results.drawdown.label" => "Drawdown maximo",
            "results.drawdown.body" => "La peor caida de pico a valle. Si el drawdown maximo es 30%, tu cuenta habria perdido temporalmente el 30% de su valor en el peor momento.",
            "results.sharpe.label" => "Ratio de Sharpe",
            "results.sharpe.body" => "Rendimiento dividido por cuanto fluctua. Por encima de 1 es decente, por encima de 2 es bueno. Negativo significa que el riesgo no fue recompensado.",
            "results.winrate.label" => "Tasa de acierto vs. factor de beneficio",
            "results.winrate.body" => "Tasa de acierto = % de operaciones con ganancia. Factor de beneficio = total de ganancias ÷ total de perdidas. Una tasa de acierto del 40% con factor de beneficio de 2,0 es mejor que 80% de acierto con factor de beneficio de 1,05.",
            "results.standard" => "Campos estandar del informe: curva de capital, rendimientos diarios, Sharpe / Sortino / Calmar, drawdown maximo, factor de beneficio, operacion promedio, tasa de acierto, numero de operaciones, comisiones pagadas, slippage aplicado.",
            "results.glossary" => "Ver las definiciones en el glosario →",

            "form.title" => "Ya tienes un bot? Haz backtest desde el formulario",
            "form.body" => "En el panel, el formulario de creacion de bot ya tiene los botones \"Ejecutar Backtest\" y \"Ejecutar Monte Carlo\" — ejecutan los parametros que ingresaste contra el bot que seleccionaste en la barra lateral. Usa esta pagina cuando quieras empezar desde un preset; usa el panel cuando ya hayas construido el bot.",
            "form.open_dashboard" => "Abrir panel",

            "advanced.title" => "Avanzado: schema completo de configuracion",
            "advanced.body" => "Los usuarios avanzados pueden pegar un JSON historical_test completo en el editor avanzado del formulario del bot. El schema refleja el motor de backtest del backend.",
            "advanced.show_schema" => "Mostrar referencia del schema",
            _ => backtest_text(Language::EnUs, key),
        },
    }
}

#[derive(Clone, Copy, PartialEq)]
struct BacktestPreset {
    id: &'static str,
    title_key: &'static str,
    summary_key: &'static str,
    risk_key: &'static str,
    timeframe_key: &'static str,
    horizon_key: &'static str,
    expected_key: &'static str,
}

const PRESETS: &[BacktestPreset] = &[
    BacktestPreset {
        id: "conservative-spot",
        title_key: "preset.conservative.title",
        summary_key: "preset.conservative.summary",
        risk_key: "preset.conservative.risk",
        timeframe_key: "preset.conservative.timeframe",
        horizon_key: "preset.conservative.horizon",
        expected_key: "preset.conservative.expected",
    },
    BacktestPreset {
        id: "balanced-swing",
        title_key: "preset.balanced.title",
        summary_key: "preset.balanced.summary",
        risk_key: "preset.balanced.risk",
        timeframe_key: "preset.balanced.timeframe",
        horizon_key: "preset.balanced.horizon",
        expected_key: "preset.balanced.expected",
    },
    BacktestPreset {
        id: "aggressive-scalp",
        title_key: "preset.aggressive.title",
        summary_key: "preset.aggressive.summary",
        risk_key: "preset.aggressive.risk",
        timeframe_key: "preset.aggressive.timeframe",
        horizon_key: "preset.aggressive.horizon",
        expected_key: "preset.aggressive.expected",
    },
];

#[component]
pub fn BacktestPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = backtest_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut beginner = use_beginner_mode();
    let mut glossary_open = use_signal(|| false);
    let beginner_on = *beginner.read();

    rsx! {
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { style: "max-width: 1100px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            MetricsGlossaryModal { lang: language, open: glossary_open }

            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 1rem; flex-wrap: wrap; margin-bottom: 1.25rem;",
                div {
                    span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0, 178, 252, 0.315); color: #a6e1ff; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                        { backtest_text(language, "hero.badge") }
                    }
                    h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", { backtest_text(language, "hero.title") } }
                    p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;",
                        { backtest_text(language, "hero.subtitle") }
                    }
                }
                div { style: "display: flex; flex-direction: column; gap: 0.5rem; align-items: flex-end;",
                    GlossaryButton { lang: language, open: glossary_open }
                    label { style: "display: flex; align-items: center; gap: 0.5rem; font-size: 0.85rem; color: var(--text-muted);",
                        input {
                            r#type: "checkbox",
                            checked: beginner_on,
                            onchange: move |_| {
                                let cur = *beginner.read();
                                set_beginner_mode(&mut beginner, !cur);
                            },
                        }
                        { backtest_text(language, "beginner.toggle") }
                    }
                }
            }

            if beginner_on {
                BeginnerCallout {
                    title: backtest_text(language, "beginner.callout.title").to_string(),
                    body: backtest_text(language, "beginner.callout.body").to_string(),
                }
            }

            section { style: "margin-top: 1.5rem; display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));",
                for preset in PRESETS.iter() {
                    PresetCard { preset: *preset, beginner_on, language }
                }
            }

            section { style: "margin-top: 2rem; padding: 1.25rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45);",
                h2 { style: "margin: 0 0 0.75rem; font-size: 1.15rem;", { backtest_text(language, "results.title") } }
                if beginner_on {
                    BeginnerExplain {
                        lang: language,
                        label: backtest_text(language, "results.equity.label").to_string(),
                        body: backtest_text(language, "results.equity.body").to_string(),
                        start_open: true,
                    }
                    BeginnerExplain {
                        lang: language,
                        label: backtest_text(language, "results.drawdown.label").to_string(),
                        body: backtest_text(language, "results.drawdown.body").to_string(),
                    }
                    BeginnerExplain {
                        lang: language,
                        label: backtest_text(language, "results.sharpe.label").to_string(),
                        body: backtest_text(language, "results.sharpe.body").to_string(),
                    }
                    BeginnerExplain {
                        lang: language,
                        label: backtest_text(language, "results.winrate.label").to_string(),
                        body: backtest_text(language, "results.winrate.body").to_string(),
                    }
                } else {
                    p { style: "margin: 0 0 0.75rem; color: var(--text-secondary); font-size: 0.92rem; line-height: 1.6;",
                        { backtest_text(language, "results.standard") }
                    }
                    button {
                        r#type: "button",
                        style: "appearance: none; border: none; background: none; color: #a6e1ff; cursor: pointer; padding: 0; font-size: 0.85rem; text-decoration: underline;",
                        onclick: move |_| glossary_open.set(true),
                        { backtest_text(language, "results.glossary") }
                    }
                }
            }

            section { style: "margin-top: 2rem; padding: 1.25rem; border: 1px solid rgba(0, 178, 252, 0.21); border-radius: 12px; background: rgba(0, 178, 252, 0.042);",
                h2 { style: "margin: 0 0 0.5rem; font-size: 1.1rem; color: #a6e1ff;", { backtest_text(language, "form.title") } }
                p { style: "margin: 0 0 0.85rem; color: var(--text-secondary); font-size: 0.92rem; line-height: 1.55;",
                    { backtest_text(language, "form.body") }
                }
                a {
                    href: "/dashboard",
                    style: "display: inline-block; padding: 0.6rem 1.1rem; border-radius: 8px; background: #00b2fc; color: #02110b; font-weight: 600; text-decoration: none;",
                    { backtest_text(language, "form.open_dashboard") }
                }
            }

            section { style: "margin-top: 2rem;",
                h2 { style: "font-size: 1.15rem; margin: 0 0 0.5rem;", { backtest_text(language, "advanced.title") } }
                p { style: "margin: 0 0 0.5rem; color: var(--text-muted); font-size: 0.85rem;",
                    { backtest_text(language, "advanced.body") }
                }
                details { style: "border: 1px solid rgba(148,163,184,0.18); border-radius: 8px; padding: 0.6rem 0.85rem; background: rgba(15,23,42,0.55);",
                    summary { style: "cursor: pointer; color: var(--text-primary); font-size: 0.9rem;",
                        { backtest_text(language, "advanced.show_schema") }
                    }
                    pre { style: "margin: 0.6rem 0 0; padding: 0.75rem; background: #02080f; border-radius: 6px; font-size: 0.78rem; line-height: 1.5; overflow-x: auto; color: #cde6dd;",
                        {SCHEMA_REFERENCE}
                    }
                }
            }
        }
    }
}

#[component]
fn PresetCard(preset: BacktestPreset, beginner_on: bool, language: Language) -> Element {
    let dashboard_link = format!("/dashboard?preset={}", preset.id);
    rsx! {
        div { style: "display: flex; flex-direction: column; gap: 0.6rem; padding: 1.1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
            h2 { style: "margin: 0; font-size: 1.05rem; color: var(--text-primary);", { backtest_text(language, preset.title_key) } }
            p { style: "margin: 0; font-size: 0.88rem; color: var(--text-secondary); line-height: 1.5;",
                { backtest_text(language, preset.summary_key) }
            }
            div { style: "display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.82rem; color: var(--text-muted); padding: 0.5rem 0; border-top: 1px solid rgba(148,163,184,0.12); border-bottom: 1px solid rgba(148,163,184,0.12);",
                div { strong { { backtest_text(language, "preset.risk.label") } } { backtest_text(language, preset.risk_key) } }
                div { strong { { backtest_text(language, "preset.timeframe.label") } } { backtest_text(language, preset.timeframe_key) } }
                div { strong { { backtest_text(language, "preset.horizon.label") } } { backtest_text(language, preset.horizon_key) } }
            }
            if beginner_on {
                p { style: "margin: 0; font-size: 0.82rem; color: var(--text-muted); font-style: italic;",
                    { backtest_text(language, "preset.expected.label") }
                    { backtest_text(language, preset.expected_key) }
                }
            }
            a {
                href: "{dashboard_link}",
                style: "display: inline-block; text-align: center; margin-top: auto; padding: 0.55rem 0.85rem; border-radius: 8px; background: #00b2fc; color: #02110b; font-weight: 600; text-decoration: none; font-size: 0.88rem;",
                { backtest_text(language, "preset.send") }
            }
        }
    }
}

const SCHEMA_REFERENCE: &str = r#"{
  "data_dir": "/tmp/past_data",
  "symbol": "BTCUSDT",
  "timeframe": "5m",
  "max_candles": 1500,
  "bot": { /* full BotFormState payload (see bot creator form) */ },
  "backtest": {
    "initial_balance": 10000.0,
    "fee_bps": 6.0,
    "slippage_bps": 10.0
  },
  "monte_carlo": {
    "iterations": 100,
    "horizon_steps": 288,
    "trades_per_step": 0.15
  }
}"#;
