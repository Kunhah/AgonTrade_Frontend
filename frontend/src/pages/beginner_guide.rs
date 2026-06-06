#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::beginner_explain::BeginnerCallout;
use crate::components::metrics_glossary::{GlossaryButton, MetricsGlossaryModal};
use crate::i18n::Language;
use crate::seo::{apply_seo, beginner_guide_seo};

fn beginner_guide_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "eyebrow" => "Beginner guide",
            "h1" => "Find a copy-trade bot in 1 minute",
            "subtitle" => "Answer 4 questions and we'll suggest a leader to copy. Nothing is committed until you confirm on the next page.",
            "callout.title" => "How copy trading works",
            "callout.body" => "You connect your exchange account, pick a leader, and set how much to allocate. The bot mirrors their trades into your account proportionally. You can pause or unfollow anytime — funds stay in your exchange.",
            "q1.title" => "1 of 4 — How would a 20% temporary loss feel?",
            "q1.hint" => "This is your risk tolerance. There are no wrong answers.",
            "q1.opt1" => "I'd panic / sell everything",
            "q1.opt2" => "Uncomfortable but I'd hold",
            "q1.opt3" => "Fine — drawdowns are part of trading",
            "q2.title" => "2 of 4 — What are you here for?",
            "q2.hint" => "Different goals point to very different strategies.",
            "q2.opt1" => "Steady yield on idle capital",
            "q2.opt2" => "Growth — beat market returns",
            "q2.opt3" => "Mostly to learn how this works",
            "q3.title" => "3 of 4 — How long do you plan to keep funds copying?",
            "q3.hint" => "Short horizons need lower-volatility strategies.",
            "q3.opt1" => "Weeks — I want to test it out",
            "q3.opt2" => "A few months",
            "q3.opt3" => "Long term (6+ months)",
            "q4.title" => "4 of 4 — How much capital are you starting with?",
            "q4.hint" => "We use this to suggest a sensible allocation, not to gate features.",
            "q4.opt1" => "Under $250",
            "q4.opt2" => "$250 – $2,000",
            "q4.opt3" => "Over $2,000",
            "nav.back" => "Back",
            "nav.next" => "Next",
            "nav.see" => "See my recommendation",
            "footer.skip" => "Want to skip the quiz? ",
            "footer.presets" => "Browse all presets",
            "footer.api" => "How to connect your exchange (API setup)",
            "footer.backtest" => "Try a backtest first",
            "rec.match" => "Your match:",
            "rec.alloc_label" => "Suggested allocation",
            "rec.alloc_note" => "Based on your stated capital and risk. You can change this on the follow screen.",
            "rec.go_follow" => "Go follow",
            "rec.api_first" => "Set up exchange API first",
            "rec.aggressive.style" => "Multi-pair swing",
            "rec.aggressive.why" => "You're comfortable with bigger swings and aiming for growth — momentum strategies can outperform but expect 15%+ drawdowns.",
            "rec.aggressive.risk" => "Medium-high risk",
            "rec.conservative.style" => "Funding-rate arbitrage",
            "rec.conservative.why" => "You prefer steady, low-volatility returns. Delta-neutral strategies aim for small consistent gains rather than big swings.",
            "rec.conservative.risk" => "Low risk",
            "rec.balanced.style" => "BTC/ETH trend follow",
            "rec.balanced.why" => "A balanced trend follower on majors — gives you exposure to crypto upside while keeping drawdowns moderate.",
            "rec.balanced.risk" => "Medium risk",
            _ => key,
        },
        Language::PtBr => match key {
            "eyebrow" => "Guia para iniciantes",
            "h1" => "Encontre um bot de copy trade em 1 minuto",
            "subtitle" => "Responda 4 perguntas e sugerimos um líder para copiar. Nada é confirmado até você aprovar na próxima página.",
            "callout.title" => "Como funciona o copy trading",
            "callout.body" => "Você conecta sua conta na corretora, escolhe um líder e define quanto alocar. O bot espelha as operações dele na sua conta de forma proporcional. Você pode pausar ou deixar de seguir quando quiser — os fundos permanecem na sua corretora.",
            "q1.title" => "1 de 4 — Como você se sentiria com uma perda temporária de 20%?",
            "q1.hint" => "Isso é a sua tolerância a risco. Não há respostas erradas.",
            "q1.opt1" => "Entraria em pânico / venderia tudo",
            "q1.opt2" => "Desconfortável, mas seguraria a posição",
            "q1.opt3" => "Tranquilo — quedas fazem parte do trading",
            "q2.title" => "2 de 4 — O que você busca aqui?",
            "q2.hint" => "Objetivos diferentes levam a estratégias bem diferentes.",
            "q2.opt1" => "Rendimento estável sobre capital parado",
            "q2.opt2" => "Crescimento — superar o mercado",
            "q2.opt3" => "Principalmente aprender como isso funciona",
            "q3.title" => "3 de 4 — Por quanto tempo pretende manter os fundos copiando?",
            "q3.hint" => "Horizontes curtos pedem estratégias de menor volatilidade.",
            "q3.opt1" => "Semanas — quero testar",
            "q3.opt2" => "Alguns meses",
            "q3.opt3" => "Longo prazo (6+ meses)",
            "q4.title" => "4 de 4 — Com quanto capital você está começando?",
            "q4.hint" => "Usamos isso para sugerir uma alocação sensata, não para limitar recursos.",
            "q4.opt1" => "Menos de US$ 250",
            "q4.opt2" => "US$ 250 – US$ 2.000",
            "q4.opt3" => "Mais de US$ 2.000",
            "nav.back" => "Voltar",
            "nav.next" => "Próximo",
            "nav.see" => "Ver minha recomendação",
            "footer.skip" => "Quer pular o quiz? ",
            "footer.presets" => "Ver todos os presets",
            "footer.api" => "Como conectar sua corretora (configuração da API)",
            "footer.backtest" => "Faça um backtest primeiro",
            "rec.match" => "Seu match:",
            "rec.alloc_label" => "Alocação sugerida",
            "rec.alloc_note" => "Com base no capital e no risco que você informou. Você pode alterar isso na tela de seguir.",
            "rec.go_follow" => "Seguir",
            "rec.api_first" => "Configurar a API da corretora primeiro",
            "rec.aggressive.style" => "Swing em múltiplos pares",
            "rec.aggressive.why" => "Você lida bem com oscilações maiores e busca crescimento — estratégias de momentum podem render mais, mas espere quedas de 15%+.",
            "rec.aggressive.risk" => "Risco médio-alto",
            "rec.conservative.style" => "Arbitragem de funding rate",
            "rec.conservative.why" => "Você prefere retornos estáveis e de baixa volatilidade. Estratégias delta-neutras buscam ganhos pequenos e consistentes, em vez de grandes oscilações.",
            "rec.conservative.risk" => "Risco baixo",
            "rec.balanced.style" => "Seguidor de tendência BTC/ETH",
            "rec.balanced.why" => "Um seguidor de tendência equilibrado nas principais moedas — dá exposição à alta do cripto mantendo as quedas moderadas.",
            "rec.balanced.risk" => "Risco médio",
            _ => beginner_guide_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "eyebrow" => "Guía para principiantes",
            "h1" => "Encuentra un bot de copy trade en 1 minuto",
            "subtitle" => "Responde 4 preguntas y te sugeriremos un líder para copiar. Nada se confirma hasta que lo apruebes en la página siguiente.",
            "callout.title" => "Cómo funciona el copy trading",
            "callout.body" => "Conectas tu cuenta del exchange, eliges un líder y defines cuánto asignar. El bot replica sus operaciones en tu cuenta de forma proporcional. Puedes pausar o dejar de seguir cuando quieras — los fondos permanecen en tu exchange.",
            "q1.title" => "1 de 4 — ¿Cómo te sentirías con una pérdida temporal del 20%?",
            "q1.hint" => "Esta es tu tolerancia al riesgo. No hay respuestas incorrectas.",
            "q1.opt1" => "Entraría en pánico / vendería todo",
            "q1.opt2" => "Incómodo, pero mantendría la posición",
            "q1.opt3" => "Tranquilo — las caídas son parte del trading",
            "q2.title" => "2 de 4 — ¿Para qué estás aquí?",
            "q2.hint" => "Objetivos distintos llevan a estrategias muy diferentes.",
            "q2.opt1" => "Rendimiento estable sobre capital inactivo",
            "q2.opt2" => "Crecimiento — superar al mercado",
            "q2.opt3" => "Sobre todo aprender cómo funciona esto",
            "q3.title" => "3 de 4 — ¿Cuánto tiempo planeas mantener los fondos copiando?",
            "q3.hint" => "Los horizontes cortos requieren estrategias de menor volatilidad.",
            "q3.opt1" => "Semanas — quiero probarlo",
            "q3.opt2" => "Unos meses",
            "q3.opt3" => "Largo plazo (6+ meses)",
            "q4.title" => "4 de 4 — ¿Con cuánto capital estás empezando?",
            "q4.hint" => "Usamos esto para sugerir una asignación sensata, no para limitar funciones.",
            "q4.opt1" => "Menos de $250",
            "q4.opt2" => "$250 – $2,000",
            "q4.opt3" => "Más de $2,000",
            "nav.back" => "Atrás",
            "nav.next" => "Siguiente",
            "nav.see" => "Ver mi recomendación",
            "footer.skip" => "¿Quieres saltarte el quiz? ",
            "footer.presets" => "Ver todos los presets",
            "footer.api" => "Cómo conectar tu exchange (configuración de la API)",
            "footer.backtest" => "Prueba un backtest primero",
            "rec.match" => "Tu match:",
            "rec.alloc_label" => "Asignación sugerida",
            "rec.alloc_note" => "Según el capital y el riesgo que indicaste. Puedes cambiarlo en la pantalla de seguir.",
            "rec.go_follow" => "Seguir a",
            "rec.api_first" => "Configurar primero la API del exchange",
            "rec.aggressive.style" => "Swing en múltiples pares",
            "rec.aggressive.why" => "Te sientes cómodo con oscilaciones mayores y buscas crecimiento — las estrategias de momentum pueden rendir más, pero espera caídas del 15%+.",
            "rec.aggressive.risk" => "Riesgo medio-alto",
            "rec.conservative.style" => "Arbitraje de funding rate",
            "rec.conservative.why" => "Prefieres retornos estables y de baja volatilidad. Las estrategias delta-neutrales buscan ganancias pequeñas y consistentes, en lugar de grandes oscilaciones.",
            "rec.conservative.risk" => "Riesgo bajo",
            "rec.balanced.style" => "Seguidor de tendencia BTC/ETH",
            "rec.balanced.why" => "Un seguidor de tendencia equilibrado en las principales monedas — te da exposición a la subida del cripto manteniendo las caídas moderadas.",
            "rec.balanced.risk" => "Riesgo medio",
            _ => beginner_guide_text(Language::EnUs, key),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RiskAns {
    None,
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GoalAns {
    None,
    Yield,
    Growth,
    Learn,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HorizonAns {
    None,
    Short,
    Medium,
    Long,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CapitalAns {
    None,
    Small,
    Mid,
    Large,
}

#[derive(Clone, Copy, PartialEq)]
struct Recommendation {
    handle: &'static str,
    style_key: &'static str,
    why_key: &'static str,
    suggested_alloc_usd: u32,
    risk_key: &'static str,
}

fn recommend(risk: RiskAns, goal: GoalAns, horizon: HorizonAns, capital: CapitalAns) -> Recommendation {
    let aggressive = matches!(risk, RiskAns::High)
        || matches!(goal, GoalAns::Growth) && matches!(horizon, HorizonAns::Long);
    let conservative = matches!(risk, RiskAns::Low)
        || matches!(goal, GoalAns::Yield)
        || matches!(horizon, HorizonAns::Short);

    let alloc = match capital {
        CapitalAns::Small => 100,
        CapitalAns::Mid => 500,
        CapitalAns::Large => 2500,
        CapitalAns::None => 250,
    };

    if aggressive && !conservative {
        Recommendation {
            handle: "@momentum_lab",
            style_key: "rec.aggressive.style",
            why_key: "rec.aggressive.why",
            suggested_alloc_usd: alloc / 2,
            risk_key: "rec.aggressive.risk",
        }
    } else if conservative {
        Recommendation {
            handle: "@delta_neutral",
            style_key: "rec.conservative.style",
            why_key: "rec.conservative.why",
            suggested_alloc_usd: alloc,
            risk_key: "rec.conservative.risk",
        }
    } else {
        Recommendation {
            handle: "@trend_machine",
            style_key: "rec.balanced.style",
            why_key: "rec.balanced.why",
            suggested_alloc_usd: alloc * 3 / 4,
            risk_key: "rec.balanced.risk",
        }
    }
}

#[component]
pub fn BeginnerGuidePage(lang: Language) -> Element {
    let language = lang;
    let seo_content = beginner_guide_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut step = use_signal(|| 1usize);
    let mut risk = use_signal(|| RiskAns::None);
    let mut goal = use_signal(|| GoalAns::None);
    let mut horizon = use_signal(|| HorizonAns::None);
    let mut capital = use_signal(|| CapitalAns::None);
    let mut glossary_open = use_signal(|| false);

    let current = *step.read();
    let r = *risk.read();
    let g = *goal.read();
    let h = *horizon.read();
    let c = *capital.read();

    let can_advance = match current {
        1 => r != RiskAns::None,
        2 => g != GoalAns::None,
        3 => h != HorizonAns::None,
        4 => c != CapitalAns::None,
        _ => true,
    };

    rsx! {
        main { style: "max-width: 880px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            MetricsGlossaryModal { open: glossary_open }

            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 1rem; flex-wrap: wrap;",
                div {
                    span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0,182,133,0.45); color: #9ef8c7; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                        { beginner_guide_text(language, "eyebrow") }
                    }
                    h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", { beginner_guide_text(language, "h1") } }
                    p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;",
                        { beginner_guide_text(language, "subtitle") }
                    }
                }
                GlossaryButton { open: glossary_open }
            }

            BeginnerCallout {
                title: beginner_guide_text(language, "callout.title").to_string(),
                body: beginner_guide_text(language, "callout.body").to_string(),
            }

            div { style: "display: flex; gap: 0.4rem; margin: 1.25rem 0;",
                for i in 1..=5 {
                    div { style: format!("flex: 1; height: 6px; border-radius: 999px; background: {};", if i <= current { "#00b685" } else { "rgba(148,163,184,0.25)" }) }
                }
            }

            div { style: "padding: 1.25rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
                if current == 1 {
                    QuestionBlock {
                        title: beginner_guide_text(language, "q1.title").to_string(),
                        hint: beginner_guide_text(language, "q1.hint").to_string(),
                        options: vec![
                            (beginner_guide_text(language, "q1.opt1").to_string(), r == RiskAns::Low),
                            (beginner_guide_text(language, "q1.opt2").to_string(), r == RiskAns::Medium),
                            (beginner_guide_text(language, "q1.opt3").to_string(), r == RiskAns::High),
                        ],
                        on_pick: move |idx: usize| {
                            risk.set(match idx { 0 => RiskAns::Low, 1 => RiskAns::Medium, _ => RiskAns::High });
                        }
                    }
                } else if current == 2 {
                    QuestionBlock {
                        title: beginner_guide_text(language, "q2.title").to_string(),
                        hint: beginner_guide_text(language, "q2.hint").to_string(),
                        options: vec![
                            (beginner_guide_text(language, "q2.opt1").to_string(), g == GoalAns::Yield),
                            (beginner_guide_text(language, "q2.opt2").to_string(), g == GoalAns::Growth),
                            (beginner_guide_text(language, "q2.opt3").to_string(), g == GoalAns::Learn),
                        ],
                        on_pick: move |idx: usize| {
                            goal.set(match idx { 0 => GoalAns::Yield, 1 => GoalAns::Growth, _ => GoalAns::Learn });
                        }
                    }
                } else if current == 3 {
                    QuestionBlock {
                        title: beginner_guide_text(language, "q3.title").to_string(),
                        hint: beginner_guide_text(language, "q3.hint").to_string(),
                        options: vec![
                            (beginner_guide_text(language, "q3.opt1").to_string(), h == HorizonAns::Short),
                            (beginner_guide_text(language, "q3.opt2").to_string(), h == HorizonAns::Medium),
                            (beginner_guide_text(language, "q3.opt3").to_string(), h == HorizonAns::Long),
                        ],
                        on_pick: move |idx: usize| {
                            horizon.set(match idx { 0 => HorizonAns::Short, 1 => HorizonAns::Medium, _ => HorizonAns::Long });
                        }
                    }
                } else if current == 4 {
                    QuestionBlock {
                        title: beginner_guide_text(language, "q4.title").to_string(),
                        hint: beginner_guide_text(language, "q4.hint").to_string(),
                        options: vec![
                            (beginner_guide_text(language, "q4.opt1").to_string(), c == CapitalAns::Small),
                            (beginner_guide_text(language, "q4.opt2").to_string(), c == CapitalAns::Mid),
                            (beginner_guide_text(language, "q4.opt3").to_string(), c == CapitalAns::Large),
                        ],
                        on_pick: move |idx: usize| {
                            capital.set(match idx { 0 => CapitalAns::Small, 1 => CapitalAns::Mid, _ => CapitalAns::Large });
                        }
                    }
                } else {
                    RecommendationBlock {
                        rec: recommend(r, g, h, c),
                        lang,
                    }
                }

                if current <= 4 {
                    div { style: "display: flex; justify-content: space-between; margin-top: 1rem; gap: 0.5rem;",
                        button {
                            r#type: "button",
                            disabled: current == 1,
                            style: format!("appearance: none; cursor: {}; padding: 0.55rem 1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4); opacity: {};", if current == 1 { "not-allowed" } else { "pointer" }, if current == 1 { "0.4" } else { "1" }),
                            onclick: move |_| {
                                let cur = *step.read();
                                if cur > 1 { step.set(cur - 1); }
                            },
                            { beginner_guide_text(language, "nav.back") }
                        }
                        button {
                            r#type: "button",
                            disabled: !can_advance,
                            style: format!("appearance: none; cursor: {}; padding: 0.55rem 1.1rem; border-radius: 8px; background: {}; color: #02110b; font-weight: 700; border: none; opacity: {};", if can_advance { "pointer" } else { "not-allowed" }, if can_advance { "#00b685" } else { "rgba(0,182,133,0.4)" }, if can_advance { "1" } else { "0.6" }),
                            onclick: move |_| {
                                if can_advance { let cur = *step.read(); step.set(cur + 1); }
                            },
                            { if current == 4 { beginner_guide_text(language, "nav.see") } else { beginner_guide_text(language, "nav.next") } }
                        }
                    }
                }
            }

            div { style: "margin-top: 1.5rem; padding: 1rem; border: 1px dashed rgba(148,163,184,0.25); border-radius: 12px; color: var(--text-muted); font-size: 0.85rem; line-height: 1.55;",
                { beginner_guide_text(language, "footer.skip") }
                a { href: format!("/{}/trading-presets", language.as_path()), style: "color: #9ef8c7;", { beginner_guide_text(language, "footer.presets") } }
                " · "
                // Language-prefixed path so users land on the live route directly
                // instead of going through the auto-redirect (which intermittently
                // bounced to the homepage).
                a { href: format!("/{}/broker-api-guide", language.as_path()), style: "color: #9ef8c7;", { beginner_guide_text(language, "footer.api") } }
                " · "
                a { href: format!("/{}/backtest", language.as_path()), style: "color: #9ef8c7;", { beginner_guide_text(language, "footer.backtest") } }
            }
        }
    }
}

