#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::{use_navigator, Link};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

use crate::app::Route;
use crate::components::upsell_popup::UpsellPopup;
use crate::i18n::Language;
use crate::seo::{apply_seo, freebies_seo};

fn freebies_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "error.vault_email" => "Add your email above to receive the vault link.",
            "hero.eyebrow" => "Free Month + Resource Vault",
            "hero.title" => "Get 1 free month of EpochalQuant",
            "hero.title_emphasis" => "+ the private trading vault.",
            "hero.subtitle1" => "Try the full EpochalQuant trading bot free for 30 days. Plus unlock the starter library with e-books, playbooks, and monthly drops.",
            "hero.subtitle2" => "No credit card. Real product access, plus practical resources you can use immediately.",
            "pill.1" => "30-day full access",
            "pill.2" => "3 free e-books",
            "pill.3" => "Strategy templates",
            "pill.4" => "Surprise bonuses",
            "pill.5" => "No credit card",
            "list.1" => "Full EpochalQuant access free for 1 month",
            "list.2" => "Step-by-step trade setup guides",
            "list.3" => "Risk control checklists",
            "list.4" => "Monthly market memo and watchlist",
            "card.title" => "Activate your free month",
            "card.body" => "Create a free account to start your 30-day trial and unlock the resource vault.",
            "form.name" => "Name",
            "form.email" => "Email",
            "form.account" => "I want a free EpochalQuant account and 30-day trial.",
            "form.newsletter" => "Add me to the newsletter for bonus drops and market memos.",
            "form.error" => "Please add your email and accept the free account to continue.",
            "form.hint" => "Newsletter is optional. Unsubscribe anytime.",
            "form.submit" => "Start my free month",
            "form.member" => "Already a member?",
            "form.login" => "Log in",
            "library.title" => "Inside the starter library",
            "library.body" => "Practical guides you can use immediately, written for real trading workflows.",
            "library.card1.title" => "The 30-Minute Bot Launch",
            "library.card1.body" => "A step-by-step playbook to configure a conservative bot in under an hour.",
            "library.card2.title" => "Momentum Signals That Actually Work",
            "library.card2.body" => "A simple framework for RSI + MACD confirmation with real examples.",
            "library.card3.title" => "Risk Control Checklist",
            "library.card3.body" => "Reduce drawdown with a pre-flight checklist before you deploy.",
            "library.email" => "Email me the e-books",
            "library.note" => "We will send the vault link to your inbox.",
            "steps.title" => "Your free month, step by step",
            "steps.body" => "Get the e-books now, then activate the full trial to unlock the real product.",
            "steps.card1.title" => "Create your account",
            "steps.card1.body" => "Start your 30-day trial instantly. No credit card required.",
            "steps.card2.title" => "Launch your first bot",
            "steps.card2.body" => "Follow the quick-start playbook from the vault and go live fast.",
            "steps.card3.title" => "Unlock a founder discount",
            "steps.card3.body" => "Upgrade before your trial ends to lock in a reduced first-year price.",
            "bonus.title" => "Plus rotating bonus drops",
            "bonus.body" => "You will get more than e-books. We rotate new assets every month so you keep discovering value.",
            "bonus.list1" => "Scenario-based backtest templates",
            "bonus.list2" => "Weekly trade review prompts",
            "bonus.list3" => "Surprise resources announced in the newsletter",
            "bonus.how" => "How it works",
            "bonus.step1.title" => "Create a free account",
            "bonus.step1.body" => "Unlock your resource hub in minutes.",
            "bonus.step2.title" => "Join the newsletter",
            "bonus.step2.body" => "We email fresh drops and market notes.",
            "bonus.step3.title" => "Download anytime",
            "bonus.step3.body" => "Access everything in one vault, anytime.",
            "bonus.cta" => "Get the vault access",
            "status.sent" => "Vault link sent. Check your inbox.",
            "error.web_only" => "Freebies email is only supported in the web build.",
            _ => key,
        },
        Language::PtBr => match key {
            "error.vault_email" => "Adicione seu e-mail acima para receber o link do cofre.",
            "hero.eyebrow" => "Mes Gratis + Cofre de Recursos",
            "hero.title" => "Ganhe 1 mes gratis de EpochalQuant",
            "hero.title_emphasis" => "+ o cofre privado de trading.",
            "hero.subtitle1" => "Teste o bot completo da EpochalQuant gratis por 30 dias. E ainda desbloqueie a biblioteca inicial com e-books, playbooks e bonus mensais.",
            "hero.subtitle2" => "Sem cartao de credito. Acesso real ao produto, com recursos praticos para usar imediatamente.",
            "pill.1" => "30 dias de acesso total",
            "pill.2" => "3 e-books gratis",
            "pill.3" => "Modelos de estrategia",
            "pill.4" => "Bonus surpresa",
            "pill.5" => "Sem cartao de credito",
            "list.1" => "Acesso completo a EpochalQuant gratis por 1 mes",
            "list.2" => "Guias passo a passo para montar operacoes",
            "list.3" => "Checklists de controle de risco",
            "list.4" => "Resumo mensal de mercado e watchlist",
            "card.title" => "Ative seu mes gratis",
            "card.body" => "Crie uma conta gratuita para iniciar seu teste de 30 dias e desbloquear o cofre de recursos.",
            "form.name" => "Nome",
            "form.email" => "E-mail",
            "form.account" => "Quero uma conta gratuita na EpochalQuant e um teste de 30 dias.",
            "form.newsletter" => "Quero entrar na newsletter para receber bonus e resumos de mercado.",
            "form.error" => "Adicione seu e-mail e aceite a conta gratuita para continuar.",
            "form.hint" => "A newsletter e opcional. Cancele quando quiser.",
            "form.submit" => "Comecar meu mes gratis",
            "form.member" => "Ja e membro?",
            "form.login" => "Entrar",
            "library.title" => "Dentro da biblioteca inicial",
            "library.body" => "Guias praticos para usar imediatamente, escritos para fluxos reais de trading.",
            "library.card1.title" => "Lancando um Bot em 30 Minutos",
            "library.card1.body" => "Um playbook passo a passo para configurar um bot conservador em menos de uma hora.",
            "library.card2.title" => "Sinais de Momentum que Funcionam",
            "library.card2.body" => "Uma estrutura simples para confirmacao com RSI + MACD e exemplos reais.",
            "library.card3.title" => "Checklist de Controle de Risco",
            "library.card3.body" => "Reduza o drawdown com um checklist previo antes de publicar.",
            "library.email" => "Envie os e-books por e-mail",
            "library.note" => "Vamos enviar o link do cofre para sua caixa de entrada.",
            "steps.title" => "Seu mes gratis, passo a passo",
            "steps.body" => "Receba os e-books agora e depois ative o teste completo para desbloquear o produto real.",
            "steps.card1.title" => "Crie sua conta",
            "steps.card1.body" => "Comece seu teste de 30 dias na hora. Sem cartao de credito.",
            "steps.card2.title" => "Lance seu primeiro bot",
            "steps.card2.body" => "Siga o playbook de inicio rapido do cofre e entre no ar rapidamente.",
            "steps.card3.title" => "Desbloqueie um desconto de fundador",
            "steps.card3.body" => "Faca upgrade antes do fim do teste para garantir um preco reduzido no primeiro ano.",
            "bonus.title" => "Mais bonus rotativos",
            "bonus.body" => "Voce recebe mais do que e-books. Trazemos novos materiais todo mes para que voce continue descobrindo valor.",
            "bonus.list1" => "Modelos de backtest por cenarios",
            "bonus.list2" => "Prompts semanais de revisao de trades",
            "bonus.list3" => "Recursos surpresa anunciados na newsletter",
            "bonus.how" => "Como funciona",
            "bonus.step1.title" => "Crie uma conta gratuita",
            "bonus.step1.body" => "Desbloqueie seu hub de recursos em minutos.",
            "bonus.step2.title" => "Entre na newsletter",
            "bonus.step2.body" => "Enviamos novos materiais e notas de mercado.",
            "bonus.step3.title" => "Baixe quando quiser",
            "bonus.step3.body" => "Acesse tudo em um unico cofre, a qualquer hora.",
            "bonus.cta" => "Quero acessar o cofre",
            "status.sent" => "Link do cofre enviado. Verifique sua caixa de entrada.",
            "error.web_only" => "O envio de freebies so e suportado na versao web.",
            _ => freebies_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "error.vault_email" => "Agrega tu correo arriba para recibir el enlace de la boveda.",
            "hero.eyebrow" => "Mes Gratis + Boveda de Recursos",
            "hero.title" => "Consigue 1 mes gratis de EpochalQuant",
            "hero.title_emphasis" => "+ la boveda privada de trading.",
            "hero.subtitle1" => "Prueba el bot completo de EpochalQuant gratis por 30 dias. Ademas desbloquea la biblioteca inicial con e-books, playbooks y bonos mensuales.",
            "hero.subtitle2" => "Sin tarjeta. Acceso real al producto, mas recursos practicos que puedes usar de inmediato.",
            "pill.1" => "30 dias de acceso total",
            "pill.2" => "3 e-books gratis",
            "pill.3" => "Plantillas de estrategia",
            "pill.4" => "Bonos sorpresa",
            "pill.5" => "Sin tarjeta",
            "list.1" => "Acceso completo a EpochalQuant gratis por 1 mes",
            "list.2" => "Guias paso a paso para preparar operaciones",
            "list.3" => "Checklists de control de riesgo",
            "list.4" => "Memo mensual de mercado y watchlist",
            "card.title" => "Activa tu mes gratis",
            "card.body" => "Crea una cuenta gratuita para iniciar tu prueba de 30 dias y desbloquear la boveda de recursos.",
            "form.name" => "Nombre",
            "form.email" => "Correo",
            "form.account" => "Quiero una cuenta gratuita de EpochalQuant y una prueba de 30 dias.",
            "form.newsletter" => "Agregame al boletin para recibir bonos y notas de mercado.",
            "form.error" => "Agrega tu correo y acepta la cuenta gratuita para continuar.",
            "form.hint" => "El boletin es opcional. Puedes darte de baja cuando quieras.",
            "form.submit" => "Empezar mi mes gratis",
            "form.member" => "Ya eres miembro?",
            "form.login" => "Ingresar",
            "library.title" => "Dentro de la biblioteca inicial",
            "library.body" => "Guias practicas para usar de inmediato, escritas para flujos reales de trading.",
            "library.card1.title" => "Lanza un Bot en 30 Minutos",
            "library.card1.body" => "Un playbook paso a paso para configurar un bot conservador en menos de una hora.",
            "library.card2.title" => "Senales de Momentum que si Funcionan",
            "library.card2.body" => "Un marco simple para confirmar con RSI + MACD usando ejemplos reales.",
            "library.card3.title" => "Checklist de Control de Riesgo",
            "library.card3.body" => "Reduce el drawdown con una checklist previa antes de desplegar.",
            "library.email" => "Enviame los e-books",
            "library.note" => "Te enviaremos el enlace de la boveda a tu inbox.",
            "steps.title" => "Tu mes gratis, paso a paso",
            "steps.body" => "Recibe los e-books ahora y luego activa la prueba completa para desbloquear el producto real.",
            "steps.card1.title" => "Crea tu cuenta",
            "steps.card1.body" => "Inicia tu prueba de 30 dias al instante. Sin tarjeta.",
            "steps.card2.title" => "Lanza tu primer bot",
            "steps.card2.body" => "Sigue el playbook de inicio rapido desde la boveda y sal a produccion rapido.",
            "steps.card3.title" => "Desbloquea un descuento fundador",
            "steps.card3.body" => "Haz upgrade antes de que termine tu prueba para asegurar un precio reducido el primer ano.",
            "bonus.title" => "Mas bonos rotativos",
            "bonus.body" => "Recibiras mas que e-books. Rotamos nuevos recursos cada mes para que sigas descubriendo valor.",
            "bonus.list1" => "Plantillas de backtest por escenarios",
            "bonus.list2" => "Prompts semanales para revisar trades",
            "bonus.list3" => "Recursos sorpresa anunciados en el boletin",
            "bonus.how" => "Como funciona",
            "bonus.step1.title" => "Crea una cuenta gratuita",
            "bonus.step1.body" => "Desbloquea tu centro de recursos en minutos.",
            "bonus.step2.title" => "Unete al boletin",
            "bonus.step2.body" => "Enviamos nuevos materiales y notas de mercado.",
            "bonus.step3.title" => "Descarga cuando quieras",
            "bonus.step3.body" => "Accede a todo en una sola boveda, cuando quieras.",
            "bonus.cta" => "Quiero acceso a la boveda",
            "status.sent" => "Enlace de la boveda enviado. Revisa tu bandeja de entrada.",
            "error.web_only" => "El envio de freebies solo esta disponible en la version web.",
            _ => freebies_text(Language::EnUs, key),
        },
    }
}

