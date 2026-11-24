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
            "h1" => "Find your strategy in 1 minute",
            "subtitle" => "Answer 4 questions to see which built-in risk profile fits your risk tolerance and capital, and how to run it. None of them is a promise of returns.",
            "callout.title" => "How these strategies work",
            "callout.body" => "These are built-in strategies you run on your own exchange account with a trade-only key (withdrawals disabled). They're risk-managed — built to lose less in bad markets — not get-rich schemes: we don't promise returns, and none beats simply holding through a sustained bull market. You can stop anytime; funds stay in your exchange.",
            "q1.title" => "1 of 4 — How would a 20% temporary loss feel?",
            "q1.hint" => "This is your risk tolerance. There are no wrong answers.",
            "q1.opt1" => "I'd panic / sell everything",
            "q1.opt2" => "Uncomfortable but I'd hold",
            "q1.opt3" => "Fine — drawdowns are part of trading",
            "q2.title" => "2 of 4 — What are you here for?",
            "q2.hint" => "Different goals point to very different strategies.",
            "q2.opt1" => "Lower-volatility strategies for idle capital",
            "q2.opt2" => "Growth — higher-volatility strategies",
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
            "rec.alloc_note" => "Based on your stated capital and risk. Start smaller while you're in paper mode.",
            "rec.use_strategy" => "Use this strategy →",
            "rec.api_first" => "Set up exchange API first",
            "rec.howto.title" => "How to run it",
            "rec.howto.s1" => "Connect a trade-only API key (withdrawals disabled) — see the exchange setup guide below.",
            "rec.howto.s2" => "Click \"Use this strategy\" — it opens the bot builder with this strategy pre-filled.",
            "rec.howto.s3" => "Choose your market (e.g. BTCUSDT) and start in paper mode to watch how it behaves first — no real capital is at risk while in paper mode.",
            "rec.howto.s4" => "When you're comfortable, turn off paper mode and start with a small allocation.",
            "rec.aggressive.style" => "Balanced Shield (stay mostly invested)",
            "rec.aggressive.why" => "You're comfortable with swings and aiming for growth. Honest answer first: no strategy we tested beat simply holding. If you still want a safety net, this one stays fully invested while the price is above its long-term trend and drops to half when it falls below, so you keep most of the upside and soften the worst crashes.",
            "rec.aggressive.risk" => "Higher participation",
            "rec.conservative.style" => "Drawdown Shield (capital preservation)",
            "rec.conservative.why" => "You want to protect capital. This holds the coin while it's above its long-term trend and moves entirely to cash when it falls below. In our tests it had a smaller worst loss than holding on 30 of 35 coins, but it earned less than holding Bitcoin. Best when you'd rather miss some upside than take a big loss.",
            "rec.conservative.risk" => "Lowest drawdown",
            "rec.balanced.style" => "Balanced Shield (keep the upside, trim the crashes)",
            "rec.balanced.why" => "A middle ground. It stays fully invested above the long-term trend and half-invested below it. In our tests it had a smaller worst loss than holding on 32 of 35 coins. It doesn't beat holding on return; it makes the crashes shallower.",
            "rec.balanced.risk" => "Drawdown-managed",
            _ => key,
        },
        Language::PtBr => match key {
            "eyebrow" => "Guia para iniciantes",
            "h1" => "Encontre sua estratégia em 1 minuto",
            "subtitle" => "Responda 4 perguntas para ver qual perfil de risco integrado combina com sua tolerância a risco e seu capital, e como usá-lo. Nenhum deles é promessa de retorno.",
            "callout.title" => "Como essas estratégias funcionam",
            "callout.body" => "São estratégias integradas que você roda na sua própria conta da corretora com uma chave só de trade (saques desativados). Têm risco gerenciado — feitas para perder menos em mercados ruins — não são esquemas de enriquecer: não prometemos retornos, e nenhuma supera simplesmente segurar o ativo num bull market sustentado. Você pode parar a qualquer momento; os fundos ficam na sua corretora.",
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
            "rec.alloc_note" => "Com base no capital e no risco que você informou. Comece menor enquanto estiver no modo simulação.",
            "rec.use_strategy" => "Usar esta estratégia →",
            "rec.api_first" => "Configurar a API da corretora primeiro",
            "rec.howto.title" => "Como usar",
            "rec.howto.s1" => "Conecte uma chave de API só de trade (saques desativados) — veja o guia de configuração abaixo.",
            "rec.howto.s2" => "Clique em \"Usar esta estratégia\" — abre o construtor de bots já preenchido com ela.",
            "rec.howto.s3" => "Escolha seu mercado (ex.: BTCUSDT) e comece no modo simulação para acompanhar sem risco antes.",
            "rec.howto.s4" => "Quando estiver confortável, desative o modo simulação e comece com uma alocação pequena.",
            "rec.aggressive.style" => "Escudo Equilibrado (fica majoritariamente investido)",
            "rec.aggressive.why" => "Você lida bem com oscilações e busca crescimento. Resposta honesta primeiro: nenhuma estratégia que testamos superou simplesmente segurar. Se ainda quiser uma rede de proteção, esta fica totalmente investida enquanto o preço está acima da tendência de longo prazo e cai para metade quando ele fica abaixo, mantendo a maior parte da alta e suavizando os piores crashes.",
            "rec.aggressive.risk" => "Maior participação",
            "rec.conservative.style" => "Escudo de Drawdown (preservação de capital)",
            "rec.conservative.why" => "Você quer proteger o capital. Esta segura a moeda enquanto ela está acima da tendência de longo prazo e vai toda para caixa quando cai abaixo. Nos nossos testes teve perda máxima menor que segurar em 30 de 35 moedas, mas rendeu menos que segurar Bitcoin. Ideal quando você prefere perder parte da alta a tomar uma grande perda.",
            "rec.conservative.risk" => "Menor drawdown",
            "rec.balanced.style" => "Escudo Equilibrado (mantém a alta, apara os crashes)",
            "rec.balanced.why" => "Um meio-termo. Fica totalmente investida acima da tendência de longo prazo e meio investida abaixo dela. Nos nossos testes teve perda máxima menor que segurar em 32 de 35 moedas. Não supera segurar em retorno; deixa os crashes mais rasos.",
            "rec.balanced.risk" => "Drawdown gerenciado",
            _ => beginner_guide_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "eyebrow" => "Guía para principiantes",
            "h1" => "Encuentra tu estrategia en 1 minuto",
            "subtitle" => "Responde 4 preguntas para ver qué perfil de riesgo integrado encaja con tu tolerancia al riesgo y tu capital, y cómo usarlo. Ninguno es una promesa de rendimiento.",
            "callout.title" => "Cómo funcionan estas estrategias",
            "callout.body" => "Son estrategias integradas que ejecutas en tu propia cuenta del exchange con una clave solo de trading (retiros desactivados). Tienen riesgo gestionado — hechas para perder menos en mercados malos — no son esquemas para hacerse rico: no prometemos retornos, y ninguna supera simplemente mantener el activo en un bull market sostenido. Puedes detenerte cuando quieras; los fondos permanecen en tu exchange.",
            "q1.title" => "1 de 4 — ¿Cómo te sentirías con una pérdida temporal del 20%?",
            "q1.hint" => "Esta es tu tolerancia al riesgo. No hay respuestas incorrectas.",
            "q1.opt1" => "Entraría en pánico / vendería todo",
            "q1.opt2" => "Incómodo, pero mantendría la posición",
            "q1.opt3" => "Tranquilo — las caídas son parte del trading",
            "q2.title" => "2 de 4 — ¿Para qué estás aquí?",
            "q2.hint" => "Objetivos distintos llevan a estrategias muy diferentes.",
            "q2.opt1" => "Estrategias de menor volatilidad para capital inactivo",
            "q2.opt2" => "Crecimiento — estrategias de mayor volatilidad",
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
            "rec.alloc_note" => "Según el capital y el riesgo que indicaste. Empieza con menos mientras estés en modo simulación.",
            "rec.use_strategy" => "Usar esta estrategia →",
            "rec.api_first" => "Configurar primero la API del exchange",
            "rec.howto.title" => "Cómo usarla",
            "rec.howto.s1" => "Conecta una clave de API solo de trading (retiros desactivados) — mira la guía de configuración abajo.",
            "rec.howto.s2" => "Pulsa \"Usar esta estrategia\" — abre el constructor de bots ya rellenado con ella.",
            "rec.howto.s3" => "Elige tu mercado (p. ej. BTCUSDT) y empieza en modo simulación para observar cómo se comporta primero — en modo simulación no hay capital real en riesgo.",
            "rec.howto.s4" => "Cuando te sientas cómodo, desactiva el modo simulación y empieza con una asignación pequeña.",
            "rec.aggressive.style" => "Escudo Equilibrado (sigue mayormente invertido)",
            "rec.aggressive.why" => "Te sientes cómodo con las oscilaciones y buscas crecimiento. Primero la respuesta honesta: ninguna estrategia que probamos superó a simplemente mantener. Si aun así quieres una red de seguridad, esta se queda totalmente invertida mientras el precio está por encima de su tendencia de largo plazo y baja a la mitad cuando cae por debajo, así conservas la mayor parte de la subida y suavizas los peores desplomes.",
            "rec.aggressive.risk" => "Mayor participación",
            "rec.conservative.style" => "Escudo de Drawdown (preservación de capital)",
            "rec.conservative.why" => "Quieres proteger el capital. Esta mantiene la moneda mientras está por encima de su tendencia de largo plazo y pasa toda a efectivo cuando cae por debajo. En nuestras pruebas tuvo una pérdida máxima menor que mantener en 30 de 35 monedas, pero rindió menos que mantener Bitcoin. Ideal cuando prefieres perderte algo de subida antes que asumir una gran pérdida.",
            "rec.conservative.risk" => "Menor drawdown",
            "rec.balanced.style" => "Escudo Equilibrado (conserva la subida, recorta los desplomes)",
            "rec.balanced.why" => "Un punto intermedio. Se queda totalmente invertida por encima de la tendencia de largo plazo y medio invertida por debajo. En nuestras pruebas tuvo una pérdida máxima menor que mantener en 32 de 35 monedas. No supera a mantener en retorno; hace los desplomes menos profundos.",
            "rec.balanced.risk" => "Drawdown gestionado",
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
    /// Validated strategy-library template id (see src/strategy_library.rs).
    /// Drives the "Use this strategy" deep link → /dashboard?strategy=<id>.
    strategy_id: &'static str,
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
        // Growth-leaning. Only gate-validated templates are recommended
        // (strategy_library::publicly_validated): the Balanced Shield stays
        // fully invested above trend and half-invested below it.
        Recommendation {
            strategy_id: "balanced_shield",
            style_key: "rec.aggressive.style",
            why_key: "rec.aggressive.why",
            suggested_alloc_usd: alloc / 2,
            risk_key: "rec.aggressive.risk",
        }
    } else if conservative {
        // Capital preservation: all cash below the long-term trend.
        Recommendation {
            strategy_id: "drawdown_shield",
            style_key: "rec.conservative.style",
            why_key: "rec.conservative.why",
            suggested_alloc_usd: alloc,
            risk_key: "rec.conservative.risk",
        }
    } else {
        // Middle ground: same Balanced Shield, larger suggested allocation.
        Recommendation {
            strategy_id: "balanced_shield",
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

    rsx! {
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { style: "max-width: 880px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            BeginnerQuizPanel { lang: language }
        }
    }
}

/// The interactive quiz on its own — state + questions + recommendation, with no
/// page chrome (no <main>, no SEO). Reusable inline, e.g. the dashboard
/// "Strategies" tab, as well as inside the standalone /beginner-guide page.
#[component]
pub fn BeginnerQuizPanel(lang: Language) -> Element {
    let language = lang;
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
            MetricsGlossaryModal { lang: language, open: glossary_open }

            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 1rem; flex-wrap: wrap;",
                div {
                    span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0, 178, 252, 0.315); color: #a6e1ff; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                        { beginner_guide_text(language, "eyebrow") }
                    }
                    h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", { beginner_guide_text(language, "h1") } }
                    p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;",
                        { beginner_guide_text(language, "subtitle") }
                    }
                }
                GlossaryButton { lang: language, open: glossary_open }
            }

            BeginnerCallout {
                title: beginner_guide_text(language, "callout.title").to_string(),
                body: beginner_guide_text(language, "callout.body").to_string(),
            }

            div { style: "display: flex; gap: 0.4rem; margin: 1.25rem 0;",
                for i in 1..=5 {
                    div { style: format!("flex: 1; height: 6px; border-radius: 999px; background: {};", if i <= current { "#00b2fc" } else { "rgba(148,163,184,0.25)" }) }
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
                            style: format!("appearance: none; cursor: {}; padding: 0.55rem 1.1rem; border-radius: 8px; background: {}; color: #02110b; font-weight: 700; border: none; opacity: {};", if can_advance { "pointer" } else { "not-allowed" }, if can_advance { "#00b2fc" } else { "rgba(0, 178, 252, 0.28)" }, if can_advance { "1" } else { "0.6" }),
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
                a { href: format!("/{}/trading-presets", language.as_path()), style: "color: #a6e1ff;", { beginner_guide_text(language, "footer.presets") } }
                " · "
                // Language-prefixed path so users land on the live route directly
                // instead of going through the auto-redirect (which intermittently
                // bounced to the homepage).
                a { href: format!("/{}/broker-api-guide", language.as_path()), style: "color: #a6e1ff;", { beginner_guide_text(language, "footer.api") } }
                " · "
                a { href: format!("/{}/backtest", language.as_path()), style: "color: #a6e1ff;", { beginner_guide_text(language, "footer.backtest") } }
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
                    let bg = if is_active { "rgba(0, 178, 252, 0.126)" } else { "rgba(15,23,42,0.6)" };
                    let border = if is_active { "#00b2fc" } else { "rgba(148,163,184,0.25)" };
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
    // Deep link into the bot builder with this validated strategy pre-applied.
    // The builder reads `?strategy=<id>` and fills the form (see bot_form.rs).
    let use_href = format!("/dashboard?strategy={}", rec.strategy_id);
    let api_guide_href = format!("/{}/broker-api-guide", lang.as_path());
    let style = beginner_guide_text(lang, rec.style_key);
    let why = beginner_guide_text(lang, rec.why_key);
    let risk_label = beginner_guide_text(lang, rec.risk_key);
    let match_label = beginner_guide_text(lang, "rec.match");
    let steps = [
        beginner_guide_text(lang, "rec.howto.s1"),
        beginner_guide_text(lang, "rec.howto.s2"),
        beginner_guide_text(lang, "rec.howto.s3"),
        beginner_guide_text(lang, "rec.howto.s4"),
    ];
    rsx! {
        div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
            h2 { style: "margin: 0; font-size: 1.25rem; color: #a6e1ff;", "{match_label} {style}" }
            span { style: "padding: 0.2rem 0.65rem; border-radius: 999px; border: 1px solid rgba(148,163,184,0.35); color: var(--text-muted); font-size: 0.78rem;",
                "{risk_label}"
            }
        }
        p { style: "margin: 0.5rem 0 1rem; color: var(--text-secondary); font-size: 0.95rem; line-height: 1.55;",
            "{why}"
        }
        div { style: "padding: 0.85rem 1rem; border-radius: 10px; background: rgba(0, 178, 252, 0.056); border: 1px solid rgba(0, 178, 252, 0.21); margin-bottom: 1rem;",
            div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em;", { beginner_guide_text(lang, "rec.alloc_label") } }
            div { style: "font-size: 1.4rem; font-weight: 700; color: #a6e1ff;", "${rec.suggested_alloc_usd} USD" }
            p { style: "margin: 0.35rem 0 0; font-size: 0.82rem; color: var(--text-muted); line-height: 1.5;",
                { beginner_guide_text(lang, "rec.alloc_note") }
            }
        }
        // How to actually run it.
        div { style: "margin-bottom: 1rem;",
            div { style: "font-size: 0.92rem; font-weight: 700; color: var(--text-primary); margin-bottom: 0.5rem;",
                { beginner_guide_text(lang, "rec.howto.title") }
            }
            ol { style: "margin: 0; padding-left: 1.1rem; display: flex; flex-direction: column; gap: 0.4rem; color: var(--text-secondary); font-size: 0.9rem; line-height: 1.5;",
                for s in steps.iter() {
                    li { "{s}" }
                }
            }
        }
        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
            a { href: "{use_href}", style: "padding: 0.6rem 1.1rem; border-radius: 8px; background: #00b2fc; color: #02110b; font-weight: 700; text-decoration: none;",
                { beginner_guide_text(lang, "rec.use_strategy") }
            }
            // Language-prefixed path so the API tutorial loads directly without
            // hitting the auto-redirect.
            a { href: "{api_guide_href}", style: "padding: 0.6rem 1.1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4); text-decoration: none;",
                { beginner_guide_text(lang, "rec.api_first") }
            }
        }
    }
}
