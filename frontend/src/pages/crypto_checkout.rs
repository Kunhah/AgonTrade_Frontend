#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[cfg(target_arch = "wasm32")]
use serde_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::validated_wallet_uri;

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
    let invoice = use_signal(|| Option::<CryptoInvoice>::None);
    let status = use_signal(|| "awaiting_payment".to_string());
    let status_note = use_signal(|| Option::<String>::None);
    let confirmed = use_signal(|| false);
    let failed = use_signal(|| false);
    let expired = use_signal(|| false);
    let safe_payment_uri = invoice()
        .as_ref()
        .and_then(|inv| validated_wallet_uri(&inv.payment_uri).ok());

    use_effect({
        let invoice_id_effect = invoice_id.clone();
        to_owned![invoice, status, status_note, confirmed, failed, expired];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(stored) = get_invoice_from_storage(&invoice_id_effect) {
                    invoice.set(Some(stored));
                }
                let invoice_id = invoice_id_effect.clone();
                if !is_safe_invoice_id(&invoice_id) {
                    status.set("invalid_invoice_id".to_string());
                    status_note.set(Some("Invalid invoice identifier format.".to_string()));
                    failed.set(true);
                    return;
                }
                spawn_local(async move {
                    loop {
                        if confirmed() {
                            break;
                        }
                        if let Ok((state, reason)) = fetch_status(&invoice_id).await {
                            status.set(state.clone());
                            status_note.set(reason.clone());
                            if state == "confirmed" {
                                confirmed.set(true);
                                break;
                            }
                            if state == "failed" {
                                failed.set(true);
                                break;
                            }
                            if state == "expired" {
                                expired.set(true);
                                break;
                            }
                            if state == "failed" || state == "expired" {
                                break;
                            }
                        }
                        gloo_timers::future::TimeoutFuture::new(3000).await;
                    }
                });
            }
        }
    });

    rsx! {
        div { class: "container", style: "padding-top: 120px; padding-bottom: 80px;",
            div { class: "row justify-content-center",
                div { class: "col-lg-8",
                    h1 { class: "mb-3", "Crypto payment" }
                    p { class: "text-muted", "Invoice: {invoice_id}" }

                    if let Some(inv) = invoice() {
                        div { class: "glass-card", style: "padding: 24px;",
                            p { class: "mb-1", "Network: {inv.chain}" }
                            p { class: "mb-1", "Token: {inv.token_symbol}" }
                            p { class: "mb-1", "Amount: {inv.amount_display}" }
                            p { class: "mb-3", "Recipient: {inv.recipient}" }

                            if let Some(payment_uri) = safe_payment_uri.clone() {
                                a { class: "btn btn-primary-custom", href: "{payment_uri}", "Open in wallet" }
                                button {
                                    class: "btn btn-outline-custom ms-2",
                                    onclick: move |_| {
                                        #[cfg(target_arch = "wasm32")]
                                        {
                                            let _ = copy_to_clipboard(&payment_uri);
                                        }
                                    },
                                    "Copy payment link"
                                }
                            } else {
                                p { class: "text-warning mb-0", "Wallet link unavailable for this invoice." }
                            }
                        }
                    } else {
                        div { class: "glass-card", style: "padding: 24px;",
                            p { "Payment details are loading or unavailable." }
                        }
                    }

                    div { class: "mt-4",
                        h3 { class: "mb-2", "Status" }
                        p { class: "mb-1", "{status()}" }
                        if let Some(note) = status_note() {
                            p { class: "text-danger", "{note}" }
                        }
                        if confirmed() {
                            div { class: "alert alert-success mt-3", "Payment confirmed. Thank you!" }
                        }
                        if failed() {
                            div { class: "alert alert-danger mt-3", "Payment failed. Please try again." }
                        }
                        if expired() {
                            div { class: "alert alert-warning mt-3", "Payment expired. Please create a new invoice." }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn get_invoice_from_storage(invoice_id: &str) -> Option<CryptoInvoice> {
    let window = web_sys::window()?;
    let storage = window.local_storage().ok().flatten()?;
    let key = format!("crypto_invoice_{invoice_id}");
    let raw = storage.get_item(&key).ok().flatten()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    Some(CryptoInvoice {
        invoice_id: invoice_id.to_string(),
        chain: value.get("chain").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        token_symbol: value.get("token_symbol").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        amount_display: value.get("amount_display").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        recipient: value.get("recipient").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        payment_uri: value.get("payment_uri").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        status_url: value.get("status_url").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        expires_at: value.get("expires_at").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
async fn fetch_status(invoice_id: &str) -> Result<(String, Option<String>), String> {
    if !is_safe_invoice_id(invoice_id) {
        return Err("Invalid invoice identifier format.".to_string());
    }
    let url = format!("/api/payment/crypto/status/{invoice_id}");
    let value: serde_json::Value = grpc_json("GET", &url, None).await?;
    let status = value.get("status").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
    let reason = value.get("reason").and_then(|v| v.as_str()).map(|s| s.to_string());
    Ok((status, reason))
}

fn is_safe_invoice_id(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.len() < 12 || trimmed.len() > 128 {
        return false;
    }
    trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

#[cfg(target_arch = "wasm32")]
fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("No window")?;
    let navigator = window.navigator();
    let clipboard = navigator.clipboard();
    let promise = clipboard.write_text(text);
    wasm_bindgen_futures::spawn_local(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    });
    Ok(())
}
