// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// This whole file is excluded from the build: its `mod` declaration is commented out.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use crate::i18n::{t, Language};
use crate::utils::navigation::validated_wallet_uri;
use serde_json;
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use js_sys::Reflect;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[derive(Clone, Debug, PartialEq)]
struct CryptoInvoice {
    invoice_id: String,
    chain: String,
    token_symbol: String,
    amount_display: String,
    recipient: String,
    payment_uri: String,
    status_url: String,
    expires_at: String,
}

#[component]
pub fn CryptoCheckoutPage(lang: Language, invoice_id: String) -> Element {
    let language = lang;
    let invoice = use_signal(|| Option::<CryptoInvoice>::None);
    let status = use_signal(|| "awaiting_payment".to_string());
    let status_note = use_signal(|| Option::<String>::None);
    let confirmed = use_signal(|| false);
    let failed = use_signal(|| false);
    let expired = use_signal(|| false);
    let time_left = use_signal(|| 0i64);

    // ✅ Safe URI
    let safe_payment_uri = invoice()
        .as_ref()
        .and_then(|inv| validated_wallet_uri(&inv.payment_uri).ok());

    use_effect({
        let invoice_id_effect = invoice_id.clone();
        to_owned![invoice, status, status_note, confirmed, failed, expired, time_left];

        move || {
            if let Some(stored) = get_invoice_from_storage(&invoice_id_effect) {
                invoice.set(Some(stored.clone()));

                // ⏱️ Start countdown
                if let Ok(expiry) = stored.expires_at.parse::<i64>() {
                    let now = current_unix_timestamp();
                    time_left.set((expiry - now).max(0));
                }
            }

            let invoice_id = invoice_id_effect.clone();

            if !is_safe_invoice_id(&invoice_id) {
                status.set("invalid_invoice_id".to_string());
                status_note.set(Some(t(language, "errors.crypto_checkout.invalid_invoice_id").to_string()));
                failed.set(true);
                return;
            }

            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                loop {
                    if confirmed() || failed() || expired() {
                        break;
                    }

                    if document_is_hidden() {
                        sleep_ms(3000).await;
                        continue;
                    }

                    match fetch_status(language, &invoice_id).await {
                        Ok((state, reason)) => {
                            status.set(state.clone());
                            status_note.set(reason.clone());

                            match state.as_str() {
                                "confirmed" => {
                                    confirmed.set(true);
                                    break;
                                }
                                "failed" => {
                                    failed.set(true);
                                    break;
                                }
                                "expired" => {
                                    expired.set(true);
                                    break;
                                }
                                _ => {}
                            }
                        }
                        Err(err) => {
                            status_note.set(Some(format!(
                                "{} {}",
                                t(language, "errors.crypto_checkout.network_error"),
                                err
                            )));
                        }
                    }

                    if time_left() > 0 {
                        time_left.set(time_left() - 3);
                    }

                    sleep_ms(3000).await;
                }
            });
        }
    });

    rsx! {
        div { class: "container", style: "padding-top: 120px; padding-bottom: 80px;",
            div { class: "row justify-content-center",
                div { class: "col-lg-8",

                    h1 { class: "mb-3", { t(language, "checkout.title") } }
                    p { class: "text-muted", { format!("{} {}", t(language, "checkout.invoice_label"), invoice_id) } }

                    if let Some(inv) = invoice() {
                        div { class: "glass-card", style: "padding: 24px;",

                            p { { format!("{} {}", t(language, "checkout.network_label"), inv.chain) } }
                            p { { format!("{} {}", t(language, "checkout.token_label"), inv.token_symbol) } }
                            p { { format!("{} {}", t(language, "checkout.amount_label"), inv.amount_display) } }
                            p { { format!("{} {}", t(language, "checkout.recipient_label"), inv.recipient) } }

                            if time_left() > 0 {
                                p { class: "text-warning",
                                    { format!("{} {} {}", t(language, "checkout.expires_in"), time_left(), t(language, "checkout.seconds_suffix")) }
                                }
                            }

                            {
                                if let Some(payment_uri) = safe_payment_uri.clone() {
                                    let payment_uri_for_copy = payment_uri.clone();

                                    rsx! {
                                        div { class: "mt-3",

                                            a {
                                                class: "btn btn-primary-custom",
                                                href: "{payment_uri}",
                                                { t(language, "checkout.open_in_wallet") }
                                            }

                                            button {
                                                class: "btn btn-outline-custom ms-2",
                                                onclick: move |_| {
                                                    let _ = copy_to_clipboard(&payment_uri_for_copy);
                                                },
                                                { t(language, "checkout.copy_payment_link") }
                                            }
                                        }

                                        img {
                                            class: "mt-4",
                                            src: "https://api.qrserver.com/v1/create-qr-code/?size=200x200&data={payment_uri}"
                                        }
                                    }
                                } else {
                                    rsx! {
                                        p { class: "text-warning",
                                            { t(language, "errors.crypto_checkout.wallet_link_unavailable") }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        div { class: "glass-card", style: "padding: 24px;",
                            p { { t(language, "errors.crypto_checkout.details_unavailable") } }
                        }
                    }

                    div { class: "mt-4",

                        h3 { { t(language, "checkout.status_heading") } }

                        if status() == "awaiting_payment" {
                            div { class: "alert alert-info",
                                { t(language, "errors.crypto_checkout.awaiting_payment") }
                            }
                        }

                        p { "{status()}" }

                        if let Some(note) = status_note() {
                            p { class: "text-danger", "{note}" }
                        }

                        if confirmed() {
                            div { class: "alert alert-success",
                                { t(language, "errors.crypto_checkout.payment_confirmed") }
                            }
                        }

                        if failed() {
                            div { class: "alert alert-danger",
                                { t(language, "errors.crypto_checkout.payment_failed") }
                            }
                        }

                        if expired() {
                            div { class: "alert alert-warning",
                                { t(language, "errors.crypto_checkout.payment_expired") }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ------------------------
// Storage
// ------------------------

#[cfg(target_arch = "wasm32")]
fn get_invoice_from_storage(invoice_id: &str) -> Option<CryptoInvoice> {
    let window = web_sys::window()?;
    let storage = window.local_storage().ok().flatten()?;
    let key = format!("crypto_invoice_{invoice_id}");
    let raw = storage.get_item(&key).ok().flatten()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;

    Some(CryptoInvoice {
        invoice_id: invoice_id.to_string(),
        chain: value.get("chain")?.as_str()?.to_string(),
        token_symbol: value.get("token_symbol")?.as_str()?.to_string(),
        amount_display: value.get("amount_display")?.as_str()?.to_string(),
        recipient: value.get("recipient")?.as_str()?.to_string(),
        payment_uri: value.get("payment_uri")?.as_str()?.to_string(),
        status_url: value.get("status_url")?.as_str()?.to_string(),
        expires_at: value.get("expires_at")?.as_str()?.to_string(),
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn get_invoice_from_storage(_invoice_id: &str) -> Option<CryptoInvoice> {
    None
}

// ------------------------
// API
// ------------------------

async fn fetch_status(language: Language, invoice_id: &str) -> Result<(String, Option<String>), String> {
    if !is_safe_invoice_id(invoice_id) {
        return Err(t(language, "errors.crypto_checkout.invalid_invoice_id").to_string());
    }

    let url = format!("/api/payment/crypto/status/{invoice_id}");
    let value: serde_json::Value = grpc_json("GET", &url, None).await?;

    let status = value.get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();

    let reason = value.get("reason")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Ok((status, reason))
}

// ------------------------
// Validation
// ------------------------

fn is_safe_invoice_id(value: &str) -> bool {
    let trimmed = value.trim();

    if trimmed.len() < 12 || trimmed.len() > 128 {
        return false;
    }

    trimmed.chars().all(|ch|
        ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'
    )
}

#[cfg(target_arch = "wasm32")]
fn document_is_hidden() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Some(document) = window.document() else {
        return false;
    };

    Reflect::get(document.as_ref(), &JsValue::from_str("hidden"))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn current_unix_timestamp() -> i64 {
    js_sys::Date::now() as i64 / 1000
}

#[cfg(target_arch = "wasm32")]
async fn sleep_ms(ms: u32) {
    gloo_timers::future::TimeoutFuture::new(ms).await;
}

// ------------------------
// Clipboard
// ------------------------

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
