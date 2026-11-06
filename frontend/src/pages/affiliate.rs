#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;
#[cfg(target_arch = "wasm32")]
use crate::i18n::t;
use crate::seo::{apply_seo, affiliate_seo};

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_json, grpc_text};

#[derive(Clone, Debug)]
struct ExampleEarning {
    title: &'static str,
    detail: &'static str,
    payout: &'static str,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct LeaderboardEntry {
    rank: i64,
    affiliate_address: String,
    username: Option<String>,
    referral_count: i64,
    total_payout_cents: i64,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
struct LeaderboardEntry {
    rank: i64,
    affiliate_address: String,
    username: Option<String>,
    referral_count: i64,
    total_payout_cents: i64,
}

fn affiliate_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "error.sign_in" => "Sign in to activate your affiliate link.",
            "error.code_required" => "Add an affiliate code to continue.",
            "error.web_only" => "Affiliate activation is only supported in the web build.",
            "status.activated" => "Affiliate activated. Your link is ready.",
            "hero.eyebrow" => "Affiliate Program",
            "hero.title" => "Earn by referring traders",
            "hero.subtitle" => "Share your link and collect recurring commissions whenever your referrals subscribe.",
            "hero.highlight1" => "Recurring revenue lifetime",
            "hero.highlight2" => "3-tier payouts",
            "hero.highlight3" => "Instant activation",
            "card.title" => "One-click affiliate activation",
            "card.body" => "Use your username as your referral code or edit it before activating.",
            "card.code" => "Affiliate code",
            "card.hint" => "Sign in to activate your link.",
            "card.sign_in" => "Sign in",
            "card.activating" => "Activating...",
            "card.activate" => "Activate now",
            "card.link" => "Your referral link",
            "commission.title" => "Commission %",
            "commission.body" => "Three tiers, paid on the discounted amount every renewal.",
            "commission.tier1.body" => "Direct referrals",
            "commission.tier2.body" => "Referrals of your affiliates",
            "commission.tier3.body" => "Third-level referrals",
            "earnings.title" => "Example earnings",
            "earnings.body" => "See what recurring payouts can look like each month.",
            "disclosure.title" => "Affiliate disclosure rules",
            "disclosure.body" => "If you promote AgonTrade, you must clearly disclose that you may receive commissions from referrals. Do not make misleading earnings, performance, or guaranteed-results claims in posts, videos, messages, or reviews.",
            "card.copy" => "Copy link",
            "card.copied" => "Copied!",
            "leaderboard.title" => "Top affiliates",
            "leaderboard.body" => "Live ranking by referrals and total commissions paid.",
            "leaderboard.rank" => "Rank",
            "leaderboard.affiliate" => "Affiliate",
            "leaderboard.referrals" => "Referrals",
            "leaderboard.earned" => "Earned",
            "leaderboard.empty" => "No affiliates on the leaderboard yet. Be the first!",
            _ => key,
        },
        Language::PtBr => match key {
            "error.sign_in" => "Entre para ativar seu link de afiliado.",
            "error.code_required" => "Adicione um codigo de afiliado para continuar.",
            "error.web_only" => "A ativacao de afiliado so e suportada na versao web.",
            "status.activated" => "Afiliado ativado. Seu link esta pronto.",
            "hero.eyebrow" => "Programa de Afiliados",
            "hero.title" => "Ganhe indicando traders",
            "hero.subtitle" => "Compartilhe seu link e receba comissoes recorrentes sempre que seus indicados assinarem.",
            "hero.highlight1" => "Receita recorrente vitalicia",
            "hero.highlight2" => "Pagamentos em 3 niveis",
            "hero.highlight3" => "Ativacao instantanea",
            "card.title" => "Ativacao de afiliado em um clique",
            "card.body" => "Use seu nome de usuario como codigo de indicacao ou edite antes de ativar.",
            "card.code" => "Codigo de afiliado",
            "card.hint" => "Entre para ativar seu link.",
            "card.sign_in" => "Entrar",
            "card.activating" => "Ativando...",
            "card.activate" => "Ativar agora",
            "card.link" => "Seu link de indicacao",
            "commission.title" => "Comissao %",
            "commission.body" => "Tres niveis, pagos sobre o valor com desconto a cada renovacao.",
            "commission.tier1.body" => "Indicacoes diretas",
            "commission.tier2.body" => "Indicacoes dos seus afiliados",
            "commission.tier3.body" => "Indicacoes de terceiro nivel",
            "earnings.title" => "Exemplos de ganhos",
            "earnings.body" => "Veja como os pagamentos recorrentes podem ficar a cada mes.",
            "disclosure.title" => "Regras de divulgacao para afiliados",
            "disclosure.body" => "Se voce promover a AgonTrade, deve deixar claro que pode receber comissoes por indicacoes. Nao faca promessas enganosas de ganhos, performance ou resultados garantidos em posts, videos, mensagens ou reviews.",
            "card.copy" => "Copiar link",
            "card.copied" => "Copiado!",
            "leaderboard.title" => "Top afiliados",
            "leaderboard.body" => "Ranking ao vivo por indicacoes e comissoes pagas.",
            "leaderboard.rank" => "Posicao",
            "leaderboard.affiliate" => "Afiliado",
            "leaderboard.referrals" => "Indicacoes",
            "leaderboard.earned" => "Ganhou",
            "leaderboard.empty" => "Ainda nao ha afiliados no ranking. Seja o primeiro!",
            _ => affiliate_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "error.sign_in" => "Inicia sesion para activar tu enlace de afiliado.",
            "error.code_required" => "Agrega un codigo de afiliado para continuar.",
            "error.web_only" => "La activacion de afiliados solo esta disponible en la version web.",
            "status.activated" => "Afiliado activado. Tu enlace ya esta listo.",
            "hero.eyebrow" => "Programa de Afiliados",
            "hero.title" => "Gana recomendando traders",
            "hero.subtitle" => "Comparte tu enlace y cobra comisiones recurrentes cada vez que tus referidos se suscriban.",
            "hero.highlight1" => "Ingresos recurrentes de por vida",
            "hero.highlight2" => "Pagos en 3 niveles",
            "hero.highlight3" => "Activacion instantanea",
            "card.title" => "Activacion de afiliado en un clic",
            "card.body" => "Usa tu nombre de usuario como codigo de referido o editalo antes de activarlo.",
            "card.code" => "Codigo de afiliado",
            "card.hint" => "Inicia sesion para activar tu enlace.",
            "card.sign_in" => "Ingresar",
            "card.activating" => "Activando...",
            "card.activate" => "Activar ahora",
            "card.link" => "Tu enlace de referido",
            "commission.title" => "Comision %",
            "commission.body" => "Tres niveles, pagados sobre el importe con descuento en cada renovacion.",
            "commission.tier1.body" => "Referidos directos",
            "commission.tier2.body" => "Referidos de tus afiliados",
            "commission.tier3.body" => "Referidos de tercer nivel",
            "earnings.title" => "Ejemplos de ganancias",
            "earnings.body" => "Mira como pueden verse los pagos recurrentes cada mes.",
            "disclosure.title" => "Reglas de divulgacion para afiliados",
            "disclosure.body" => "Si promocionas AgonTrade, debes dejar claro que puedes recibir comisiones por referidos. No hagas afirmaciones enganosas sobre ganancias, rendimiento o resultados garantizados en publicaciones, videos, mensajes o resenas.",
            "card.copy" => "Copiar enlace",
            "card.copied" => "Copiado!",
            "leaderboard.title" => "Top afiliados",
            "leaderboard.body" => "Ranking en vivo por referidos y comisiones pagadas.",
            "leaderboard.rank" => "Posicion",
            "leaderboard.affiliate" => "Afiliado",
            "leaderboard.referrals" => "Referidos",
            "leaderboard.earned" => "Ganado",
            "leaderboard.empty" => "Aun no hay afiliados en el ranking. Se el primero!",
            _ => affiliate_text(Language::EnUs, key),
        },
    }
}

