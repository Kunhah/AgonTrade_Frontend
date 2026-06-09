#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;

use crate::components::beginner_explain::{BeginnerCallout, BeginnerExplain};
use crate::components::metrics_glossary::{GlossaryButton, MetricsGlossaryModal};
use crate::i18n::Language;
use crate::seo::{apply_seo, trading_presets_seo};
use crate::utils::beginner_mode::{set_beginner_mode, use_beginner_mode};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

fn trading_presets_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "eyebrow" => "Trading Presets",
            "hero.title" => "Apply proven strategy presets, automatically",
            "hero.subtitle" => "Mirror trades from public leaders into your own account. Pick someone whose risk profile matches you, set how much to allocate, and the bot handles the rest.",
            "beginner.toggle" => "Beginner mode",
            "callout.title" => "Not sure who to follow?",
            "callout.body" => "Take the 1-minute beginner quiz and we'll recommend a leader that fits your risk and goals. You can change it anytime.",
            "quiz.cta" => "Take the 1-minute quiz →",
            "tab.top" => "Top performers",
            "tab.conservative" => "Conservative",
            "tab.high_growth" => "High growth",
            "state.loading" => "Loading public trading presets...",
            "state.empty" => "No public bots available in this category right now.",
            "how.title" => "How trading presets work here",
            "how.step1.label" => "1. Pick a leader",
            "how.step1.body" => "Browse the cards above. Numbers come from the leader's verified live performance over the last 90 days.",
            "how.step2.label" => "2. Set your allocation",
            "how.step2.body" => "Choose how many dollars (or what % of your account) should follow this leader. Your funds stay in your own exchange account — we never custody money.",
            "how.step3.label" => "3. Auto-protection kicks in",
            "how.step3.body" => "Beginner mode adds a default stop-loss at -10% on the followed allocation. If the leader's drawdown crosses this line, the copy session pauses automatically.",
            "how.step4.label" => "4. Pause or unfollow anytime",
            "how.step4.body" => "From the dashboard you can pause copying, change allocation, or stop entirely. Open positions stay yours to manage.",
            "how.advanced" => "Trades are mirrored proportionally based on your allocation. Configurable filters: max drawdown halt, min Sharpe, allowed symbols, max leverage, fee model. See API docs for the underlying contract.",
            "tooltip.return" => "Average monthly return based on the backtest window — geometric annualization of total return.",
            "tooltip.dd" => "Max drawdown: the worst peak-to-trough loss the strategy showed during the backtest. Lower = smoother equity curve.",
            "tooltip.win" => "Percent of trades that closed profitable. High win rate ≠ profitable — mean-reversion strategies often win often but lose big when wrong.",
            "tooltip.sharpe" => "Return per unit of risk (annualized). >1 decent, >2 strong, >3 exceptional. \"—\" means too few trades to compute.",
            "tooltip.risk" => "Color-coded volatility bucket: green = low, yellow = medium, red = high.",
            "tooltip.mc" => "Monte Carlo projection: hundreds of simulated paths over the same window, calibrated from historical volatility. p05/p50/p95 = pessimistic / median / optimistic final-balance percentiles. Complements the single-path backtest above with a forward-looking distribution.",
            "tooltip.robustness" => "Walk-forward test: same config split across 6 contiguous historical chunks. Shows how many chunks were profitable. FRAGILE = edge depended on a lucky window. ROBUST = edge held across most chunks. This is the most honest signal of whether the strategy generalizes.",
            "tooltip.adaptive" => "This bot classifies the market each day (bull / bear / chop) and only trades during the listed regimes. It holds cash in other regimes. Capital preservation is part of the design.",
            "risk.low" => "Low risk",
            "risk.medium" => "Medium risk",
            "risk.high" => "High risk",
            "label.strategy" => "Strategy",
            "label.backtest" => "Backtest",
            "label.dd_max" => "DD máx.",
            "label.win" => "Win",
            "label.sharpe" => "Sharpe",
            "label.total" => "Total",
            "label.trades" => "trades",
            "label.monte_carlo" => "Monte Carlo",
            "label.sims" => "sims",
            "label.exp_mo" => "Exp / mo",
            "label.mc_dd" => "MC DD",
            "label.profit_prob" => "Profit prob.",
            "label.range" => "Range",
            "label.robustness" => "Robustness",
            "robustness.chunks" => "historical chunks were profitable",
            "robustness.not_measured" => "Robustness: not yet measured for this strategy.",
            "adaptive.badge" => "🔄 Adaptive",
            "adaptive.trades_only" => "Trades only in:",
            "adaptive.confirmation" => "-day confirmation before switching · holds cash otherwise",
            "regime.bull" => "bull",
            "regime.bear" => "bear",
            "regime.calm_chop" => "calm chop",
            "regime.volatile_chop" => "volatile chop",
            "regime.none" => "no regimes active",
            "live.prefix" => "Live:",
            "live.trades" => "trades",
            "live.win" => "win",
            "warn.higher_swings" => "⚠ Higher swings",
            "card.follow" => "Follow with $",
            "dialog.following" => "Following",
            "dialog.following.body" => "Allocation set. New trades from this leader will mirror to your selected exchange account starting from the next signal. You can pause or change allocation from the dashboard at any time.",
            "dialog.open_dashboard" => "Open dashboard",
            "dialog.close" => "Close",
            "dialog.follow" => "Follow",
            "dialog.follow.body" => "Set how much to allocate. Your funds stay in your own exchange account.",
            "dialog.allocation" => "Allocation in USD",
            "dialog.stop_loss" => "Auto stop-loss (% of allocation)",
            "dialog.why_sl.label" => "Why a stop-loss?",
            "dialog.why_sl.body" => "If the leader's allocation drops by this % from peak, copying pauses automatically. Default 10% caps your downside while you learn the leader's style.",
            "dialog.cancel" => "Cancel",
            "dialog.confirm" => "Confirm follow",
            _ => key,
        },
        Language::PtBr => match key {
            "eyebrow" => "Trading Presets",
            "hero.title" => "Aplique presets de estratégia comprovados, automaticamente",
            "hero.subtitle" => "Espelhe operações de líderes públicos na sua própria conta. Escolha alguém cujo perfil de risco combine com o seu, defina quanto alocar e o bot cuida do resto.",
            "beginner.toggle" => "Modo iniciante",
            "callout.title" => "Não sabe quem seguir?",
            "callout.body" => "Faça o quiz de 1 minuto para iniciantes e recomendaremos um líder que combine com seu risco e objetivos. Você pode mudar a qualquer momento.",
            "quiz.cta" => "Fazer o quiz de 1 minuto →",
            "tab.top" => "Melhores desempenhos",
            "tab.conservative" => "Conservador",
            "tab.high_growth" => "Alto crescimento",
            "state.loading" => "Carregando trading presets públicos...",
            "state.empty" => "Nenhum bot público disponível nesta categoria no momento.",
            "how.title" => "Como funcionam os trading presets aqui",
            "how.step1.label" => "1. Escolha um líder",
            "how.step1.body" => "Navegue pelos cartões acima. Os números vêm do desempenho ao vivo verificado do líder nos últimos 90 dias.",
            "how.step2.label" => "2. Defina sua alocação",
            "how.step2.body" => "Escolha quantos dólares (ou que % da sua conta) devem seguir este líder. Seus fundos ficam na sua própria conta da corretora — nunca custodiamos dinheiro.",
            "how.step3.label" => "3. A proteção automática entra em ação",
            "how.step3.body" => "O modo iniciante adiciona um stop-loss padrão de -10% sobre a alocação seguida. Se o drawdown do líder cruzar essa linha, a sessão de cópia pausa automaticamente.",
            "how.step4.label" => "4. Pause ou deixe de seguir a qualquer momento",
            "how.step4.body" => "No painel você pode pausar a cópia, mudar a alocação ou parar totalmente. As posições abertas continuam sob seu controle.",
            "how.advanced" => "As operações são espelhadas proporcionalmente com base na sua alocação. Filtros configuráveis: parada por drawdown máximo, Sharpe mínimo, símbolos permitidos, alavancagem máxima, modelo de taxas. Veja a documentação da API para o contrato subjacente.",
            "tooltip.return" => "Retorno mensal médio com base na janela do backtest — anualização geométrica do retorno total.",
            "tooltip.dd" => "Drawdown máximo: a pior perda de pico a vale que a estratégia apresentou durante o backtest. Menor = curva de capital mais suave.",
            "tooltip.win" => "Percentual de operações fechadas com lucro. Win rate alto ≠ lucrativo — estratégias de reversão à média costumam ganhar com frequência, mas perder muito quando erram.",
            "tooltip.sharpe" => "Retorno por unidade de risco (anualizado). >1 razoável, >2 forte, >3 excepcional. \"—\" significa operações insuficientes para calcular.",
            "tooltip.risk" => "Faixa de volatilidade por cores: verde = baixa, amarelo = média, vermelho = alta.",
            "tooltip.mc" => "Projeção de Monte Carlo: centenas de caminhos simulados na mesma janela, calibrados pela volatilidade histórica. p05/p50/p95 = percentis de saldo final pessimista / mediano / otimista. Complementa o backtest de caminho único acima com uma distribuição prospectiva.",
            "tooltip.robustness" => "Teste walk-forward: a mesma configuração dividida em 6 blocos históricos contíguos. Mostra quantos blocos foram lucrativos. FRAGILE = o resultado dependeu de uma janela de sorte. ROBUST = o resultado se manteve na maioria dos blocos. Este é o sinal mais honesto de que a estratégia generaliza.",
            "tooltip.adaptive" => "Este bot classifica o mercado a cada dia (alta / baixa / lateral) e só opera durante os regimes listados. Mantém caixa nos demais regimes. A preservação de capital faz parte do design.",
            "risk.low" => "Risco baixo",
            "risk.medium" => "Risco médio",
            "risk.high" => "Risco alto",
            "label.strategy" => "Estratégia",
            "label.backtest" => "Backtest",
            "label.dd_max" => "DD máx.",
            "label.win" => "Win",
            "label.sharpe" => "Sharpe",
            "label.total" => "Total",
            "label.trades" => "operações",
            "label.monte_carlo" => "Monte Carlo",
            "label.sims" => "sims",
            "label.exp_mo" => "Esp / mês",
            "label.mc_dd" => "DD MC",
            "label.profit_prob" => "Prob. lucro",
            "label.range" => "Faixa",
            "label.robustness" => "Robustez",
            "robustness.chunks" => "blocos históricos foram lucrativos",
            "robustness.not_measured" => "Robustez: ainda não medida para esta estratégia.",
            "adaptive.badge" => "🔄 Adaptativo",
            "adaptive.trades_only" => "Opera somente em:",
            "adaptive.confirmation" => " dias de confirmação antes de trocar · mantém caixa caso contrário",
            "regime.bull" => "alta",
            "regime.bear" => "baixa",
            "regime.calm_chop" => "lateral calma",
            "regime.volatile_chop" => "lateral volátil",
            "regime.none" => "nenhum regime ativo",
            "live.prefix" => "Ao vivo:",
            "live.trades" => "operações",
            "live.win" => "win",
            "warn.higher_swings" => "⚠ Oscilações maiores",
            "card.follow" => "Seguir com $",
            "dialog.following" => "Seguindo",
            "dialog.following.body" => "Alocação definida. Novas operações deste líder serão espelhadas na conta da corretora selecionada a partir do próximo sinal. Você pode pausar ou alterar a alocação no painel a qualquer momento.",
            "dialog.open_dashboard" => "Abrir painel",
            "dialog.close" => "Fechar",
            "dialog.follow" => "Seguir",
            "dialog.follow.body" => "Defina quanto alocar. Seus fundos ficam na sua própria conta da corretora.",
            "dialog.allocation" => "Alocação em USD",
            "dialog.stop_loss" => "Stop-loss automático (% da alocação)",
            "dialog.why_sl.label" => "Por que um stop-loss?",
            "dialog.why_sl.body" => "Se a alocação do líder cair esse % a partir do pico, a cópia pausa automaticamente. O padrão de 10% limita seu risco enquanto você aprende o estilo do líder.",
            "dialog.cancel" => "Cancelar",
            "dialog.confirm" => "Confirmar seguir",
            _ => trading_presets_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "eyebrow" => "Trading Presets",
            "hero.title" => "Aplica presets de estrategia comprobados, automáticamente",
            "hero.subtitle" => "Replica operaciones de líderes públicos en tu propia cuenta. Elige a alguien cuyo perfil de riesgo coincida contigo, define cuánto asignar y el bot se encarga del resto.",
            "beginner.toggle" => "Modo principiante",
            "callout.title" => "¿No sabes a quién seguir?",
            "callout.body" => "Haz el quiz de 1 minuto para principiantes y te recomendaremos un líder que se ajuste a tu riesgo y objetivos. Puedes cambiarlo cuando quieras.",
            "quiz.cta" => "Hacer el quiz de 1 minuto →",
            "tab.top" => "Mejores rendimientos",
            "tab.conservative" => "Conservador",
            "tab.high_growth" => "Alto crecimiento",
            "state.loading" => "Cargando trading presets públicos...",
            "state.empty" => "No hay bots públicos disponibles en esta categoría ahora mismo.",
            "how.title" => "Cómo funcionan los trading presets aquí",
            "how.step1.label" => "1. Elige un líder",
            "how.step1.body" => "Explora las tarjetas de arriba. Los números provienen del rendimiento en vivo verificado del líder en los últimos 90 días.",
            "how.step2.label" => "2. Define tu asignación",
            "how.step2.body" => "Elige cuántos dólares (o qué % de tu cuenta) deben seguir a este líder. Tus fondos permanecen en tu propia cuenta del exchange — nunca custodiamos dinero.",
            "how.step3.label" => "3. La protección automática se activa",
            "how.step3.body" => "El modo principiante añade un stop-loss predeterminado de -10% sobre la asignación seguida. Si el drawdown del líder cruza esta línea, la sesión de copia se pausa automáticamente.",
            "how.step4.label" => "4. Pausa o deja de seguir cuando quieras",
            "how.step4.body" => "Desde el panel puedes pausar la copia, cambiar la asignación o detenerla por completo. Las posiciones abiertas siguen siendo tuyas para gestionar.",
            "how.advanced" => "Las operaciones se replican proporcionalmente según tu asignación. Filtros configurables: parada por drawdown máximo, Sharpe mínimo, símbolos permitidos, apalancamiento máximo, modelo de comisiones. Consulta la documentación de la API para el contrato subyacente.",
            "tooltip.return" => "Retorno mensual promedio basado en la ventana del backtest — anualización geométrica del retorno total.",
            "tooltip.dd" => "Drawdown máximo: la peor pérdida de pico a valle que mostró la estrategia durante el backtest. Menor = curva de capital más suave.",
            "tooltip.win" => "Porcentaje de operaciones que cerraron con ganancia. Win rate alto ≠ rentable — las estrategias de reversión a la media suelen ganar a menudo pero pierden mucho cuando fallan.",
            "tooltip.sharpe" => "Retorno por unidad de riesgo (anualizado). >1 decente, >2 fuerte, >3 excepcional. \"—\" significa muy pocas operaciones para calcular.",
            "tooltip.risk" => "Banda de volatilidad por colores: verde = baja, amarillo = media, rojo = alta.",
            "tooltip.mc" => "Proyección de Monte Carlo: cientos de trayectorias simuladas en la misma ventana, calibradas con la volatilidad histórica. p05/p50/p95 = percentiles de saldo final pesimista / mediano / optimista. Complementa el backtest de trayectoria única de arriba con una distribución prospectiva.",
            "tooltip.robustness" => "Prueba walk-forward: la misma configuración dividida en 6 bloques históricos contiguos. Muestra cuántos bloques fueron rentables. FRAGILE = el resultado dependió de una ventana afortunada. ROBUST = el resultado se mantuvo en la mayoría de los bloques. Esta es la señal más honesta de si la estrategia generaliza.",
            "tooltip.adaptive" => "Este bot clasifica el mercado cada día (alcista / bajista / lateral) y solo opera durante los regímenes listados. Mantiene efectivo en los demás regímenes. La preservación del capital es parte del diseño.",
            "risk.low" => "Riesgo bajo",
            "risk.medium" => "Riesgo medio",
            "risk.high" => "Riesgo alto",
            "label.strategy" => "Estrategia",
            "label.backtest" => "Backtest",
            "label.dd_max" => "DD máx.",
            "label.win" => "Win",
            "label.sharpe" => "Sharpe",
            "label.total" => "Total",
            "label.trades" => "operaciones",
            "label.monte_carlo" => "Monte Carlo",
            "label.sims" => "sims",
            "label.exp_mo" => "Esp / mes",
            "label.mc_dd" => "DD MC",
            "label.profit_prob" => "Prob. ganancia",
            "label.range" => "Rango",
            "label.robustness" => "Robustez",
            "robustness.chunks" => "bloques históricos fueron rentables",
            "robustness.not_measured" => "Robustez: aún no medida para esta estrategia.",
            "adaptive.badge" => "🔄 Adaptativo",
            "adaptive.trades_only" => "Opera solo en:",
            "adaptive.confirmation" => " días de confirmación antes de cambiar · mantiene efectivo en caso contrario",
            "regime.bull" => "alcista",
            "regime.bear" => "bajista",
            "regime.calm_chop" => "lateral tranquilo",
            "regime.volatile_chop" => "lateral volátil",
            "regime.none" => "ningún régimen activo",
            "live.prefix" => "En vivo:",
            "live.trades" => "operaciones",
            "live.win" => "win",
            "warn.higher_swings" => "⚠ Mayores oscilaciones",
            "card.follow" => "Seguir con $",
            "dialog.following" => "Siguiendo a",
            "dialog.following.body" => "Asignación definida. Las nuevas operaciones de este líder se replicarán en la cuenta del exchange seleccionada a partir de la próxima señal. Puedes pausar o cambiar la asignación desde el panel en cualquier momento.",
            "dialog.open_dashboard" => "Abrir panel",
            "dialog.close" => "Cerrar",
            "dialog.follow" => "Seguir a",
            "dialog.follow.body" => "Define cuánto asignar. Tus fondos permanecen en tu propia cuenta del exchange.",
            "dialog.allocation" => "Asignación en USD",
            "dialog.stop_loss" => "Stop-loss automático (% de la asignación)",
            "dialog.why_sl.label" => "¿Por qué un stop-loss?",
            "dialog.why_sl.body" => "Si la asignación del líder cae este % desde el pico, la copia se pausa automáticamente. El 10% predeterminado limita tu riesgo mientras aprendes el estilo del líder.",
            "dialog.cancel" => "Cancelar",
            "dialog.confirm" => "Confirmar seguimiento",
            _ => trading_presets_text(Language::EnUs, key),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LeaderTab {
    Top,
    Conservative,
    HighGrowth,
}

#[derive(Clone, Copy, PartialEq)]
enum RiskBand {
    Low,
    Medium,
    High,
}

/// Real-data leader pulled from `/api/public/copy-trading/sources`. Mirrors
/// the `PublicCopyTradingSourceResponse` Rust struct on the backend. This is
/// the SAME data the dashboard copy-trading card shows — the public route
/// just renders it in a richer landing-page layout.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct PublicLeader {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    broker: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    simulation_mode: bool,
    // Live trading row (zero for unused sim seeds).
    #[serde(default)]
    total_trades: i32,
    #[serde(default)]
    winning_trades: i32,
    #[serde(default, deserialize_with = "deserialize_decimal_to_f64")]
    win_rate: f64,
    #[serde(default, deserialize_with = "deserialize_decimal_to_f64")]
    profit: f64,
    // Validated backtest stats (2y · 1h · $10k initial, realistic fees).
    #[serde(default)]
    backtest_return_pct: f64,
    /// Compound monthly return over 24 months.
    #[serde(default)]
    backtest_monthly_return_pct: f64,
    #[serde(default)]
    backtest_max_drawdown_pct: f64,
    #[serde(default)]
    backtest_sharpe: f64,
    #[serde(default)]
    backtest_win_rate_pct: f64,
    #[serde(default)]
    backtest_trade_events: i32,
    // Monte Carlo projection.
    #[serde(default)]
    mc_iterations: i32,
    #[serde(default)]
    mc_horizon_steps: i32,
    #[serde(default)]
    mc_profit_probability: f64,
    #[serde(default)]
    mc_p05: f64,
    #[serde(default)]
    mc_median_ending: f64,
    #[serde(default)]
    mc_avg_ending: f64,
    #[serde(default)]
    mc_p95: f64,
    #[serde(default)]
    mc_std_dev: f64,
    #[serde(default)]
    mc_best: f64,
    #[serde(default)]
    mc_worst: f64,
    #[serde(default)]
    mc_max_drawdown_pct: f64,
    #[serde(default)]
    mc_sharpe: f64,
    // Walk-forward robustness (honest cross-segment validation).
    #[serde(default)]
    wf_robustness_score: f64,
    #[serde(default)]
    wf_verdict: String,
    #[serde(default)]
    wf_positive_periods: u8,
    #[serde(default)]
    wf_total_periods: u8,
    // Regime filter status.
    #[serde(default)]
    regime_filter_enabled: bool,
    #[serde(default)]
    regime_hysteresis_days: Option<u32>,
    #[serde(default)]
    regime_trade_bull_trending: Option<bool>,
    #[serde(default)]
    regime_trade_bear_trending: Option<bool>,
    #[serde(default)]
    regime_trade_choppy_low_vol: Option<bool>,
    #[serde(default)]
    regime_trade_choppy_high_vol: Option<bool>,
}

