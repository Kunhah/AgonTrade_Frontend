#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;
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
            "disclosure.body" => "If you promote EpochalQuant, you must clearly disclose that you may receive commissions from referrals. Do not make misleading earnings, performance, or guaranteed-results claims in posts, videos, messages, or reviews.",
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
            "disclosure.body" => "Se voce promover a EpochalQuant, deve deixar claro que pode receber comissoes por indicacoes. Nao faca promessas enganosas de ganhos, performance ou resultados garantidos em posts, videos, mensagens ou reviews.",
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
            "disclosure.body" => "Si promocionas EpochalQuant, debes dejar claro que puedes recibir comisiones por referidos. No hagas afirmaciones enganosas sobre ganancias, rendimiento o resultados garantizados en publicaciones, videos, mensajes o resenas.",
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
                detail: "Plano de US$77,70/mes x 10 indicacoes",
                payout: "US$466,20/mes a 60%",
            },
            ExampleEarning {
                title: "5 traders Advanced",
                detail: "Plano de US$147,70/mes x 5 indicacoes",
                payout: "US$443,10/mes a 60%",
            },
            ExampleEarning {
                title: "Ganhos de nivel 2",
                detail: "Seu afiliado indica 8 traders Pro",
                payout: "US$63/mes a 10%",
            },
        ],
        Language::Es => vec![
            ExampleEarning {
                title: "10 traders Pro",
                detail: "Plan de US$77,70/mes x 10 referidos",
                payout: "US$466,20/mes al 60%",
            },
            ExampleEarning {
                title: "5 traders Advanced",
                detail: "Plan de US$147,70/mes x 5 referidos",
                payout: "US$443,10/mes al 60%",
            },
            ExampleEarning {
                title: "Ganancias de nivel 2",
                detail: "Tu afiliado refiere a 8 traders Pro",
                payout: "US$63/mes al 10%",
            },
        ],
        Language::EnUs => vec![
            ExampleEarning {
                title: "10 Pro traders",
                detail: "$77.70/mo plan x 10 referrals",
                payout: "$466.20/mo at 60%",
            },
            ExampleEarning {
                title: "5 Advanced traders",
                detail: "$147.70/mo plan x 5 referrals",
                payout: "$443.10/mo at 60%",
            },
            ExampleEarning {
                title: "Tier 2 earnings",
                detail: "Your affiliate refers 8 Pro traders",
                payout: "$63/mo at 10%",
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
    let status_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let is_activating = use_signal(|| false);
    let leaderboard = use_signal(Vec::<LeaderboardEntry>::new);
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
            to_owned![leaderboard];
            move || {
                spawn_local(async move {
                    if let Ok(rows) = fetch_leaderboard().await {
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
                    match register_affiliate(&code, &user_name, &user_email).await {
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

    let examples = affiliate_examples(language);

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
            section { class: "affiliate-hero reveal-on-scroll",
                div { class: "container affiliate-hero-grid",
                    div { class: "affiliate-hero-copy fade-in-up reveal-item",
                        p { class: "affiliate-eyebrow", { affiliate_text(language, "hero.eyebrow") } }
                        h1 { class: "affiliate-title", { affiliate_text(language, "hero.title") } }
                        p { class: "affiliate-subtitle",
                            { affiliate_text(language, "hero.subtitle") }
                        }
                        div { class: "affiliate-highlights",
                            div { class: "affiliate-pill",
                                i { class: "fas fa-chart-line" }
                                span { { affiliate_text(language, "hero.highlight1") } }
                            }
                            div { class: "affiliate-pill",
                                i { class: "fas fa-layer-group" }
                                span { { affiliate_text(language, "hero.highlight2") } }
                            }
                            div { class: "affiliate-pill",
                                i { class: "fas fa-bolt" }
                                span { { affiliate_text(language, "hero.highlight3") } }
                            }
                        }
                    }
                    div { class: "affiliate-hero-card glass-card reveal-item lift-hover",
                        h3 { { affiliate_text(language, "card.title") } }
                        p { { affiliate_text(language, "card.body") } }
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
                        if username.read().is_none() {
                            p { class: "form-hint", { affiliate_text(language, "card.hint") } }
                            Link { class: "btn btn-primary-custom", to: Route::LoginRoute { lang: language }, { affiliate_text(language, "card.sign_in") } }
                        } else {
                            button {
                                class: "btn btn-primary-custom",
                                onclick: activate,
                                disabled: *is_activating.read(),
                                { if *is_activating.read() { affiliate_text(language, "card.activating") } else { affiliate_text(language, "card.activate") } }
                            }
                        }
                        div { class: "affiliate-link-preview",
                            span { { affiliate_text(language, "card.link") } }
                            code { "{share_link}" }
                            button {
                                class: "btn btn-outline-custom",
                                style: "margin-top: 0.5rem;",
                                r#type: "button",
                                onclick: copy_link,
                                "{copy_label}"
                            }
                        }
                        if let Some(msg) = status_message.read().clone() {
                            div { class: "alert alert-success", style: "margin-top: 0.75rem;", "{msg}" }
                        }
                        if let Some(err) = error_message.read().clone() {
                            div { class: "alert alert-danger", style: "margin-top: 0.75rem;", "{err}" }
                        }
                    }
                }
            }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { affiliate_text(language, "commission.title") } }
                        p { { affiliate_text(language, "commission.body") } }
                    }
                    div { class: "affiliate-commission-grid",
                        div { class: "affiliate-commission-card glass-card reveal-item lift-hover",
                            h3 { "Tier 1" }
                            p { { affiliate_text(language, "commission.tier1.body") } }
                            span { "60%" }
                        }
                        div { class: "affiliate-commission-card glass-card reveal-item lift-hover",
                            h3 { "Tier 2" }
                            p { { affiliate_text(language, "commission.tier2.body") } }
                            span { "10%" }
                        }
                        div { class: "affiliate-commission-card glass-card reveal-item lift-hover",
                            h3 { "Tier 3" }
                            p { { affiliate_text(language, "commission.tier3.body") } }
                            span { "5%" }
                        }
                    }
                }
            }

            section { class: "affiliate-section affiliate-section-alt reveal-on-scroll",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { affiliate_text(language, "earnings.title") } }
                        p { { affiliate_text(language, "earnings.body") } }
                    }
                    div { class: "affiliate-earnings-grid",
                        for example in examples.iter() {
                            div { class: "affiliate-earnings-card glass-card reveal-item lift-hover",
                                h4 { "{example.title}" }
                                p { "{example.detail}" }
                                span { "{example.payout}" }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { affiliate_text(language, "leaderboard.title") } }
                        p { { affiliate_text(language, "leaderboard.body") } }
                    }
                    if leaderboard_rows.is_empty() {
                        div { class: "glass-card", style: "padding: 1.15rem 1.2rem; border-radius: 18px; text-align: center; color: var(--text-muted);",
                            { affiliate_text(language, "leaderboard.empty") }
                        }
                    } else {
                        div { class: "glass-card", style: "padding: 0.5rem 0.5rem; border-radius: 18px; overflow-x: auto;",
                            table { class: "affiliate-leaderboard-table", style: "width: 100%; border-collapse: collapse; color: var(--text-light);",
                                thead {
                                    tr { style: "text-align: left; color: var(--text-muted);",
                                        th { style: "padding: 0.6rem 0.8rem;", { affiliate_text(language, "leaderboard.rank") } }
                                        th { style: "padding: 0.6rem 0.8rem;", { affiliate_text(language, "leaderboard.affiliate") } }
                                        th { style: "padding: 0.6rem 0.8rem; text-align: right;", { affiliate_text(language, "leaderboard.referrals") } }
                                        th { style: "padding: 0.6rem 0.8rem; text-align: right;", { affiliate_text(language, "leaderboard.earned") } }
                                    }
                                }
                                tbody {
                                    for entry in leaderboard_rows.iter() {
                                        tr { style: "border-top: 1px solid rgba(255,255,255,0.08);",
                                            td { style: "padding: 0.7rem 0.8rem; font-weight: 600;", "#{entry.rank}" }
                                            td { style: "padding: 0.7rem 0.8rem;",
                                                { display_affiliate_label(entry) }
                                            }
                                            td { style: "padding: 0.7rem 0.8rem; text-align: right;", "{entry.referral_count}" }
                                            td { style: "padding: 0.7rem 0.8rem; text-align: right;", { format_cents(entry.total_payout_cents) } }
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
    affiliate_code: &str,
    username: &str,
    email: &str,
) -> Result<(), String> {
    let payload = serde_json::json!({
        "affiliate_address": affiliate_code,
        "username": username,
        "email": email,
        "source": "affiliate_portal"
    });
    match grpc_text("POST", "/api/affiliate/register", Some(payload.to_string())).await {
        Ok(_) => Ok(()),
        Err(err) if err.contains("409") => Err("Affiliate already exists for this email.".to_string()),
        Err(_) => Err("Affiliate activation failed. Try again.".to_string()),
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_leaderboard() -> Result<Vec<LeaderboardEntry>, String> {
    grpc_json("GET", "/api/affiliate/leaderboard?limit=20", None)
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