fn affiliate_examples(lang: Language) -> Vec<ExampleEarning> {
    match lang {
        Language::PtBr => vec![
            ExampleEarning {
                title: "10 traders Pro",
                detail: "Plano de US$34,70/mes x 10 indicacoes",
                payout: "US$208,20/mes a 60%",
            },
            ExampleEarning {
                title: "5 traders Advanced",
                detail: "Plano de US$69,70/mes x 5 indicacoes",
                payout: "US$209,10/mes a 60%",
            },
            ExampleEarning {
                title: "Ganhos de nivel 2",
                detail: "Seu afiliado indica 8 traders Pro",
                payout: "US$28/mes a 10%",
            },
        ],
        Language::Es => vec![
            ExampleEarning {
                title: "10 traders Pro",
                detail: "Plan de US$34,70/mes x 10 referidos",
                payout: "US$208,20/mes al 60%",
            },
            ExampleEarning {
                title: "5 traders Advanced",
                detail: "Plan de US$69,70/mes x 5 referidos",
                payout: "US$209,10/mes al 60%",
            },
            ExampleEarning {
                title: "Ganancias de nivel 2",
                detail: "Tu afiliado refiere a 8 traders Pro",
                payout: "US$28/mes al 10%",
            },
        ],
        Language::EnUs => vec![
            ExampleEarning {
                title: "10 Pro traders",
                detail: "$34.70/mo plan x 10 referrals",
                payout: "$208.20/mo at 60%",
            },
            ExampleEarning {
                title: "5 Advanced traders",
                detail: "$69.70/mo plan x 5 referrals",
                payout: "$209.10/mo at 60%",
            },
            ExampleEarning {
                title: "Tier 2 earnings",
                detail: "Your affiliate refers 8 Pro traders",
                payout: "$28/mo at 10%",
            },
        ],
    }
}

