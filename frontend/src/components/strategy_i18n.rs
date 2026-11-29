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
        status: tpl.status.clone(),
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
            validation: "O mecanismo da pesquisa passou no walk-forward; este preset ao vivo, com filtro ADX, NÃO foi validado com base nesse estudo.",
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
                ("vs. comprar e segurar", "defensiva nas quedas; fica atrás numa alta forte"),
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
                      simplesmente segurar cripto. Na repetição exata em 35 moedas, teve uma \
                      perda máxima menor que segurar em 30 delas, líquido de taxas.",
            caveat: "É uma ferramenta de drawdown, não um motor de retorno: NÃO melhora o \
                     retorno ajustado ao risco (Sharpe) em média — dias em caixa e whipsaws \
                     em torno da tendência custam caro — e fica para trás num bull limpo. \
                     Use para reduzir a queda em crashes, não para superar os retornos de \
                     segurar.",
            validation: "Aprovado no teste de publicação (22/11/2026) como ferramenta de DRAWDOWN: repetição horária exata em 35 moedas, 2022-01→2026-03, 15bps por ordem — perda máxima menor em 30/35 moedas e 155/175 janelas, e timing melhor que o aleatório (p ajustado = 0,015 nos 15 testes do portão). Não é promessa de retorno: ficou atrás de segurar BTC. Timing por IA e desempenho real não validados.",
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
                        com perda máxima menor em 155 de 175 janelas de teste, mas não em todas as moedas.",
            out_of_regime: "Num mercado lateral que fica cruzando a linha de tendência ele \
                            sofre whipsaw: vende após a queda e recompra após a recuperação (a \
                            trava atrasa), então você repetidamente trava o custo da \
                            ida-e-volta.",
            metrics: &[
                ("Testado em", "35 moedas · 5 janelas cada · 15bps por ordem"),
                ("Perda máxima menor", "30/35 moedas; 155/175 janelas"),
                ("Perda máxima mediana", "75% vs 94% segurando (inclui o bear de 2022)"),
                ("vs. comprar e segurar", "BTC −5,4%/ano vs +12,0%/ano segurando; NÃO supera segurar"),
                ("Limite", "~200 cruzamentos de tendência por ano; sem amostra futura intocada"),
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
                      tenta fazer: ficar majoritariamente investido enquanto apara o pior \
                      das quedas. Na repetição exata em 35 moedas, teve uma perda máxima \
                      menor que segurar em 32 delas, líquido de taxas. Não é almoço grátis: \
                      no BTC rendeu um pouco menos que simplesmente segurar.",
            caveat: "Proteção mais branda que o Escudo de Drawdown completo, por design — \
                     fica parcialmente investido nas quedas, então ainda sofre quedas reais, \
                     apenas mais rasas. Há uma compensação genuína: mais proteção contra \
                     drawdown sempre custa algum upside.",
            validation: "Aprovado no teste de publicação (22/11/2026) como ferramenta de DRAWDOWN: repetição horária exata em 35 moedas, 2022-01→2026-03, 15bps por ordem — perda máxima menor em 32/35 moedas e 165/175 janelas, e timing melhor que o aleatório (p ajustado = 0,09 nos 15 testes do portão, a margem mais estreita entre os aprovados). Não é promessa de retorno. Apenas bot (paridade do backtest offline para exposição parcial pendente → não implantável em fundo).",
            best_when: "Você quer permanecer essencialmente investido no longo prazo pelo \
                        upside, mas aparar o pior dos crashes — o mais próximo de \
                        sempre-ligado da família de tendência, para quando você não quer se \
                        afastar totalmente nas quedas.",
            avoid_when: "Você precisa de proteção máxima contra crashes — ele fica meio \
                         investido abaixo da tendência por design, então ainda sofre quedas \
                         reais (ainda que mais rasas). Use o Escudo de Drawdown completo se a \
                         preservação de capital vem primeiro.",
            in_regime: "Segura totalmente acima de sua tendência de 800h, reduz para ~50% \
                        investido abaixo dela, reinvestindo na recuperação — no BTC manteve a \
                        maior parte do retorno de segurar (12,8%/ano vs 15,9%/ano) com perda \
                        máxima menor (55% vs 67%).",
            out_of_regime: "Como nunca sai totalmente, um bear profundo e sustentado ainda o \
                            atinge — mais suave que segurar, mas não protege o capital como uma \
                            saída total para caixa faz.",
            metrics: &[
                ("Testado em", "35 moedas · 5 janelas cada · 15bps por ordem"),
                ("Perda máxima menor", "32/35 moedas; 165/175 janelas"),
                ("Perda máxima mediana", "83% vs 93% segurando (inclui o bear de 2022)"),
                ("vs. comprar e segurar", "BTC +12,8%/ano vs +15,9%/ano segurando; NÃO supera segurar"),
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
                ("vs. comprar e segurar", "menos exposição às quedas; não supera numa alta forte"),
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
            name: "Funding Fade (BTC + ETH) — experimental",
            category: "Experimental / estratégia de crise",
            summary: "O que faz: ignora gráficos de preço e opera o funding lotado dos perpétuos \
                      de BTC e ETH. Quando o funding está anormalmente alto (os comprados estão \
                      lotados e pagando), fica vendido por 24 horas; quando está anormalmente \
                      baixo, fica comprado. O que tenta fazer: lucrar quando o lado lotado é \
                      espremido. Numa repetição destas regras exatas de 2022 a março de 2026, \
                      rendeu cerca de 16% ao ano, principalmente em mercados em queda e voláteis.",
            caveat: "EXPERIMENTAL — não passou no nosso teste de lucro. Os 16% ao ano não foram \
                     estatisticamente significativos (uma em cada cinco vezes a sorte faria igual), \
                     perdeu dinheiro em 2024–25 e com taxas em dobro, e sua perda máxima foi de 59%. \
                     É uma aposta 1x comprada ou vendida em BTC e ETH, não uma renda segura ou \
                     estável. Roda em papel até que ordens reais em perpétuos sejam liberadas para \
                     sua conta.",
            validation: "NÃO CONFIRMADA — a repetição fiel das regras do bot (BTC+ETH, 2022-02→2026-03, 10bps ida e volta mais funding) rendeu ~+16%/ano, mas reprovou no teste de lucro: p=0,20, negativa com taxas em dobro, perda máxima de 59%. O t≈3,36 anterior não se reproduziu.",
            best_when: "Mercados em queda, voláteis e em pânico. Na repetição teve média de cerca de \
                        +81% ao ano com o BTC abaixo da média de 200 dias e +70% ao ano em alta \
                        volatilidade.",
            avoid_when: "Um mercado calmo ou em alta constante. Na repetição teve média de cerca de \
                         −26% ao ano com o BTC acima da média de 200 dias e −38% ao ano em baixa \
                         volatilidade, porque continua apostando contra uma tendência que não vira.",
            in_regime: "Em pânicos e liquidações, posições lotadas se desfazem e apostar contra elas \
                        compensa: 2022 +52%, 2023 +29% na repetição.",
            out_of_regime: "Num bull calmo continua apostando contra uma multidão que está certa: 2025 \
                            −32% na repetição. Ninguém, nem a nossa IA, tem um jeito comprovado de \
                            saber de antemão que tipo de mercado vem aí.",
            metrics: &[
                ("Testado em", "BTC + ETH · 2022-02 a 2026-03 · 10bps ida e volta + funding"),
                ("Retorno anual", "+15,9% (não significativo, p=0,20)"),
                ("Perda máxima", "59%"),
                ("Por ano", "2022 +52% · 2023 +29% · 2024 +10% · 2025 −32%"),
                ("vs. comprar e segurar", "BTC segurado: +27%/ano aritmético; NÃO supera segurar"),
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
        "trend_composite" => Copy {
            name: "Composto de Tendência (quatro sinais, uma posição)",
            category: "Preservação de capital (menor drawdown)",
            summary: "O que faz: quatro sinais de tendência votam numa única posição: a tendência de \
                      400 horas, a de 200 horas, um detector de mercado de alta e um rompimento de \
                      20 dias. O bot mantém a média dos votos, reduzida quando o mercado está muito \
                      volátil; quando os quatro dizem caixa, fica todo em caixa. O que tenta fazer: \
                      tirar os piores crashes de segurar cripto sem apostar tudo num único sinal. \
                      Na repetição exata em 35 moedas, teve perda máxima menor que segurar em 34 \
                      delas, líquido de taxas.",
            caveat: "É uma ferramenta de drawdown, não um motor de retorno. Ficou investido só cerca \
                     de um quarto do tempo e perde boa parte das altas: no Bitcoin perdeu 6% ao ano \
                     enquanto segurar rendeu 16% ao ano.",
            validation: "Aprovado no teste de publicação (22/11/2026, rodada 2) como ferramenta de DRAWDOWN: o código de decisão do bot composto repetido em 35 moedas, 2022-01→2026-03, 15bps por unidade negociada — perda máxima menor em 34/35 moedas e 172/175 janelas, e timing melhor que o aleatório (p ajustado = 0,015 nos 15 testes do portão). Não é promessa de retorno: ficou atrás de segurar BTC.",
            best_when: "Você quer exposição a cripto, mas a prioridade é evitar uma queda de 70–90%, e \
                        aceita perder boa parte da alta por isso.",
            avoid_when: "Um bull estável. Ele se afasta a cada oscilação e fica atrás de simplesmente \
                         segurar, às vezes por muito.",
            in_regime: "Numa tendência de baixa prolongada os quatro sinais vão para caixa. No teste de \
                        2022–2026 a perda máxima da moeda mediana foi 52% contra 93% segurando.",
            out_of_regime: "Num bull forte mas instável ele reduz e reconstrói a posição várias vezes, \
                            pagando taxas e ficando atrás de segurar.",
            metrics: &[
                ("Testado em", "35 moedas · 5 janelas cada · 15bps por unidade negociada"),
                ("Perda máxima menor", "34/35 moedas; 172/175 janelas"),
                ("Perda máxima mediana", "52% vs 93% segurando (inclui o bear de 2022)"),
                ("vs. comprar e segurar", "BTC −6,2%/ano vs +15,9%/ano segurando; NÃO supera segurar"),
                ("Tempo investido", "~26% na moeda mediana"),
            ],
        },
        "breakout_composite" => Copy {
            name: "Rompimento (entra na máxima de 20 dias, sai na mínima de 10)",
            category: "Menor drawdown, participação em tendência",
            summary: "O que faz: compra quando o preço fecha acima da máxima dos últimos 20 dias e \
                      volta para caixa quando fecha abaixo da mínima dos últimos 10 dias, com \
                      tamanho reduzido quando a volatilidade está alta. O que tenta fazer: estar no \
                      mercado nas grandes altas e fora dele nas quedas longas. Na repetição exata em \
                      35 moedas, teve perda máxima menor que segurar em todas as 35, líquido de taxas.",
            caveat: "Não supera segurar uma moeda em alta: no Bitcoin rendeu 7,6% ao ano enquanto \
                     segurar rendeu 15,9% ao ano. Muitos rompimentos falham, então espere várias \
                     pequenas perdas entre os grandes ganhos.",
            validation: "Aprovado no teste de publicação (22/11/2026, rodada 2) como ferramenta de DRAWDOWN: o código de decisão do bot composto (um membro Donchian 480/240h) repetido em 35 moedas, 2022-01→2026-03, 15bps por unidade negociada — perda máxima menor em 35/35 moedas e 173/175 janelas, e timing melhor que o aleatório (p ajustado = 0,015 nos 15 testes do portão). Não é promessa de retorno: ficou atrás de segurar BTC.",
            best_when: "Mercados que fazem movimentos longos e claros, para cima ou para baixo, em vez \
                        de andar de lado.",
            avoid_when: "Um mercado lateral cheio de falsos rompimentos. Cada um custa uma ida e volta.",
            in_regime: "Acompanha o rompimento até o preço marcar uma mínima de 10 dias. No teste de \
                        2022–2026 a perda máxima da moeda mediana foi 53% contra 93% segurando.",
            out_of_regime: "Num mercado lateral compra perto do topo de cada falso rompimento e vende \
                            perto do fundo.",
            metrics: &[
                ("Testado em", "35 moedas · 5 janelas cada · 15bps por unidade negociada"),
                ("Perda máxima menor", "35/35 moedas; 173/175 janelas"),
                ("Perda máxima mediana", "53% vs 93% segurando (inclui o bear de 2022)"),
                ("vs. comprar e segurar", "BTC +7,6%/ano vs +15,9%/ano segurando; NÃO supera segurar"),
                ("Tempo investido", "~23% na moeda mediana"),
            ],
        },
        "bull_regime_composite" => Copy {
            name: "Só no Bull (dentro apenas em altas confirmadas)",
            category: "Preservação de capital (menor drawdown)",
            summary: "O que faz: segura a moeda só enquanto um detector de regime diz que ela está \
                      numa tendência de alta confirmada e estável, e fica em caixa no resto do \
                      tempo, com tamanho reduzido quando a volatilidade está alta. O que tenta \
                      fazer: evitar totalmente bear markets e oscilações violentas. Na repetição \
                      exata em 35 moedas, teve perda máxima menor que segurar em todas as 35, \
                      líquido de taxas.",
            caveat: "Ficou investido só cerca de 12% do tempo e perde a maior parte de cada alta: no \
                     Bitcoin rendeu 1,4% ao ano enquanto segurar rendeu 15,9% ao ano. Sua vantagem \
                     sobre o timing aleatório foi a mais estreita entre os aprovados.",
            validation: "Aprovado no teste de publicação (22/11/2026, rodada 2) como ferramenta de DRAWDOWN: o código de decisão do bot composto (um membro de regime de alta) repetido em 35 moedas, 2022-01→2026-03, 15bps por unidade negociada — perda máxima menor em 35/35 moedas e 175/175 janelas, e timing melhor que o aleatório (p ajustado = 0,081, a margem mais estreita entre os aprovados). Não é promessa de retorno.",
            best_when: "A preservação de capital vem primeiro e você aceita ficar em caixa a maior \
                        parte do tempo.",
            avoid_when: "Você quer aproveitar os bull markets. O detector confirma a alta tarde e sai \
                         cedo.",
            in_regime: "Segura apenas durante altas estáveis confirmadas. No teste de 2022–2026 a perda \
                        máxima da moeda mediana foi 45% contra 93% segurando.",
            out_of_regime: "Em altas rápidas ou recuperações costuma ainda estar em caixa.",
            metrics: &[
                ("Testado em", "35 moedas · 5 janelas cada · 15bps por unidade negociada"),
                ("Perda máxima menor", "35/35 moedas; 175/175 janelas"),
                ("Perda máxima mediana", "45% vs 93% segurando (inclui o bear de 2022)"),
                ("vs. comprar e segurar", "BTC +1,4%/ano vs +15,9%/ano segurando; NÃO supera segurar"),
                ("Tempo investido", "~12% na moeda mediana"),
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
            validation: "El mecanismo de la investigación superó el walk-forward; este preset en vivo, con filtro ADX, NO fue validado con base en ese estudio.",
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
                ("vs. comprar y mantener", "defensiva en caídas; queda atrás en una subida fuerte"),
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
                ("vs. comprar y mantener", "menos exposición a caídas; no supera una subida fuerte"),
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
                      simplemente mantener cripto. En la repetición exacta en 35 monedas tuvo \
                      una pérdida máxima menor que mantener en 30 de ellas, neto de comisiones.",
            caveat: "Es una herramienta de drawdown, no un motor de retorno: NO mejora el \
                     retorno ajustado al riesgo (Sharpe) en promedio — los días en efectivo y \
                     los whipsaws alrededor de la tendencia cuestan — y se queda atrás en un \
                     bull limpio. Úsalo para reducir la caída en crashes, no para superar los \
                     retornos de mantener.",
            validation: "Aprobado en la prueba de publicación (22/11/2026) como herramienta de DRAWDOWN: repetición horaria exacta en 35 monedas, 2022-01→2026-03, 15bps por orden — pérdida máxima menor en 30/35 monedas y 155/175 ventanas, y timing mejor que el aleatorio (p ajustado = 0,015 en las 15 pruebas del filtro). No es promesa de retorno: quedó detrás de mantener BTC. Timing por IA y rendimiento real no validados.",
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
                        recuperar — con pérdida máxima menor en 155 de 175 ventanas de prueba, pero no en todas las monedas.",
            out_of_regime: "En un mercado lateral que cruza la línea de tendencia una y otra vez \
                            hace whipsaw: vende después de la caída y recompra después de la \
                            recuperación (el gate va con retraso), así que repetidamente asumes el \
                            costo de la ida y vuelta.",
            metrics: &[
                ("Probado en", "35 monedas · 5 ventanas cada una · 15bps por orden"),
                ("Pérdida máxima menor", "30/35 monedas; 155/175 ventanas"),
                ("Pérdida máxima mediana", "75% vs 94% manteniendo (incluye el bear de 2022)"),
                ("vs. comprar y mantener", "BTC −5,4%/año vs +12,0%/año manteniendo; NO supera mantener"),
                ("Límite", "~200 cruces de tendencia al año; sin muestra futura intacta"),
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
                      intenta hacer: seguir mayormente invertido mientras recorta lo peor de \
                      las caídas. En la repetición exacta en 35 monedas tuvo una pérdida \
                      máxima menor que mantener en 32 de ellas, neto de comisiones. No es un \
                      almuerzo gratis: en BTC rindió un poco menos que simplemente mantener.",
            caveat: "Protección más suave que el Escudo de Drawdown completo, por diseño — se \
                     queda parcialmente invertido en las caídas, así que aún sufre caídas \
                     reales, solo más superficiales. Hay una contrapartida genuina: más \
                     protección contra drawdown siempre cuesta algo de upside.",
            validation: "Aprobado en la prueba de publicación (22/11/2026) como herramienta de DRAWDOWN: repetición horaria exacta en 35 monedas, 2022-01→2026-03, 15bps por orden — pérdida máxima menor en 32/35 monedas y 165/175 ventanas, y timing mejor que el aleatorio (p ajustado = 0,09 en las 15 pruebas del filtro, el margen más estrecho entre los aprobados). No es promesa de retorno. Solo bot (paridad del backtest offline para exposición parcial pendiente → no desplegable en fondo).",
            best_when: "Quieres permanecer esencialmente invertido a largo plazo por el upside \
                        pero recortar lo peor de los crashes — lo más cercano a siempre activo de \
                        la familia de tendencia, para cuando no quieres apartarte del todo en las \
                        caídas.",
            avoid_when: "Necesitas la máxima protección contra crashes — se queda medio invertido \
                         por debajo de la tendencia por diseño, así que aún sufre caídas reales (si \
                         bien más superficiales). Usa el Escudo de Drawdown completo si la \
                         preservación de capital va primero.",
            in_regime: "Mantiene totalmente por encima de su tendencia de 800h, recorta a ~50% \
                        invertido por debajo, reinvirtiendo en la recuperación — en BTC mantuvo la \
                        mayor parte del retorno de mantener (12,8%/año vs 15,9%/año) con pérdida \
                        máxima menor (55% vs 67%).",
            out_of_regime: "Como nunca sale del todo, un bear profundo y sostenido igual lo golpea \
                            — más suave que mantener, pero no protege el capital de la forma en que \
                            lo hace una salida total a efectivo.",
            metrics: &[
                ("Probado en", "35 monedas · 5 ventanas cada una · 15bps por orden"),
                ("Pérdida máxima menor", "32/35 monedas; 165/175 ventanas"),
                ("Pérdida máxima mediana", "83% vs 93% manteniendo (incluye el bear de 2022)"),
                ("vs. comprar y mantener", "BTC +12,8%/año vs +15,9%/año manteniendo; NO supera mantener"),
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
            name: "Funding Fade (BTC + ETH) — experimental",
            category: "Experimental / estrategia de crisis",
            summary: "Qué hace: ignora los gráficos de precio y opera el funding saturado de los \
                      perpetuos de BTC y ETH. Cuando el funding está anormalmente alto (los largos \
                      están saturados y pagando), queda en corto 24 horas; cuando está anormalmente \
                      bajo, queda en largo. Qué intenta hacer: ganar cuando el lado saturado es \
                      exprimido. En una repetición de estas reglas exactas de 2022 a marzo de 2026 \
                      ganó cerca de 16% al año, sobre todo en mercados bajistas y volátiles.",
            caveat: "EXPERIMENTAL — no pasó nuestra prueba de beneficio. El 16% al año no fue \
                     estadísticamente significativo (una de cada cinco veces la suerte haría lo \
                     mismo), perdió dinero en 2024–25 y con comisiones dobles, y su pérdida máxima \
                     fue del 59%. Es una apuesta 1x en largo o en corto sobre BTC y ETH, no un \
                     ingreso seguro ni estable. Funciona en papel hasta que se habiliten órdenes \
                     reales de perpetuos para tu cuenta.",
            validation: "NO CONFIRMADA — la repetición fiel de las reglas del bot (BTC+ETH, 2022-02→2026-03, 10bps ida y vuelta más funding) ganó ~+16%/año, pero no pasó la prueba de beneficio: p=0,20, negativa con comisiones dobles, pérdida máxima de 59%. El t≈3,36 anterior no se reprodujo.",
            best_when: "Mercados bajistas, volátiles y en pánico. En la repetición promedió cerca de \
                        +81% al año con BTC por debajo de su media de 200 días y +70% al año con \
                        volatilidad alta.",
            avoid_when: "Un mercado tranquilo o en subida constante. En la repetición promedió cerca \
                         de −26% al año con BTC por encima de su media de 200 días y −38% al año con \
                         volatilidad baja, porque sigue apostando contra una tendencia que no se da \
                         la vuelta.",
            in_regime: "En pánicos y liquidaciones, las posiciones saturadas se deshacen y apostar en \
                        su contra paga: 2022 +52%, 2023 +29% en la repetición.",
            out_of_regime: "En un bull tranquilo sigue apostando contra una multitud que tiene razón: \
                            2025 −32% en la repetición. Nadie, ni nuestra IA, tiene una forma \
                            comprobada de saber de antemano qué tipo de mercado viene.",
            metrics: &[
                ("Probado en", "BTC + ETH · 2022-02 a 2026-03 · 10bps ida y vuelta + funding"),
                ("Retorno anual", "+15,9% (no significativo, p=0,20)"),
                ("Pérdida máxima", "59%"),
                ("Por año", "2022 +52% · 2023 +29% · 2024 +10% · 2025 −32%"),
                ("vs. comprar y mantener", "BTC mantenido: +27%/año aritmético; NO supera mantener"),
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
        "trend_composite" => Copy {
            name: "Compuesto de Tendencia (cuatro señales, una posición)",
            category: "Preservación de capital (menor drawdown)",
            summary: "Qué hace: cuatro señales de tendencia votan sobre una sola posición: la tendencia \
                      de 400 horas, la de 200 horas, un detector de mercado alcista y una ruptura de \
                      20 días. El bot mantiene el promedio de los votos, reducido cuando el mercado \
                      está muy volátil; cuando las cuatro dicen efectivo, queda todo en efectivo. Qué \
                      intenta hacer: quitar los peores desplomes de mantener cripto sin apostar todo \
                      a una sola señal. En la repetición exacta en 35 monedas tuvo una pérdida máxima \
                      menor que mantener en 34 de ellas, neto de comisiones.",
            caveat: "Es una herramienta de drawdown, no un motor de retorno. Estuvo invertido solo \
                     cerca de un cuarto del tiempo y se pierde buena parte de las subidas: en Bitcoin \
                     perdió 6% al año mientras mantener ganó 16% al año.",
            validation: "Aprobado en la prueba de publicación (22/11/2026, ronda 2) como herramienta de DRAWDOWN: el código de decisión del bot compuesto repetido en 35 monedas, 2022-01→2026-03, 15bps por unidad negociada — pérdida máxima menor en 34/35 monedas y 172/175 ventanas, y timing mejor que el aleatorio (p ajustado = 0,015 en las 15 pruebas del filtro). No es promesa de retorno: quedó detrás de mantener BTC.",
            best_when: "Quieres exposición a cripto, pero tu prioridad es evitar una caída del 70–90%, y \
                        aceptas perder buena parte de la subida a cambio.",
            avoid_when: "Un bull estable. Se aparta en cada oscilación y queda detrás de simplemente \
                         mantener, a veces por mucho.",
            in_regime: "En una tendencia bajista prolongada las cuatro señales pasan a efectivo. En la \
                        prueba de 2022–2026 la pérdida máxima de la moneda mediana fue 52% frente a 93% \
                        manteniendo.",
            out_of_regime: "En un bull fuerte pero inestable reduce y reconstruye la posición muchas \
                            veces, pagando comisiones y quedando detrás de mantener.",
            metrics: &[
                ("Probado en", "35 monedas · 5 ventanas cada una · 15bps por unidad negociada"),
                ("Pérdida máxima menor", "34/35 monedas; 172/175 ventanas"),
                ("Pérdida máxima mediana", "52% vs 93% manteniendo (incluye el bear de 2022)"),
                ("vs. comprar y mantener", "BTC −6,2%/año vs +15,9%/año manteniendo; NO supera mantener"),
                ("Tiempo invertido", "~26% en la moneda mediana"),
            ],
        },
        "breakout_composite" => Copy {
            name: "Ruptura (entra en el máximo de 20 días, sale en el mínimo de 10)",
            category: "Menor drawdown, participación en tendencia",
            summary: "Qué hace: compra cuando el precio cierra por encima del máximo de los últimos 20 \
                      días y vuelve a efectivo cuando cierra por debajo del mínimo de los últimos 10 \
                      días, con tamaño reducido cuando la volatilidad es alta. Qué intenta hacer: \
                      estar en el mercado en las grandes subidas y fuera en las caídas largas. En la \
                      repetición exacta en 35 monedas tuvo una pérdida máxima menor que mantener en \
                      las 35, neto de comisiones.",
            caveat: "No supera mantener una moneda que sube: en Bitcoin ganó 7,6% al año mientras \
                     mantener ganó 15,9% al año. Muchas rupturas fallan, así que espera varias \
                     pérdidas pequeñas entre las grandes ganancias.",
            validation: "Aprobado en la prueba de publicación (22/11/2026, ronda 2) como herramienta de DRAWDOWN: el código de decisión del bot compuesto (un miembro Donchian 480/240h) repetido en 35 monedas, 2022-01→2026-03, 15bps por unidad negociada — pérdida máxima menor en 35/35 monedas y 173/175 ventanas, y timing mejor que el aleatorio (p ajustado = 0,015 en las 15 pruebas del filtro). No es promesa de retorno: quedó detrás de mantener BTC.",
            best_when: "Mercados que hacen movimientos largos y claros, hacia arriba o hacia abajo, en \
                        vez de ir de lado.",
            avoid_when: "Un mercado lateral lleno de falsas rupturas. Cada una cuesta una ida y vuelta.",
            in_regime: "Sigue la ruptura hasta que el precio marca un mínimo de 10 días. En la prueba de \
                        2022–2026 la pérdida máxima de la moneda mediana fue 53% frente a 93% \
                        manteniendo.",
            out_of_regime: "En un rango compra cerca del techo de cada falsa ruptura y vende cerca del \
                            piso.",
            metrics: &[
                ("Probado en", "35 monedas · 5 ventanas cada una · 15bps por unidad negociada"),
                ("Pérdida máxima menor", "35/35 monedas; 173/175 ventanas"),
                ("Pérdida máxima mediana", "53% vs 93% manteniendo (incluye el bear de 2022)"),
                ("vs. comprar y mantener", "BTC +7,6%/año vs +15,9%/año manteniendo; NO supera mantener"),
                ("Tiempo invertido", "~23% en la moneda mediana"),
            ],
        },
        "bull_regime_composite" => Copy {
            name: "Solo en Bull (dentro solo en subidas confirmadas)",
            category: "Preservación de capital (menor drawdown)",
            summary: "Qué hace: mantiene la moneda solo mientras un detector de régimen dice que está \
                      en una tendencia alcista confirmada y estable, y se queda en efectivo el resto \
                      del tiempo, con tamaño reducido cuando la volatilidad es alta. Qué intenta \
                      hacer: evitar por completo los mercados bajistas y las oscilaciones violentas. \
                      En la repetición exacta en 35 monedas tuvo una pérdida máxima menor que \
                      mantener en las 35, neto de comisiones.",
            caveat: "Estuvo invertido solo cerca del 12% del tiempo y se pierde la mayor parte de cada \
                     subida: en Bitcoin ganó 1,4% al año mientras mantener ganó 15,9% al año. Su \
                     ventaja sobre el timing aleatorio fue la más estrecha entre los aprobados.",
            validation: "Aprobado en la prueba de publicación (22/11/2026, ronda 2) como herramienta de DRAWDOWN: el código de decisión del bot compuesto (un miembro de régimen alcista) repetido en 35 monedas, 2022-01→2026-03, 15bps por unidad negociada — pérdida máxima menor en 35/35 monedas y 175/175 ventanas, y timing mejor que el aleatorio (p ajustado = 0,081, el margen más estrecho entre los aprobados). No es promesa de retorno.",
            best_when: "La preservación de capital va primero y aceptas estar en efectivo la mayor \
                        parte del tiempo.",
            avoid_when: "Quieres aprovechar los mercados alcistas. El detector confirma la subida tarde y \
                         sale temprano.",
            in_regime: "Mantiene solo durante subidas estables confirmadas. En la prueba de 2022–2026 la \
                        pérdida máxima de la moneda mediana fue 45% frente a 93% manteniendo.",
            out_of_regime: "En subidas rápidas o recuperaciones suele seguir en efectivo.",
            metrics: &[
                ("Probado en", "35 monedas · 5 ventanas cada una · 15bps por unidad negociada"),
                ("Pérdida máxima menor", "35/35 monedas; 175/175 ventanas"),
                ("Pérdida máxima mediana", "45% vs 93% manteniendo (incluye el bear de 2022)"),
                ("vs. comprar y mantener", "BTC +1,4%/año vs +15,9%/año manteniendo; NO supera mantener"),
                ("Tiempo invertido", "~12% en la moneda mediana"),
            ],
        },
        _ => return None,
    })
}

// ── Library-level framing notes (translated bodies; en source = backend) ──────

const NOTE_SITUATIONAL_PT: &str = "O Drawdown Shield é uma ferramenta de risco situacional: pode reduzir perdas nas quedas e ficar bem atrás em uma alta. O assistente de IA pode explicar quando faz sentido, mas nenhuma política de troca automática passou por validação walk-forward. Defina seu objetivo de risco e teste em modo simulado antes de operar ao vivo.";

const NOTE_REGIME_PT: &str = "O classificador de regime pode atrasar e mudar tarde demais. Resultados de uma estratégia dentro de um regime não provam que a IA consiga reconhecê-lo a tempo após custos de troca. A seleção automática ainda é uma hipótese de pesquisa.";

const NOTE_SITUATIONAL_ES: &str = "Drawdown Shield es una herramienta de riesgo situacional: puede reducir pérdidas en caídas y quedar muy atrás en una subida. El asistente de IA puede explicar cuándo encaja, pero ninguna política de cambio automático superó la validación walk-forward. Define tu objetivo de riesgo y pruébalo en simulación antes de operar en vivo.";

const NOTE_REGIME_ES: &str = "El clasificador de régimen puede retrasarse y cambiar demasiado tarde. Los resultados de una estrategia dentro de un régimen no prueban que la IA pueda detectarlo a tiempo tras los costos de cambio. La selección automática sigue siendo una hipótesis de investigación.";
