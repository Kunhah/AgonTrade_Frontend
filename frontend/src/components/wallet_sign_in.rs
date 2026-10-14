//! "Continue with wallet" for the login and register pages.
//!
//! One button runs the whole wallet sign-in (connect → sign → verify). The
//! server's answer decides what happens next, the same on both pages:
//! an existing account signs in, a new wallet continues on the register
//! form, and an account with an authenticator app asks for its code here.

use dioxus::prelude::*;

use crate::i18n::{t, Language};
use crate::utils::wallet_auth::{SignedChallenge, WalletSignIn};

#[derive(Props, Clone, PartialEq)]
pub struct WalletSignInButtonProps {
    pub lang: Language,
    /// Called with the post-login path once a session exists.
    pub on_logged_in: EventHandler<String>,
    /// Called when the wallet has no account yet (the pending sign-up
    /// cookie is set; the register form reads it).
    pub on_signup_required: EventHandler<()>,
}

#[component]
pub fn WalletSignInButton(props: WalletSignInButtonProps) -> Element {
    let language = props.lang;
    let busy = use_signal(|| false);
    let error = use_signal(|| Option::<String>::None);
    let pending_totp = use_signal(|| Option::<SignedChallenge>::None);
    let mut totp_code = use_signal(String::new);

    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
    let handle_result = {
        let on_logged_in = props.on_logged_in;
        let on_signup_required = props.on_signup_required;
        move |result: Result<WalletSignIn, String>,
              mut error: Signal<Option<String>>,
              mut pending_totp: Signal<Option<SignedChallenge>>| {
            match result {
                Ok(WalletSignIn::LoggedIn { post_login_path }) => {
                    pending_totp.set(None);
                    on_logged_in.call(post_login_path);
                }
                Ok(WalletSignIn::SignupRequired) => {
                    pending_totp.set(None);
                    on_signup_required.call(());
                }
                Ok(WalletSignIn::TotpRequired { address, signature }) => {
                    error.set(None);
                    pending_totp.set(Some(SignedChallenge { address, signature }));
                }
                Err(err) => error.set(Some(wallet_error_text(language, &err))),
            }
        }
    };

    let start = {
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut busy = busy;
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut error = error;
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                if *busy.read() {
                    return;
                }
                busy.set(true);
                error.set(None);
                let handle_result = handle_result.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let result = match crate::utils::wallet_auth::sign_challenge().await {
                        Ok(signed) => crate::utils::wallet_auth::verify(&signed, None).await,
                        Err(err) => Err(err),
                    };
                    handle_result(result, error, pending_totp);
                    busy.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error.set(Some(t(language, "wallet_auth.web_only").to_string()));
            }
        }
    };

    let submit_totp = {
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut busy = busy;
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let Some(signed) = pending_totp.read().clone() else {
                    return;
                };
                let code = totp_code.read().trim().to_string();
                if code.is_empty() {
                    return;
                }
                busy.set(true);
                let handle_result = handle_result.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let result = crate::utils::wallet_auth::verify(&signed, Some(&code)).await;
                    handle_result(result, error, pending_totp);
                    busy.set(false);
                });
            }
        }
    };

    rsx! {
        div { class: "wallet-sign-in", style: "display: grid; gap: 0.5rem;",
            button {
                r#type: "button",
                class: "btn btn-secondary",
                style: "width: 100%; display: inline-flex; align-items: center; justify-content: center; gap: 0.5rem;",
                disabled: *busy.read(),
                onclick: start,
                span { "aria-hidden": "true", "◈" }
                if *busy.read() {
                    { t(language, "wallet_auth.waiting") }
                } else {
                    { t(language, "wallet_auth.button") }
                }
            }
            p { style: "margin: 0; color: var(--text-muted); font-size: 0.8rem; text-align: center;",
                { t(language, "wallet_auth.hint") }
            }
            if pending_totp.read().is_some() {
                div { class: "form-group", style: "margin: 0;",
                    label { class: "form-label", r#for: "wallet-totp", { t(language, "auth.verify.totp_label") } }
                    div { style: "display: flex; gap: 0.5rem;",
                        input {
                            id: "wallet-totp",
                            class: "form-input",
                            inputmode: "numeric",
                            autocomplete: "one-time-code",
                            maxlength: "6",
                            value: "{totp_code.read()}",
                            oninput: move |e| totp_code.set(e.value()),
                        }
                        button {
                            r#type: "button",
                            class: "btn btn-primary",
                            disabled: *busy.read(),
                            onclick: submit_totp,
                            { t(language, "wallet_auth.totp_submit") }
                        }
                    }
                }
            }
            if let Some(err) = error.read().clone() {
                p { role: "alert", style: "margin: 0; color: #ffb3ba; font-size: 0.88rem;", "{err}" }
            }
        }
    }
}

fn wallet_error_text(language: Language, raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if raw == "no_wallet" {
        t(language, "wallet_auth.error.no_wallet").to_string()
    } else if lower.contains("reject") || lower.contains("denied") || lower.contains("4001") {
        t(language, "wallet_auth.error.rejected").to_string()
    } else if lower.contains("expired") {
        t(language, "wallet_auth.error.expired").to_string()
    } else if lower.contains("invalid two-factor") {
        t(language, "wallet_auth.error.totp").to_string()
    } else if lower.contains("admin") {
        t(language, "wallet_auth.error.admin").to_string()
    } else if lower.contains("confirm your email") {
        t(language, "wallet_auth.error.unconfirmed").to_string()
    } else {
        format!("{} {}", t(language, "wallet_auth.error.generic"), raw)
    }
}
