//! Localized display copy for the curated strategy library.
//!
//! The backend (`GET /api/strategy-library`, `src/strategy_library.rs`) remains
//! the SINGLE SOURCE OF TRUTH for the English copy and the validated config.
//! Translations are a frontend display concern and live here, keyed by the
//! stable strategy `id`. English passes through unchanged; for pt-BR / es any
//! id (or metric index) without a translation falls back to the backend's
//! English string, so a strategy added server-side still renders — just
//! untranslated — instead of disappearing.
//!
//! Keep the metric order here in sync with the backend `metrics` vec for each
//! strategy. If they diverge (e.g. a metric is added server-side), the extra
//! backend metric is shown verbatim rather than dropped.

use crate::components::bot_form::{StrategyStatDto, StrategyTemplateDto};
use crate::i18n::Language;

/// Localized copy for one strategy. `metrics` are `(label, value)` pairs in the
/// same order the backend emits them.
struct Copy {
    name: &'static str,
    category: &'static str,
    summary: &'static str,
    caveat: &'static str,
    validation: &'static str,
    metrics: &'static [(&'static str, &'static str)],
}

/// Return a copy of `tpl` with its display strings localized to `lang`. The
/// `id`, `fund_deployable`, and `config` are preserved verbatim so apply-time
/// behaviour is identical regardless of display language.
pub fn localize_strategy(lang: Language, tpl: &StrategyTemplateDto) -> StrategyTemplateDto {
    let Some(c) = copy_for(lang, &tpl.id) else {
        return tpl.clone();
    };
    // Translate metrics by index; fall back to the backend metric for any index
    // the translation table doesn't cover so nothing is silently dropped.
    let metrics = tpl
        .metrics
        .iter()
        .enumerate()
        .map(|(i, m)| match c.metrics.get(i) {
            Some((label, value)) => StrategyStatDto {
                label: (*label).to_string(),
                value: (*value).to_string(),
            },
            None => m.clone(),
        })
        .collect();
    StrategyTemplateDto {
        id: tpl.id.clone(),
        name: c.name.to_string(),
        category: c.category.to_string(),
        summary: c.summary.to_string(),
        honest_caveat: c.caveat.to_string(),
        validation: c.validation.to_string(),
        metrics,
        fund_deployable: tpl.fund_deployable,
        config: tpl.config.clone(),
    }
}

fn copy_for(lang: Language, id: &str) -> Option<Copy> {
    match lang {
        Language::EnUs => None,
        Language::PtBr => pt_br(id),
        Language::Es => es(id),
    }
}

