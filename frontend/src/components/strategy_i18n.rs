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
//!
//! The two library-level framing notes (situational disclaimer + regime-filter
//! lag warning) are localized separately by [`localize_notes`]; their English
//! source is the backend `notes` object.

use crate::components::bot_form::{LibraryNotesDto, StrategyStatDto, StrategyTemplateDto};
use crate::i18n::Language;

/// Localized copy for one strategy. `metrics` are `(label, value)` pairs in the
/// same order the backend emits them.
struct Copy {
    name: &'static str,
    category: &'static str,
    summary: &'static str,
    caveat: &'static str,
    validation: &'static str,
    /// When to TURN IT ON — the regime this situational tool is built for.
    best_when: &'static str,
    /// When to TURN IT OFF — the regime where leaving it on hurts.
    avoid_when: &'static str,
    /// What it does while its intended regime is present.
    in_regime: &'static str,
    /// The cost of leaving it on through the WRONG regime.
    out_of_regime: &'static str,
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
        // `family` is a short grouping key ("Trend-following", …); it passes
        // through from the backend so the frontend groups identically in every
        // language (the card localizes the visible header via `strategy_preset.*`
        // strings, not this raw key).
        family: tpl.family.clone(),
        category: c.category.to_string(),
        summary: c.summary.to_string(),
        honest_caveat: c.caveat.to_string(),
        // When-to-use / when-to-avoid + in/out-of-regime, localized. A template
        // with a translation arm supplies all four; the `_ => return None` arm
        // above already falls the WHOLE card back to the backend English when a
        // template has no arm, so these are always the translated strings here.
        best_when: c.best_when.to_string(),
        avoid_when: c.avoid_when.to_string(),
        in_regime: c.in_regime.to_string(),
        out_of_regime: c.out_of_regime.to_string(),
        is_variant: tpl.is_variant,
        validation: c.validation.to_string(),
        metrics,
        fund_deployable: tpl.fund_deployable,
        config: tpl.config.clone(),
        // Evidence fields pass through untranslated: badge details carry
        // provenance (dates, symbols, p-values) that must not drift in
        // translation.
        badges: tpl.badges.clone(),
        last_validated: tpl.last_validated.clone(),
    }
}