fn deserialize_decimal_to_f64<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Null => 0.0,
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::String(s) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    })
}

impl PublicLeader {
    /// Derive risk band from backtest max drawdown. Cutoffs match the
    /// "Conservative / High growth" buckets the page surfaces.
    fn risk_band(&self) -> RiskBand {
        if self.backtest_max_drawdown_pct < 25.0 {
            RiskBand::Low
        } else if self.backtest_max_drawdown_pct < 50.0 {
            RiskBand::Medium
        } else {
            RiskBand::High
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_public_leaders() -> Option<Vec<PublicLeader>> {
    grpc_json("GET", "/api/public/trading-presets/sources", None)
        .await
        .ok()
}

#[component]
pub fn TradingPresetsPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = trading_presets_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });
    let mut beginner = use_beginner_mode();
    let mut glossary_open = use_signal(|| false);
    let mut tab = use_signal(|| LeaderTab::Top);
    let mut follow_target = use_signal(|| Option::<String>::None);
    let mut leaders = use_signal(Vec::<PublicLeader>::new);
    let mut loading = use_signal(|| true);
    // Built-in validated strategy presets (curated catalog = /api/strategy-library).
    let strategies = use_signal(Vec::<crate::components::bot_form::StrategyTemplateDto>::new);

    // Fetch the real catalog from the backend (same endpoint the dashboard
    // hits). In non-wasm builds `leaders` stays empty and a placeholder
    // message renders — no SSG dependency on a live API.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![leaders, loading];
            move || {
                spawn_local(async move {
                    if let Some(items) = fetch_public_leaders().await {
                        leaders.set(items);
                    }
                    loading.set(false);
                });
            }
        });
        use_effect({
            to_owned![strategies];
            move || {
                spawn_local(async move {
                    let items = crate::components::bot_form::fetch_strategy_library().await;
                    strategies.set(items);
                });
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Non-wasm (SSG) build: no fetch, no spinner.
        loading.set(false);
    }

    let beginner_on = *beginner.read();
    let active_tab = *tab.read();
    let is_loading = *loading.read();

    let visible: Vec<PublicLeader> = leaders
        .read()
        .iter()
        .cloned()
        .filter(|l| match active_tab {
            LeaderTab::Top => true,
            LeaderTab::Conservative => l.risk_band() == RiskBand::Low,
            LeaderTab::HighGrowth => l.risk_band() == RiskBand::High,
        })
        .collect();

    rsx! {
        main { style: "max-width: 1200px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            MetricsGlossaryModal { open: glossary_open }

            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 1rem; flex-wrap: wrap; margin-bottom: 1.25rem;",
                div {
                    span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0,182,133,0.45); color: #9ef8c7; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                        { trading_presets_text(language, "eyebrow") }
                    }
                    h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", { trading_presets_text(language, "hero.title") } }
                    p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;",
                        { trading_presets_text(language, "hero.subtitle") }
                    }
                }
                div { style: "display: flex; flex-direction: column; gap: 0.5rem; align-items: flex-end;",
                    GlossaryButton { open: glossary_open }
                    label { style: "display: flex; align-items: center; gap: 0.5rem; font-size: 0.85rem; color: var(--text-muted);",
                        input {
                            r#type: "checkbox",
                            checked: beginner_on,
                            onchange: move |_| {
                                let cur = *beginner.read();
                                set_beginner_mode(&mut beginner, !cur);
                            },
                        }
                        { trading_presets_text(language, "beginner.toggle") }
                    }
                }
            }

            if beginner_on {
                BeginnerCallout {
                    title: trading_presets_text(language, "callout.title").to_string(),
                    body: trading_presets_text(language, "callout.body").to_string(),
                }
                div { style: "margin-bottom: 1rem;",
                    a {
                        href: "/beginner-guide",
                        style: "display: inline-block; padding: 0.55rem 1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; text-decoration: none; font-size: 0.9rem;",
                        { trading_presets_text(language, "quiz.cta") }
                    }
                }
            }

            div { style: "display: flex; gap: 0.5rem; margin: 1rem 0; flex-wrap: wrap;",
                TabButton { label: trading_presets_text(language, "tab.top").to_string(), active: active_tab == LeaderTab::Top, on_click: move |_| tab.set(LeaderTab::Top) }
                TabButton { label: trading_presets_text(language, "tab.conservative").to_string(), active: active_tab == LeaderTab::Conservative, on_click: move |_| tab.set(LeaderTab::Conservative) }
                TabButton { label: trading_presets_text(language, "tab.high_growth").to_string(), active: active_tab == LeaderTab::HighGrowth, on_click: move |_| tab.set(LeaderTab::HighGrowth) }
            }

            section { style: "display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));",
                if is_loading {
                    div { style: "grid-column: 1 / -1; color: var(--text-muted); padding: 2rem; text-align: center;",
                        { trading_presets_text(language, "state.loading") }
                    }
                } else if visible.is_empty() {
                    div { style: "grid-column: 1 / -1; color: var(--text-muted); padding: 2rem; text-align: center;",
                        { trading_presets_text(language, "state.empty") }
                    }
                } else {
                    for leader in visible.iter() {
                        LeaderCard {
                            lang: language,
                            leader: leader.clone(),
                            beginner_on,
                            on_follow: {
                                let name = leader.name.clone();
                                move |_| follow_target.set(Some(name.clone()))
                            }
                        }
                    }
                }
            }

            {
                let target = follow_target.read().clone();
                if let Some(handle) = target {
                    rsx! {
                        FollowDialog {
                            lang: language,
                            handle: handle,
                            beginner_on,
                            on_close: move |_| follow_target.set(None)
                        }
                    }
                } else {
                    rsx! { }
                }
            }

            // ── Built-in validated strategy presets ─────────────────────────
            section { style: "margin-top: 2.75rem;",
                div { style: "margin-bottom: 0.5rem;",
                    h2 { style: "margin: 0; font-size: 1.25rem;", "Built-in strategy presets" }
                    p { style: "margin: 0.35rem 0 0; color: var(--text-muted); max-width: 70ch; font-size: 0.92rem;",
                        "Ready-to-run strategies that survived honest walk-forward validation on 1h data — "
                        "free to use on your own account. Each one says plainly how it makes money and the "
                        "market it's built for. We don't promise returns: these are risk-managed profiles, "
                        "and none beats simply holding through a sustained bull market."
                    }
                }
                {
                    let list = strategies.read().clone();
                    if list.is_empty() {
                        rsx! {
                            p { style: "color: var(--text-muted); padding: 1rem 0; font-size: 0.9rem;",
                                "Loading built-in strategies…" }
                        }
                    } else {
                        rsx! {
                            div { style: "display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));",
                                for tpl in list.iter().cloned() {
                                    StrategyPresetCard { lang: language, tpl: tpl }
                                }
                            }
                        }
                    }
                }
            }

            section { style: "margin-top: 2.5rem; padding: 1.25rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45);",
                h2 { style: "margin: 0 0 0.75rem; font-size: 1.15rem;", { trading_presets_text(language, "how.title") } }
                if beginner_on {
                    BeginnerExplain {
                        label: trading_presets_text(language, "how.step1.label").to_string(),
                        body: trading_presets_text(language, "how.step1.body").to_string(),
                        start_open: true,
                    }
                    BeginnerExplain {
                        label: trading_presets_text(language, "how.step2.label").to_string(),
                        body: trading_presets_text(language, "how.step2.body").to_string(),
                        start_open: true,
                    }
                    BeginnerExplain {
                        label: trading_presets_text(language, "how.step3.label").to_string(),
                        body: trading_presets_text(language, "how.step3.body").to_string(),
                        start_open: true,
                    }
                    BeginnerExplain {
                        label: trading_presets_text(language, "how.step4.label").to_string(),
                        body: trading_presets_text(language, "how.step4.body").to_string(),
                        start_open: true,
                    }
                } else {
                    p { style: "margin: 0; font-size: 0.92rem; color: var(--text-secondary); line-height: 1.6;",
                        { trading_presets_text(language, "how.advanced") }
                    }
                }
            }
        }
    }
}