#[component]
fn QuestionBlock(title: String, hint: String, options: Vec<(String, bool)>, on_pick: EventHandler<usize>) -> Element {
    rsx! {
        h2 { style: "margin: 0 0 0.25rem; font-size: 1.15rem;", "{title}" }
        p { style: "margin: 0 0 1rem; color: var(--text-muted); font-size: 0.88rem;", "{hint}" }
        div { style: "display: flex; flex-direction: column; gap: 0.5rem;",
            for (idx, (label, is_active)) in options.into_iter().enumerate() {
                {
                    let bg = if is_active { "rgba(0,182,133,0.18)" } else { "rgba(15,23,42,0.6)" };
                    let border = if is_active { "#00b685" } else { "rgba(148,163,184,0.25)" };
                    rsx! {
                        button {
                            r#type: "button",
                            style: "text-align: left; appearance: none; cursor: pointer; padding: 0.7rem 0.9rem; border-radius: 10px; background: {bg}; border: 1px solid {border}; color: var(--text-primary); font-size: 0.92rem;",
                            onclick: move |_| on_pick.call(idx),
                            "{label}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn RecommendationBlock(rec: Recommendation, lang: Language) -> Element {
    let copy_href = format!("/{}/trading-presets", lang.as_path());
    let api_guide_href = format!("/{}/broker-api-guide", lang.as_path());
    let style = beginner_guide_text(lang, rec.style_key);
    let why = beginner_guide_text(lang, rec.why_key);
    let risk_label = beginner_guide_text(lang, rec.risk_key);
    let match_label = beginner_guide_text(lang, "rec.match");
    let go_follow = beginner_guide_text(lang, "rec.go_follow");
    rsx! {
        div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
            h2 { style: "margin: 0; font-size: 1.25rem; color: #9ef8c7;", "{match_label} {rec.handle}" }
            span { style: "padding: 0.2rem 0.65rem; border-radius: 999px; border: 1px solid rgba(148,163,184,0.35); color: var(--text-muted); font-size: 0.78rem;",
                "{risk_label}"
            }
        }
        p { style: "margin: 0.5rem 0 1rem; color: var(--text-secondary); font-size: 0.95rem; line-height: 1.55;",
            "{style}. {why}"
        }
        div { style: "padding: 0.85rem 1rem; border-radius: 10px; background: rgba(0,182,133,0.08); border: 1px solid rgba(0,182,133,0.30); margin-bottom: 1rem;",
            div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em;", { beginner_guide_text(lang, "rec.alloc_label") } }
            div { style: "font-size: 1.4rem; font-weight: 700; color: #9ef8c7;", "${rec.suggested_alloc_usd} USD" }
            p { style: "margin: 0.35rem 0 0; font-size: 0.82rem; color: var(--text-muted); line-height: 1.5;",
                { beginner_guide_text(lang, "rec.alloc_note") }
            }
        }
        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
            a { href: "{copy_href}", style: "padding: 0.6rem 1.1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; text-decoration: none;",
                "{go_follow} {rec.handle} →"
            }
            // Language-prefixed path so the API tutorial loads directly without
            // hitting the auto-redirect.
            a { href: "{api_guide_href}", style: "padding: 0.6rem 1.1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4); text-decoration: none;",
                { beginner_guide_text(lang, "rec.api_first") }
            }
        }
    }
}