fn pt_br(id: &str) -> Option<Copy> {
    Some(match id {
        "vol_gated_mean_reversion" => Copy {
            name: "Comprador de Quedas com Trava de Volatilidade",
            category: "Lateral / alta volatilidade",
            summary: "O que faz: espera o mercado ficar lateral e volátil, então compra as \
                      quedas e vende nas recuperações — mas SOMENTE enquanto a volatilidade \
                      está alta, o único regime em que comprar o medo historicamente \
                      compensou. Em mercados calmos ou em tendência ele não faz nada e fica \
                      em caixa. O que tenta fazer: capturar as oscilações de \
                      pânico-e-recuperação de um mercado lateral e assustador, ficando de \
                      fora o resto do tempo. Nos nossos testes walk-forward ele ganhou \
                      dinheiro em quedas onde simplesmente segurar perdeu 50–80% — \
                      resultados passados, não uma promessa.",
            caveat: "Fica para trás num bull forte e não é \"seguro\" — períodos individuais \
                     ainda sofrem quedas. É uma estratégia de gestão de risco de baixa, não \
                     de superar o mercado.",
            validation: "Validado — 28/35 alts lucrativos em ≥4/5 janelas walk-forward não vistas (Tier-1)",
            metrics: &[
                ("Testado em", "35 alts · walk-forward de 5 janelas · custos ≥25bps"),
                ("Lucrativo", "28 / 35 alts em ≥4 de 5 janelas não vistas"),
                ("Melhor em", "mercados laterais e em queda"),
                ("Compensação", "fica para trás num bull forte"),
            ],
        },
        "trend_participation" => Copy {
            name: "Trend Rider (sai quando a tendência quebra)",
            category: "Alta / tendência de subida",
            summary: "O que faz: permanece investido enquanto o ativo está em uma tendência \
                      de alta confirmada, depois vai para caixa no momento em que a tendência \
                      se inverte, voltando quando uma nova alta se confirma. O que tenta \
                      fazer: capturar a maior parte da subida de um bull evitando a forte \
                      devolução quando a tendência termina — um overlay para quem segura que \
                      reduziu a queda em quase todos os alts. É gestão de risco sobre uma \
                      posição comprada, não uma forma de superar um bull limpo.",
            caveat: "Num bull sustentado o simples buy-and-hold ainda vence — nenhuma \
                     estratégia que testamos supera segurar quando o ativo só sobe. Seu \
                     valor vem de sair antes de a tendência se inverter.",
            validation: "Overlay de drawdown validado (Tier-1) — reduz a queda em quase todos os 35 alts; NÃO supera segurar de forma confiável",
            metrics: &[
                ("Testado em", "35 alts · walk-forward"),
                ("Drawdown", "reduzido em quase todos os alts"),
                ("vs. buy & hold", "igualou ou superou em apenas ~metade (18/35) — sem vantagem confiável"),
                ("Compensação", "segurar ainda vence num bull estável"),
            ],
        },
        "regime_defensive" => Copy {
            name: "Preservador de Capital Todo-Clima",
            category: "Baixa & quedas (preservação de capital)",
            summary: "O que faz: classifica o mercado em quatro regimes e opera apenas os \
                      dois seguros — tendências de alta confirmadas e faixas calmas — \
                      ficando 100% em caixa durante tendências de baixa e turbulência \
                      volátil. O que tenta fazer: manter o capital intacto ao longo de um \
                      ciclo completo de mercado, ausentando-se das piores condições e \
                      aceitando ganhos menores em troca de quedas muito mais rasas. \
                      Preservação de capital primeiro, crescimento depois.",
            caveat: "Abre mão de upside ao ficar de fora de movimentos voláteis; vai render \
                     menos que uma posição comprada pura numa alta rápida e volátil.",
            validation: "Perfil defensivo validado, confirmado de 3 formas independentes (Tier-1)",
            metrics: &[
                ("Testado em", "35 alts · walk-forward de várias janelas"),
                ("Confirmado", "vantagem defensiva, de 3 formas independentes"),
                ("Em caixa durante", "tendências de baixa + turbulência volátil"),
                ("Objetivo", "preservar capital ao longo de um ciclo completo"),
            ],
        },
        "drawdown_shield" => Copy {
            name: "Escudo de Drawdown (segura a tendência, caixa no resto)",
            category: "Preservação de capital (menor drawdown)",
            summary: "O que faz: mantém o ativo enquanto ele está acima de sua tendência de \
                      longo prazo (a média móvel de 400 horas), dimensionado pela \
                      volatilidade, e no momento em que o preço cai abaixo da tendência ele \
                      VENDE PARA CAIXA — recomprando apenas quando o preço retoma a \
                      tendência. Não faz mais nada; apenas acompanha a tendência e se afasta \
                      nas quedas. O que tenta fazer: tirar as quedas mais profundas de \
                      simplesmente segurar cripto. Nos testes, reduziu o pior drawdown \
                      típico de ~67% para ~39% e diminuiu a queda em 94% de 35 moedas, \
                      líquido de taxas.",
            caveat: "É uma ferramenta de drawdown, não um motor de retorno: NÃO melhora o \
                     retorno ajustado ao risco (Sharpe) em média — dias em caixa e whipsaws \
                     em torno da tendência custam caro — e fica para trás num bull limpo. \
                     Use para reduzir a queda em crashes, não para superar os retornos de \
                     segurar.",
            validation: "Validado em walk-forward (35 ativos): corta o drawdown máximo em ~95% das moedas, mediana de ~40-58% do drawdown do buy&hold. O gate de tendência bidirecional ao vivo + o backtest offline rodam a mesma regra de hold puro (verificado de ponta a ponta).",
            metrics: &[
                ("Testado em", "35 moedas · 6 janelas walk-forward · líquido de taxas"),
                ("Drawdown máximo", "~67% → ~39% (mediana)"),
                ("Reduziu drawdown em", "~95% das moedas"),
                ("Retorno mantido (bull)", "~46% do buy & hold"),
                ("Compensação", "maior proteção, abre mão de mais upside"),
            ],
        },
        "balanced_shield" => Copy {
            name: "Escudo Equilibrado (mantém o upside, apara os crashes)",
            category: "Menor drawdown, retorno próximo ao mercado",
            summary: "O que faz: mantém o ativo totalmente enquanto está acima de sua \
                      tendência de longo prazo (a média móvel de 800 horas ≈ 33 dias), e \
                      fica MEIO investido (não tudo em caixa) quando cai abaixo — \
                      reinvestindo automaticamente quando a tendência se recupera. O que \
                      tenta fazer: manter essencialmente todo o retorno do buy-and-hold \
                      enquanto apara o pior das quedas. Nos testes manteve ~100% do retorno \
                      do mercado e cortou o drawdown máximo em ~18% em 97% de 35 moedas, \
                      líquido de taxas — o mais próximo de um almoço grátis que encontramos \
                      (e não existe um; veja o aviso).",
            caveat: "Proteção mais branda que o Escudo de Drawdown completo, por design — \
                     fica parcialmente investido nas quedas, então ainda sofre quedas reais, \
                     apenas mais rasas. Há uma compensação genuína: mais proteção contra \
                     drawdown sempre custa algum upside.",
            validation: "Walk-forward (35 ativos × 6 janelas): manteve ~100% do retorno de bull, cortou o drawdown ~18% em 97% das moedas. Rebalanceia ao vivo para a exposição-alvo nos cruzamentos de tendência. Apenas bot por enquanto (paridade do backtest offline para exposição parcial pendente → ainda não implantável em fundo).",
            metrics: &[
                ("Testado em", "35 moedas · 6 janelas walk-forward · líquido de taxas"),
                ("Retorno mantido", "~100% do buy & hold"),
                ("Drawdown cortado", "~18% (mediana)"),
                ("Reduziu drawdown em", "97% das moedas"),
                ("Compensação", "proteção mais branda; ainda sofre quedas reais"),
            ],
        },
        "balanced_growth" => Copy {
            name: "Crescimento Equilibrado Ativo",
            category: "Equilibrado / todo-clima",
            summary: "O que faz: opera em todos os regimes exceto tendências de baixa \
                      confirmadas — tendências de alta, faixas calmas E turbulência volátil \
                      — indo para caixa apenas quando o mercado está claramente caindo. O \
                      que tenta fazer: manter-se ativo e capturar mais upside que os modelos \
                      defensivos ao trabalhar também as oscilações de turbulência volátil, \
                      aceitando mais risco e mais operações em troca. O mais agressivo dos \
                      quatro.",
            caveat: "AINDA NÃO passou pelo guard completo de testes múltiplos — oferecido \
                     como um meio-termo ajustável, não uma vantagem comprovada em \
                     walk-forward. Operar turbulência volátil adiciona risco. Apenas bot \
                     (não implantável em fundo).",
            validation: "Promissor em verificações pontuais; não totalmente protegido",
            metrics: &[
                ("Testado em", "apenas verificações pontuais — NÃO o guard completo"),
                ("Status", "experimental / ainda não validado"),
                ("Compensação", "opera turbulência volátil → mais risco"),
            ],
        },
        _ => return None,
    })
}

