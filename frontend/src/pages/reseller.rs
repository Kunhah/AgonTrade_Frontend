// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// This whole file is excluded from the build: its `mod` declaration is commented out.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::components::billing_cycle_selector::{BillingCycle, BillingCycleSelector};
use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_json, grpc_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::navigate_to_checkout_url;

fn reseller_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "error.sign_in" => "Sign in to request reseller access.",
            "error.code_required" => "Choose a reseller code to continue.",
            "error.web_only" => "Reseller activation is only supported in the web build.",
            "error.link_web_only" => "Reseller links are only supported in the web build.",
            "error.quantity" => "Enter a valid quantity greater than zero.",
            "error.quote_web_only" => "Bulk quote is only supported in the web build.",
            "error.bulk_web_only" => "Bulk purchases are only supported in the web build.",
            "status.requested" => "Reseller request submitted. We will review it shortly.",
            "status.link_generated" => "Reseller link generated.",
            "status.quote_updated" => "Bulk quote updated.",
            "status.redirecting" => "Redirecting to secure checkout...",
            "hero.eyebrow" => "Reseller program",
            "hero.title" => "Sell licenses with your own pricing",
            "hero.subtitle" => "Approved resellers pre-buy licenses, set custom pricing, and share signed links with their customers.",
            "access.title" => "Reseller access",
            "access.body" => "Request access or manage your reseller link once approved.",
            "access.code" => "Reseller code",
            "access.hint" => "Sign in to request reseller access.",
            "access.sign_in" => "Sign in",
            "access.submitting" => "Submitting...",
            "access.submit" => "Request access",
            "dashboard.title" => "Reseller dashboard",
            "dashboard.body" => "Monitor credits, generate signed links, and track sales.",
            "status.card" => "Status",
            "status.approved" => "Approved",
            "status.pending" => "Pending",
            "status.not_registered" => "Not registered",
            "status.id" => "Reseller ID:",
            "credits.card" => "Credits",
            "credits.available" => "Available:",
            "credits.used" => "Used:",
            "credits.available_suffix" => "available",
            "link.card" => "Active link",
            "link.uses" => "Uses:",
            "link.price" => "Price:",
            "link.none" => "No link",
            "performance.card" => "Performance",
            "performance.conversions" => "Conversions:",
            "performance.sold" => "Sold:",
            "performance.none" => "No data yet",
            "bulk.title" => "Buy licenses in bulk",
            "bulk.body" => "Higher quantities automatically apply better discounts.",
            "common.tier" => "Tier",
            "common.quantity" => "Quantity",
            "bulk.loading" => "Loading...",
            "bulk.quote" => "Get quote",
            "bulk.processing" => "Processing...",
            "bulk.buy" => "Buy licenses",
            "bulk.quote_label" => "Bulk quote",
            "link.title" => "Generate a reseller link",
            "link.body" => "Set your customer price and share a signed URL.",
            "link.price_label" => "Price (USD)",
            "link.billing" => "Billing",
            "link.monthly" => "Monthly",
            "link.annual" => "Annual",
            "link.expires" => "Expires (days, optional)",
            "link.creating" => "Creating...",
            "link.create" => "Create link",
            "link.yours" => "Your reseller link",
            "sales.title" => "Recent sales",
            "sales.body" => "Payments tagged to your reseller link.",
            "sales.empty" => "No sales yet.",
            "sales.date" => "Date",
            "sales.type" => "Type",
            "sales.amount" => "Amount",
            "sales.payout" => "Payout",
            _ => key,
        },
        Language::PtBr => match key {
            "error.sign_in" => "Entre para solicitar acesso de revendedor.",
            "error.code_required" => "Escolha um codigo de revendedor para continuar.",
            "error.web_only" => "A ativacao de revendedor so e suportada na versao web.",
            "error.link_web_only" => "Links de revendedor so sao suportados na versao web.",
            "error.quantity" => "Informe uma quantidade valida maior que zero.",
            "error.quote_web_only" => "A cotacao em lote so e suportada na versao web.",
            "error.bulk_web_only" => "Compras em lote so sao suportadas na versao web.",
            "status.requested" => "Solicitacao de revendedor enviada. Vamos analisar em breve.",
            "status.link_generated" => "Link de revendedor gerado.",
            "status.quote_updated" => "Cotacao em lote atualizada.",
            "status.redirecting" => "Redirecionando para o checkout seguro...",
            "hero.eyebrow" => "Programa de Revendedores",
            "hero.title" => "Venda licencas com seu proprio preco",
            "hero.subtitle" => "Revendedores aprovados compram licencas antecipadamente, definem precos personalizados e compartilham links assinados com seus clientes.",
            "access.title" => "Acesso de revendedor",
            "access.body" => "Solicite acesso ou gerencie seu link de revendedor quando for aprovado.",
            "access.code" => "Codigo de revendedor",
            "access.hint" => "Entre para solicitar acesso de revendedor.",
            "access.sign_in" => "Entrar",
            "access.submitting" => "Enviando...",
            "access.submit" => "Solicitar acesso",
            "dashboard.title" => "Painel do revendedor",
            "dashboard.body" => "Monitore creditos, gere links assinados e acompanhe vendas.",
            "status.card" => "Status",
            "status.approved" => "Aprovado",
            "status.pending" => "Pendente",
            "status.not_registered" => "Nao registrado",
            "status.id" => "ID do revendedor:",
            "credits.card" => "Creditos",
            "credits.available" => "Disponiveis:",
            "credits.used" => "Usados:",
            "credits.available_suffix" => "disponiveis",
            "link.card" => "Link ativo",
            "link.uses" => "Usos:",
            "link.price" => "Preco:",
            "link.none" => "Sem link",
            "performance.card" => "Performance",
            "performance.conversions" => "Conversoes:",
            "performance.sold" => "Vendido:",
            "performance.none" => "Sem dados ainda",
            "bulk.title" => "Compre licencas em lote",
            "bulk.body" => "Quantidades maiores aplicam descontos melhores automaticamente.",
            "common.tier" => "Plano",
            "common.quantity" => "Quantidade",
            "bulk.loading" => "Carregando...",
            "bulk.quote" => "Gerar cotacao",
            "bulk.processing" => "Processando...",
            "bulk.buy" => "Comprar licencas",
            "bulk.quote_label" => "Cotacao em lote",
            "link.title" => "Gerar um link de revendedor",
            "link.body" => "Defina o preco do cliente e compartilhe uma URL assinada.",
            "link.price_label" => "Preco (USD)",
            "link.billing" => "Cobranca",
            "link.monthly" => "Mensal",
            "link.annual" => "Anual",
            "link.expires" => "Expira (dias, opcional)",
            "link.creating" => "Criando...",
            "link.create" => "Criar link",
            "link.yours" => "Seu link de revendedor",
            "sales.title" => "Vendas recentes",
            "sales.body" => "Pagamentos vinculados ao seu link de revendedor.",
            "sales.empty" => "Sem vendas ainda.",
            "sales.date" => "Data",
            "sales.type" => "Tipo",
            "sales.amount" => "Valor",
            "sales.payout" => "Repasse",
            _ => reseller_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "error.sign_in" => "Inicia sesion para solicitar acceso de revendedor.",
            "error.code_required" => "Elige un codigo de revendedor para continuar.",
            "error.web_only" => "La activacion de revendedores solo esta disponible en la version web.",
            "error.link_web_only" => "Los enlaces de revendedor solo estan disponibles en la version web.",
            "error.quantity" => "Ingresa una cantidad valida mayor que cero.",
            "error.quote_web_only" => "La cotizacion por lote solo esta disponible en la version web.",
            "error.bulk_web_only" => "Las compras por lote solo estan disponibles en la version web.",
            "status.requested" => "Solicitud de revendedor enviada. La revisaremos pronto.",
            "status.link_generated" => "Enlace de revendedor generado.",
            "status.quote_updated" => "Cotizacion por lote actualizada.",
            "status.redirecting" => "Redirigiendo al checkout seguro...",
            "hero.eyebrow" => "Programa de Revendedores",
            "hero.title" => "Vende licencias con tu propio precio",
            "hero.subtitle" => "Los revendedores aprobados compran licencias por adelantado, fijan precios personalizados y comparten enlaces firmados con sus clientes.",
            "access.title" => "Acceso de revendedor",
            "access.body" => "Solicita acceso o gestiona tu enlace de revendedor una vez aprobado.",
            "access.code" => "Codigo de revendedor",
            "access.hint" => "Inicia sesion para solicitar acceso de revendedor.",
            "access.sign_in" => "Ingresar",
            "access.submitting" => "Enviando...",
            "access.submit" => "Solicitar acceso",
            "dashboard.title" => "Panel del revendedor",
            "dashboard.body" => "Monitorea creditos, genera enlaces firmados y sigue las ventas.",
            "status.card" => "Estado",
            "status.approved" => "Aprobado",
            "status.pending" => "Pendiente",
            "status.not_registered" => "No registrado",
            "status.id" => "ID del revendedor:",
            "credits.card" => "Creditos",
            "credits.available" => "Disponibles:",
            "credits.used" => "Usados:",
            "credits.available_suffix" => "disponibles",
            "link.card" => "Enlace activo",
            "link.uses" => "Usos:",
            "link.price" => "Precio:",
            "link.none" => "Sin enlace",
            "performance.card" => "Rendimiento",
            "performance.conversions" => "Conversiones:",
            "performance.sold" => "Vendido:",
            "performance.none" => "Sin datos todavia",
            "bulk.title" => "Compra licencias por lote",
            "bulk.body" => "Las cantidades mas altas aplican mejores descuentos automaticamente.",
            "common.tier" => "Plan",
            "common.quantity" => "Cantidad",
            "bulk.loading" => "Cargando...",
            "bulk.quote" => "Obtener cotizacion",
            "bulk.processing" => "Procesando...",
            "bulk.buy" => "Comprar licencias",
            "bulk.quote_label" => "Cotizacion por lote",
            "link.title" => "Genera un enlace de revendedor",
            "link.body" => "Define el precio para tu cliente y comparte una URL firmada.",
            "link.price_label" => "Precio (USD)",
            "link.billing" => "Facturacion",
            "link.monthly" => "Mensual",
            "link.annual" => "Anual",
            "link.expires" => "Expira (dias, opcional)",
            "link.creating" => "Creando...",
            "link.create" => "Crear enlace",
            "link.yours" => "Tu enlace de revendedor",
            "sales.title" => "Ventas recientes",
            "sales.body" => "Pagos asociados a tu enlace de revendedor.",
            "sales.empty" => "Aun no hay ventas.",
            "sales.date" => "Fecha",
            "sales.type" => "Tipo",
            "sales.amount" => "Importe",
            "sales.payout" => "Pago",
            _ => reseller_text(Language::EnUs, key),
        },
    }
}