/// Localize the two library framing-note bodies (the English source is the
/// backend `notes` object). English passes through; pt-BR / es substitute their
/// translated bodies. Empty backend notes stay empty so the banner still hides
/// when the backend sent nothing (older backend).
pub fn localize_notes(lang: Language, notes: &LibraryNotesDto) -> LibraryNotesDto {
    let (situational, regime_filter) = match lang {
        Language::EnUs => return notes.clone(),
        Language::PtBr => (NOTE_SITUATIONAL_PT, NOTE_REGIME_PT),
        Language::Es => (NOTE_SITUATIONAL_ES, NOTE_REGIME_ES),
    };
    LibraryNotesDto {
        situational: if notes.situational.trim().is_empty() {
            String::new()
        } else {
            situational.to_string()
        },
        regime_filter: if notes.regime_filter.trim().is_empty() {
            String::new()
        } else {
            regime_filter.to_string()
        },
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
            best_when: "O mercado está indo de lado-para-baixo e com MEDO — alta volatilidade, \
                        quedas de pânico e repiques bruscos, sem tendência limpa. Este é o \
                        único regime em que comprar o medo historicamente compensou.",
            avoid_when: "Um mercado calmo e de baixa volatilidade, ou um bull forte e \
                         sustentado. Ele vai ou ficar em caixa (calmo) ou seguir vendendo na \
                         força e ficando para trás de um simples hold (bull).",
            in_regime: "Compra as quedas de pânico e vende os repiques, dimensionado de forma \
                        inversa à volatilidade; ganhou dinheiro em crashes onde o \
                        buy-and-hold perdeu 50–80%.",
            out_of_regime: "Num bull ele vende na alta e rende menos que segurar; numa faixa \
                            calma não há nada a capturar, então fica quase todo em caixa e \
                            não ganha nada.",
            metrics: &[
                ("Testado em", "35 alts · walk-forward de 5 janelas · custos ≥25bps"),
                ("Lucrativo", "28 / 35 alts em ≥4 de 5 janelas não vistas"),
                ("Melhor em", "mercados laterais e em queda"),
                ("Compensação", "fica para trás num bull forte"),
            ],
        },
        "vol_gated_mean_reversion_wide" => Copy {
            name: "Comprador de Quedas com Trava Ampla (variante — opera mais)",
            category: "Lateral / volatilidade moderada a alta",
            summary: "O que é: o MESMO mecanismo do Comprador de Quedas com Trava de \
                      Volatilidade, mas com uma trava de volatilidade MAIS AMPLA — ele \
                      também opera o meio de volatilidade moderada, não apenas o extremo de \
                      alta volatilidade. Mais tempo no mercado, mais quedas compradas, mais \
                      operações. A ideia é capturar a reversão à média mais cedo e com mais \
                      frequência; o custo é operar em condições onde a vantagem de comprar \
                      quedas é mais fina e menos comprovada.",
            caveat: "Esta é uma VARIANTE, não uma estratégia validada separadamente. Afrouxar \
                     a trava significa operar onde a vantagem é mais fraca, então espere mais \
                     whipsaw e mais quedas falsas que o original de trava estreita. Apenas bot.",
            validation: "Variante de um mecanismo Tier-1 — NÃO validada separadamente em walk-forward. Mesmo motor do Comprador de Quedas validado, com uma trava de volatilidade mais frouxa.",
            best_when: "Você acredita que o regime lateral e de reversão à média está presente, \
                        mas a trava estrita de alta volatilidade está te deixando de fora \
                        demais, e você quer mais participação — de olhos abertos para a \
                        vantagem mais fraca.",
            avoid_when: "Um mercado em tendência (de alta OU de baixa) — uma trava mais ampla \
                         deixa passar mais quedas de dias de tendência, e comprar quedas numa \
                         baixa real é como a reversão à média explode. Evite também se você \
                         quer apenas a configuração comprovada.",
            in_regime: "Mesmo comportamento de comprar-a-queda / vender-o-repique do original, \
                        só que ativo por uma faixa maior de volatilidade, então faz mais \
                        operações.",
            out_of_regime: "A trava mais ampla torna o dano de regime-errado PIOR que o \
                            original: mais custo de taxas em faixas calmas e mais perdas \
                            comprando quedas que seguem caindo numa tendência de baixa.",
            metrics: &[
                ("Baseado em", "o Comprador de Quedas com Trava de Volatilidade validado"),
                ("Mudança", "trava de volatilidade mais ampla (opera vol moderada também)"),
                ("Status", "variante — não validada separadamente"),
                ("Compensação", "mais operações, vantagem mais fina/menos comprovada"),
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
            best_when: "Há uma tendência de ALTA clara e confirmada que você quer surfar, mas \
                        você tem medo da devolução quando ela termina. Ele participa da \
                        subida e se afasta quando a tendência se inverte.",
            avoid_when: "Uma faixa lateral e sem direção. Sem tendência real para seguir, ele é \
                         picotado entrando e saindo em rompimentos falsos, pagando taxas a \
                         cada virada. Também é redundante num bull limpo de mão única, onde \
                         simplesmente segurar já vence.",
            in_regime: "Permanece investido durante a tendência de alta, depois vai para caixa \
                        quando a tendência quebra — capturando a maior parte da subida \
                        enquanto desvia do topo profundo.",
            out_of_regime: "Numa faixa ele sofre whipsaw: a trava de tendência inverte \
                            repetidamente, entrando tarde e saindo tarde (veja a nota sobre o \
                            filtro de regime), então você paga taxas por idas-e-voltas que não \
                            levam a lugar nenhum.",
            metrics: &[
                ("Testado em", "35 alts · walk-forward"),
                ("Drawdown", "reduzido em quase todos os alts"),
                ("vs. buy & hold", "igualou ou superou em apenas ~metade (18/35) — sem vantagem confiável"),
                ("Compensação", "segurar ainda vence num bull estável"),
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
            best_when: "Você quer SEGURAR um ativo no longo prazo mas não aguenta os crashes de \
                        50–80%. Melhor entrando em, ou atravessando, condições \
                        incertas/de baixa onde cortar as quedas mais profundas importa mais \
                        que espremer o último resto da subida.",
            avoid_when: "Um bull limpo e estável. A trava lenta de 400h te mantém quase sempre \
                         investido de qualquer forma, mas cada queda abaixo dela força uma \
                         ida-e-volta ao caixa que custa taxas e pode vender o fundo de um \
                         susto — então fica para trás de simplesmente segurar quando a \
                         tendência nunca realmente quebra.",
            in_regime: "Segura enquanto o preço está acima de sua tendência de longo prazo, \
                        vende para caixa no momento em que cai abaixo, recompra na retomada — \
                        cortando o pior drawdown típico de ~67% para ~39%.",
            out_of_regime: "Num mercado lateral que fica cruzando a linha de tendência ele \
                            sofre whipsaw: vende após a queda e recompra após a recuperação (a \
                            trava atrasa), então você repetidamente trava o custo da \
                            ida-e-volta.",
            metrics: &[
                ("Testado em", "35 moedas · 6 janelas walk-forward · líquido de taxas"),
                ("Drawdown máximo", "~67% → ~39% (mediana)"),
                ("Reduziu drawdown em", "~95% das moedas"),
                ("Retorno mantido (bull)", "~46% do buy & hold"),
                ("Compensação", "maior proteção, abre mão de mais upside"),
            ],
        },
        "drawdown_shield_fast" => Copy {
            name: "Escudo de Drawdown Rápido (variante — saídas mais rápidas)",
            category: "Preservação de capital (mais rápido, mais whipsaw)",
            summary: "O que é: a MESMA regra de segurar-acima-da-tendência / caixa-abaixo-da-tendência \
                      do Escudo de Drawdown, mas usando uma linha de tendência MAIS RÁPIDA de \
                      200 horas em vez da de 400 horas. Ele reage a rompimentos de baixa mais \
                      cedo — cortando perdas mais cedo num crash brusco — ao preço de muito \
                      mais saídas falsas quando o preço oscila em torno da linha mais rápida. \
                      Velocidade vs. whipsaw, nada mais.",
            caveat: "Esta é uma VARIANTE, não uma estratégia validada separadamente. Uma trava \
                     mais rápida significa MAIS whipsaw: mais idas-e-voltas ao caixa, mais \
                     vendas em sustos que se recuperam na hora. Sai de crashes mais cedo, mas \
                     custa mais em taxas e mau timing o resto do tempo. Apenas bot.",
            validation: "Variante do Escudo de Drawdown Tier-1 — NÃO validada separadamente em walk-forward. Mesmo gate de tendência bidirecional ao vivo, com linha de tendência mais rápida (200h).",
            best_when: "Você espera rompimentos de baixa RÁPIDOS e violentos e prefere estar \
                        fora cedo demais que tarde demais — e você aceita whipsaw extra como o \
                        preço de uma proteção mais rápida.",
            avoid_when: "Mercados laterais ou de subida lenta, onde a linha de 200h é cruzada \
                         constantemente e você fica girando entrando e saindo à toa. Prefira o \
                         Escudo padrão de 400h se você quer o comportamento validado.",
            in_regime: "Mesma regra de tendência segura/caixa, só que mais rápida para virar \
                        para caixa num rompimento de baixa e mais rápida para recomprar numa \
                        retomada.",
            out_of_regime: "A linha mais rápida torna o whipsaw de regime-errado PIOR que o \
                            Escudo padrão — espere sensivelmente mais taxas de ida-e-volta e \
                            momentos de vendeu-o-fundo em qualquer coisa que não seja uma \
                            tendência decisiva.",
            metrics: &[
                ("Baseado em", "o Escudo de Drawdown validado (400h)"),
                ("Mudança", "gate de tendência mais rápido de 200h"),
                ("Status", "variante — não validada separadamente"),
                ("Compensação", "sai mais cedo, sofre mais whipsaw"),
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
            best_when: "Você quer permanecer essencialmente investido no longo prazo pelo \
                        upside, mas aparar o pior dos crashes — o mais próximo de \
                        sempre-ligado da família de tendência, para quando você não quer se \
                        afastar totalmente nas quedas.",
            avoid_when: "Você precisa de proteção máxima contra crashes — ele fica meio \
                         investido abaixo da tendência por design, então ainda sofre quedas \
                         reais (ainda que mais rasas). Use o Escudo de Drawdown completo se a \
                         preservação de capital vem primeiro.",
            in_regime: "Segura totalmente acima de sua tendência de 800h, reduz para ~50% \
                        investido abaixo dela, reinvestindo na recuperação — mantendo ~100% do \
                        retorno do mercado enquanto corta o drawdown máximo ~18%.",
            out_of_regime: "Como nunca sai totalmente, um bear profundo e sustentado ainda o \
                            atinge — mais suave que segurar, mas não protege o capital como uma \
                            saída total para caixa faz.",
            metrics: &[
                ("Testado em", "35 moedas · 6 janelas walk-forward · líquido de taxas"),
                ("Retorno mantido", "~100% do buy & hold"),
                ("Drawdown cortado", "~18% (mediana)"),
                ("Reduziu drawdown em", "97% das moedas"),
                ("Compensação", "proteção mais branda; ainda sofre quedas reais"),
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
            best_when: "Você quer um único padrão sem-intervenção que fica de fora das piores \
                        condições ao longo de um ciclo inteiro — opera apenas tendências de \
                        alta confirmadas e faixas calmas, ficando em caixa nas demais.",
            avoid_when: "Uma alta rápida e volátil na qual você quer estar totalmente dentro — \
                         ele trata a turbulência volátil como regime de não-operar e vai ficar \
                         de fora de movimentos que uma posição comprada pura surfaria. É o que \
                         mais se apoia no filtro de regime (que atrasa), então atenção a essa \
                         nota.",
            in_regime: "Em tendências de alta e faixas calmas ele participa; em tendências de \
                        baixa e turbulência volátil ele fica 100% em caixa — operando os dois \
                        regimes seguros de quatro.",
            out_of_regime: "Sua função inteira é estar FORA durante os regimes ruins, então a \
                            desvantagem é custo de oportunidade: ele abre mão do upside de \
                            qualquer movimento que aconteça enquanto está em caixa.",
            metrics: &[
                ("Testado em", "35 alts · walk-forward de várias janelas"),
                ("Confirmado", "vantagem defensiva, de 3 formas independentes"),
                ("Em caixa durante", "tendências de baixa + turbulência volátil"),
                ("Objetivo", "preservar capital ao longo de um ciclo completo"),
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
            best_when: "Você quer o arcabouço defensivo, mas com MAIS participação — disposto a \
                        também trabalhar as oscilações de turbulência volátil por upside extra, \
                        aceitando mais risco e mais operações, e ficando de fora apenas de \
                        tendências de baixa confirmadas.",
            avoid_when: "Você quer uma vantagem comprovada ou um percurso calmo — operar \
                         turbulência volátil adiciona risco real e este NÃO é validado em \
                         walk-forward. Use o Preservador Todo-Clima se a preservação de \
                         capital é o ponto.",
            in_regime: "Ativo em bull, faixa calma E turbulência volátil, fora apenas em bear \
                        confirmado — mais tempo no mercado que o preset defensivo.",
            out_of_regime: "Operar turbulência volátil é exatamente onde a vantagem é menos \
                            comprovada, então o risco de regime-errado é mais alto aqui; e ele \
                            só se afasta quando um bear é CONFIRMADO, o que o filtro atrasado \
                            faz tarde.",
            metrics: &[
                ("Testado em", "apenas verificações pontuais — NÃO o guard completo"),
                ("Status", "experimental / ainda não validado"),
                ("Compensação", "opera turbulência volátil → mais risco"),
            ],
        },
        "funding_fade_majors" => Copy {
            name: "Funding Fade (BTC + ETH)",
            category: "Neutro ao mercado / vantagem não-preço",
            summary: "O que faz: ignora indicadores de preço por completo e opera a ÚNICA \
                      vantagem não-preço que sobreviveu à validação honesta — funding de \
                      perpétuo aglomerado. Quando a taxa de funding fica extrema (um lado \
                      está pagando muito para manter sua posição) ele contraria a multidão: \
                      vende quando os comprados estão super-aglomerados, compra quando os \
                      vendidos estão, em BTC e ETH apenas, segurando ~24h. O que tenta \
                      fazer: capturar a pequena reversão repetível que segue o posicionamento \
                      super-aglomerado — uma vantagem independente de o mercado subir ou \
                      cair. Esta é a lição de 'diversifique sua informação' feita concreta: \
                      um sinal ortogonal a todo indicador de preço.",
            caveat: "Apenas majors (BTC/ETH) — o sinal é ruído em alts menores. É uma \
                     vantagem pequena e estável, NÃO um bate-mercado: ao longo de um bull o \
                     simples buy-and-hold ainda rende mais que ela. Seu valor é ser \
                     agnóstica à direção (ganha na alta ou na baixa) e não correlacionada com \
                     segurar. Inclui o filtro recomendado de divergência de fluxo de ordens \
                     (só contrariar quando o fluxo ao vivo se opõe à multidão). Um bot \
                     'Live' roda como PAPER até o operador habilitar ordens de perpétuo ao \
                     vivo (FUNDING_FADE_LIVE_ENABLED).",
            validation: "Vantagem NÃO-PREÇO validada — walk-forward agrupado BTC+ETH t≈3,36, líquido de 10bps taker (Tier-1)",
            best_when: "Você quer um fluxo de retorno que NÃO dependa da direção do mercado — \
                        ele ganha dinheiro do funding aglomerado, na alta ou na baixa. Melhor \
                        como diversificador ao lado de uma carteira direcional, em BTC/ETH.",
            avoid_when: "Você quer apostar no preço, ou rodá-la em alts — funding_z é ruído \
                         fora das majors. E ela NÃO vai render mais que simplesmente segurar \
                         num bull; é um diversificador, não um substituto para uma posição \
                         comprada.",
            in_regime: "Contraria funding extremo em BTC/ETH (holds de 24h, filtro de \
                        divergência de fluxo de ordens ligado), ganhando uma pequena reversão \
                        estável não correlacionada com o mercado — Sharpe líquido agrupado \
                        ≈1,15 após custos.",
            out_of_regime: "Quando o funding está calmo não há nada a contrariar, então ela \
                            fica quase toda de fora; não é uma explosão de regime-errado, e sim \
                            um fluxo pequeno-e-não-correlacionado que um bull vai render mais.",
            metrics: &[
                ("Testado em", "BTC + ETH · walk-forward · ida-e-volta 10bps taker"),
                ("Sharpe líquido", "≈1,15 (majors agrupados, após custos)"),
                ("Sinal", "contrariar top-50% |funding z|, holds de 24h, filtro de divergência de fluxo"),
                ("vs. buy & hold", "NÃO supera num bull; agnóstica à direção + não correlacionada"),
            ],
        },
        "diversified_book" => Copy {
            name: "Carteira Diversificada (Fade + Yield + Escudo)",
            category: "Carteira diversificada / com risco gerido",
            summary: "O que é: NÃO um bot, mas a COMBINAÇÃO recomendada de três estratégias \
                      validadas rodadas juntas com capital aproximadamente igual — o Funding \
                      Fade (agnóstico à direção), o Funding-Yield cash-and-carry (neutro ao \
                      mercado) e o Escudo de Drawdown (posição comprada com risco gerido). \
                      Nos testes essas três eram essencialmente NÃO CORRELACIONADAS entre si, \
                      então combiná-las produziu uma carteira muito mais suave (Sharpe ≈1, \
                      drawdown máximo ~22%) que qualquer uma delas sozinha — um PERCURSO \
                      melhor, vindo de diversificação e gestão de risco em vez de previsão. \
                      Como usar: clicar abaixo configura a fatia 1 de 3 (o Funding Fade). \
                      Depois crie um bot 'Funding Yield — cash & carry' e um bot 'Escudo de \
                      Drawdown' com capital semelhante para a carteira completa.",
            caveat: "Este é o produto mais honesto e VENDÁVEL aqui — mas NÃO é um \
                     bate-mercado: ao longo de um bull sustentado, simplesmente segurar ainda \
                     rende mais que ele (carteira ~+14%/ano vs BTC-hold ~+34% na janela de \
                     teste). Seu valor é um percurso muito mais suave (drawdown ~22% vs os \
                     ~75% de segurar) e retornos não correlacionados com o mercado. Peso \
                     igual é a alocação recomendada; não sobreponha a fatia cash-and-carry (a \
                     suavidade dela no backtest subestima o risco de base real).",
            validation: "Combinação validada — 3 fatias validadas não correlacionadas; carteira de peso igual Sharpe ≈1, maxDD ~22% (componentes Tier-1)",
            best_when: "Você quer o percurso todo-clima mais SUAVE e aceita ficar para trás de \
                        um bull por um drawdown muito menor — o mais próximo aqui de uma \
                        carteira rode-e-deixe, porque suas três fatias cobrem regimes \
                        diferentes, então ela depende menos de você acertar o timing de \
                        qualquer uma.",
            avoid_when: "Você está tentando MAXIMIZAR retornos num bull — simplesmente segurar \
                         rende mais que ela ali. Ela foi construída para reduzir drawdown e \
                         descorrelacionar, não para vencer uma alta.",
            in_regime: "Roda três fatias ~não correlacionadas juntas (fade + carry + escudo), \
                        então qualquer que seja o regime que apareça, ao menos uma fatia está \
                        no seu elemento — uma carteira com Sharpe ≈1 e drawdown máximo ~22%.",
            out_of_regime: "O principal risco é subdiversificá-la: sobrepor a fatia \
                            cash-and-carry (cujo backtest subestima o risco de base real) \
                            remove a suavidade sobre a qual a carteira de peso igual é \
                            construída.",
            metrics: &[
                ("Fatias", "Funding Fade + Cash-and-Carry + Escudo de Drawdown (peso igual)"),
                ("Diversificação", "as três são ~não correlacionadas (|corr| ≤ 0,10)"),
                ("Sharpe / maxDD da carteira", "≈1,0 / ~22% (mais suave que qualquer fatia sozinha)"),
                ("vs. buy & hold", "NÃO supera; drawdown muito menor + não correlacionada"),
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
            best_when: "El mercado va de lateral a la baja y con MIEDO — alta volatilidad, \
                        caídas de pánico y rebotes bruscos, sin una tendencia limpia. Este es el \
                        único régimen donde comprar el miedo históricamente pagó.",
            avoid_when: "Un mercado calmo y de baja volatilidad, o un bull fuerte y sostenido. \
                         O bien se quedará en efectivo (calmo) o seguirá vendiendo en la fuerza y \
                         quedándose atrás de un simple mantener (bull).",
            in_regime: "Compra las caídas de pánico y vende los rebotes, dimensionado inverso a \
                        la volatilidad; ganó dinero en crashes donde buy-and-hold perdió 50–80%.",
            out_of_regime: "En un bull se opone al rally y rinde menos que mantener; en un rango \
                            calmo no hay nada que aprovechar, así que en su mayoría se queda en \
                            efectivo y no gana nada.",
            metrics: &[
                ("Probado en", "35 alts · walk-forward de 5 ventanas · costos ≥25bps"),
                ("Rentable", "28 / 35 alts en ≥4 de 5 ventanas no vistas"),
                ("Mejor en", "mercados laterales y a la baja"),
                ("Contrapartida", "se queda atrás en un bull fuerte"),
            ],
        },
        "vol_gated_mean_reversion_wide" => Copy {
            name: "Comprador de Caídas de Filtro Amplio (variante — opera más)",
            category: "Lateral / volatilidad moderada a alta",
            summary: "Qué es: el MISMO mecanismo que el Comprador de Caídas con Filtro de \
                      Volatilidad, pero con un filtro de volatilidad MÁS AMPLIO — también opera \
                      la zona media de volatilidad moderada, no solo el extremo de alta \
                      volatilidad. Más tiempo en el mercado, más caídas compradas, más \
                      operaciones. La idea es capturar la reversión a la media antes y más \
                      seguido; el costo es operar en condiciones donde la ventaja de comprar \
                      caídas es más delgada y menos probada.",
            caveat: "Esta es una VARIANTE, no una estrategia validada por separado. Aflojar el \
                     filtro significa operar donde la ventaja es más débil, así que espera más \
                     whipsaw y más caídas falsas que el original de filtro estricto. Solo bot.",
            validation: "Variante de un mecanismo Tier-1 — NO validada por separado en walk-forward. Mismo motor que el Comprador de Caídas validado con un filtro de volatilidad más flojo.",
            best_when: "Crees que el régimen lateral y de reversión a la media está presente pero \
                        el filtro estricto de alta volatilidad te deja fuera demasiado, y quieres \
                        más participación — con los ojos abiertos a la ventaja más débil.",
            avoid_when: "Un mercado en tendencia (alcista O bajista) — un filtro más amplio deja \
                         pasar más caídas de días de tendencia, y comprar caídas en una tendencia \
                         bajista real es como la reversión a la media revienta. Evítala también si \
                         quieres solo la configuración probada.",
            in_regime: "Mismo comportamiento de comprar la caída / vender el rebote que el \
                        original, solo que activo en más del rango de volatilidad, así que toma \
                        más operaciones.",
            out_of_regime: "El filtro más amplio hace que el daño en el régimen equivocado sea \
                            PEOR que el original: más arrastre de comisiones en rangos calmos y \
                            más pérdidas comprando caídas que siguen cayendo en una tendencia \
                            bajista.",
            metrics: &[
                ("Basado en", "el Comprador de Caídas con Filtro de Volatilidad validado"),
                ("Cambio", "filtro de volatilidad más amplio (opera también volatilidad moderada)"),
                ("Estado", "variante — no validada por separado"),
                ("Contrapartida", "más operaciones, ventaja más delgada/menos probada"),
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
            best_when: "Hay una tendencia ALCISTA clara y confirmada que quieres aprovechar pero \
                        temes la devolución cuando termine. Participa en el movimiento de subida y \
                        se aparta cuando la tendencia se da vuelta.",
            avoid_when: "Un rango lateral y sin dirección. Sin una tendencia real que seguir se \
                         entra y sale a golpes por rupturas falsas, pagando comisiones en cada \
                         giro. También redundante en un bull limpio de una sola vía, donde el \
                         simple mantener gana.",
            in_regime: "Permanece invertido durante la tendencia alcista, luego pasa a efectivo \
                        cuando la tendencia se rompe — capturando la mayor parte de la subida \
                        mientras esquiva el techo profundo.",
            out_of_regime: "En un rango hace whipsaw: el filtro de tendencia se da vuelta \
                            repetidamente, entrando tarde y saliendo tarde (ve la nota sobre el \
                            filtro de régimen), así que pagas comisiones por idas y vueltas que no \
                            llegan a ningún lado.",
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
            best_when: "Quieres un único ajuste por defecto sin intervención que se mantenga \
                        fuera de las peores condiciones a lo largo de todo un ciclo — opera solo \
                        tendencias alcistas confirmadas y rangos calmos, y se queda en efectivo el \
                        resto del tiempo.",
            avoid_when: "Un rally rápido y volátil en el que quieres estar completamente dentro — \
                         trata la turbulencia volátil como un régimen de no operar y se quedará \
                         fuera de empujes que una posición larga simple aprovecharía. Se apoya al \
                         máximo en el filtro de régimen (que va con retraso), así que ten en cuenta \
                         esa nota.",
            in_regime: "En tendencias alcistas y rangos calmos participa; en tendencias bajistas \
                        y turbulencia volátil mantiene 100% efectivo — operando los dos seguros de \
                        los cuatro regímenes.",
            out_of_regime: "Todo su trabajo es estar FUERA durante los regímenes malos, así que \
                            la desventaja es el costo de oportunidad: renuncia al upside de \
                            cualquier movimiento que ocurra mientras está en efectivo.",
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
            best_when: "Quieres MANTENER un activo a largo plazo pero no soportas los crashes del \
                        50–80%. Mejor de cara a, o a través de, condiciones inciertas/bajistas \
                        donde recortar las caídas más profundas importa más que exprimir el último \
                        tramo del upside.",
            avoid_when: "Un bull limpio y estable. El gate lento de 400h te mantiene mayormente \
                         invertido de todos modos, pero cada caída por debajo fuerza una ida y \
                         vuelta a efectivo que cuesta comisiones y puede vender el fondo de un \
                         sacudón — así que se queda atrás del simple mantener cuando la tendencia \
                         nunca se rompe de verdad.",
            in_regime: "Mantiene mientras el precio está por encima de su tendencia de largo \
                        plazo, vende a efectivo en el momento en que cae por debajo, recompra al \
                        recuperar — cortando el peor drawdown típico de ~67% a ~39%.",
            out_of_regime: "En un mercado lateral que cruza la línea de tendencia una y otra vez \
                            hace whipsaw: vende después de la caída y recompra después de la \
                            recuperación (el gate va con retraso), así que repetidamente asumes el \
                            costo de la ida y vuelta.",
            metrics: &[
                ("Probado en", "35 monedas · 6 ventanas walk-forward · neto de comisiones"),
                ("Drawdown máximo", "~67% → ~39% (mediana)"),
                ("Redujo drawdown en", "~95% de las monedas"),
                ("Retorno mantenido (bull)", "~46% del buy & hold"),
                ("Contrapartida", "mayor protección, renuncia a más upside"),
            ],
        },
        "drawdown_shield_fast" => Copy {
            name: "Escudo de Drawdown Rápido (variante — salidas más veloces)",
            category: "Preservación de capital (más rápido, más whipsaw)",
            summary: "Qué es: la MISMA regla de mantener-sobre-la-tendencia / efectivo-bajo-la- \
                      tendencia que el Escudo de Drawdown, pero usando una línea de tendencia MÁS \
                      RÁPIDA de 200 horas en lugar de la de 400 horas. Reacciona antes a las \
                      rupturas — cortando pérdidas más temprano en un crash brusco — a cambio de \
                      muchas más salidas falsas cuando el precio oscila alrededor de la línea más \
                      rápida. Velocidad vs. whipsaw, nada más.",
            caveat: "Esta es una VARIANTE, no una estrategia validada por separado. Un gate más \
                     rápido significa MÁS whipsaw: más idas y vueltas a efectivo, más ventas en \
                     sacudones que se recuperan de inmediato. Sale de los crashes antes pero \
                     cuesta más en comisiones y mal timing el resto del tiempo. Solo bot.",
            validation: "Variante del Escudo de Drawdown Tier-1 — NO validada por separado en walk-forward. Mismo gate de tendencia bidireccional en vivo, línea de tendencia más rápida (200h).",
            best_when: "Esperas rupturas RÁPIDAS y violentas y prefieres salir demasiado temprano \
                        que demasiado tarde — y aceptas whipsaw extra como el precio de una \
                        protección más veloz.",
            avoid_when: "Mercados laterales o de arrastre lento, donde la línea de 200h se cruza \
                         constantemente y entras y sales para nada. Prefiere el Escudo estándar de \
                         400h si quieres el comportamiento validado.",
            in_regime: "Misma regla de tendencia mantener/efectivo, solo que más rápida para \
                        pasar a efectivo en una ruptura y más rápida para recomprar en una \
                        recuperación.",
            out_of_regime: "La línea más rápida hace que el whipsaw en el régimen equivocado sea \
                            PEOR que el Escudo estándar — espera notablemente más comisiones de \
                            ida y vuelta y más momentos de vender-el-fondo en cualquier cosa que no \
                            sea una tendencia decisiva.",
            metrics: &[
                ("Basado en", "el Escudo de Drawdown validado (400h)"),
                ("Cambio", "gate de tendencia más rápido de 200h"),
                ("Estado", "variante — no validada por separado"),
                ("Contrapartida", "sale antes, hace más whipsaw"),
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
            best_when: "Quieres permanecer esencialmente invertido a largo plazo por el upside \
                        pero recortar lo peor de los crashes — lo más cercano a siempre activo de \
                        la familia de tendencia, para cuando no quieres apartarte del todo en las \
                        caídas.",
            avoid_when: "Necesitas la máxima protección contra crashes — se queda medio invertido \
                         por debajo de la tendencia por diseño, así que aún sufre caídas reales (si \
                         bien más superficiales). Usa el Escudo de Drawdown completo si la \
                         preservación de capital va primero.",
            in_regime: "Mantiene totalmente por encima de su tendencia de 800h, recorta a ~50% \
                        invertido por debajo, reinvirtiendo en la recuperación — manteniendo ~100% \
                        del retorno del mercado mientras corta el drawdown máximo ~18%.",
            out_of_regime: "Como nunca sale del todo, un bear profundo y sostenido igual lo golpea \
                            — más suave que mantener, pero no protege el capital de la forma en que \
                            lo hace una salida total a efectivo.",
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
            best_when: "Quieres el marco defensivo pero MÁS participación — dispuesto a trabajar \
                        también las oscilaciones de turbulencia volátil por upside extra, \
                        aceptando más riesgo y más operaciones, y a quedarte fuera solo de las \
                        tendencias bajistas confirmadas.",
            avoid_when: "Quieres una ventaja probada o un recorrido tranquilo — operar turbulencia \
                         volátil agrega riesgo real y esta NO está validada en walk-forward. Usa \
                         el Preservador para Todo Clima si el punto es la preservación de capital.",
            in_regime: "Activo en bull, rango calmo Y turbulencia volátil, solo plano en un bear \
                        confirmado — más tiempo en el mercado que el ajuste defensivo.",
            out_of_regime: "Operar turbulencia volátil es justo donde la ventaja está menos \
                            probada, así que el riesgo del régimen equivocado es más alto aquí; y \
                            solo se aparta una vez que un bear está CONFIRMADO, cosa que el filtro \
                            que va con retraso hace tarde.",
            metrics: &[
                ("Probado en", "solo chequeos puntuales — NO el guard completo"),
                ("Estado", "experimental / aún no validado"),
                ("Contrapartida", "opera turbulencia volátil → más riesgo"),
            ],
        },
        "funding_fade_majors" => Copy {
            name: "Funding Fade (BTC + ETH)",
            category: "Neutral al mercado / ventaja no basada en precio",
            summary: "Qué hace: ignora por completo los indicadores de precio y opera la ÚNICA \
                      ventaja no basada en precio que sobrevivió a una validación honesta — el \
                      funding aglomerado de los perpetuos. Cuando la tasa de funding se vuelve \
                      extrema (un lado está pagando mucho por mantener su posición) se opone a la \
                      multitud: se pone corto cuando los largos están sobre-aglomerados, largo \
                      cuando lo están los cortos, solo en BTC y ETH, manteniendo ~24h. Qué \
                      intenta hacer: aprovechar la pequeña reversión repetible que sigue al \
                      posicionamiento sobre-aglomerado — una ventaja independiente de si el \
                      mercado sube o baja. Esta es la lección de 'diversifica tu información' \
                      hecha concreta: una señal ortogonal a todo indicador de precio.",
            caveat: "Solo majors (BTC/ETH) — la señal es ruido en alts más pequeños. Es una \
                     ventaja pequeña y constante, NO un vencedor del mercado: a lo largo de un \
                     bull el simple buy-and-hold igual rinde más. Su valor es ser agnóstica a la \
                     dirección (gana suba o baje) y no estar correlacionada con mantener. Incluye \
                     el filtro recomendado de divergencia de order-flow (opónete solo cuando el \
                     flujo en vivo va contra la multitud). Un bot 'Live' corre como PAPEL hasta \
                     que el operador habilita las órdenes perpetuas en vivo \
                     (FUNDING_FADE_LIVE_ENABLED).",
            validation: "Ventaja NO basada en precio validada — walk-forward agrupado BTC+ETH t≈3.36, neto de 10bps taker (Tier-1)",
            best_when: "Quieres un flujo de retorno que NO dependa de la dirección del mercado — \
                        gana su dinero del funding aglomerado, suba o baje. Mejor como \
                        diversificador junto a un libro direccional, en BTC/ETH.",
            avoid_when: "Quieres apostar al precio, o correrlo en alts — funding_z es ruido fuera \
                         de los majors. Y NO rendirá más que el simple mantener a través de un \
                         bull; es un diversificador, no un reemplazo de una posición larga.",
            in_regime: "Se opone al funding extremo en BTC/ETH (holds de 24h, filtro de \
                        divergencia de order-flow activo), ganando una pequeña reversión constante \
                        no correlacionada con el mercado — Sharpe neto agrupado ≈1.15 tras costos.",
            out_of_regime: "Cuando el funding está calmo no hay nada a lo que oponerse, así que en \
                            su mayoría se queda fuera; no es tanto un reventón en el régimen \
                            equivocado como un flujo pequeño y no correlacionado que un bull \
                            superará en retorno.",
            metrics: &[
                ("Probado en", "BTC + ETH · walk-forward · ida y vuelta 10bps taker"),
                ("Sharpe neto", "≈1.15 (majors agrupados, tras costos)"),
                ("Señal", "opónete al 50% superior de |funding z|, holds 24h, filtro de divergencia de order-flow"),
                ("vs. buy & hold", "NO lo supera en un bull; agnóstica a la dirección + no correlacionada"),
            ],
        },
        "diversified_book" => Copy {
            name: "Libro Diversificado (Fade + Yield + Shield)",
            category: "Diversificado / libro con riesgo gestionado",
            summary: "Qué es: NO un solo bot sino la COMBINACIÓN recomendada de tres estrategias \
                      validadas corridas juntas con capital aproximadamente igual — el Funding \
                      Fade (agnóstico a la dirección), el cash-and-carry de Funding-Yield (neutral \
                      al mercado) y el Escudo de Drawdown (posición larga con riesgo gestionado). \
                      En las pruebas estas tres estaban esencialmente NO CORRELACIONADAS entre sí, \
                      así que combinarlas produjo un libro mucho más suave (Sharpe ≈1, drawdown \
                      máximo ~22%) que cualquiera de ellas sola — un mejor RECORRIDO, por \
                      diversificación y gestión de riesgo más que por predicción. Cómo usarlo: al \
                      hacer clic abajo se configura la manga 1 de 3 (el Funding Fade). Luego crea \
                      un bot 'Funding Yield — cash & carry' y un bot 'Escudo de Drawdown' con \
                      capital similar para el libro completo.",
            caveat: "Este es el producto más honesto y VENDIBLE de aquí — pero NO es un vencedor \
                     del mercado: a lo largo de un bull sostenido, el simple mantener igual rinde \
                     más (libro ~+14%/año vs BTC-hold ~+34% en la ventana de prueba). Su valor es \
                     un recorrido mucho más suave (drawdown ~22% vs el ~75% de mantener) y \
                     retornos no correlacionados con el mercado. El peso igual es la asignación \
                     recomendada; no sobre-pondere la manga de cash-and-carry (su suavidad en \
                     backtest subestima el riesgo de base real).",
            validation: "Combinación validada — 3 mangas validadas no correlacionadas; libro de peso igual Sharpe ≈1, maxDD ~22% (componentes Tier-1)",
            best_when: "Quieres el recorrido para todo clima más SUAVE y puedes aceptar quedarte \
                        atrás de un bull a cambio de un drawdown mucho menor — lo más parecido aquí \
                        a un libro de córrelo-y-déjalo, porque sus tres mangas cubren distintos \
                        regímenes así que depende menos de que tú aciertes el timing de alguna.",
            avoid_when: "Estás intentando MAXIMIZAR retornos en un bull — el simple mantener rinde \
                         más allí. Está construido para bajar el drawdown y descorrelacionar, no \
                         para ganar un rally.",
            in_regime: "Corre tres mangas ~no correlacionadas juntas (fade + carry + shield), así \
                        que aparezca el régimen que aparezca, al menos una manga está en su \
                        elemento — un Sharpe de libro ≈1 con drawdown máximo ~22%.",
            out_of_regime: "El riesgo principal es sub-diversificarlo: sobre-ponderar la manga de \
                            cash-and-carry (cuyo backtest subestima el riesgo de base real) quita \
                            la suavidad sobre la que está construido el libro de peso igual.",
            metrics: &[
                ("Mangas", "Funding Fade + Cash-and-Carry + Escudo de Drawdown (peso igual)"),
                ("Diversificación", "las tres son ~no correlacionadas (|corr| ≤ 0.10)"),
                ("Sharpe / maxDD del libro", "≈1.0 / ~22% (más suave que cualquier manga sola)"),
                ("vs. buy & hold", "NO lo supera; drawdown mucho menor + no correlacionado"),
            ],
        },
        _ => return None,
    })
}

// ── Library-level framing notes (translated bodies; en source = backend) ──────

const NOTE_SITUATIONAL_PT: &str = "Estes presets são FERRAMENTAS situacionais, não máquinas de dinheiro sempre-ligadas. Cada um só se paga no regime de mercado específico para o qual foi construído — e no regime errado ele sangra taxas, fica para trás de um simples buy-and-hold ou fica inutilmente em caixa. Nenhum deles funciona o tempo todo, e nenhum supera de forma confiável apenas segurar através de um bull limpo. Decidir QUANDO ligar cada um é seu trabalho, não do bot: ele precisa da sua leitura de em que regime o mercado realmente está. A forma mais rápida de perder dinheiro com uma boa estratégia é deixá-la rodando através do regime para o qual ela nunca foi feita.";

const NOTE_REGIME_PT: &str = "Sobre o filtro automático de regime: ele é um classificador ATRASADO, não uma bola de cristal. Ele só confirma um regime depois que esse regime já está em curso há várias barras — e ele deliberadamente segura (histerese) para evitar ficar oscilando — então muito frequentemente ele muda TARDE DEMAIS: entrando depois que um movimento já se desenrolou em grande parte, e se afastando só depois que uma reversão já te custou. Trate-o como uma proteção grosseira que te mantém fora das piores condições em média, NÃO como um sinal de timing. Seu próprio julgamento sobre o regime atual muitas vezes vai superá-lo, então use estes presets de forma deliberada em vez de confiar que o filtro vai acertar o timing da troca por você.";

const NOTE_SITUATIONAL_ES: &str = "Estos presets son HERRAMIENTAS situacionales, no máquinas de dinero siempre encendidas. Cada uno se gana su lugar solo en el régimen de mercado específico para el que fue construido — y en el régimen equivocado sangra comisiones, se queda atrás de un simple buy-and-hold, o se queda inútilmente en efectivo. Ninguno funciona todo el tiempo, y ninguno supera de forma confiable el simple mantener a través de un bull limpio. Decidir CUÁNDO encender cada uno es tu tarea, no la del bot: necesita tu lectura de en qué régimen está realmente el mercado. La forma más rápida de perder dinero con una buena estrategia es dejarla corriendo a través del régimen para el que nunca fue pensada.";

const NOTE_REGIME_ES: &str = "Sobre el filtro de régimen automático: es un clasificador que va CON RETRASO, no una bola de cristal. Solo confirma un régimen después de que ese régimen ya lleva varias barras en marcha — y deliberadamente mantiene (histéresis) para evitar oscilar de un lado a otro — así que muy a menudo cambia DEMASIADO TARDE: entrando después de que un movimiento ya se agotó en gran parte, y apartándose solo después de que una reversión ya te costó. Trátalo como una barrera de protección tosca que te mantiene fuera de las peores condiciones en promedio, NO como una señal de timing. Tu propio criterio sobre el régimen actual a menudo le ganará, así que usa estos presets de forma deliberada en lugar de confiar en que el filtro acierte el timing del cambio por ti.";