#[component]
fn TabButton(label: String, active: bool, on_click: EventHandler<MouseEvent>) -> Element {
    let bg = if active { "#00b685" } else { "transparent" };
    let color = if active { "#02110b" } else { "var(--text-primary)" };
    let border = if active { "#00b685" } else { "rgba(148,163,184,0.35)" };
    rsx! {
        button {
            r#type: "button",
            style: "appearance: none; cursor: pointer; padding: 0.5rem 1rem; border-radius: 999px; background: {bg}; color: {color}; border: 1px solid {border}; font-weight: 600; font-size: 0.88rem;",
            onclick: move |evt| on_click.call(evt),
            "{label}"
        }
    }
}

/// One built-in validated strategy preset card. Shows, plainly: the market it's
/// for (category), how it makes money (summary), the honest downside (caveat),
/// its validation status, and a one-click deep-link into the bot builder with
/// the template pre-applied (`/dashboard?strategy=<id>`).
#[component]
fn StrategyPresetCard(lang: Language, tpl: crate::components::bot_form::StrategyTemplateDto) -> Element {
    let _ = lang;
    let use_href = format!("/dashboard?strategy={}", tpl.id);
    rsx! {
        div {
            style: "display: flex; flex-direction: column; gap: 0.6rem; padding: 1.1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45);",
            // When to use it.
            span { style: "align-self: flex-start; padding: 0.2rem 0.6rem; border-radius: 999px; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em; background: rgba(0,182,133,0.12); border: 1px solid rgba(0,182,133,0.4); color: #9ef8c7;",
                "Best for: {tpl.category}" }
            h3 { style: "margin: 0; font-size: 1.08rem; color: var(--text-primary);", "{tpl.name}" }
            // How it makes money.
            div {
                span { style: "display:block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.03em; color: var(--text-muted); margin-bottom: 0.15rem;", "How it profits" }
                p { style: "margin: 0; font-size: 0.9rem; color: var(--text-secondary); line-height: 1.55;", "{tpl.summary}" }
            }
            // The honest downside.
            div {
                span { style: "display:block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.03em; color: var(--text-muted); margin-bottom: 0.15rem;", "When it lags / heads-up" }
                p { style: "margin: 0; font-size: 0.86rem; color: var(--text-muted); font-style: italic; line-height: 1.5;", "{tpl.honest_caveat}" }
            }
            span { style: "font-size: 0.74rem; color: #6cc06c;", "✓ {tpl.validation}" }
            a {
                href: "{use_href}",
                style: "margin-top: auto; align-self: flex-start; padding: 0.55rem 1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; text-decoration: none; font-size: 0.9rem;",
                "Use this strategy →"
            }
        }
    }
}