#[component]
pub fn ResellerPage(lang: Language) -> Element {
    let language = lang;

    let username = use_signal(|| Option::<String>::None);
    let email = use_signal(|| Option::<String>::None);
    let reseller_account = use_signal(|| Option::<ResellerAccount>::None);
    let reseller_credits = use_signal(|| Option::<ResellerCredits>::None);
    let reseller_link = use_signal(|| Option::<ResellerLink>::None);
    let reseller_sales = use_signal(|| Vec::<ResellerSale>::new());
    let reseller_stats = use_signal(|| Option::<ResellerStats>::None);

    let mut reseller_code = use_signal(String::new);
    let mut price_input = use_signal(|| "79".to_string());
    let mut tier_input = use_signal(|| "pro".to_string());
    let mut billing_input = use_signal(|| BillingCycle::Monthly);
    let mut expires_input = use_signal(String::new);
    let mut purchase_quantity_input = use_signal(|| "10".to_string());
    let mut purchase_tier_input = use_signal(|| "pro".to_string());
    let purchase_quote = use_signal(|| Option::<ResellerPurchaseQuote>::None);
    let status_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let loading = use_signal(|| false);
    let purchase_loading = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                username,
                email,
                reseller_account,
                reseller_credits,
                reseller_link,
                reseller_sales,
                reseller_stats,
                reseller_code
            ];
            move || {
                spawn_local(async move {
                    if let Ok(current) = fetch_current_user(language).await {
                        username.set(Some(current.username.clone()));
                        email.set(Some(current.email.clone()));
                        if reseller_code.read().trim().is_empty() {
                            reseller_code.set(current.username);
                        }
                    }

                    if let Ok(me) = fetch_reseller_me(language).await {
                        reseller_account.set(me.account.clone());
                        reseller_credits.set(me.credits.clone());
                        reseller_link.set(me.link.clone());
                        reseller_stats.set(me.stats.clone());
                    }

                    if let Ok(sales) = fetch_reseller_sales(language).await {
                        reseller_sales.set(sales);
                    }
                });
            }
        });
    }

    let request_access = {
        to_owned![username, email, reseller_code, status_message, error_message, loading];
        move |_| {
            status_message.set(None);
            error_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let user_name = username.read().clone();
                let user_email = email.read().clone();
                let code = reseller_code.read().trim().to_string();
                if user_name.is_none() || user_email.is_none() {
                    error_message.set(Some(reseller_text(language, "error.sign_in").to_string()));
                    return;
                }
                if code.is_empty() {
                    error_message.set(Some(reseller_text(language, "error.code_required").to_string()));
                    return;
                }
                let (Some(user_name), Some(user_email)) = (user_name, user_email) else {
                    error_message.set(Some(reseller_text(language, "error.sign_in").to_string()));
                    return;
                };
                loading.set(true);
                spawn_local(async move {
                    match register_reseller(&code, &user_name, &user_email, language).await {
                        Ok(_) => status_message.set(Some(reseller_text(language, "status.requested").to_string())),
                        Err(err) => error_message.set(Some(err)),
                    }
                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(reseller_text(language, "error.web_only").to_string()));
            }
        }
    };

    let create_link = {
        to_owned![price_input, tier_input, billing_input, expires_input, status_message, error_message, loading, reseller_link];
        move |_| {
            status_message.set(None);
            error_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let price_raw = price_input.read().trim().to_string();
                let tier = tier_input.read().trim().to_string();
                let billing = match *billing_input.read() {
                    BillingCycle::Monthly => "monthly".to_string(),
                    BillingCycle::AnnualUpfront | BillingCycle::AnnualInstallments => {
                        "annual".to_string()
                    }
                };
                let expires_raw = expires_input.read().trim().to_string();
                let price_cents = match parse_price_cents(&price_raw, language) {
                    Ok(value) => value,
                    Err(err) => {
                        error_message.set(Some(err));
                        return;
                    }
                };
                let expires_days = expires_raw.parse::<i64>().ok();
                loading.set(true);
                spawn_local(async move {
                    match create_reseller_link(price_cents, &tier, &billing, expires_days, language).await {
                        Ok(link) => {
                            reseller_link.set(Some(link));
                            status_message.set(Some(reseller_text(language, "status.link_generated").to_string()));
                        }
                        Err(err) => error_message.set(Some(err)),
                    }
                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(reseller_text(language, "error.link_web_only").to_string()));
            }
        }
    };

    let quote_bulk_purchase = {
        to_owned![purchase_quantity_input, purchase_tier_input, purchase_quote, error_message, status_message, purchase_loading];
        move |_| {
            status_message.set(None);
            error_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let quantity = match purchase_quantity_input.read().trim().parse::<i32>() {
                    Ok(quantity) if quantity > 0 => quantity,
                    _ => {
                        error_message.set(Some(reseller_text(language, "error.quantity").to_string()));
                        return;
                    }
                };
                let tier = purchase_tier_input.read().trim().to_string();
                purchase_loading.set(true);
                spawn_local(async move {
                    match fetch_purchase_quote(quantity, &tier, language).await {
                        Ok(quote) => {
                            purchase_quote.set(Some(quote));
                            status_message.set(Some(reseller_text(language, "status.quote_updated").to_string()));
                        }
                        Err(err) => error_message.set(Some(err)),
                    }
                    purchase_loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(reseller_text(language, "error.quote_web_only").to_string()));
            }
        }
    };

    let buy_bulk_licenses = {
        to_owned![
            purchase_quantity_input,
            purchase_tier_input,
            purchase_quote,
            reseller_credits,
            reseller_stats,
            status_message,
            error_message,
            purchase_loading
        ];
        move |_| {
            status_message.set(None);
            error_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let quantity = match purchase_quantity_input.read().trim().parse::<i32>() {
                    Ok(quantity) if quantity > 0 => quantity,
                    _ => {
                        error_message.set(Some(reseller_text(language, "error.quantity").to_string()));
                        return;
                    }
                };
                let tier = purchase_tier_input.read().trim().to_string();
                purchase_loading.set(true);
                spawn_local(async move {
                    match purchase_reseller_licenses(quantity, &tier, language).await {
                        Ok(checkout) => {
                            status_message.set(Some(reseller_text(language, "status.redirecting").to_string()));
                            let _ = navigate_to_checkout_url(&checkout.url);
                            if let Ok(quote) = fetch_purchase_quote(quantity, &tier, language).await {
                                purchase_quote.set(Some(quote));
                            }
                        }
                        Err(err) => error_message.set(Some(err)),
                    }
                    purchase_loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(reseller_text(language, "error.bulk_web_only").to_string()));
            }
        }
    };

    let account = reseller_account.read().clone();
    let credits = reseller_credits.read().clone();
    let link = reseller_link.read().clone();
    let sales = reseller_sales.read().clone();
    let stats = reseller_stats.read().clone();

    rsx! {
        div { class: "affiliate-page gradient-bg",
            section { class: "affiliate-hero",
                div { class: "container affiliate-hero-grid",
                    div { class: "affiliate-hero-copy fade-in-up",
                        p { class: "affiliate-eyebrow", { reseller_text(language, "hero.eyebrow") } }
                        h1 { class: "affiliate-title", { reseller_text(language, "hero.title") } }
                        p { class: "affiliate-subtitle",
                            { reseller_text(language, "hero.subtitle") }
                        }
                    }
                    div { class: "affiliate-hero-card glass-card",
                        h3 { { reseller_text(language, "access.title") } }
                        p { { reseller_text(language, "access.body") } }
                        div { class: "form-group",
                            label { class: "form-label", { reseller_text(language, "access.code") } }
                            input {
                                class: "form-input",
                                r#type: "text",
                                value: "{reseller_code.read()}",
                                oninput: move |evt| reseller_code.set(evt.value()),
                                placeholder: "your-reseller-code",
                            }
                        }
                        if username.read().is_none() {
                            p { class: "form-hint", { reseller_text(language, "access.hint") } }
                            Link { class: "btn btn-primary-custom", to: Route::LoginRoute { lang: language }, { reseller_text(language, "access.sign_in") } }
                        } else {
                            button {
                                class: "btn btn-primary-custom",
                                onclick: request_access,
                                disabled: *loading.read(),
                                { if *loading.read() { reseller_text(language, "access.submitting") } else { reseller_text(language, "access.submit") } }
                            }
                        }
                        if let Some(msg) = status_message.read().clone() {
                            div { class: "eq-panel eq-panel--accent eq-panel--tight eq-panel--no-crosshair",
                                style: "margin-top: 0.75rem; display: flex; align-items: center; gap: 0.6rem;",
                                span { class: "eq-pill eq-pill--accent eq-live" }
                                p { style: "margin: 0; color: var(--eq-body-ink);", "{msg}" }
                            }
                        }
                        if let Some(err) = error_message.read().clone() {
                            div { class: "eq-panel eq-panel--tight eq-panel--no-crosshair",
                                style: "margin-top: 0.75rem; border-color: rgba(255, 71, 87, 0.35); background: rgba(255, 71, 87, 0.06);",
                                p { style: "margin: 0; color: #ffb3ba;", "{err}" }
                            }
                        }
                        Link {
                            class: "btn btn-outline-custom",
                            style: "margin-top: 0.75rem;",
                            to: Route::ResellerEarningsRoute { lang: language },
                            "View earnings & withdrawals"
                        }
                    }
                }
            }

            section { class: "affiliate-section",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { reseller_text(language, "dashboard.title") } }
                        p { { reseller_text(language, "dashboard.body") } }
                    }
                    div { class: "affiliate-commission-grid",
                        div { class: "affiliate-commission-card glass-card",
                            h3 { { reseller_text(language, "status.card") } }
                            if let Some(account) = account.clone() {
                                {
                                    let label = if account.approved {
                                        reseller_text(language, "status.approved")
                                    } else if account.rejection_reason.is_some() {
                                        "Rejected"
                                    } else {
                                        reseller_text(language, "status.pending")
                                    };
                                    rsx! { span { "{label}" } }
                                }
                                p { { reseller_text(language, "status.id") } " " strong { "{account.reseller_id}" } }
                                if let Some(reason) = account.rejection_reason.clone().filter(|_| !account.approved) {
                                    p { class: "form-hint", style: "color: #f87171; margin-top: 0.4rem;",
                                        "Reason: {reason}"
                                    }
                                }
                            } else {
                                span { { reseller_text(language, "status.not_registered") } }
                            }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { { reseller_text(language, "credits.card") } }
                            if let Some(credits) = credits.clone() {
                                span { { reseller_text(language, "credits.available") } " " strong { "{credits.available_licenses}" } }
                                p { { reseller_text(language, "credits.used") } " " strong { "{credits.used_licenses}" } }
                                p { class: "form-hint",
                                    {format!(
                                        "{}",
                                        credits
                                            .tier_credits
                                            .iter()
                                            .map(|entry| format!("{}: {} {}", entry.tier, entry.available_licenses, reseller_text(language, "credits.available_suffix")))
                                            .collect::<Vec<_>>()
                                            .join(" | ")
                                    )}
                                }
                            } else {
                                span { "0" }
                            }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { { reseller_text(language, "link.card") } }
                            if let Some(link) = link.clone() {
                                span { { reseller_text(language, "link.uses") } " " strong { "{link.uses}/{link.max_uses}" } }
                                p { { reseller_text(language, "link.price") } " " strong { {format!("${:.2}", link.price_cents as f64 / 100.0)} } }
                            } else {
                                span { { reseller_text(language, "link.none") } }
                            }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { { reseller_text(language, "performance.card") } }
                            if let Some(stats) = stats.clone() {
                                span { { reseller_text(language, "performance.conversions") } " " strong { "{stats.total_conversions}" } }
                                p { { reseller_text(language, "performance.sold") } " " strong { {format!("${:.2}", stats.total_sold_cents as f64 / 100.0)} } }
                                p { style: "margin: 0.4rem 0 0; color: var(--text-muted); font-size: 0.85rem;",
                                    "Conversion score: "
                                    strong { style: "color: var(--text-light);", "{stats.conversion_score}" }
                                }
                                p { style: "margin: 0.2rem 0 0; color: var(--text-muted); font-size: 0.85rem;",
                                    "Initial: " strong { style: "color: var(--text-light);", "{stats.initial_sales_count}" }
                                    " · Renewals: " strong { style: "color: var(--text-light);", "{stats.renewal_sales_count}" }
                                }
                            } else {
                                span { { reseller_text(language, "performance.none") } }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section affiliate-section-alt",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { reseller_text(language, "bulk.title") } }
                        p { { reseller_text(language, "bulk.body") } }
                    }
                        div { class: "glass-card", style: "padding: 1.5rem; border-radius: 16px;",
                            div { class: "form-grid",
                                div { class: "form-group",
                                    label { class: "form-label", { reseller_text(language, "common.tier") } }
                                    select {
                                        class: "form-input",
                                        value: "{purchase_tier_input.read()}",
                                        onchange: move |evt| purchase_tier_input.set(evt.value()),
                                        option { value: "basic", "Basic" }
                                        option { value: "pro", "Pro" }
                                        option { value: "advanced", "Advanced" }
                                        option { value: "vip", "VIP" }
                                        option { value: "fund", "Fund" }
                                        option { value: "enterprise", "Enterprise" }
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", { reseller_text(language, "common.quantity") } }
                                    input {
                                    class: "form-input",
                                    value: "{purchase_quantity_input.read()}",
                                    oninput: move |evt| purchase_quantity_input.set(evt.value()),
                                    placeholder: "10",
                                }
                            }
                        }
                        div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 1rem;",
                            button {
                                class: "btn btn-secondary",
                                onclick: quote_bulk_purchase,
                                disabled: *purchase_loading.read(),
                                { if *purchase_loading.read() { reseller_text(language, "bulk.loading") } else { reseller_text(language, "bulk.quote") } }
                            }
                            button {
                                class: "btn btn-primary-custom",
                                onclick: buy_bulk_licenses,
                                disabled: *purchase_loading.read(),
                                { if *purchase_loading.read() { reseller_text(language, "bulk.processing") } else { reseller_text(language, "bulk.buy") } }
                            }
                        }
                        if let Some(quote) = purchase_quote.read().clone() {
                            div { class: "affiliate-link-preview",
                                span { { reseller_text(language, "bulk.quote_label") } }
                                code {
                                    {format!(
                                        "{} licenses | {} | unit ${} | discount {}% | total ${}",
                                        quote.quantity,
                                        quote.tier,
                                        format_money_cents(quote.unit_price_cents),
                                        quote.discount_percent,
                                        format_money_cents(quote.total_cents)
                                    )}
                                }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section affiliate-section-alt",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { reseller_text(language, "link.title") } }
                        p { { reseller_text(language, "link.body") } }
                    }
                    div { class: "glass-card", style: "padding: 1.5rem; border-radius: 16px;",
                        div { class: "form-grid",
                            div { class: "form-group",
                                label { class: "form-label", { reseller_text(language, "link.price_label") } }
                                input {
                                    class: "form-input",
                                    value: "{price_input.read()}",
                                    oninput: move |evt| price_input.set(evt.value()),
                                    placeholder: "79",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { reseller_text(language, "common.tier") } }
                                input {
                                    class: "form-input",
                                    value: "{tier_input.read()}",
                                    oninput: move |evt| tier_input.set(evt.value()),
                                    placeholder: "pro",
                                }
                            }
                            div { class: "form-group",
                                BillingCycleSelector {
                                    lang: language,
                                    selected: *billing_input.read(),
                                    on_change: move |value| billing_input.set(value),
                                    title: reseller_text(language, "link.billing"),
                                    monthly_label: reseller_text(language, "link.monthly"),
                                    annual_upfront_label: reseller_text(language, "link.annual"),
                                    annual_installments_label: t(language, "billing_cycle.annual_installments"),
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { reseller_text(language, "link.expires") } }
                                input {
                                    class: "form-input",
                                    value: "{expires_input.read()}",
                                    oninput: move |evt| expires_input.set(evt.value()),
                                    placeholder: "30",
                                }
                            }
                        }
                        button {
                            class: "btn btn-primary-custom",
                            onclick: create_link,
                            disabled: *loading.read(),
                            { if *loading.read() { reseller_text(language, "link.creating") } else { reseller_text(language, "link.create") } }
                        }
                        if let Some(link) = link.clone() {
                            div { class: "affiliate-link-preview",
                                span { { reseller_text(language, "link.yours") } }
                                code { "{link.url}" }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { reseller_text(language, "sales.title") } }
                        p { { reseller_text(language, "sales.body") } }
                    }
                    if sales.is_empty() {
                        div { class: "glass-card", style: "padding: 1.25rem; border-radius: 16px;", { reseller_text(language, "sales.empty") } }
                    } else {
                        div { class: "glass-card", style: "padding: 1.25rem; border-radius: 16px; overflow-x: auto;",
                            table { class: "table",
                                thead { tr { th { { reseller_text(language, "sales.date") } } th { { reseller_text(language, "sales.type") } } th { { reseller_text(language, "sales.amount") } } th { { reseller_text(language, "sales.payout") } } } }
                                tbody {
                                    for sale in sales.iter().take(10) {
                                        tr {
                                            td { "{sale.created_at}" }
                                            td { "{sale.sale_type}" }
                                            td { {format!("${:.2}", sale.amount_cents as f64 / 100.0)} }
                                            td { {format!("${:.2}", sale.payout_cents as f64 / 100.0)} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug)]
struct CurrentUserResponse {
    username: String,
    email: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user(language: Language) -> Result<CurrentUserResponse, String> {
    grpc_json("GET", "/api/users/me", None)
        .await
        .map_err(|_| t(language, "errors.reseller.fetch_profile_failed").to_string())
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerAccount {
    reseller_id: String,
    username: String,
    email: String,
    approved: bool,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    rejection_reason: Option<String>,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerCredits {
    available_licenses: i32,
    used_licenses: i32,
    tier_credits: Vec<ResellerTierCredits>,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerTierCredits {
    tier: String,
    available_licenses: i32,
    used_licenses: i32,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerLink {
    link_id: String,
    url: String,
    price_cents: i64,
    tier: String,
    billing_period: String,
    max_uses: i32,
    uses: i32,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerSale {
    created_at: String,
    sale_type: String,
    amount_cents: i64,
    payout_cents: i64,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug)]
struct ResellerMeResponse {
    account: Option<ResellerAccount>,
    credits: Option<ResellerCredits>,
    link: Option<ResellerLink>,
    stats: Option<ResellerStats>,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerStats {
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    conversion_score: i32,
    total_sales_count: i64,
    initial_sales_count: i64,
    renewal_sales_count: i64,
    total_conversions: i64,
    total_sold_cents: i64,
    total_payout_cents: i64,
    total_licenses_purchased: i32,
    total_license_purchase_cents: i64,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerPurchaseQuote {
    tier: String,
    quantity: i32,
    unit_price_cents: i64,
    discount_percent: i32,
    total_cents: i64,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerPurchase {
    session_id: String,
    url: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_me(language: Language) -> Result<ResellerMeResponse, String> {
    grpc_json("GET", "/api/reseller/me", None)
        .await
        .map_err(|_| t(language, "errors.reseller.load_details_failed").to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_sales(language: Language) -> Result<Vec<ResellerSale>, String> {
    grpc_json("GET", "/api/reseller/sales", None)
        .await
        .map_err(|_| t(language, "errors.reseller.load_sales_failed").to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_purchase_quote(
    quantity: i32,
    tier: &str,
    language: Language,
) -> Result<ResellerPurchaseQuote, String> {
    let payload = serde_json::json!({ "quantity": quantity, "tier": tier });
    grpc_json("POST", "/api/reseller/purchase/quote", Some(payload.to_string()))
        .await
        .map_err(|_| t(language, "errors.reseller.generate_quote_failed").to_string())
}

#[cfg(target_arch = "wasm32")]
async fn purchase_reseller_licenses(
    quantity: i32,
    tier: &str,
    language: Language,
) -> Result<ResellerPurchase, String> {
    let payload = serde_json::json!({ "quantity": quantity, "tier": tier });
    grpc_json("POST", "/api/reseller/purchase/checkout", Some(payload.to_string()))
        .await
        .map_err(|_| t(language, "errors.reseller.purchase_failed").to_string())
}

#[cfg(target_arch = "wasm32")]
async fn register_reseller(
    reseller_id: &str,
    username: &str,
    email: &str,
    language: Language,
) -> Result<(), String> {
    let payload = serde_json::json!({
        "reseller_id": reseller_id,
        "username": username,
        "email": email,
    });
    match grpc_text("POST", "/api/reseller/register", Some(payload.to_string())).await {
        Ok(_) => Ok(()),
        Err(err) if err.contains("409") => {
            Err(t(language, "errors.reseller.request_already_exists").to_string())
        }
        Err(_) => Err(t(language, "errors.reseller.request_failed").to_string()),
    }
}

#[cfg(target_arch = "wasm32")]
async fn create_reseller_link(
    price_cents: i64,
    tier: &str,
    billing: &str,
    expires_days: Option<i64>,
    language: Language,
) -> Result<ResellerLink, String> {
    let payload = serde_json::json!({
        "price_cents": price_cents,
        "tier": tier,
        "billing_period": billing,
        "expires_days": expires_days,
    });
    grpc_json("POST", "/api/reseller/link", Some(payload.to_string()))
        .await
        .map_err(|_| t(language, "errors.reseller.generate_link_failed").to_string())
}

fn parse_price_cents(raw: &str, language: Language) -> Result<i64, String> {
    let clean = raw.trim();
    if clean.is_empty() {
        return Err(t(language, "errors.reseller.price_required").to_string());
    }
    let normalized = clean.replace(',', ".");
    let value: f64 = normalized
        .parse()
        .map_err(|_| t(language, "errors.reseller.invalid_price_format").to_string())?;
    if value <= 0.0 {
        return Err(t(language, "errors.reseller.price_must_be_positive").to_string());
    }
    Ok((value * 100.0).round() as i64)
}

fn format_money_cents(value: i64) -> String {
    format!("{:.2}", value as f64 / 100.0)
}