#[component]
pub fn AffiliatePage(lang: Language) -> Element {
    let language = lang;
    let seo_content = affiliate_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let username = use_signal(|| Option::<String>::None);
    let email = use_signal(|| Option::<String>::None);
    let affiliate_code = use_signal(String::new);
    let parent_code = use_signal(String::new);
    let status_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let is_activating = use_signal(|| false);
    let leaderboard = use_signal(Vec::<LeaderboardEntry>::new);
    let leaderboard_sort = use_signal(|| "referrals".to_string());
    let leaderboard_period = use_signal(|| "all".to_string());
    let calculator_input = use_signal(|| "10".to_string());
    let link_copied = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![username, email, affiliate_code];
            move || {
                spawn_local(async move {
                    if let Ok(current) = fetch_current_user().await {
                        username.set(Some(current.username.clone()));
                        email.set(Some(current.email.clone()));
                        if affiliate_code.read().trim().is_empty() {
                            affiliate_code.set(current.username);
                        }
                    }
                });
            }
        });

        use_effect({
            to_owned![leaderboard, leaderboard_sort, leaderboard_period];
            move || {
                let sort = leaderboard_sort.read().clone();
                let period = leaderboard_period.read().clone();
                spawn_local(async move {
                    if let Ok(rows) = fetch_leaderboard(&sort, &period).await {
                        leaderboard.set(rows);
                    }
                });
            }
        });
    }

    let activate = {
        to_owned![
            username,
            email,
            affiliate_code,
            parent_code,
            status_message,
            error_message,
            is_activating
        ];
        move |_| {
            status_message.set(None);
            error_message.set(None);

            #[cfg(target_arch = "wasm32")]
            {
                let user_name = username.read().clone();
                let user_email = email.read().clone();
                let code = affiliate_code.read().trim().to_string();
                let parent = parent_code.read().trim().to_string();

                if user_name.is_none() || user_email.is_none() {
                    error_message.set(Some(affiliate_text(language, "error.sign_in").to_string()));
                    return;
                }
                if code.is_empty() {
                    error_message.set(Some(affiliate_text(language, "error.code_required").to_string()));
                    return;
                }

                let (Some(user_name), Some(user_email)) = (user_name, user_email) else {
                    error_message.set(Some(affiliate_text(language, "error.sign_in").to_string()));
                    return;
                };
                is_activating.set(true);
                spawn_local(async move {
                    let parent_opt = if parent.is_empty() { None } else { Some(parent.as_str()) };
                    match register_affiliate(language, &code, &user_name, &user_email, parent_opt).await {
                        Ok(_) => {
                            status_message.set(Some(affiliate_text(language, "status.activated").to_string()));
                        }
                        Err(err) => {
                            error_message.set(Some(err));
                        }
                    }
                    is_activating.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(affiliate_text(language, "error.web_only").to_string()));
            }
        }
    };

    let _examples = affiliate_examples(language); // kept for backwards compat; rendering now uses the live calculator
    let signed_in = username.read().is_some();

    let lang_path = language.as_path().to_string();
    let link_value = affiliate_code.read().trim().to_string();
    let origin = page_origin();
    let share_link = if link_value.is_empty() {
        format!("{}/{}/register?ref=YOURCODE", origin, lang_path)
    } else {
        format!("{}/{}/register?ref={}", origin, lang_path, link_value)
    };
    let mut affiliate_code_input = affiliate_code.clone();
    let copy_link = {
        to_owned![link_copied];
        let share_link = share_link.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let _ = copy_to_clipboard(&share_link);
                link_copied.set(true);
                let mut copied = link_copied.clone();
                spawn_local(async move {
                    use gloo_timers::future::TimeoutFuture;
                    TimeoutFuture::new(1500).await;
                    copied.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = &share_link;
                let _ = link_copied;
            }
        }
    };
    let copy_label = if *link_copied.read() {
        affiliate_text(language, "card.copied")
    } else {
        affiliate_text(language, "card.copy")
    };
    let leaderboard_rows = leaderboard.read().clone();

    rsx! {
        div { class: "affiliate-page gradient-bg",
            style { {AFFILIATE_PAGE_STYLES} }

            section { class: "affiliate-hero reveal-on-scroll",
                div { class: "container aff-hero",
                    div { class: "aff-hero-copy fade-in-up reveal-item",
                        p { class: "affiliate-eyebrow", { affiliate_text(language, "hero.eyebrow") } }
                        h1 { class: "affiliate-title", { affiliate_text(language, "hero.title") } }
                        p { class: "affiliate-subtitle", { affiliate_text(language, "hero.subtitle") } }
                        div { class: "aff-stat-row",
                            div { class: "aff-stat aff-stat--primary",
                                span { class: "aff-stat-num", "60%" }
                                span { class: "aff-stat-label", "Tier 1 · direct" }
                            }
                            div { class: "aff-stat",
                                span { class: "aff-stat-num", "10%" }
                                span { class: "aff-stat-label", "Tier 2" }
                            }
                            div { class: "aff-stat",
                                span { class: "aff-stat-num", "5%" }
                                span { class: "aff-stat-label", "Tier 3" }
                            }
                        }
                        p { class: "form-hint", style: "margin-top: 0.6rem;",
                            "Recurring on every renewal. Paid in USD via crypto or Stripe Connect."
                        }
                    }

                    div { class: "aff-card glass-card reveal-item lift-hover",
                        if !signed_in {
                            h3 { style: "margin: 0;", { affiliate_text(language, "card.title") } }
                            p { class: "form-hint", style: "margin: 0.4rem 0 0.9rem;",
                                { affiliate_text(language, "card.hint") }
                            }
                            Link {
                                class: "btn btn-primary-custom",
                                to: Route::LoginRoute { lang: language },
                                { affiliate_text(language, "card.sign_in") }
                            }
                        } else {
                            h3 { style: "margin: 0;", "Activate your link" }
                            p { class: "form-hint", style: "margin: 0.4rem 0 0.9rem;",
                                { affiliate_text(language, "card.body") }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { affiliate_text(language, "card.code") } }
                                input {
                                    class: "form-input",
                                    r#type: "text",
                                    value: "{affiliate_code.read()}",
                                    oninput: move |evt| affiliate_code_input.set(evt.value()),
                                    placeholder: "your-username",
                                }
                            }
                            {
                                let mut parent_input = parent_code.clone();
                                rsx! {
                                    details { class: "aff-collapsible",
                                        summary { "Have a referrer code?" }
                                        div { class: "form-group", style: "margin-top: 0.6rem;",
                                            input {
                                                class: "form-input",
                                                r#type: "text",
                                                value: "{parent_code.read()}",
                                                oninput: move |evt| parent_input.set(evt.value()),
                                                placeholder: "Code of the affiliate who referred you",
                                            }
                                        }
                                    }
                                }
                            }
                            button {
                                class: "btn btn-primary-custom aff-card-cta",
                                onclick: activate,
                                disabled: *is_activating.read(),
                                { if *is_activating.read() { affiliate_text(language, "card.activating") } else { affiliate_text(language, "card.activate") } }
                            }
                            if let Some(err) = error_message.read().clone() {
                                div { class: "alert alert-danger", style: "margin-top: 0.75rem;", "{err}" }
                            }
                            if status_message.read().is_some() {
                                div { class: "aff-share-box",
                                    div { class: "aff-share-label", { affiliate_text(language, "card.link") } }
                                    code { class: "aff-share-link", "{share_link}" }
                                    div { class: "aff-share-actions",
                                        button {
                                            class: "btn btn-outline-custom",
                                            r#type: "button",
                                            onclick: copy_link,
                                            i { class: "fas fa-copy", style: "margin-right: 0.4rem;" }
                                            "{copy_label}"
                                        }
                                        Link {
                                            class: "btn btn-primary-custom",
                                            to: Route::AffiliateEarningsRoute { lang: language },
                                            "Earnings →"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { "How it works" }
                        p { "Three steps to your first commission." }
                    }
                    div { class: "aff-steps",
                        div { class: "aff-step glass-card",
                            span { class: "aff-step-num", "1" }
                            h3 { "Activate" }
                            p { "Pick a code, hit activate. Your link is live instantly." }
                        }
                        div { class: "aff-step glass-card",
                            span { class: "aff-step-num", "2" }
                            h3 { "Share" }
                            p { "Drop your link in tutorials, threads, communities — anywhere traders read." }
                        }
                        div { class: "aff-step glass-card",
                            span { class: "aff-step-num", "3" }
                            h3 { "Earn" }
                            p { "60% · 10% · 5% across three tiers, every renewal, lifetime." }
                        }
                    }
                }
            }

            // PRICING-DISABLED: the earnings calculator multiplies the Pro list price, which is
            // hidden while the team decides pricing. Not deleted on purpose — restore with pricing.
            // section { class: "affiliate-section affiliate-section-alt reveal-on-scroll",
            //     div { class: "container",
            //         div { class: "affiliate-section-title",
            //             h2 { "Estimate your earnings" }
            //             p { "Plug in the Pro subs you'd refer per month — we'll show all three tiers." }
            //         }
            //         div { class: "aff-calc",
            //             {
            //                 let mut input_signal = calculator_input.clone();
            //                 let input_value = calculator_input.read().clone();
            //                 let count: f64 = input_value.trim().parse::<f64>().unwrap_or(0.0).max(0.0);
            //                 let pro = 34.70_f64;
            //                 let t1_monthly = (count * pro * 0.60 * 100.0).round() / 100.0;
            //                 let t1_yearly = t1_monthly * 12.0;
            //                 let t2_monthly = (count * 5.0 * pro * 0.10 * 100.0).round() / 100.0;
            //                 let t3_monthly = (count * 5.0 * 5.0 * pro * 0.05 * 100.0).round() / 100.0;
            //                 let total_monthly = t1_monthly + t2_monthly + t3_monthly;
            //                 rsx! {
            //                     div { class: "aff-calc-input glass-card",
            //                         label { class: "form-label", "Direct Pro referrals per month" }
            //                         input {
            //                             class: "form-input",
            //                             r#type: "number",
            //                             min: "0",
            //                             step: "1",
            //                             value: "{input_value}",
            //                             oninput: move |evt| input_signal.set(evt.value()),
            //                         }
            //                         p { class: "form-hint", style: "margin-top: 0.4rem;",
            //                             "Pro plan reference: $34.70/mo. Estimate uses default tier percentages."
            //                         }
            //                         div { class: "aff-calc-total",
            //                             span { class: "aff-stat-label", "Total per month (all tiers)" }
            //                             span { class: "aff-calc-total-num", "${total_monthly:.2}" }
            //                         }
            //                     }
            //                     div { class: "aff-calc-tiles",
            //                         div { class: "aff-calc-tile aff-calc-tile--primary",
            //                             span { class: "aff-calc-badge", "Tier 1 · 60%" }
            //                             span { class: "aff-calc-amount", "${t1_monthly:.2}" }
            //                             span { class: "aff-calc-meta", "monthly · ${t1_yearly:.2}/yr" }
            //                         }
            //                         div { class: "aff-calc-tile",
            //                             span { class: "aff-calc-badge", "Tier 2 · 10%" }
            //                             span { class: "aff-calc-amount", "${t2_monthly:.2}" }
            //                             span { class: "aff-calc-meta", "if each refers 5" }
            //                         }
            //                         div { class: "aff-calc-tile",
            //                             span { class: "aff-calc-badge", "Tier 3 · 5%" }
            //                             span { class: "aff-calc-amount", "${t3_monthly:.2}" }
            //                             span { class: "aff-calc-meta", "if T2 each refers 5" }
            //                         }
            //                     }
            //                 }
            //             }
            //         }
            //     }
            // }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "aff-leaderboard-head",
                        div { class: "affiliate-section-title", style: "margin: 0;",
                            h2 { { affiliate_text(language, "leaderboard.title") } }
                            p { { affiliate_text(language, "leaderboard.body") } }
                        }
                        div { class: "aff-toggles",
                            div { class: "aff-segmented",
                                {
                                    let mut sort_signal = leaderboard_sort.clone();
                                    let v = leaderboard_sort.read().clone();
                                    rsx! {
                                        button {
                                            class: if v == "referrals" { "aff-seg-on" } else { "aff-seg-off" },
                                            onclick: move |_| sort_signal.set("referrals".to_string()),
                                            "Referrals"
                                        }
                                    }
                                }
                                {
                                    let mut sort_signal = leaderboard_sort.clone();
                                    let v = leaderboard_sort.read().clone();
                                    rsx! {
                                        button {
                                            class: if v == "earnings" { "aff-seg-on" } else { "aff-seg-off" },
                                            onclick: move |_| sort_signal.set("earnings".to_string()),
                                            "Earnings"
                                        }
                                    }
                                }
                            }
                            div { class: "aff-segmented",
                                {
                                    let mut p = leaderboard_period.clone();
                                    let v = leaderboard_period.read().clone();
                                    rsx! {
                                        button {
                                            class: if v == "30d" { "aff-seg-on" } else { "aff-seg-off" },
                                            onclick: move |_| p.set("30d".to_string()),
                                            "30d"
                                        }
                                    }
                                }
                                {
                                    let mut p = leaderboard_period.clone();
                                    let v = leaderboard_period.read().clone();
                                    rsx! {
                                        button {
                                            class: if v == "90d" { "aff-seg-on" } else { "aff-seg-off" },
                                            onclick: move |_| p.set("90d".to_string()),
                                            "90d"
                                        }
                                    }
                                }
                                {
                                    let mut p = leaderboard_period.clone();
                                    let v = leaderboard_period.read().clone();
                                    rsx! {
                                        button {
                                            class: if v == "all" { "aff-seg-on" } else { "aff-seg-off" },
                                            onclick: move |_| p.set("all".to_string()),
                                            "All"
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if leaderboard_rows.is_empty() {
                        div { class: "glass-card", style: "padding: 1.5rem; border-radius: 18px; text-align: center; color: var(--text-muted);",
                            { affiliate_text(language, "leaderboard.empty") }
                        }
                    } else {
                        div { class: "glass-card aff-board",
                            table { class: "aff-board-table",
                                thead {
                                    tr {
                                        th { { affiliate_text(language, "leaderboard.rank") } }
                                        th { { affiliate_text(language, "leaderboard.affiliate") } }
                                        th { class: "aff-num", { affiliate_text(language, "leaderboard.referrals") } }
                                        th { class: "aff-num", { affiliate_text(language, "leaderboard.earned") } }
                                    }
                                }
                                tbody {
                                    for entry in leaderboard_rows.iter() {
                                        tr {
                                            td {
                                                span { class: { rank_pill_class(entry.rank) }, "{entry.rank}" }
                                            }
                                            td { { display_affiliate_label(entry) } }
                                            td { class: "aff-num", "{entry.referral_count}" }
                                            td { class: "aff-num aff-num-strong", { format_cents(entry.total_payout_cents) } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "glass-card", style: "padding: 1.15rem 1.2rem; border-radius: 18px;" ,
                        h3 { style: "margin: 0 0 0.45rem; color: var(--text-light);", { affiliate_text(language, "disclosure.title") } }
                        p { style: "margin: 0; color: var(--text-muted); line-height: 1.65;",
                            { affiliate_text(language, "disclosure.body") }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Deserialize)]
struct CurrentUserResponse {
    username: String,
    email: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    grpc_json("GET", "/api/users/me", None)
        .await
        .map_err(|_| "Failed to fetch profile".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn register_affiliate(
    language: Language,
    affiliate_code: &str,
    username: &str,
    email: &str,
    parent_code: Option<&str>,
) -> Result<(), String> {
    let mut payload = serde_json::json!({
        "affiliate_address": affiliate_code,
        "username": username,
        "email": email,
        "source": "affiliate_portal",
    });
    if let Some(parent) = parent_code.map(|p| p.trim()).filter(|p| !p.is_empty()) {
        payload["parent_affiliate_address"] = serde_json::Value::String(parent.to_string());
    }
    match grpc_text("POST", "/api/affiliate/register", Some(payload.to_string())).await {
        Ok(_) => Ok(()),
        Err(err) if err.contains("409") => Err(t(language, "errors.affiliate.already_exists").to_string()),
        Err(_) => Err(t(language, "errors.affiliate.activation_failed").to_string()),
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_leaderboard(sort: &str, period: &str) -> Result<Vec<LeaderboardEntry>, String> {
    let sort_param = if sort == "earnings" { "earnings" } else { "referrals" };
    let since = match period {
        "30d" => "&since_days=30",
        "90d" => "&since_days=90",
        _ => "",
    };
    let path = format!("/api/affiliate/leaderboard?limit=20&sort_by={sort_param}{since}");
    grpc_json("GET", &path, None)
        .await
        .map_err(|_| "Failed to fetch leaderboard".to_string())
}

fn page_origin() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(origin) = web_sys::window()
            .and_then(|w| w.location().origin().ok())
        {
            return origin;
        }
    }
    String::new()
}

fn display_affiliate_label(entry: &LeaderboardEntry) -> String {
    if let Some(name) = entry.username.as_ref().filter(|s| !s.trim().is_empty()) {
        return name.clone();
    }
    let address = entry.affiliate_address.trim();
    if address.len() > 12 {
        format!("{}...{}", &address[..6], &address[address.len() - 4..])
    } else {
        address.to_string()
    }
}

fn rank_pill_class(rank: i64) -> &'static str {
    match rank {
        1 => "aff-rank aff-rank-1",
        2 => "aff-rank aff-rank-2",
        3 => "aff-rank aff-rank-3",
        _ => "aff-rank",
    }
}

const AFFILIATE_PAGE_STYLES: &str = r#"
.aff-hero { display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr); gap: 2.5rem; align-items: center; }
.aff-hero-copy .affiliate-title { margin: 0.4rem 0 0.6rem; line-height: 1.05; font-size: clamp(2rem, 4vw, 3.2rem); }
.aff-hero-copy .affiliate-subtitle { color: var(--text-muted); line-height: 1.6; max-width: 38rem; }
.aff-stat-row { display: flex; flex-wrap: wrap; gap: 1.25rem; margin-top: 1.4rem; align-items: stretch; }
.aff-stat { display: flex; flex-direction: column; padding: 0.85rem 1.1rem; border-radius: 14px; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08); min-width: 6.5rem; }
.aff-stat--primary { background: linear-gradient(135deg, rgba(16, 185, 129, 0.18), rgba(16, 185, 129, 0.04)); border-color: rgba(16, 185, 129, 0.45); box-shadow: 0 0 0 1px rgba(16, 185, 129, 0.15) inset; }
.aff-stat-num { font-size: 1.9rem; font-weight: 800; line-height: 1; color: var(--text-light); }
.aff-stat--primary .aff-stat-num { color: #34d399; font-size: 2.2rem; }
.aff-stat-label { color: var(--text-muted); font-size: 0.8rem; letter-spacing: 0.04em; text-transform: uppercase; margin-top: 0.35rem; }

.aff-card { padding: 1.5rem; border-radius: 22px; display: flex; flex-direction: column; gap: 0.4rem; }
.aff-card-cta { width: 100%; margin-top: 0.5rem; }
.aff-collapsible { color: var(--text-muted); margin: 0.2rem 0 0.4rem; }
.aff-collapsible summary { cursor: pointer; padding: 0.35rem 0; font-size: 0.9rem; }
.aff-collapsible summary:hover { color: var(--text-light); }

.aff-share-box { margin-top: 1rem; padding: 0.9rem 1rem; border-radius: 14px; background: rgba(16, 185, 129, 0.08); border: 1px solid rgba(16, 185, 129, 0.3); }
.aff-share-label { display: block; color: #6ee7b7; font-size: 0.78rem; letter-spacing: 0.06em; text-transform: uppercase; margin-bottom: 0.4rem; }
.aff-share-link { display: block; word-break: break-all; padding: 0.5rem 0.7rem; border-radius: 10px; background: rgba(0,0,0,0.3); color: var(--text-light); font-size: 0.88rem; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.aff-share-actions { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.6rem; }

.aff-steps { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1rem; }
.aff-step { padding: 1.2rem 1.3rem; border-radius: 16px; position: relative; }
.aff-step h3 { margin: 0.6rem 0 0.4rem; color: var(--text-light); }
.aff-step p { margin: 0; color: var(--text-muted); line-height: 1.55; }
.aff-step-num { display: inline-flex; align-items: center; justify-content: center; width: 2rem; height: 2rem; border-radius: 50%; background: rgba(16, 185, 129, 0.15); color: #34d399; font-weight: 700; font-size: 0.95rem; }

.aff-calc { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.4fr); gap: 1.2rem; align-items: stretch; }
.aff-calc-input { padding: 1.25rem; border-radius: 18px; display: flex; flex-direction: column; }
.aff-calc-total { margin-top: auto; padding-top: 1rem; display: flex; flex-direction: column; }
.aff-calc-total-num { font-size: 1.8rem; font-weight: 800; color: #34d399; line-height: 1.1; }
.aff-calc-tiles { display: grid; grid-template-rows: repeat(3, 1fr); gap: 0.6rem; }
.aff-calc-tile { display: grid; grid-template-columns: max-content 1fr max-content; align-items: center; gap: 0.85rem; padding: 0.85rem 1.1rem; border-radius: 14px; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08); }
.aff-calc-tile--primary { background: linear-gradient(135deg, rgba(16, 185, 129, 0.16), rgba(16, 185, 129, 0.03)); border-color: rgba(16, 185, 129, 0.4); }
.aff-calc-badge { padding: 0.25rem 0.6rem; border-radius: 999px; background: rgba(255,255,255,0.06); font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase; color: var(--text-muted); }
.aff-calc-tile--primary .aff-calc-badge { background: rgba(16, 185, 129, 0.2); color: #6ee7b7; }
.aff-calc-amount { font-size: 1.4rem; font-weight: 700; color: var(--text-light); justify-self: end; line-height: 1; }
.aff-calc-meta { color: var(--text-muted); font-size: 0.78rem; grid-column: 1 / -1; margin-top: -0.15rem; }

.aff-leaderboard-head { display: flex; flex-wrap: wrap; gap: 1rem 1.5rem; align-items: flex-end; justify-content: space-between; margin-bottom: 1rem; }
.aff-toggles { display: flex; flex-wrap: wrap; gap: 0.6rem; }
.aff-segmented { display: inline-flex; padding: 3px; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08); border-radius: 12px; }
.aff-segmented button { appearance: none; border: 0; background: transparent; padding: 0.45rem 0.95rem; border-radius: 9px; font-size: 0.85rem; cursor: pointer; transition: background 0.15s, color 0.15s; }
.aff-seg-off { color: var(--text-muted); }
.aff-seg-off:hover { color: var(--text-light); }
.aff-seg-on { background: rgba(16, 185, 129, 0.18); color: #6ee7b7; font-weight: 600; }

.aff-board { padding: 0.4rem; border-radius: 18px; overflow-x: auto; }
.aff-board-table { width: 100%; border-collapse: collapse; color: var(--text-light); }
.aff-board-table thead th { padding: 0.7rem 0.9rem; text-align: left; color: var(--text-muted); font-weight: 500; font-size: 0.82rem; letter-spacing: 0.04em; text-transform: uppercase; }
.aff-board-table tbody td { padding: 0.75rem 0.9rem; border-top: 1px solid rgba(255,255,255,0.06); }
.aff-board-table .aff-num { text-align: right; font-variant-numeric: tabular-nums; }
.aff-board-table .aff-num-strong { font-weight: 600; color: #6ee7b7; }
.aff-rank { display: inline-flex; align-items: center; justify-content: center; width: 1.9rem; height: 1.9rem; border-radius: 50%; background: rgba(255,255,255,0.06); color: var(--text-muted); font-weight: 700; font-size: 0.85rem; }
.aff-rank-1 { background: linear-gradient(135deg, #fde68a, #f59e0b); color: #1f2937; }
.aff-rank-2 { background: linear-gradient(135deg, #e5e7eb, #94a3b8); color: #1f2937; }
.aff-rank-3 { background: linear-gradient(135deg, #fbbf24, #b45309); color: #1f2937; }

@media (max-width: 860px) {
  .aff-hero { grid-template-columns: 1fr; gap: 1.6rem; }
  .aff-calc { grid-template-columns: 1fr; }
  .aff-calc-tiles { grid-template-rows: auto; }
  .aff-leaderboard-head { align-items: flex-start; flex-direction: column; }
  .aff-toggles { width: 100%; }
}

@media (max-width: 480px) {
  .aff-stat-row { gap: 0.6rem; }
  .aff-stat { flex: 1 1 0; min-width: 0; padding: 0.7rem 0.8rem; }
  .aff-stat-num { font-size: 1.4rem; }
  .aff-stat--primary .aff-stat-num { font-size: 1.6rem; }
  .aff-segmented button { padding: 0.4rem 0.7rem; font-size: 0.78rem; }
  .aff-board-table thead th, .aff-board-table tbody td { padding: 0.55rem 0.6rem; }
}
"#;

fn format_cents(cents: i64) -> String {
    let dollars = cents / 100;
    let remainder = (cents % 100).abs();
    format!("${}.{:02}", dollars, remainder)
}

#[cfg(target_arch = "wasm32")]
fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("No window")?;
    let navigator = window.navigator();
    let clipboard = navigator.clipboard();
    let promise = clipboard.write_text(text);
    spawn_local(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    });
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_to_clipboard(_text: &str) -> Result<(), String> {
    Err("Clipboard is only available in the browser.".to_string())
}
