//! Profile → "Sign-in methods": the providers and wallets linked to the
//! account (`GET /api/users/me/identities`), with "Link a wallet" and an
//! unlink button per entry. Google, X and Discord link themselves the first
//! time the user signs in with them; a wallet is linked here by signing a
//! one-time message.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::{t, Language};

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct LinkedIdentity {
    provider: String,
    subject: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct IdentitiesResponse {
    #[serde(default)]
    identities: Vec<LinkedIdentity>,
}

fn provider_name(language: Language, identity: &LinkedIdentity) -> String {
    match identity.provider.as_str() {
        "google" => "Google".into(),
        "x" => "X".into(),
        "discord" => "Discord".into(),
        "wallet_evm" => format!(
            "{} {}",
            t(language, "login_methods.wallet"),
            crate::utils::wallet_auth::short_address(&identity.subject)
        ),
        other => other.to_string(),
    }
}

#[component]
pub fn LoginMethodsPanel(lang: Language) -> Element {
    let language = lang;
    let identities = use_signal(Vec::<LinkedIdentity>::new);
    let reload = use_signal(|| 0u32);
    let status = use_signal(|| Option::<String>::None);
    let busy = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        let _ = reload.read();
        let mut identities = identities;
        wasm_bindgen_futures::spawn_local(async move {
            let resp: IdentitiesResponse = crate::utils::http::rest_json(
                "GET",
                "/api/users/me/identities",
                None,
            )
            .await
            .unwrap_or_default();
            identities.set(resp.identities);
        });
    });

    let link_wallet = {
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut busy = busy;
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut status = status;
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                busy.set(true);
                status.set(None);
                let mut reload = reload;
                wasm_bindgen_futures::spawn_local(async move {
                    match crate::utils::wallet_auth::link_to_current_account().await {
                        Ok(_) => {
                            status.set(Some(t(language, "login_methods.linked").to_string()));
                            reload.set(reload() + 1);
                        }
                        Err(err) if err == "no_wallet" => {
                            status.set(Some(t(language, "wallet_auth.error.no_wallet").to_string()))
                        }
                        Err(err) => status.set(Some(err)),
                    }
                    busy.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            status.set(Some(t(language, "wallet_auth.web_only").to_string()));
        }
    };

    rsx! {
        div { class: "card profile-section",
            h4 { class: "profile-section-title", { t(language, "login_methods.title") } }
            p { class: "profile-section-body", { t(language, "login_methods.body") } }
            ul { style: "list-style: none; margin: 0 0 0.75rem; padding: 0; display: grid; gap: 0.4rem;",
                li { style: "display: flex; justify-content: space-between; color: var(--text-light);",
                    span { { t(language, "login_methods.password") } }
                }
                for identity in identities.read().iter().cloned() {
                    li { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; color: var(--text-light);",
                        span { { provider_name(language, &identity) } }
                        button {
                            r#type: "button",
                            class: "btn btn-outline-custom",
                            style: "padding: 0.2rem 0.6rem; font-size: 0.8rem;",
                            onclick: {
                                let identity = identity.clone();
                                #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
                                let mut reload = reload;
                                move |_| {
                                    #[cfg(target_arch = "wasm32")]
                                    {
                                        let body = serde_json::json!({
                                            "provider": identity.provider,
                                            "subject": identity.subject,
                                        })
                                        .to_string();
                                        wasm_bindgen_futures::spawn_local(async move {
                                            let _ = crate::utils::http::rest_text(
                                                "DELETE",
                                                "/api/users/me/identities",
                                                Some(body),
                                            )
                                            .await;
                                            reload.set(reload() + 1);
                                        });
                                    }
                                    #[cfg(not(target_arch = "wasm32"))]
                                    let _ = (&identity, &mut reload);
                                }
                            },
                            { t(language, "login_methods.unlink") }
                        }
                    }
                }
            }
            button {
                r#type: "button",
                class: "btn btn-secondary",
                disabled: *busy.read(),
                onclick: link_wallet,
                { t(language, "login_methods.link_wallet") }
            }
            if let Some(msg) = status.read().clone() {
                p { role: "status", style: "margin: 0.5rem 0 0; color: var(--text-muted); font-size: 0.88rem;", "{msg}" }
            }
        }
    }
}
