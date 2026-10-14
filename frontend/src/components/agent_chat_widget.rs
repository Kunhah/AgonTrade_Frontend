#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[derive(Clone, Debug, PartialEq)]
struct WidgetTurn {
    user: String,
    ai: String,
}

#[derive(Serialize)]
struct WidgetChatRequest {
    message: String,
}

#[derive(Deserialize)]
struct WidgetChatResponse {
    reply: String,
}

#[component]
pub fn AgentChatWidget(lang: Language) -> Element {
    let mut open = use_signal(|| false);
    let mut input = use_signal(String::new);
    let mut messages = use_signal(Vec::<WidgetTurn>::new);
    let mut pending = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    let toggle = move |_| {
        let next = !*open.read();
        open.set(next);
    };

    let mut submit = move || {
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
                match post_widget_message(user_message.clone()).await {
                    Ok(reply) => messages.write().push(WidgetTurn {
                        user: user_message,
                        ai: reply,
                    }),
                    Err(err) => {
                        error.set(Some(err.clone()));
                        messages.write().push(WidgetTurn {
                            user: user_message,
                            ai: t(lang, "agent_widget.error.unreachable").to_string(),
                        });
                    }
                }
                pending.set(false);
            });
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            messages.write().push(WidgetTurn {
                user: user_message,
                ai: t(lang, "agent_widget.error.web_only").to_string(),
            });
            pending.set(false);
        }
    };
    let send_click = {
        let mut submit = submit.clone();
        move |_| submit()
    };
    let send_key = {
        let mut submit = submit.clone();
        move |evt: KeyboardEvent| {
            if evt.key() == Key::Enter {
                submit();
            }
        }
    };
    let _ = &submit;

    let is_open = *open.read();

    rsx! {
        div {
            id: "eq-chat-dock",
            style: "position: fixed; right: max(0.75rem, env(safe-area-inset-right)); bottom: max(0.75rem, env(safe-area-inset-bottom)); z-index: 1100; display: flex; flex-direction: column; align-items: flex-end; gap: 0.55rem; max-width: min(calc(100vw - 1.5rem), 22rem);",
            if is_open {
                div {
                    style: "width: min(320px, calc(100vw - 1.5rem)); max-height: min(60vh, 420px); display: flex; flex-direction: column; background: rgba(8, 15, 26, 0.96); border: 1px solid rgba(148, 163, 184, 0.18); border-radius: clamp(14px, 4vw, 16px); box-shadow: 0 18px 48px rgba(0, 0, 0, 0.36); overflow: hidden; backdrop-filter: blur(18px);",
                    div {
                        style: "display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; padding: clamp(0.5rem, 2vw, 0.6rem) clamp(0.6rem, 2.4vw, 0.75rem); border-bottom: 1px solid rgba(148, 163, 184, 0.12);",
                        div { style: "display: flex; align-items: center; gap: 0.5rem; min-width: 0;",
                            span {
                                style: "display: inline-flex; align-items: center; justify-content: center; width: clamp(1.45rem, 5vw, 1.6rem); height: clamp(1.45rem, 5vw, 1.6rem); border-radius: 999px; background: rgba(0, 178, 252, 0.126); color: var(--accent-brand);",
                                i { class: "fas fa-robot", style: "font-size: clamp(0.68rem, 2.3vw, 0.75rem);" }
                            }
                            span { style: "color: var(--text-light); font-weight: 700; font-size: clamp(0.82rem, 2.7vw, 0.88rem); white-space: nowrap; overflow: hidden; text-overflow: ellipsis;", { t(lang, "agent_widget.title") } }
                        }
                        button {
                            r#type: "button",
                            style: "background: transparent; border: none; color: var(--text-muted); font-size: clamp(0.95rem, 3vw, 1.05rem); cursor: pointer; padding: 0.25rem; line-height: 1;",
                            onclick: toggle,
                            i { class: "fas fa-times" }
                        }
                    }
                    div {
                        style: "flex: 1; overflow-y: auto; padding: clamp(0.6rem, 2.4vw, 0.75rem); display: grid; align-content: start; gap: 0.55rem;",
                        if messages.read().is_empty() {
                            div {
                                style: "color: var(--text-muted); font-size: clamp(0.78rem, 2.5vw, 0.82rem); line-height: 1.45;",
                                { t(lang, "agent_widget.empty") }
                            }
                        }
                        for turn in messages.read().iter() {
                            div {
                                style: "display: grid; gap: 0.35rem;",
                                div {
                                    style: "justify-self: end; max-width: 90%; padding: clamp(0.45rem, 1.8vw, 0.5rem) clamp(0.6rem, 2.3vw, 0.7rem); border-radius: 10px; background: rgba(0, 178, 252, 0.098); border: 1px solid rgba(0, 178, 252, 0.154); color: var(--text-light); font-size: clamp(0.8rem, 2.6vw, 0.85rem); white-space: pre-wrap;",
                                    "{turn.user}"
                                }
                                div {
                                    style: "justify-self: start; max-width: 92%; padding: clamp(0.45rem, 1.8vw, 0.5rem) clamp(0.6rem, 2.3vw, 0.7rem); border-radius: 10px; background: rgba(148, 163, 184, 0.10); border: 1px solid rgba(148, 163, 184, 0.16); color: var(--text-light); font-size: clamp(0.8rem, 2.6vw, 0.85rem); white-space: pre-wrap;",
                                    "{turn.ai}"
                                }
                            }
                        }
                        if *pending.read() {
                            div { style: "color: var(--text-muted); font-size: clamp(0.76rem, 2.4vw, 0.8rem);", { t(lang, "agent_widget.pending") } }
                        }
                        if let Some(err) = error.read().as_ref() {
                            div { style: "color: #ff8899; font-size: clamp(0.76rem, 2.4vw, 0.8rem);", "{err}" }
                        }
                    }
                    div {
                        style: "display: flex; gap: 0.4rem; padding: clamp(0.5rem, 2vw, 0.55rem) clamp(0.55rem, 2.2vw, 0.6rem); border-top: 1px solid rgba(148, 163, 184, 0.12);",
                        input {
                            r#type: "text",
                            placeholder: t(lang, "agent_widget.placeholder"),
                            value: "{input.read()}",
                            oninput: move |evt| input.set(evt.value()),
                            onkeydown: send_key,
                            disabled: *pending.read(),
                            style: "flex: 1; min-width: 0; padding: clamp(0.42rem, 1.8vw, 0.45rem) clamp(0.55rem, 2.2vw, 0.6rem); border-radius: 10px; border: 1px solid rgba(148, 163, 184, 0.18); background: rgba(255, 255, 255, 0.04); color: var(--text-light); font-size: clamp(0.8rem, 2.6vw, 0.85rem);",
                        }
                        button {
                            r#type: "button",
                            class: "btn btn-primary-custom",
                            style: "padding: clamp(0.42rem, 1.8vw, 0.45rem) clamp(0.6rem, 2.3vw, 0.7rem); font-size: clamp(0.8rem, 2.6vw, 0.85rem);",
                            disabled: *pending.read(),
                            onclick: send_click,
                            i { class: "fas fa-paper-plane" }
                        }
                    }
                }
            }
            button {
                r#type: "button",
                style: "display: inline-flex; align-items: center; gap: clamp(0.5rem, 2.2vw, 0.65rem); padding: clamp(0.72rem, 2.8vw, 0.85rem) clamp(1rem, 4vw, 1.25rem); border-radius: 999px; background: rgba(8, 15, 26, 0.92); border: 1px solid rgba(148, 163, 184, 0.22); color: var(--text-light); font-size: clamp(0.9rem, 3vw, 1rem); font-weight: 700; cursor: pointer; box-shadow: 0 14px 32px rgba(0, 0, 0, 0.36); backdrop-filter: blur(12px);",
                onclick: toggle,
                span {
                    style: "display: inline-flex; align-items: center; justify-content: center; width: clamp(1.6rem, 5.8vw, 1.85rem); height: clamp(1.6rem, 5.8vw, 1.85rem); border-radius: 999px; background: rgba(0, 178, 252, 0.154); color: var(--accent-brand);",
                    i { class: "fas fa-robot", style: "font-size: clamp(0.82rem, 3vw, 0.95rem);" }
                }
                { if is_open { t(lang, "agent_widget.toggle.close") } else { t(lang, "agent_widget.toggle.open") } }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn post_widget_message(message: String) -> Result<String, String> {
    let body = serde_json::to_string(&WidgetChatRequest { message }).map_err(|e| format!("{e}"))?;
    let response: WidgetChatResponse = rest_json("POST", "/api/agent/chat", Some(body)).await?;
    Ok(response.reply)
}