fn es(id: &str) -> Option<Copy> {
    Some(match id {
        "vol_gated_mean_reversion" => Copy {
            name: "Comprador de Caídas con Filtro de Volatilidad",
            category: "Lateral / alta volatilidad",
            summary: "Qué hace: espera a que el mercado se ponga lateral y volátil, entonces \
                      compra las caídas y vende en los rebotes — pero SOLO mientras la \
                      volatilidad es alta, el único régimen donde comprar el miedo \
                      históricamente pagó. En mercados calmos o en tendencia no hace nada y \
                      se queda en efectivo. Qué intenta hacer: aprovechar las oscilaciones de \
                      pánico-y-rebote de un mercado lateral y temible, quedándose fuera el \
                      resto del tiempo. En nuestras pruebas walk-forward ganó dinero en \
                      caídas donde simplemente mantener perdió 50–80% — resultados pasados, \
                      no una promesa.",
            caveat: "Se queda atrás en un bull fuerte y no es \"seguro\" — los períodos \
                     individuales aún sufren caídas. Es una estrategia de gestión de riesgo \
                     a la baja, no de superar al mercado.",
            validation: "Validado — 28/35 alts rentables en ≥4/5 ventanas walk-forward no vistas (Tier-1)",
            metrics: &[
                ("Probado en", "35 alts · walk-forward de 5 ventanas · costos ≥25bps"),
                ("Rentable", "28 / 35 alts en ≥4 de 5 ventanas no vistas"),
                ("Mejor en", "mercados laterales y a la baja"),
                ("Contrapartida", "se queda atrás en un bull fuerte"),
            ],
        },
        "trend_participation" => Copy {
            name: "Trend Rider (sale cuando la tendencia se rompe)",
            category: "Alza / tendencia alcista",
            summary: "Qué hace: permanece invertido mientras el activo está en una tendencia \
                      alcista confirmada, luego pasa a efectivo en el momento en que la \
                      tendencia se da vuelta, volviendo a entrar cuando se confirma una nueva \
                      alza. Qué intenta hacer: capturar la mayor parte de la subida de un \
                      bull evitando la fuerte devolución cuando la tendencia termina — un \
                      overlay para quien mantiene que redujo la caída en casi todos los alts. \
                      Es gestión de riesgo sobre una posición larga, no una forma de superar \
                      un bull limpio.",
            caveat: "En un bull sostenido el simple buy-and-hold sigue ganando — ninguna \
                     estrategia que probamos supera mantener cuando el activo solo sube. Su \
                     valor viene de salir antes de que la tendencia se dé vuelta.",
            validation: "Overlay de drawdown validado (Tier-1) — reduce la caída en casi todos los 35 alts; NO supera mantener de forma confiable",
            metrics: &[
                ("Probado en", "35 alts · walk-forward"),
                ("Drawdown", "reducido en casi todos los alts"),
                ("vs. buy & hold", "igualó o superó en solo ~la mitad (18/35) — sin ventaja confiable"),
                ("Contrapartida", "mantener sigue ganando en un bull estable"),
            ],
        },
        "regime_defensive" => Copy {
            name: "Preservador de Capital para Todo Clima",
            category: "Baja & caídas (preservación de capital)",
            summary: "Qué hace: clasifica el mercado en cuatro regímenes y opera solo los dos \
                      seguros — tendencias alcistas confirmadas y rangos calmos — quedándose \
                      100% en efectivo durante tendencias bajistas y turbulencia volátil. \
                      Qué intenta hacer: mantener el capital intacto a lo largo de un ciclo \
                      completo de mercado, ausentándose de las peores condiciones y aceptando \
                      ganancias menores a cambio de caídas mucho más superficiales. \
                      Preservación de capital primero, crecimiento después.",
            caveat: "Renuncia a parte del upside al quedarse fuera de los movimientos \
                     volátiles; rendirá menos que una posición larga pura en un rally rápido \
                     y volátil.",
            validation: "Perfil defensivo validado, confirmado de 3 formas independientes (Tier-1)",
            metrics: &[
                ("Probado en", "35 alts · walk-forward de varias ventanas"),
                ("Confirmado", "ventaja defensiva, de 3 formas independientes"),
                ("En efectivo durante", "tendencias bajistas + turbulencia volátil"),
                ("Objetivo", "preservar capital a lo largo de un ciclo completo"),
            ],
        },
        "drawdown_shield" => Copy {
            name: "Escudo de Drawdown (mantén la tendencia, efectivo el resto)",
            category: "Preservación de capital (menor drawdown)",
            summary: "Qué hace: mantiene el activo mientras está por encima de su tendencia \
                      de largo plazo (la media móvil de 400 horas), dimensionado por la \
                      volatilidad, y en el momento en que el precio cae por debajo de la \
                      tendencia VENDE A EFECTIVO — recomprando solo cuando el precio recupera \
                      la tendencia. No hace nada más; solo sigue la tendencia y se aparta en \
                      las caídas. Qué intenta hacer: quitar las caídas más profundas de \
                      simplemente mantener cripto. En las pruebas redujo el peor drawdown \
                      típico de ~67% a ~39% y disminuyó la caída en 94% de 35 monedas, neto \
                      de comisiones.",
            caveat: "Es una herramienta de drawdown, no un motor de retorno: NO mejora el \
                     retorno ajustado al riesgo (Sharpe) en promedio — los días en efectivo y \
                     los whipsaws alrededor de la tendencia cuestan — y se queda atrás en un \
                     bull limpio. Úsalo para reducir la caída en crashes, no para superar los \
                     retornos de mantener.",
            validation: "Validado en walk-forward (35 activos): corta el drawdown máximo en ~95% de las monedas, mediana de ~40-58% del drawdown del buy&hold. El gate de tendencia bidireccional en vivo + el backtest offline ejecutan la misma regla de hold puro (verificado de extremo a extremo).",
            metrics: &[
                ("Probado en", "35 monedas · 6 ventanas walk-forward · neto de comisiones"),
                ("Drawdown máximo", "~67% → ~39% (mediana)"),
                ("Redujo drawdown en", "~95% de las monedas"),
                ("Retorno mantenido (bull)", "~46% del buy & hold"),
                ("Contrapartida", "mayor protección, renuncia a más upside"),
            ],
        },
        "balanced_shield" => Copy {
            name: "Escudo Equilibrado (mantén el upside, recorta los crashes)",
            category: "Menor drawdown, retorno cercano al mercado",
            summary: "Qué hace: mantiene el activo totalmente mientras está por encima de su \
                      tendencia de largo plazo (la media móvil de 800 horas ≈ 33 días), y se \
                      queda MEDIO invertido (no todo en efectivo) cuando cae por debajo — \
                      reinvirtiendo automáticamente cuando la tendencia se recupera. Qué \
                      intenta hacer: mantener esencialmente todo el retorno del buy-and-hold \
                      mientras recorta lo peor de las caídas. En las pruebas mantuvo ~100% \
                      del retorno del mercado y cortó el drawdown máximo ~18% en 97% de 35 \
                      monedas, neto de comisiones — lo más cercano a un almuerzo gratis que \
                      encontramos (y no existe uno; ve el aviso).",
            caveat: "Protección más suave que el Escudo de Drawdown completo, por diseño — se \
                     queda parcialmente invertido en las caídas, así que aún sufre caídas \
                     reales, solo más superficiales. Hay una contrapartida genuina: más \
                     protección contra drawdown siempre cuesta algo de upside.",
            validation: "Walk-forward (35 activos × 6 ventanas): mantuvo ~100% del retorno de bull, cortó el drawdown ~18% en 97% de las monedas. Rebalancea en vivo a la exposición objetivo en los cruces de tendencia. Solo bot por ahora (paridad del backtest offline para exposición parcial pendiente → aún no desplegable en fondo).",
            metrics: &[
                ("Probado en", "35 monedas · 6 ventanas walk-forward · neto de comisiones"),
                ("Retorno mantenido", "~100% del buy & hold"),
                ("Drawdown cortado", "~18% (mediana)"),
                ("Redujo drawdown en", "97% de las monedas"),
                ("Contrapartida", "protección más suave; aún sufre caídas reales"),
            ],
        },
        "balanced_growth" => Copy {
            name: "Crecimiento Equilibrado Activo",
            category: "Equilibrado / todo clima",
            summary: "Qué hace: opera en todos los regímenes excepto tendencias bajistas \
                      confirmadas — tendencias alcistas, rangos calmos Y turbulencia volátil \
                      — pasando a efectivo solo cuando el mercado cae claramente. Qué intenta \
                      hacer: mantenerse activo y capturar más upside que los modelos \
                      defensivos al trabajar también las oscilaciones de turbulencia \
                      volátil, aceptando más riesgo y más operaciones a cambio. El más \
                      agresivo de los cuatro.",
            caveat: "AÚN NO ha pasado por el guard completo de pruebas múltiples — ofrecido \
                     como un punto intermedio ajustable, no una ventaja probada en \
                     walk-forward. Operar turbulencia volátil agrega riesgo. Solo bot (no \
                     desplegable en fondo).",
            validation: "Prometedor en chequeos puntuales; no totalmente protegido",
            metrics: &[
                ("Probado en", "solo chequeos puntuales — NO el guard completo"),
                ("Estado", "experimental / aún no validado"),
                ("Contrapartida", "opera turbulencia volátil → más riesgo"),
            ],
        },
        _ => return None,
    })
}