// Tooltip help text mirrors the dashboard's featured-leaders card so users
// see consistent help text wherever they encounter these metrics. The strings
// are localized via `trading_presets_text(lang, "tooltip.*")` at render time.

/// Geometric monthly return from a cumulative percentage return over an
/// assumed 24-month backtest window (the "2y · 1h" the backend reports).
fn monthly_return_from_total(total_pct: f64) -> f64 {
    if total_pct <= -100.0 {
        return -100.0;
    }
    ((1.0 + total_pct / 100.0).powf(1.0 / 24.0) - 1.0) * 100.0
}

fn format_monthly_return(pct: f64) -> String {
    if pct >= 0.0 {
        format!("+{pct:.1}% / mo")
    } else {
        format!("{pct:.1}% / mo")
    }
}

fn format_pct_one_decimal(pct: f64) -> String {
    format!("{pct:.1}%")
}

fn format_pct_no_decimal(pct: f64) -> String {
    format!("{pct:.0}%")
}

fn format_sharpe(s: f64) -> String {
    if s.is_finite() && s != 0.0 {
        format!("{s:.1}")
    } else {
        "—".to_string()
    }
}

/// Reduce a trading pair to its base coin for human copy: "SOLUSDT" -> "SOL".
/// Mirrors the implementation in `pages/dashboard.rs`.
fn humanize_coin(symbol: &str) -> String {
    let token = symbol
        .split_whitespace()
        .next()
        .unwrap_or(symbol)
        .to_uppercase();
    for quote in ["USDT", "USDC", "BUSD", "TUSD", "USD", "PERP"] {
        if let Some(base) = token.strip_suffix(quote) {
            if base.len() >= 2 {
                return base.to_string();
            }
        }
    }
    if token.is_empty() {
        "this market".to_string()
    } else {
        token
    }
}