#[component]
pub fn FreebiesPage(lang: Language) -> Element {
    let language = lang;
    let navigator = use_navigator();
    let seo_content = freebies_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let name = use_signal(String::new);
    let email = use_signal(String::new);
    let account_consent = use_signal(|| false);
    let newsletter_consent = use_signal(|| false);
    let show_error = use_signal(|| false);
    let show_upsell = use_signal(|| false);
    let freebies_message = use_signal(|| Option::<String>::None);
    let freebies_error = use_signal(|| Option::<String>::None);

    let can_continue = !email.read().trim().is_empty() && *account_consent.read();

    let toggle_account = {
        let mut account_consent = account_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let current = *account_consent.read();
            account_consent.set(!current);
            show_error.set(false);
        }
    };

    let toggle_newsletter = {
        let mut newsletter_consent = newsletter_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let current = *newsletter_consent.read();
            newsletter_consent.set(!current);
            show_error.set(false);
        }
    };

    let submit = {
        let mut show_error = show_error.clone();
        move |_| {
            if !can_continue {
                show_error.set(true);
                return;
            }
            navigator.push(Route::RegisterRoute { lang: language });
        }
    };

    let mut show_error_for_name = show_error.clone();
    let mut show_error_for_email = show_error.clone();
    let mut name_input = name.clone();
    let mut email_input = email.clone();

    let open_upsell = {
        let mut show_upsell = show_upsell.clone();
        let mut freebies_message = freebies_message.clone();
        let mut freebies_error = freebies_error.clone();
        let email = email.clone();
        #[cfg(target_arch = "wasm32")]
        let name = name.clone();
        #[cfg(target_arch = "wasm32")]
        let newsletter_consent = newsletter_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let email_value = email.read().trim().to_string();
            if email_value.is_empty() {
                show_error.set(true);
                freebies_error.set(Some(freebies_text(language, "error.vault_email").to_string()));
                return;
            }
            freebies_error.set(None);
            freebies_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let name_value = name.read().trim().to_string();
                let subscribe = *newsletter_consent.read();
                let mut show_upsell = show_upsell.clone();
                let mut freebies_message = freebies_message.clone();
                let mut freebies_error = freebies_error.clone();
                spawn_local(async move {
                    match send_freebies_email(language, &email_value, &name_value, subscribe).await {
                        Ok(message) => {
                            freebies_message.set(Some(message));
                            show_upsell.set(true);
                        }
                        Err(err) => {
                            freebies_error.set(Some(err));
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                show_upsell.set(true);
            }
        }
    };

    let close_upsell = {
        let mut show_upsell = show_upsell.clone();
        move |_| {
            show_upsell.set(false);
        }
    };

    let upsell_cta = {
        let mut show_upsell = show_upsell.clone();
        move |_| {
            show_upsell.set(false);
            navigator.push(Route::RegisterRoute { lang: language });
        }
    };

    rsx! {
        div { class: "freebies-page gradient-bg",
            UpsellPopup {
                lang: language,
                show: *show_upsell.read(),
                on_close: close_upsell,
                on_cta: upsell_cta,
            }
            section { class: "freebies-hero reveal-on-scroll",
                div { class: "container freebies-hero-grid",
                    div { class: "freebies-hero-copy fade-in-up reveal-item",
                        p { class: "freebies-eyebrow", { freebies_text(language, "hero.eyebrow") } }
                        h1 { class: "freebies-title",
                            { freebies_text(language, "hero.title") }
                            " "
                            span { { freebies_text(language, "hero.title_emphasis") } }
                        }
                        p { class: "freebies-subtitle",
                            { freebies_text(language, "hero.subtitle1") }
                        }
                        p { class: "freebies-subtitle",
                            { freebies_text(language, "hero.subtitle2") }
                        }
                        div { class: "freebies-offer",
                            div { class: "freebies-pill",
                                i { class: "fas fa-bolt" }
                                span { { freebies_text(language, "pill.1") } }
                            }
                            div { class: "freebies-pill",
                                i { class: "fas fa-book-open" }
                                span { { freebies_text(language, "pill.2") } }
                            }
                            div { class: "freebies-pill",
                                i { class: "fas fa-layer-group" }
                                span { { freebies_text(language, "pill.3") } }
                            }
                            div { class: "freebies-pill",
                                i { class: "fas fa-gift" }
                                span { { freebies_text(language, "pill.4") } }
                            }
                            div { class: "freebies-pill",
                                i { class: "fas fa-lock-open" }
                                span { { freebies_text(language, "pill.5") } }
                            }
                        }
                        ul { class: "freebies-list",
                            li { { freebies_text(language, "list.1") } }
                            li { { freebies_text(language, "list.2") } }
                            li { { freebies_text(language, "list.3") } }
                            li { { freebies_text(language, "list.4") } }
                        }
                    }
                    div { class: "freebies-hero-card glass-card float-card reveal-item lift-hover",
                        div { class: "freebies-card-header",
                            h3 { { freebies_text(language, "card.title") } }
                            p { { freebies_text(language, "card.body") } }
                        }
                        form { class: "freebies-form",
                            div { class: "form-group",
                                label { class: "form-label", { freebies_text(language, "form.name") } }
                                input {
                                    class: "form-input",
                                    r#type: "text",
                                    value: "{name.read()}",
                                    oninput: move |evt| {
                                        name_input.set(evt.value());
                                        show_error_for_name.set(false);
                                    },
                                    placeholder: "Taylor",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { freebies_text(language, "form.email") } }
                                input {
                                    class: "form-input",
                                    r#type: "email",
                                    value: "{email.read()}",
                                    oninput: move |evt| {
                                        email_input.set(evt.value());
                                        show_error_for_email.set(false);
                                    },
                                    placeholder: "you@example.com",
                                }
                            }
                            div { class: "consent-row",
                                input {
                                    r#type: "checkbox",
                                    checked: *account_consent.read(),
                                    onclick: toggle_account,
                                }
                                span { { freebies_text(language, "form.account") } }
                            }
                            div { class: "consent-row",
                                input {
                                    r#type: "checkbox",
                                    checked: *newsletter_consent.read(),
                                    onclick: toggle_newsletter,
                                }
                                span { { freebies_text(language, "form.newsletter") } }
                            }
                            if *show_error.read() {
                                p { class: "form-hint error", { freebies_text(language, "form.error") } }
                            } else {
                                p { class: "form-hint", { freebies_text(language, "form.hint") } }
                            }
                            button {
                                class: "btn btn-primary-custom freebies-submit",
                                r#type: "button",
                                disabled: !can_continue,
                                onclick: submit,
                                { freebies_text(language, "form.submit") }
                            }
                            p { class: "form-disclaimer",
                                { freebies_text(language, "form.member") }
                                " "
                                Link { to: Route::LoginRoute { lang: language }, { freebies_text(language, "form.login") } }
                            }
                        }
                    }
                }
            }

            section { class: "freebies-section reveal-on-scroll",
                div { class: "container",
                    div { class: "freebies-section-title",
                        h2 { { freebies_text(language, "library.title") } }
                        p { { freebies_text(language, "library.body") } }
                    }
                    div { class: "freebies-grid",
                        div { class: "freebies-card glass-card fade-in-up reveal-item lift-hover",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-book" }
                            }
                            h3 { { freebies_text(language, "library.card1.title") } }
                            p { { freebies_text(language, "library.card1.body") } }
                            span { class: "freebies-tag", "E-book 01" }
                        }
                        div { class: "freebies-card glass-card fade-in-up reveal-item lift-hover",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-chart-line" }
                            }
                            h3 { { freebies_text(language, "library.card2.title") } }
                            p { { freebies_text(language, "library.card2.body") } }
                            span { class: "freebies-tag", "E-book 02" }
                        }
                        div { class: "freebies-card glass-card fade-in-up reveal-item lift-hover",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-shield-alt" }
                            }
                            h3 { { freebies_text(language, "library.card3.title") } }
                            p { { freebies_text(language, "library.card3.body") } }
                            span { class: "freebies-tag", "E-book 03" }
                        }
                    }
                    div { class: "freebies-cta",
                        button {
                            class: "btn btn-outline-custom freebies-ebook-cta",
                            r#type: "button",
                            onclick: open_upsell,
                            { freebies_text(language, "library.email") }
                        }
                        p { class: "freebies-cta-note", { freebies_text(language, "library.note") } }
                        if let Some(message) = freebies_message.read().clone() {
                            p { class: "freebies-cta-note", "{message}" }
                        }
                        if let Some(message) = freebies_error.read().clone() {
                            p { class: "form-hint error", "{message}" }
                        }
                    }
                }
            }

            section { class: "freebies-section",
                div { class: "container",
                    div { class: "freebies-section-title",
                        h2 { { freebies_text(language, "steps.title") } }
                        p { { freebies_text(language, "steps.body") } }
                    }
                    div { class: "freebies-grid",
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-user-plus" }
                            }
                            h3 { { freebies_text(language, "steps.card1.title") } }
                            p { { freebies_text(language, "steps.card1.body") } }
                            span { class: "freebies-tag", "Step 01" }
                        }
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-rocket" }
                            }
                            h3 { { freebies_text(language, "steps.card2.title") } }
                            p { { freebies_text(language, "steps.card2.body") } }
                            span { class: "freebies-tag", "Step 02" }
                        }
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-tags" }
                            }
                            h3 { { freebies_text(language, "steps.card3.title") } }
                            p { { freebies_text(language, "steps.card3.body") } }
                            span { class: "freebies-tag", "Step 03" }
                        }
                    }
                }
            }

            section { class: "freebies-section freebies-bonus",
                div { class: "container freebies-bonus-grid",
                    div { class: "freebies-bonus-copy",
                        h2 { { freebies_text(language, "bonus.title") } }
                        p { { freebies_text(language, "bonus.body") } }
                        ul { class: "freebies-bonus-list",
                            li { { freebies_text(language, "bonus.list1") } }
                            li { { freebies_text(language, "bonus.list2") } }
                            li { { freebies_text(language, "bonus.list3") } }
                        }
                    }
                    div { class: "freebies-bonus-card glass-card",
                        h3 { { freebies_text(language, "bonus.how") } }
                        div { class: "freebies-steps",
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "01" }
                                div {
                                    h4 { { freebies_text(language, "bonus.step1.title") } }
                                    p { { freebies_text(language, "bonus.step1.body") } }
                                }
                            }
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "02" }
                                div {
                                    h4 { { freebies_text(language, "bonus.step2.title") } }
                                    p { { freebies_text(language, "bonus.step2.body") } }
                                }
                            }
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "03" }
                                div {
                                    h4 { { freebies_text(language, "bonus.step3.title") } }
                                    p { { freebies_text(language, "bonus.step3.body") } }
                                }
                            }
                        }
                        Link { class: "btn btn-outline-custom freebies-secondary", to: Route::RegisterRoute { lang: language }, { freebies_text(language, "bonus.cta") } }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn send_freebies_email(
    language: Language,
    email: &str,
    name: &str,
    subscribe_newsletter: bool,
) -> Result<String, String> {
    let body = serde_json::json!({
        "email": email,
        "name": if name.is_empty() { None } else { Some(name) },
        "subscribe_newsletter": subscribe_newsletter,
    });
    let _ = grpc_text("POST", "/api/freebies/send", Some(body.to_string())).await?;
    Ok(freebies_text(language, "status.sent").to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_freebies_email(
    language: Language,
    _email: &str,
    _name: &str,
    _subscribe_newsletter: bool,
) -> Result<String, String> {
    Err(freebies_text(language, "error.web_only").into())
}
