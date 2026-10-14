#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::seo::{apply_seo, agent_chat_seo};

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

fn agent_chat_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "hero.eyebrow" => "AI assistant",
            "hero.title" => "Epochal Agent",
            "hero.copy" => "Ask platform questions, troubleshoot bot setup, and get educational strategy guidance without leaving the workspace.",
            "badge.support" => "Platform support",
            "badge.education" => "Strategy education",
            "badge.risk" => "Risk aware",
            "chat.title" => "Chat",
            "chat.disclaimer" => "Responses are educational and platform-focused. They are not financial advice.",
            "chat.you" => "You",
            "chat.try" => "Try asking",
            "chat.example" => "How should I combine RSI and MACD in a bot?",
            "chat.thinking" => "Epochal is thinking...",
            "chat.placeholder" => "Type your message...",
            "chat.sending" => "Sending",
            "chat.send" => "Send",
            "chat.unreachable" => "I could not reach the EpochalQuant agent. Try again in a moment.",
            "chat.web_only" => "Agent chat is available in the web build.",
            "prompts.title" => "Good prompts",
            "prompts.setup_label" => "Setup",
            "prompts.setup" => "Help me configure a BTC bot for a ranging market.",
            "prompts.debug_label" => "Debug",
            "prompts.debug" => "Why might my backtest look better than live results?",
            "prompts.risk_label" => "Risk",
            "prompts.risk" => "How should I think about position sizing?",
            _ => key,
        },
        Language::PtBr => match key {
            "hero.eyebrow" => "Assistente de IA",
            "hero.title" => "Epochal Agent",
            "hero.copy" => "Tire duvidas sobre a plataforma, resolva a configuracao do bot e receba orientacao educativa de estrategia sem sair do espaco de trabalho.",
            "badge.support" => "Suporte da plataforma",
            "badge.education" => "Educacao em estrategia",
            "badge.risk" => "Consciente de risco",
            "chat.title" => "Chat",
            "chat.disclaimer" => "As respostas sao educativas e focadas na plataforma. Nao sao recomendacoes financeiras.",
            "chat.you" => "Voce",
            "chat.try" => "Experimente perguntar",
            "chat.example" => "Como devo combinar RSI e MACD em um bot?",
            "chat.thinking" => "O Epochal esta pensando...",
            "chat.placeholder" => "Digite sua mensagem...",
            "chat.sending" => "Enviando",
            "chat.send" => "Enviar",
            "chat.unreachable" => "Nao consegui acessar o agente da EpochalQuant. Tente novamente em instantes.",
            "chat.web_only" => "O chat do agente esta disponivel na versao web.",
            "prompts.title" => "Bons prompts",
            "prompts.setup_label" => "Configuracao",
            "prompts.setup" => "Me ajude a configurar um bot de BTC para um mercado lateral.",
            "prompts.debug_label" => "Depuracao",
            "prompts.debug" => "Por que meu backtest pode parecer melhor que os resultados ao vivo?",
            "prompts.risk_label" => "Risco",
            "prompts.risk" => "Como devo pensar sobre o tamanho da posicao?",
            _ => agent_chat_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "hero.eyebrow" => "Asistente de IA",
            "hero.title" => "Epochal Agent",
            "hero.copy" => "Haz preguntas sobre la plataforma, resuelve la configuracion del bot y recibe orientacion educativa de estrategia sin salir del espacio de trabajo.",
            "badge.support" => "Soporte de la plataforma",
            "badge.education" => "Educacion en estrategia",
            "badge.risk" => "Consciente del riesgo",
            "chat.title" => "Chat",
            "chat.disclaimer" => "Las respuestas son educativas y enfocadas en la plataforma. No son asesoramiento financiero.",
            "chat.you" => "Tu",
            "chat.try" => "Prueba preguntar",
            "chat.example" => "Como deberia combinar RSI y MACD en un bot?",
            "chat.thinking" => "Epochal esta pensando...",
            "chat.placeholder" => "Escribe tu mensaje...",
            "chat.sending" => "Enviando",
            "chat.send" => "Enviar",
            "chat.unreachable" => "No pude conectar con el agente de EpochalQuant. Intentalo de nuevo en un momento.",
            "chat.web_only" => "El chat del agente esta disponible en la version web.",
            "prompts.title" => "Buenos prompts",
            "prompts.setup_label" => "Configuracion",
            "prompts.setup" => "Ayudame a configurar un bot de BTC para un mercado lateral.",
            "prompts.debug_label" => "Depuracion",
            "prompts.debug" => "Por que mi backtest podria verse mejor que los resultados en vivo?",
            "prompts.risk_label" => "Riesgo",
            "prompts.risk" => "Como deberia pensar sobre el tamano de la posicion?",
            _ => agent_chat_text(Language::EnUs, key),
        },
    }
}