/// The backend `description` is a dense, jargon-heavy paragraph (walk-forward
/// holdouts, GPU-sweep provenance, stat clauses). The numbers already appear in
/// the structured Backtest/MC panels, so for the human-facing "Strategy" line
/// we collapse it to a single plain-English sentence keyed off the strategy
/// type and coin, plus an optional risk-preset pill tag. Mirrors
/// `pages/dashboard.rs::humanize_strategy_summary`.
fn humanize_strategy_summary(description: &str, symbol: &str) -> (String, Option<String>) {
    let lower = description.to_lowercase();
    let coin = humanize_coin(symbol);
    let sentence = if lower.contains("mean reversion") || lower.contains("mean-reversion") {
        format!("Automatically trades {coin}, buying dips and selling rebounds.")
    } else if lower.contains("trend follow") || lower.contains("trend-follow") {
        format!("Automatically trades {coin}, riding sustained price trends.")
    } else if lower.contains("adaptive") {
        format!("Automatically trades {coin}, adapting to changing market conditions.")
    } else {
        format!("Automatically trades {coin} with a tuned automated strategy.")
    };
    (sentence, extract_preset_tag(description))
}

/// Pull a short "… preset" qualifier out of the description so it can render as
/// a pill next to the plain sentence (e.g. "Best-DD preset", "lowest-edge
/// preset in the catalog"). Returns None when the description names no preset.
fn extract_preset_tag(description: &str) -> Option<String> {
    for raw in description.split(". ") {
        let clause = raw.trim().trim_end_matches('.').trim();
        if clause.to_lowercase().contains("preset") {
            let candidate = clause.rsplit(" — ").next().unwrap_or(clause).trim();
            let chosen = if candidate.to_lowercase().contains("preset") {
                candidate
            } else {
                clause
            };
            return Some(chosen.to_string());
        }
    }
    None
}

