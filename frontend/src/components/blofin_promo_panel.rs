//! BloFin sponsorship promo — redeem a free month of Pro with a BloFin API key.
//!
//! The panel hides itself entirely when the promo isn't running: the status
//! endpoint returns a flat "not redeemed" while `BLOFIN_PROMO_ENABLED` is off,
//! and the redeem call 404s, so an ended sponsorship can't be redeemed by anyone
//! who kept the page open.
//!
//! The key is sent once, verified server-side, and discarded — it is never
//! stored. The copy says so, because asking for a trading secret without
//! explaining what happens to it is how you train users to get phished.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

/// Where users create the BloFin account that qualifies. Redemptions from
/// accounts not registered under this link are rejected once the affiliate
/// credentials are configured server-side.
const BLOFIN_REFERRAL_URL: &str = "https://partner.blofin.com/d/epochalquant";
const BLOFIN_API_KEY_URL: &str = "https://blofin.com/account/apis";

#[derive(Debug, Clone, Default, Deserialize)]
struct PromoStatus {
    redeemed: bool,
    /// Redeemed, but waiting for the current plan to lapse before it starts.
    banked: bool,
    expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct RedeemRequest {
    api_key: String,
    secret_key: String,
    passphrase: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RedeemResponse {
    message: String,
}

#[derive(Debug, Clone, PartialEq)]
enum PanelState {
    Idle,
    Submitting,
    Done(String),
    Failed(String),
}

/// Trim an ISO timestamp to just the date — the hour a promo lapses is noise.
fn date_only(raw: &str) -> String {
    raw.split('T').next().unwrap_or(raw).to_string()
}

#[component]
pub fn BlofinPromoPanel(lang: Language) -> Element {
    let mut status = use_signal(PromoStatus::default);
    let mut state = use_signal(|| PanelState::Idle);
    let mut api_key = use_signal(String::new);
    let mut secret_key = use_signal(String::new);
    let mut passphrase = use_signal(String::new);

    use_effect(move || {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = &mut status;
        }
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                // Promo off or request failed → leave the default (not redeemed);
                // the panel simply offers the form, and redeem 404s if it's off.
                if let Ok(loaded) =
                    grpc_json::<PromoStatus>("GET", "/api/promos/blofin/status", None).await
                {
                    status.set(loaded);
                }
            });
        }
    });

    let submit = move |_| {
        let key = api_key.read().trim().to_string();
        let secret = secret_key.read().trim().to_string();
        let pass = passphrase.read().trim().to_string();
        if key.is_empty() || secret.is_empty() || pass.is_empty() {
            state.set(PanelState::Failed(
                t(lang, "promo.blofin.error.missing_fields").to_string(),
            ));
            return;
        }
        state.set(PanelState::Submitting);

        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let payload = RedeemRequest {
                api_key: key,
                secret_key: secret,
                passphrase: pass,
            };
            let body = serde_json::to_string(&payload).ok();
            match grpc_json::<RedeemResponse>("POST", "/api/promos/blofin/redeem", body).await {
                Ok(resp) => {
                    // Clear the secret from the form the moment it's no longer
                    // needed — no reason to leave it sitting in the DOM.
                    api_key.set(String::new());
                    secret_key.set(String::new());
                    passphrase.set(String::new());
                    state.set(PanelState::Done(resp.message.clone()));
                    if let Ok(loaded) =
                        grpc_json::<PromoStatus>("GET", "/api/promos/blofin/status", None).await
                    {
                        status.set(loaded);
                    }
                }
                Err(err) => {
                    let message = err.to_string();
                    state.set(PanelState::Failed(if message.trim().is_empty() {
                        t(lang, "promo.blofin.error.generic").to_string()
                    } else {
                        message
                    }));
                }
            }
        });
        #[cfg(not(target_arch = "wasm32"))]
        {
            state.set(PanelState::Idle);
        }
    };

    let snapshot = status.read().clone();
    let current = state.read().clone();

    rsx! {
        div { class: "card profile-section",
            h4 { class: "profile-section-title", { t(lang, "promo.blofin.title") } }

            if snapshot.redeemed {
                // Already redeemed: say which of the two states they're in, since
                // "banked" looks like nothing happened otherwise.
                if snapshot.banked {
                    p { class: "profile-section-body", { t(lang, "promo.blofin.status.banked") } }
                } else {
                    p { class: "profile-section-body",
                        { t(lang, "promo.blofin.status.active") }
                        if let Some(expires) = snapshot.expires_at.as_deref() {
                            " " { date_only(expires) }
                        }
                    }
                }
            } else {
                p { class: "profile-section-body", { t(lang, "promo.blofin.body") } }
                p { style: "margin: 0 0 0.85rem; color: var(--text-muted); font-size: 0.85rem;",
                    { t(lang, "promo.blofin.privacy") }
                }
                p { style: "margin: 0 0 0.85rem; font-size: 0.9rem;",
                    a { href: BLOFIN_REFERRAL_URL, target: "_blank", rel: "noopener noreferrer",
                        { t(lang, "promo.blofin.link.signup") }
                    }
                    " · "
                    a { href: BLOFIN_API_KEY_URL, target: "_blank", rel: "noopener noreferrer",
                        { t(lang, "promo.blofin.link.create_key") }
                    }
                }

                div { style: "display: flex; flex-direction: column; gap: 0.6rem; max-width: 26rem;",
                    input {
                        class: "form-control",
                        r#type: "text",
                        autocomplete: "off",
                        placeholder: "API Key",
                        value: "{api_key}",
                        oninput: move |e| api_key.set(e.value()),
                    }
                    input {
                        class: "form-control",
                        // password, not text: this is a live trading secret and
                        // users paste it on shared screens.
                        r#type: "password",
                        autocomplete: "off",
                        placeholder: "Secret Key",
                        value: "{secret_key}",
                        oninput: move |e| secret_key.set(e.value()),
                    }
                    input {
                        class: "form-control",
                        r#type: "password",
                        autocomplete: "off",
                        placeholder: "Passphrase",
                        value: "{passphrase}",
                        oninput: move |e| passphrase.set(e.value()),
                    }
                    button {
                        class: "btn btn-primary-custom",
                        disabled: current == PanelState::Submitting,
                        onclick: submit,
                        {
                            if current == PanelState::Submitting {
                                t(lang, "promo.blofin.cta.checking")
                            } else {
                                t(lang, "promo.blofin.cta.redeem")
                            }
                        }
                    }
                }
            }

            match current {
                PanelState::Done(message) => rsx! {
                    p { style: "margin: 0.85rem 0 0; color: var(--bs-success, #29b36b); font-size: 0.9rem;", "{message}" }
                },
                PanelState::Failed(message) => rsx! {
                    p { style: "margin: 0.85rem 0 0; color: var(--bs-danger, #e5534b); font-size: 0.9rem;", "{message}" }
                },
                _ => rsx! {},
            }
        }
    }
}