#[derive(Clone, Debug, PartialEq)]
struct ChatTurn {
    user: String,
    ai: String,
}

#[derive(Serialize)]
struct ChatRequest {
    message: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    reply: String,
}

#[component]
pub fn AgentChatPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = agent_chat_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });
    let mut input = use_signal(String::new);
    let mut messages = use_signal(Vec::<ChatTurn>::new);
    let mut pending = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    let send_message = move |_| {
        let user_message = input.read().trim().to_string();
        if user_message.is_empty() || *pending.read() {
            return;
        }

        input.set(String::new());
        pending.set(true);
        error.set(None);

        #[cfg(target_arch = "wasm32")]
        {
            let mut messages = messages.clone();
            let mut pending = pending.clone();
            let mut error = error.clone();
            spawn_local(async move {
                match post_chat_message(user_message.clone()).await {
                    Ok(reply) => messages.write().push(ChatTurn {
                        user: user_message,
                        ai: reply,
                    }),
                    Err(err) => {
                        error.set(Some(err.clone()));
                        messages.write().push(ChatTurn {
                            user: user_message,
                            ai: agent_chat_text(language, "chat.unreachable").to_string(),
                        });
                    }
                }
                pending.set(false);
            });
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            messages.write().push(ChatTurn {
                user: user_message,
                ai: agent_chat_text(language, "chat.web_only").to_string(),
            });
            pending.set(false);
        }
    };

    rsx! {
        div { class: "dashboard-page",
            // The `main` landmark is owned by AppShell (app.rs), which renders it once
            // around the router Outlet and uses it as the skip-link target. A second
            // `main` here would nest the element (invalid HTML) and give the document
            // two `main` landmarks. This keeps the layout, drops the duplicate role.
            div { class: "main-content",
                div { class: "container",
                    section { class: "dashboard-hero",
                        div { class: "dashboard-eyebrow", { agent_chat_text(language, "hero.eyebrow") } }
                        h1 { class: "dashboard-hero-title", { agent_chat_text(language, "hero.title") } }
                        p { class: "dashboard-hero-copy",
                            { agent_chat_text(language, "hero.copy") }
                        }
                        div { class: "dashboard-hero-badges",
                            span { class: "badge badge-success", { agent_chat_text(language, "badge.support") } }
                            span { class: "badge badge-info", { agent_chat_text(language, "badge.education") } }
                            span { class: "badge badge-warning", { agent_chat_text(language, "badge.risk") } }
                        }
                    }

                    div {
                        style: "display: grid; grid-template-columns: minmax(0, 1fr) minmax(260px, 0.35fr); gap: 1rem; align-items: start;",
                        div { class: "card",
                            style: "min-height: 32rem; display: flex; flex-direction: column;",
                            div { class: "card-header",
                                div {
                                    h2 { class: "card-title", { agent_chat_text(language, "chat.title") } }
                                    p { style: "margin: 0.3rem 0 0; color: var(--text-muted);",
                                        { agent_chat_text(language, "chat.disclaimer") }
                                    }
                                }
                                i { class: "fas fa-comments", style: "color: var(--accent-brand); font-size: 1.35rem;" }
                            }

                            div {
                                style: "flex: 1; min-height: 20rem; max-height: 30rem; overflow-y: auto; display: grid; align-content: start; gap: 0.8rem; padding-right: 0.25rem;",
                                if messages.read().is_empty() {
                                    div { class: "indicator",
                                        div { class: "indicator-label", { agent_chat_text(language, "chat.try") } }
                                        div { class: "indicator-value", style: "font-size: 1rem; line-height: 1.45;",
                                            { agent_chat_text(language, "chat.example") }
                                        }
                                    }
                                }
                                for turn in messages.read().iter() {
                                    div {
                                        style: "display: grid; gap: 0.55rem;",
                                        div {
                                            style: "justify-self: end; max-width: 84%; padding: 0.85rem 1rem; border-radius: 8px; background: rgba(0, 178, 252, 0.098); color: var(--text-light); border: 1px solid rgba(0, 178, 252, 0.175);",
                                            strong { style: "display: block; color: var(--accent-brand); font-size: 0.78rem; margin-bottom: 0.25rem;", { agent_chat_text(language, "chat.you") } }
                                            span { "{turn.user}" }
                                        }
                                        div {
                                            style: "justify-self: start; max-width: 88%; padding: 0.85rem 1rem; border-radius: 8px; background: rgba(148, 163, 184, 0.10); color: var(--text-light); border: 1px solid rgba(148, 163, 184, 0.16); white-space: pre-wrap;",
                                            strong { style: "display: block; color: var(--text-muted); font-size: 0.78rem; margin-bottom: 0.25rem;", "Epochal" }
                                            span { "{turn.ai}" }
                                        }
                                    }
                                }
                                if *pending.read() {
                                    div { class: "loading", { agent_chat_text(language, "chat.thinking") } }
                                }
                            }

                            if let Some(err) = error.read().as_ref() {
                                div { class: "error-message", style: "margin-top: 0.85rem;", "{err}" }
                            }

                            div {
                                style: "display: flex; gap: 0.7rem; margin-top: 1rem; align-items: stretch;",
                                input {
                                    class: "form-input",
                                    value: "{input.read()}",
                                    oninput: move |event| input.set(event.value()),
                                    placeholder: agent_chat_text(language, "chat.placeholder"),
                                    disabled: *pending.read(),
                                    style: "flex: 1; min-width: 0;",
                                }
                                button {
                                    class: "btn btn-primary-custom",
                                    onclick: send_message,
                                    disabled: *pending.read(),
                                    i { class: "fas fa-paper-plane", style: "margin-right: 0.45rem;" }
                                    { if *pending.read() { agent_chat_text(language, "chat.sending") } else { agent_chat_text(language, "chat.send") } }
                                }
                            }
                        }

                        aside { class: "card",
                            div { class: "card-header",
                                h3 { class: "card-title", { agent_chat_text(language, "prompts.title") } }
                                i { class: "fas fa-lightbulb", style: "color: var(--accent-brand);" }
                            }
                            div { class: "indicator-grid", style: "grid-template-columns: 1fr;",
                                div { class: "indicator",
                                    div { class: "indicator-label", { agent_chat_text(language, "prompts.setup_label") } }
                                    div { class: "indicator-value", style: "font-size: 0.95rem;", { agent_chat_text(language, "prompts.setup") } }
                                }
                                div { class: "indicator",
                                    div { class: "indicator-label", { agent_chat_text(language, "prompts.debug_label") } }
                                    div { class: "indicator-value", style: "font-size: 0.95rem;", { agent_chat_text(language, "prompts.debug") } }
                                }
                                div { class: "indicator",
                                    div { class: "indicator-label", { agent_chat_text(language, "prompts.risk_label") } }
                                    div { class: "indicator-value", style: "font-size: 0.95rem;", { agent_chat_text(language, "prompts.risk") } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn post_chat_message(message: String) -> Result<String, String> {
    let body = serde_json::to_string(&ChatRequest { message }).map_err(|e| format!("{e}"))?;
    let response: ChatResponse = rest_json("POST", "/api/agent/chat", Some(body)).await?;
    Ok(response.reply)
}
