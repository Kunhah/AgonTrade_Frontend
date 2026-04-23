#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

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
    let _language = lang;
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
                            ai: "I could not reach the EpochalQuant agent. Try again in a moment."
                                .to_string(),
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
                ai: "Agent chat is available in the web build.".to_string(),
            });
            pending.set(false);
        }
    };

    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content",
                div { class: "container",
                    section { class: "dashboard-hero",
                        div { class: "dashboard-eyebrow", "AI assistant" }
                        h1 { class: "dashboard-hero-title", "Epochal Agent" }
                        p { class: "dashboard-hero-copy",
                            "Ask platform questions, troubleshoot bot setup, and get educational strategy guidance without leaving the workspace."
                        }
                        div { class: "dashboard-hero-badges",
                            span { class: "badge badge-success", "Platform support" }
                            span { class: "badge badge-info", "Strategy education" }
                            span { class: "badge badge-warning", "Risk aware" }
                        }
                    }

                    div {
                        style: "display: grid; grid-template-columns: minmax(0, 1fr) minmax(260px, 0.35fr); gap: 1rem; align-items: start;",
                        div { class: "card",
                            style: "min-height: 32rem; display: flex; flex-direction: column;",
                            div { class: "card-header",
                                div {
                                    h2 { class: "card-title", "Chat" }
                                    p { style: "margin: 0.3rem 0 0; color: var(--text-muted);",
                                        "Responses are educational and platform-focused. They are not financial advice."
                                    }
                                }
                                i { class: "fas fa-comments", style: "color: var(--accent-green); font-size: 1.35rem;" }
                            }

                            div {
                                style: "flex: 1; min-height: 20rem; max-height: 30rem; overflow-y: auto; display: grid; align-content: start; gap: 0.8rem; padding-right: 0.25rem;",
                                if messages.read().is_empty() {
                                    div { class: "indicator",
                                        div { class: "indicator-label", "Try asking" }
                                        div { class: "indicator-value", style: "font-size: 1rem; line-height: 1.45;",
                                            "How should I combine RSI and MACD in a bot?"
                                        }
                                    }
                                }
                                for turn in messages.read().iter() {
                                    div {
                                        style: "display: grid; gap: 0.55rem;",
                                        div {
                                            style: "justify-self: end; max-width: 84%; padding: 0.85rem 1rem; border-radius: 8px; background: rgba(0, 217, 167, 0.14); color: var(--text-light); border: 1px solid rgba(0, 217, 167, 0.25);",
                                            strong { style: "display: block; color: var(--accent-green); font-size: 0.78rem; margin-bottom: 0.25rem;", "You" }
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
                                    div { class: "loading", "Epochal is thinking..." }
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
                                    placeholder: "Type your message...",
                                    disabled: *pending.read(),
                                    style: "flex: 1; min-width: 0;",
                                }
                                button {
                                    class: "btn btn-primary-custom",
                                    onclick: send_message,
                                    disabled: *pending.read(),
                                    i { class: "fas fa-paper-plane", style: "margin-right: 0.45rem;" }
                                    { if *pending.read() { "Sending" } else { "Send" } }
                                }
                            }
                        }

                        aside { class: "card",
                            div { class: "card-header",
                                h3 { class: "card-title", "Good prompts" }
                                i { class: "fas fa-lightbulb", style: "color: var(--accent-green);" }
                            }
                            div { class: "indicator-grid", style: "grid-template-columns: 1fr;",
                                div { class: "indicator",
                                    div { class: "indicator-label", "Setup" }
                                    div { class: "indicator-value", style: "font-size: 0.95rem;", "Help me configure a BTC bot for a ranging market." }
                                }
                                div { class: "indicator",
                                    div { class: "indicator-label", "Debug" }
                                    div { class: "indicator-value", style: "font-size: 0.95rem;", "Why might my backtest look better than live results?" }
                                }
                                div { class: "indicator",
                                    div { class: "indicator-label", "Risk" }
                                    div { class: "indicator-value", style: "font-size: 0.95rem;", "How should I think about position sizing?" }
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