#[component]
fn LeaderCard(lang: Language, leader: PublicLeader, beginner_on: bool, on_follow: EventHandler<MouseEvent>) -> Element {
    let language = lang;
    let band = leader.risk_band();
    let (risk_label, risk_color) = match band {
        RiskBand::Low => (trading_presets_text(language, "risk.low"), "#9ef8c7"),
        RiskBand::Medium => (trading_presets_text(language, "risk.medium"), "#fde68a"),
        RiskBand::High => (trading_presets_text(language, "risk.high"), "#fca5a5"),
    };

    // Backtest reports 2-year total return; the dashboard convention is
    // monthly. Convert geometrically so the two pages line up.
    let monthly_return = monthly_return_from_total(leader.backtest_return_pct);
    let return_str = format_monthly_return(monthly_return);
    let total_return_str = if leader.backtest_return_pct >= 0.0 {
        format!("+{:.1}%", leader.backtest_return_pct)
    } else {
        format!("{:.1}%", leader.backtest_return_pct)
    };
    let dd_str = format_pct_one_decimal(leader.backtest_max_drawdown_pct);
    let win_str = format_pct_no_decimal(leader.backtest_win_rate_pct);
    let sharpe_str = format_sharpe(leader.backtest_sharpe);
    let trade_events = leader.backtest_trade_events;
    let (strategy_summary, strategy_tag) = humanize_strategy_summary(&leader.description, &leader.symbol);

    // MC sub-card is shown whenever the backend supplied an MC run.
    // Heuristic: iterations > 0 (zero-defaulted serde when MC is absent).
    let has_mc = leader.mc_iterations > 0;
    // MC expected monthly: derive from avg ending vs the conventional
    // 10k starting balance over the MC horizon (days → months).
    let mc_months = (leader.mc_horizon_steps as f64 / 30.4).max(1.0);
    let mc_expected_monthly = if leader.mc_avg_ending > 0.0 {
        ((leader.mc_avg_ending / 10_000.0).powf(1.0 / mc_months) - 1.0) * 100.0
    } else {
        0.0
    };

    rsx! {
        div { style: "display: flex; flex-direction: column; gap: 0.55rem; padding: 1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
            // Header: name + symbol + risk badge with ⓘ tooltip
            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 0.5rem;",
                div {
                    div { style: "color: var(--text-primary); font-weight: 700; font-size: 0.98rem; line-height: 1.2;", "{leader.name}" }
                    div { style: "color: rgba(148,163,184,0.7); font-size: 0.76rem; margin-top: 0.1rem;",
                        "{leader.symbol} \u{00b7} {leader.broker}"
                    }
                }
                span {
                    style: format!("flex-shrink: 0; font-size: 0.7rem; padding: 0.18rem 0.55rem; border-radius: 999px; border: 1px solid {}; color: {}; cursor: help;", risk_color, risk_color),
                    title: trading_presets_text(language, "tooltip.risk"),
                    "{risk_label} ⓘ"
                }
            }
            // Headline monthly return with tooltip
            div { style: "display: flex; align-items: baseline; gap: 0.45rem;",
                span { style: "color: #9ef8c7; font-size: 1.35rem; font-weight: 700; line-height: 1;", "{return_str}" }
                span {
                    style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.85rem;",
                    title: trading_presets_text(language, "tooltip.return"),
                    "ⓘ"
                }
            }
            // Strategy summary (parsed: stat clauses stripped, trailing
            // qualifier rendered as a pill tag).
            if !strategy_summary.is_empty() || strategy_tag.is_some() {
                div { style: "display: flex; flex-direction: column; gap: 0.35rem;",
                    div { style: "color: rgba(148,163,184,0.6); font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.04em; font-weight: 700;",
                        { trading_presets_text(language, "label.strategy") }
                    }
                    if !strategy_summary.is_empty() {
                        div { style: "color: rgba(203,213,225,0.92); font-size: 0.82rem; line-height: 1.45;",
                            "{strategy_summary}"
                        }
                    }
                    if let Some(tag) = strategy_tag.as_ref() {
                        div {
                            span { style: "display: inline-block; padding: 0.15rem 0.55rem; border-radius: 999px; background: rgba(59, 130, 246, 0.12); border: 1px solid rgba(59, 130, 246, 0.32); color: #93c5fd; font-size: 0.7rem; font-weight: 600;",
                                "{tag}"
                            }
                        }
                    }
                }
            }
            // Backtest panel: 3-col grid + a footer row for total return and
            // trade-event count (so the cumulative 2y figure and sample size
            // stay visible alongside the per-month headline).
            div { style: "padding: 0.55rem 0.6rem; border-radius: 8px; background: rgba(148,163,184,0.06); border: 1px solid rgba(148,163,184,0.15); font-size: 0.78rem;",
                div { style: "display: flex; align-items: center; gap: 0.3rem; color: rgba(148,163,184,0.78); font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.04em; margin-bottom: 0.4rem; font-weight: 700;",
                    { trading_presets_text(language, "label.backtest") }
                    span { style: "color: rgba(148,163,184,0.55); font-weight: 400; text-transform: none; letter-spacing: 0;",
                        "2y · 1h"
                    }
                }
                div { style: "display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.4rem;",
                    div { style: "display: flex; flex-direction: column;",
                        div { style: "display: flex; align-items: center; gap: 0.2rem;",
                            span { style: "color: rgba(148,163,184,0.6); font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.04em;",
                                { trading_presets_text(language, "label.dd_max") }
                            }
                            span { style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.7rem;", title: trading_presets_text(language, "tooltip.dd"), "ⓘ" }
                        }
                        span { style: "color: var(--text-primary); font-size: 0.88rem; font-weight: 600;", "{dd_str}" }
                    }
                    div { style: "display: flex; flex-direction: column;",
                        div { style: "display: flex; align-items: center; gap: 0.2rem;",
                            span { style: "color: rgba(148,163,184,0.6); font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.04em;",
                                { trading_presets_text(language, "label.win") }
                            }
                            span { style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.7rem;", title: trading_presets_text(language, "tooltip.win"), "ⓘ" }
                        }
                        span { style: "color: var(--text-primary); font-size: 0.88rem; font-weight: 600;", "{win_str}" }
                    }
                    div { style: "display: flex; flex-direction: column;",
                        div { style: "display: flex; align-items: center; gap: 0.2rem;",
                            span { style: "color: rgba(148,163,184,0.6); font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.04em;",
                                { trading_presets_text(language, "label.sharpe") }
                            }
                            span { style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.7rem;", title: trading_presets_text(language, "tooltip.sharpe"), "ⓘ" }
                        }
                        span { style: "color: var(--text-primary); font-size: 0.88rem; font-weight: 600;", "{sharpe_str}" }
                    }
                }
                div { style: "display: flex; gap: 0.5rem; margin-top: 0.4rem; color: rgba(148,163,184,0.78); font-size: 0.72rem;",
                    span { { trading_presets_text(language, "label.total") } " " span { style: "color: var(--text-primary); font-weight: 600;", "{total_return_str}" } }
                    if trade_events > 0 {
                        span { style: "color: rgba(148,163,184,0.45);", "·" }
                        span { span { style: "color: var(--text-primary); font-weight: 600;", "{trade_events}" } " " { trading_presets_text(language, "label.trades") } }
                    }
                }
            }
            // Monte Carlo sub-card (dashed border, matches the dashboard).
            // Skipped when the backend didn't run MC for this leader.
            if has_mc {
                {
                    let mc_exp = format_monthly_return(mc_expected_monthly);
                    let mc_dd = format_pct_one_decimal(leader.mc_max_drawdown_pct);
                    let mc_pp = format_pct_no_decimal(leader.mc_profit_probability);
                    let mc_p05 = format!("${:.0}", leader.mc_p05);
                    let mc_p50 = format!("${:.0}", leader.mc_median_ending);
                    let mc_p95 = format!("${:.0}", leader.mc_p95);
                    let mc_worst = format!("${:.0}", leader.mc_worst);
                    let mc_best = format!("${:.0}", leader.mc_best);
                    let n_iter = leader.mc_iterations;
                    let has_range = leader.mc_best > 0.0 || leader.mc_worst > 0.0;
                    rsx! {
                        div { style: "padding: 0.55rem 0.6rem; border-radius: 8px; background: rgba(148,163,184,0.08); border: 1px dashed rgba(148,163,184,0.25); font-size: 0.78rem;",
                            div { style: "display: flex; align-items: center; gap: 0.3rem; color: rgba(148,163,184,0.78); font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.04em; margin-bottom: 0.35rem; font-weight: 700;",
                                { trading_presets_text(language, "label.monte_carlo") }
                                span { style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.75rem;", title: trading_presets_text(language, "tooltip.mc"), "ⓘ" }
                                span { style: "color: rgba(148,163,184,0.55); font-weight: 400; text-transform: none; letter-spacing: 0; margin-left: auto;",
                                    "{n_iter} " { trading_presets_text(language, "label.sims") }
                                }
                            }
                            div { style: "display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.3rem; color: var(--text-primary); font-size: 0.78rem;",
                                div { style: "display: flex; flex-direction: column;",
                                    span { style: "color: rgba(148,163,184,0.65); font-size: 0.62rem; text-transform: uppercase;", { trading_presets_text(language, "label.exp_mo") } }
                                    span { style: "font-weight: 600;", "{mc_exp}" }
                                }
                                div { style: "display: flex; flex-direction: column;",
                                    span { style: "color: rgba(148,163,184,0.65); font-size: 0.62rem; text-transform: uppercase;", { trading_presets_text(language, "label.mc_dd") } }
                                    span { style: "font-weight: 600;", "{mc_dd}" }
                                }
                                div { style: "display: flex; flex-direction: column;",
                                    span { style: "color: rgba(148,163,184,0.65); font-size: 0.62rem; text-transform: uppercase;", { trading_presets_text(language, "label.profit_prob") } }
                                    span { style: "font-weight: 600;", "{mc_pp}" }
                                }
                            }
                            div { style: "display: flex; gap: 0.5rem; margin-top: 0.4rem; color: rgba(148,163,184,0.78); font-size: 0.72rem;",
                                span { "p05 " span { style: "color: var(--text-primary); font-weight: 600;", "{mc_p05}" } }
                                span { style: "color: rgba(148,163,184,0.45);", "·" }
                                span { "p50 " span { style: "color: var(--text-primary); font-weight: 600;", "{mc_p50}" } }
                                span { style: "color: rgba(148,163,184,0.45);", "·" }
                                span { "p95 " span { style: "color: var(--text-primary); font-weight: 600;", "{mc_p95}" } }
                            }
                            if has_range {
                                div { style: "color: rgba(148,163,184,0.65); font-size: 0.7rem; margin-top: 0.25rem;",
                                    { trading_presets_text(language, "label.range") }
                                    " "
                                    span { style: "color: rgba(252,165,165,0.85); font-weight: 600;", "{mc_worst}" }
                                    " — "
                                    span { style: "color: rgba(158,248,199,0.85); font-weight: 600;", "{mc_best}" }
                                }
                            }
                        }
                    }
                }
            }
            // Walk-forward robustness — honest cross-segment validation.
            // Shown when `wf_total_periods > 0`; otherwise we skip the row
            // rather than display a fake/zero verdict.
            if leader.wf_total_periods > 0 {
                {
                    let score = leader.wf_robustness_score;
                    let verdict = leader.wf_verdict.clone();
                    let (vcol, vbg) = match verdict.as_str() {
                        "ROBUST"   => ("#9ef8c7", "rgba(34, 197, 94, 0.10)"),
                        "MARGINAL" => ("#fde68a", "rgba(251, 191, 36, 0.10)"),
                        "FRAGILE"  => ("#fca5a5", "rgba(239, 68, 68, 0.10)"),
                        _          => ("#cbd5e1", "rgba(148, 163, 184, 0.10)"),
                    };
                    let pos = leader.wf_positive_periods;
                    let tot = leader.wf_total_periods;
                    rsx! {
                        div { style: format!("padding: 0.5rem 0.6rem; border-radius: 8px; background: {}; border: 1px solid {}; font-size: 0.78rem;", vbg, vcol),
                            div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.4rem;",
                                div { style: "display: flex; align-items: center; gap: 0.35rem;",
                                    span { style: "color: rgba(148,163,184,0.78); font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.04em; font-weight: 700;",
                                        { trading_presets_text(language, "label.robustness") }
                                    }
                                    span {
                                        style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.75rem;",
                                        title: trading_presets_text(language, "tooltip.robustness"),
                                        "ⓘ"
                                    }
                                }
                                span { style: format!("color: {}; font-weight: 700; font-size: 0.82rem;", vcol),
                                    "{verdict} · {score:.0}/100"
                                }
                            }
                            div { style: "color: var(--text-primary); font-size: 0.78rem; margin-top: 0.25rem;",
                                "{pos}/{tot} " { trading_presets_text(language, "robustness.chunks") }
                            }
                        }
                    }
                }
            } else {
                div { style: "padding: 0.45rem 0.6rem; border-radius: 8px; background: rgba(148,163,184,0.05); border: 1px dashed rgba(148,163,184,0.2); font-size: 0.76rem; color: rgba(148,163,184,0.7);",
                    { trading_presets_text(language, "robustness.not_measured") }
                }
            }
            // Adaptive (regime-switching) badge — surfaces that this seed
            // only trades during specific market regimes, with a list of
            // which regimes are active.
            if leader.regime_filter_enabled {
                {
                    let bull = leader.regime_trade_bull_trending.unwrap_or(false);
                    let bear = leader.regime_trade_bear_trending.unwrap_or(false);
                    let lo   = leader.regime_trade_choppy_low_vol.unwrap_or(false);
                    let hi   = leader.regime_trade_choppy_high_vol.unwrap_or(false);
                    let mut active: Vec<&str> = Vec::new();
                    if bull { active.push(trading_presets_text(language, "regime.bull")); }
                    if bear { active.push(trading_presets_text(language, "regime.bear")); }
                    if lo   { active.push(trading_presets_text(language, "regime.calm_chop")); }
                    if hi   { active.push(trading_presets_text(language, "regime.volatile_chop")); }
                    let active_label = if active.is_empty() {
                        trading_presets_text(language, "regime.none").to_string()
                    } else {
                        active.join(", ")
                    };
                    let hyst = leader.regime_hysteresis_days.unwrap_or(7);
                    rsx! {
                        div { style: "padding: 0.5rem 0.6rem; border-radius: 8px; background: linear-gradient(135deg, rgba(34, 197, 94, 0.10), rgba(59, 130, 246, 0.10)); border: 1px solid rgba(59, 130, 246, 0.35); font-size: 0.78rem;",
                            div { style: "display: flex; align-items: center; gap: 0.35rem;",
                                span { style: "color: #93c5fd; font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.04em; font-weight: 700;",
                                    { trading_presets_text(language, "adaptive.badge") }
                                }
                                span {
                                    style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.75rem;",
                                    title: trading_presets_text(language, "tooltip.adaptive"),
                                    "ⓘ"
                                }
                            }
                            div { style: "color: var(--text-primary); font-size: 0.78rem; margin-top: 0.2rem;",
                                { trading_presets_text(language, "adaptive.trades_only") } " " span { style: "font-weight: 600;", "{active_label}" }
                            }
                            div { style: "color: rgba(148,163,184,0.72); font-size: 0.72rem; margin-top: 0.18rem;",
                                "{hyst}" { trading_presets_text(language, "adaptive.confirmation") }
                            }
                        }
                    }
                }
            }
            // Live trading activity if this bot has any (otherwise omit
            // so the card doesn't carry an empty "live" row).
            if leader.total_trades > 0 {
                div { style: "display: flex; flex-wrap: wrap; gap: 0.35rem; font-size: 0.72rem; color: rgba(148,163,184,0.78);",
                    span {
                        { trading_presets_text(language, "live.prefix") }
                        " {leader.total_trades} "
                        { trading_presets_text(language, "live.trades") }
                        " \u{00b7} "
                        { trading_presets_text(language, "live.win") }
                        " {leader.win_rate:.1}% \u{00b7} P&L ${leader.profit:.2}"
                    }
                }
            }
            // Mode badge row + optional beginner warning, then CTA.
            div { style: "display: flex; align-items: center; justify-content: space-between; font-size: 0.74rem; color: rgba(148,163,184,0.65);",
                span {
                    if leader.simulation_mode { "SIM" } else { "LIVE" }
                }
                if beginner_on && band == RiskBand::High {
                    span { style: "color: #fca5a5;", { trading_presets_text(language, "warn.higher_swings") } }
                }
            }
            button {
                r#type: "button",
                style: "appearance: none; cursor: pointer; border: none; display: block; width: 100%; text-align: center; margin-top: auto; padding: 0.6rem 0.7rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; font-size: 0.88rem;",
                onclick: move |evt| on_follow.call(evt),
                { trading_presets_text(language, "card.follow") }
            }
        }
    }
}

#[component]
fn Stat(label: String, value: String, positive: bool) -> Element {
    let color = if positive { "#9ef8c7" } else { "#fca5a5" };
    rsx! {
        div { style: "display: flex; flex-direction: column;",
            span { style: "font-size: 0.72rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em;", "{label}" }
            span { style: "font-size: 0.95rem; font-weight: 600; color: {color};", "{value}" }
        }
    }
}

#[component]
fn FollowDialog(lang: Language, handle: String, beginner_on: bool, on_close: EventHandler<MouseEvent>) -> Element {
    let language = lang;
    let mut allocation = use_signal(|| "250".to_string());
    let mut stop_loss = use_signal(|| "10".to_string());
    let mut confirmed = use_signal(|| false);
    let confirmed_now = *confirmed.read();
    let handle_disp = handle.clone();
    let close_evt = on_close.clone();

    rsx! {
        div { style: "position: fixed; inset: 0; background: rgba(2,6,14,0.78); z-index: 9000; display: flex; align-items: center; justify-content: center; padding: 1.5rem;",
            onclick: move |evt| close_evt.call(evt),
            div { style: "max-width: 520px; width: 100%; background: #0b1220; border: 1px solid rgba(0,182,133,0.35); border-radius: 12px; padding: 1.5rem;",
                onclick: move |evt| { evt.stop_propagation(); },
                if confirmed_now {
                    h2 { style: "margin: 0 0 0.5rem; color: #9ef8c7; font-size: 1.2rem;", { trading_presets_text(language, "dialog.following") } " {handle_disp}" }
                    p { style: "margin: 0 0 1rem; color: var(--text-secondary); font-size: 0.92rem; line-height: 1.55;",
                        { trading_presets_text(language, "dialog.following.body") }
                    }
                    a { href: "/dashboard", style: "display: inline-block; padding: 0.55rem 1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; text-decoration: none; margin-right: 0.5rem;",
                        { trading_presets_text(language, "dialog.open_dashboard") }
                    }
                    button { r#type: "button", style: "appearance: none; cursor: pointer; padding: 0.55rem 1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4);",
                        onclick: move |evt| on_close.call(evt),
                        { trading_presets_text(language, "dialog.close") }
                    }
                } else {
                    h2 { style: "margin: 0 0 0.25rem; font-size: 1.2rem;", { trading_presets_text(language, "dialog.follow") } " {handle_disp}" }
                    p { style: "margin: 0 0 1rem; color: var(--text-muted); font-size: 0.88rem;",
                        { trading_presets_text(language, "dialog.follow.body") }
                    }
                    label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.88rem;",
                        span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", { trading_presets_text(language, "dialog.allocation") } }
                        input {
                            r#type: "number",
                            value: "{allocation.read()}",
                            min: "10",
                            step: "10",
                            style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                            oninput: move |evt| allocation.set(evt.value()),
                        }
                    }
                    label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.88rem;",
                        span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", { trading_presets_text(language, "dialog.stop_loss") } }
                        input {
                            r#type: "number",
                            value: "{stop_loss.read()}",
                            min: "1",
                            max: "50",
                            step: "1",
                            style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                            oninput: move |evt| stop_loss.set(evt.value()),
                        }
                    }
                    if beginner_on {
                        BeginnerExplain {
                            label: trading_presets_text(language, "dialog.why_sl.label").to_string(),
                            body: trading_presets_text(language, "dialog.why_sl.body").to_string(),
                            start_open: true,
                        }
                    }
                    div { style: "display: flex; gap: 0.5rem; margin-top: 1rem; justify-content: flex-end;",
                        button { r#type: "button", style: "appearance: none; cursor: pointer; padding: 0.55rem 1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4);",
                            onclick: move |evt| on_close.call(evt),
                            { trading_presets_text(language, "dialog.cancel") }
                        }
                        button { r#type: "button", style: "appearance: none; cursor: pointer; padding: 0.55rem 1.1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; border: none;",
                            onclick: move |_| confirmed.set(true),
                            { trading_presets_text(language, "dialog.confirm") }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{humanize_coin, humanize_strategy_summary};

    #[test]
    fn adaptive_jargon_collapses_to_plain_sentence_with_preset_tag() {
        // The dense GPU-sweep wording the user flagged must reduce to one
        // readable sentence; the numbers live in the structured panels.
        let (summary, tag) = humanize_strategy_summary(
            "SOL adaptive bot tuned by the 500k-trial GPU sweep (post-bugfix). Hottest catalog seed — captured the 2024-26 SOL move. 2y backtest (2024-04 → 2026-04): +31.25% / 41.8% DD / Sharpe 0.53. Best-DD preset.",
            "SOLUSDT",
        );
        assert_eq!(
            summary,
            "Automatically trades SOL, adapting to changing market conditions."
        );
        assert_eq!(tag.as_deref(), Some("Best-DD preset"));
    }

    #[test]
    fn mean_reversion_maps_to_plain_sentence_and_lifts_mc_tail_tag() {
        let (summary, tag) = humanize_strategy_summary(
            "DOT mean-reversion bot. 2y backtest: +15.5% / 68.8% DD / Sharpe 0.48. Strategy-aware MC 1y: 60% profit probability — lowest-edge preset in the catalog.",
            "DOTUSDT",
        );
        assert_eq!(
            summary,
            "Automatically trades DOT, buying dips and selling rebounds."
        );
        assert_eq!(tag.as_deref(), Some("lowest-edge preset in the catalog"));
    }

    #[test]
    fn no_preset_yields_no_tag() {
        let (summary, tag) = humanize_strategy_summary(
            "Trend Follow on LINKUSDT, selected by out-of-sample walk-forward. MC 1y: 76% profit probability.",
            "LINKUSDT",
        );
        assert_eq!(
            summary,
            "Automatically trades LINK, riding sustained price trends."
        );
        assert!(tag.is_none());
    }

    #[test]
    fn coin_extraction_strips_quote_suffix() {
        assert_eq!(humanize_coin("SOLUSDT"), "SOL");
        assert_eq!(humanize_coin("BTCUSDT perp"), "BTC");
        assert_eq!(humanize_coin(""), "this market");
    }
}
