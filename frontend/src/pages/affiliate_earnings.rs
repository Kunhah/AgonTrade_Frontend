#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::components::charts::{
    DonutChartSvg, DonutSlice, FunnelSvg, FunnelStage, LineChartSvg,
};
use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_json, grpc_text};

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Default, Deserialize)]
struct BalanceSummary {
    currency: String,
    lifetime_cents: i64,
    pending_cents: i64,
    paid_cents: i64,
    available_cents: i64,
    min_withdrawal_cents: i64,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Default)]
struct BalanceSummary {
    currency: String,
    lifetime_cents: i64,
    pending_cents: i64,
    paid_cents: i64,
    available_cents: i64,
    min_withdrawal_cents: i64,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct PayoutDestination {
    method: String,
    wallet_address: Option<String>,
    network: Option<String>,
    stripe_account_id: Option<String>,
    #[serde(default)]
    paypal_email: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Default)]
struct PayoutDestination {
    method: String,
    wallet_address: Option<String>,
    network: Option<String>,
    stripe_account_id: Option<String>,
    paypal_email: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct PayoutRecord {
    id: String,
    amount_cents: i64,
    currency: String,
    method: String,
    destination: PayoutDestination,
    status: String,
    requested_at: String,
    processed_at: Option<String>,
    tx_ref: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct DownlineNode {
    affiliate_address: String,
    username: Option<String>,
    depth: i32,
    referral_count: i64,
    total_payout_cents: i64,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct DownlineResponse {
    root: String,
    nodes: Vec<DownlineNode>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Default)]
struct DownlineNode {
    affiliate_address: String,
    username: Option<String>,
    depth: i32,
    referral_count: i64,
    total_payout_cents: i64,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Default)]
struct PayoutRecord {
    id: String,
    amount_cents: i64,
    currency: String,
    method: String,
    destination: PayoutDestination,
    status: String,
    requested_at: String,
    processed_at: Option<String>,
    tx_ref: Option<String>,
}

// ---------------------------------------------------------------------------
// Analytics (/api/affiliate/me/analytics) — referral funnel + monthly trend.
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Default, Deserialize)]
struct PartnerAnalytics {
    #[serde(default)]
    totals: PartnerTotals,
    #[serde(default)]
    monthly: Vec<PartnerMonthly>,
    #[serde(default)]
    tier_breakdown: Vec<PartnerTier>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Default)]
struct PartnerAnalytics {
    totals: PartnerTotals,
    monthly: Vec<PartnerMonthly>,
    tier_breakdown: Vec<PartnerTier>,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Clone, Debug, Default)]
struct PartnerTotals {
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    signups: i64,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    conversions: i64,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    active_subscriptions: i64,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    conversion_rate: f64,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    revenue_cents: i64,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Clone, Debug, Default)]
struct PartnerMonthly {
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    month: String,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    signups: i64,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    conversions: i64,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Clone, Debug, Default)]
struct PartnerTier {
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    tier: i32,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    label: String,
    #[cfg_attr(target_arch = "wasm32", serde(default))]
    customers: i64,
}

fn t(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::PtBr => match key {
            "page.title" => "Ganhos de afiliado",
            "page.subtitle" => "Suas comissões, saldo e histórico de saques.",
            "balance.lifetime" => "Total acumulado",
            "balance.available" => "Disponível para saque",
            "balance.pending" => "Saque pendente",
            "balance.paid" => "Pago",
            "balance.min_note" => "Saque mínimo:",
            "balance.empty" => "Nenhuma comissão registrada ainda — compartilhe seu link para começar a ganhar.",
            "withdraw.title" => "Solicitar um saque",
            "withdraw.amount" => "Valor (USD)",
            "withdraw.method" => "Método",
            "withdraw.method.crypto" => "Carteira de cripto",
            "withdraw.method.stripe" => "Stripe Connect",
            "withdraw.method.paypal" => "PayPal (fiat)",
            "withdraw.wallet" => "Endereço da carteira",
            "withdraw.network" => "Rede (opcional, ex.: ethereum, polygon)",
            "withdraw.stripe" => "ID da conta Stripe (acct_…)",
            "withdraw.paypal" => "E-mail do PayPal",
            "withdraw.notes" => "Observações (opcional)",
            "withdraw.submit" => "Solicitar saque",
            "withdraw.submitting" => "Enviando...",
            "withdraw.success" => "Saque solicitado. Vamos analisar e processar em breve.",
            "withdraw.locked" => "Entre como afiliado para solicitar um saque.",
            "history.title" => "Histórico de saques",
            "history.amount" => "Valor",
            "history.method" => "Método",
            "history.destination" => "Destino",
            "history.status" => "Status",
            "history.requested" => "Solicitado",
            "history.processed" => "Processado",
            "history.empty" => "Nenhuma solicitação de saque ainda.",
            "back" => "Voltar para a página de afiliado",
            "tree.title" => "Sua rede de indicados",
            "tree.body" => "Três níveis de indicações pelas quais você ganhou comissões.",
            "tree.empty" => "Nenhuma indicação ainda — compartilhe seu link para começar a ganhar comissões de nível 1.",
            "tree.tier1" => "Nível 1 (direto)",
            "tree.tier2" => "Nível 2",
            "tree.tier3" => "Nível 3",
            "tree.referrals" => "indicações",
            "tree.earned" => "acumulado",
            _ => en(key),
        },
        Language::Es => match key {
            "page.title" => "Ganancias de afiliado",
            "page.subtitle" => "Tus comisiones, saldo e historial de retiros.",
            "balance.lifetime" => "Total acumulado",
            "balance.available" => "Disponible para retirar",
            "balance.pending" => "Retiro pendiente",
            "balance.paid" => "Pagado",
            "balance.min_note" => "Retiro mínimo:",
            "balance.empty" => "Aún no hay comisiones registradas — comparte tu enlace para empezar a ganar.",
            "withdraw.title" => "Solicitar un retiro",
            "withdraw.amount" => "Importe (USD)",
            "withdraw.method" => "Método",
            "withdraw.method.crypto" => "Billetera cripto",
            "withdraw.method.stripe" => "Stripe Connect",
            "withdraw.method.paypal" => "PayPal (fiat)",
            "withdraw.wallet" => "Dirección de la billetera",
            "withdraw.network" => "Red (opcional, p. ej. ethereum, polygon)",
            "withdraw.stripe" => "ID de cuenta de Stripe (acct_…)",
            "withdraw.paypal" => "Correo de PayPal",
            "withdraw.notes" => "Notas (opcional)",
            "withdraw.submit" => "Solicitar retiro",
            "withdraw.submitting" => "Enviando...",
            "withdraw.success" => "Retiro solicitado. Lo revisaremos y procesaremos en breve.",
            "withdraw.locked" => "Inicia sesión como afiliado para solicitar un retiro.",
            "history.title" => "Historial de retiros",
            "history.amount" => "Importe",
            "history.method" => "Método",
            "history.destination" => "Destino",
            "history.status" => "Estado",
            "history.requested" => "Solicitado",
            "history.processed" => "Procesado",
            "history.empty" => "Aún no hay solicitudes de retiro.",
            "back" => "Volver a la página de afiliado",
            "tree.title" => "Tu red de referidos",
            "tree.body" => "Tres niveles de referidos por los que has ganado comisiones.",
            "tree.empty" => "Aún no tienes referidos — comparte tu enlace para empezar a ganar comisiones de nivel 1.",
            "tree.tier1" => "Nivel 1 (directo)",
            "tree.tier2" => "Nivel 2",
            "tree.tier3" => "Nivel 3",
            "tree.referrals" => "referidos",
            "tree.earned" => "acumulado",
            _ => en(key),
        },
        Language::EnUs => en(key),
    }
}

fn en(key: &'static str) -> &'static str {
    match key {
        "page.title" => "Affiliate earnings",
        "page.subtitle" => "Your commissions, balance, and withdrawal history.",
        "balance.lifetime" => "Lifetime earned",
        "balance.available" => "Available to withdraw",
        "balance.pending" => "Pending withdrawal",
        "balance.paid" => "Paid out",
        "balance.min_note" => "Minimum withdrawal:",
        "balance.empty" => "No commissions recorded yet — share your link to start earning.",
        "withdraw.title" => "Request a withdrawal",
        "withdraw.amount" => "Amount (USD)",
        "withdraw.method" => "Method",
        "withdraw.method.crypto" => "Crypto wallet",
        "withdraw.method.stripe" => "Stripe Connect",
        "withdraw.method.paypal" => "PayPal (fiat)",
        "withdraw.wallet" => "Wallet address",
        "withdraw.network" => "Network (optional, e.g. ethereum, polygon)",
        "withdraw.stripe" => "Stripe account ID (acct_…)",
        "withdraw.paypal" => "PayPal email",
        "withdraw.notes" => "Notes (optional)",
        "withdraw.submit" => "Request withdrawal",
        "withdraw.submitting" => "Submitting...",
        "withdraw.success" => "Withdrawal requested. We'll review and process it shortly.",
        "withdraw.locked" => "Sign in as an affiliate to request a withdrawal.",
        "history.title" => "Withdrawal history",
        "history.amount" => "Amount",
        "history.method" => "Method",
        "history.destination" => "Destination",
        "history.status" => "Status",
        "history.requested" => "Requested",
        "history.processed" => "Processed",
        "history.empty" => "No withdrawal requests yet.",
        "back" => "Back to affiliate page",
        "tree.title" => "Your downline",
        "tree.body" => "Three levels of referrals you've earned commissions from.",
        "tree.empty" => "No referrals yet — share your link to start earning tier-1 commissions.",
        "tree.tier1" => "Tier 1 (direct)",
        "tree.tier2" => "Tier 2",
        "tree.tier3" => "Tier 3",
        "tree.referrals" => "referrals",
        "tree.earned" => "lifetime",
        _ => key,
    }
}

#[component]
pub fn AffiliateEarningsPage(lang: Language) -> Element {
    let language = lang;
    let balance = use_signal(BalanceSummary::default);
    let history = use_signal(Vec::<PayoutRecord>::new);
    let downline = use_signal(Vec::<DownlineNode>::new);
    let analytics = use_signal(|| Option::<PartnerAnalytics>::None);
    let amount_input = use_signal(String::new);
    let method = use_signal(|| "crypto".to_string());
    let wallet_input = use_signal(String::new);
    let network_input = use_signal(String::new);
    let stripe_input = use_signal(String::new);
    let paypal_input = use_signal(String::new);
    let notes_input = use_signal(String::new);
    let status_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let submitting = use_signal(|| false);
    let signed_in = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![balance, history, downline, signed_in, analytics];
            move || {
                spawn_local(async move {
                    if let Ok(b) = fetch_balance().await {
                        signed_in.set(true);
                        balance.set(b);
                    }
                    if let Ok(h) = fetch_history().await {
                        history.set(h);
                    }
                    if let Ok(tree) = fetch_downline().await {
                        downline.set(tree.nodes);
                    }
                    if let Ok(a) = fetch_analytics().await {
                        analytics.set(Some(a));
                    }
                });
            }
        });
    }

    let mut amount_input_w = amount_input.clone();
    let mut wallet_input_w = wallet_input.clone();
    let mut network_input_w = network_input.clone();
    let mut stripe_input_w = stripe_input.clone();
    let mut paypal_input_w = paypal_input.clone();
    let mut notes_input_w = notes_input.clone();
    let mut method_w = method.clone();

    let submit = {
        to_owned![
            balance,
            history,
            amount_input,
            method,
            wallet_input,
            network_input,
            stripe_input,
            paypal_input,
            notes_input,
            status_message,
            error_message,
            submitting
        ];
        move |_| {
            status_message.set(None);
            error_message.set(None);

            #[cfg(target_arch = "wasm32")]
            {
                let amount_str = amount_input.read().clone();
                let amount_cents = parse_amount_cents(&amount_str);
                let Some(amount_cents) = amount_cents else {
                    error_message.set(Some(
                        crate::i18n::t(language, "errors.affiliate_earnings.invalid_amount")
                            .to_string(),
                    ));
                    return;
                };
                let m = method.read().clone();
                let payload = build_payload(
                    language,
                    amount_cents,
                    &m,
                    wallet_input.read().trim(),
                    network_input.read().trim(),
                    stripe_input.read().trim(),
                    paypal_input.read().trim(),
                    notes_input.read().trim(),
                );
                let payload = match payload {
                    Ok(v) => v,
                    Err(msg) => {
                        error_message.set(Some(msg));
                        return;
                    }
                };
                submitting.set(true);
                to_owned![balance, history, status_message, error_message, submitting];
                spawn_local(async move {
                    match request_withdrawal(language, &payload).await {
                        Ok(_) => {
                            status_message.set(Some(t(language, "withdraw.success").to_string()));
                            if let Ok(b) = fetch_balance().await {
                                balance.set(b);
                            }
                            if let Ok(h) = fetch_history().await {
                                history.set(h);
                            }
                        }
                        Err(err) => error_message.set(Some(err)),
                    }
                    submitting.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(
                    crate::i18n::t(language, "errors.affiliate_earnings.web_only").to_string(),
                ));
            }
        }
    };

    let bal = balance.read().clone();
    let history_rows = history.read().clone();
    let downline_rows = downline.read().clone();
    let method_value = method.read().clone();
    let signed = *signed_in.read();
    let analytics_data = analytics.read().clone();

    rsx! {
        div { class: "affiliate-page gradient-bg",
            section { class: "affiliate-hero reveal-on-scroll",
                div { class: "container",
                    div { class: "affiliate-hero-copy fade-in-up reveal-item",
                        p { class: "affiliate-eyebrow", "Affiliate dashboard" }
                        h1 { class: "affiliate-title", { t(language, "page.title") } }
                        p { class: "affiliate-subtitle", { t(language, "page.subtitle") } }
                        { back_to_affiliate_link(language) }
                    }
                }
            }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "earnings-grid", style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1rem;",
                        BalanceCard { label: t(language, "balance.lifetime").to_string(), cents: bal.lifetime_cents, accent: "#3b82f6".to_string() }
                        BalanceCard { label: t(language, "balance.available").to_string(), cents: bal.available_cents, accent: "#10b981".to_string() }
                        BalanceCard { label: t(language, "balance.pending").to_string(), cents: bal.pending_cents, accent: "#f59e0b".to_string() }
                        BalanceCard { label: t(language, "balance.paid").to_string(), cents: bal.paid_cents, accent: "#94a3b8".to_string() }
                    }
                    if !signed {
                        div { class: "alert alert-info", style: "margin-top: 1rem;", { t(language, "balance.empty") } }
                    } else {
                        p { class: "form-hint", style: "margin-top: 0.75rem;",
                            { t(language, "balance.min_note") } " "
                            { format_cents(bal.min_withdrawal_cents) }
                        }
                    }
                }
            }

            if let Some(a) = analytics_data.clone() {
                { partner_analytics_section(&a) }
            }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { t(language, "tree.title") } }
                        p { { t(language, "tree.body") } }
                    }
                    if downline_rows.is_empty() {
                        p { class: "form-hint", { t(language, "tree.empty") } }
                    } else {
                        div { style: "display: grid; gap: 0.6rem;",
                            for tier in 1..=3 {
                                {
                                    let nodes: Vec<DownlineNode> = downline_rows
                                        .iter()
                                        .filter(|n| n.depth == tier as i32)
                                        .cloned()
                                        .collect();
                                    let label = match tier {
                                        1 => t(language, "tree.tier1"),
                                        2 => t(language, "tree.tier2"),
                                        _ => t(language, "tree.tier3"),
                                    };
                                    rsx! {
                                        details { open: tier == 1, class: "glass-card", style: "padding: 0.75rem 1rem; border-radius: 12px;",
                                            summary { style: "cursor: pointer; color: var(--text-light); font-weight: 600;",
                                                "{label} · {nodes.len()}"
                                            }
                                            if nodes.is_empty() {
                                                p { class: "form-hint", style: "margin: 0.5rem 0 0;", "—" }
                                            } else {
                                                table { style: "width: 100%; border-collapse: collapse; color: var(--text-light); margin-top: 0.5rem;",
                                                    thead {
                                                        tr { style: "text-align: left; color: var(--text-muted);",
                                                            th { style: "padding: 0.4rem 0.6rem;", "Affiliate" }
                                                            th { style: "padding: 0.4rem 0.6rem; text-align: right;", { t(language, "tree.referrals") } }
                                                            th { style: "padding: 0.4rem 0.6rem; text-align: right;", { t(language, "tree.earned") } }
                                                        }
                                                    }
                                                    tbody {
                                                        for node in nodes.iter() {
                                                            tr { key: "{node.affiliate_address}", style: "border-top: 1px solid rgba(255,255,255,0.08);",
                                                                td { style: "padding: 0.5rem 0.6rem;", { node_label(node) } }
                                                                td { style: "padding: 0.5rem 0.6rem; text-align: right;", "{node.referral_count}" }
                                                                td { style: "padding: 0.5rem 0.6rem; text-align: right;", { format_cents(node.total_payout_cents) } }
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
                }
            }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "glass-card", style: "padding: 1.5rem; border-radius: 18px; max-width: 640px;",
                        h3 { style: "margin-top: 0;", { t(language, "withdraw.title") } }
                        if !signed {
                            p { class: "form-hint", { t(language, "withdraw.locked") } }
                        } else {
                            div { class: "form-group",
                                label { class: "form-label", { t(language, "withdraw.amount") } }
                                input {
                                    class: "form-input",
                                    r#type: "number",
                                    step: "0.01",
                                    min: "0",
                                    value: "{amount_input.read()}",
                                    oninput: move |evt| amount_input_w.set(evt.value()),
                                    placeholder: "50.00",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { t(language, "withdraw.method") } }
                                div { style: "display: flex; gap: 1rem;",
                                    label { style: "display: flex; align-items: center; gap: 0.4rem; cursor: pointer;",
                                        input {
                                            r#type: "radio",
                                            name: "method",
                                            value: "crypto",
                                            checked: method_value == "crypto",
                                            onchange: move |_| method_w.set("crypto".to_string()),
                                        }
                                        span { { t(language, "withdraw.method.crypto") } }
                                    }
                                    label { style: "display: flex; align-items: center; gap: 0.4rem; cursor: pointer;",
                                        input {
                                            r#type: "radio",
                                            name: "method",
                                            value: "paypal",
                                            checked: method_value == "paypal",
                                            onchange: move |_| method.clone().set("paypal".to_string()),
                                        }
                                        span { { t(language, "withdraw.method.paypal") } }
                                    }
                                    label { style: "display: flex; align-items: center; gap: 0.4rem; cursor: pointer;",
                                        input {
                                            r#type: "radio",
                                            name: "method",
                                            value: "stripe_connect",
                                            checked: method_value == "stripe_connect",
                                            onchange: move |_| method.clone().set("stripe_connect".to_string()),
                                        }
                                        span { { t(language, "withdraw.method.stripe") } }
                                    }
                                }
                            }
                            if method_value == "crypto" {
                                div { class: "form-group",
                                    label { class: "form-label", { t(language, "withdraw.wallet") } }
                                    input {
                                        class: "form-input",
                                        r#type: "text",
                                        value: "{wallet_input.read()}",
                                        oninput: move |evt| wallet_input_w.set(evt.value()),
                                        placeholder: "0x…",
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", { t(language, "withdraw.network") } }
                                    input {
                                        class: "form-input",
                                        r#type: "text",
                                        value: "{network_input.read()}",
                                        oninput: move |evt| network_input_w.set(evt.value()),
                                        placeholder: "ethereum",
                                    }
                                }
                            } else if method_value == "paypal" {
                                div { class: "form-group",
                                    label { class: "form-label", { t(language, "withdraw.paypal") } }
                                    input {
                                        class: "form-input",
                                        r#type: "email",
                                        value: "{paypal_input.read()}",
                                        oninput: move |evt| paypal_input_w.set(evt.value()),
                                        placeholder: "you@example.com",
                                    }
                                }
                            } else {
                                div { class: "form-group",
                                    label { class: "form-label", { t(language, "withdraw.stripe") } }
                                    input {
                                        class: "form-input",
                                        r#type: "text",
                                        value: "{stripe_input.read()}",
                                        oninput: move |evt| stripe_input_w.set(evt.value()),
                                        placeholder: "acct_1ABCDEFGhijkLMNoP",
                                    }
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { t(language, "withdraw.notes") } }
                                textarea {
                                    class: "form-input",
                                    rows: "2",
                                    value: "{notes_input.read()}",
                                    oninput: move |evt| notes_input_w.set(evt.value()),
                                }
                            }
                            button {
                                class: "btn btn-primary-custom",
                                onclick: submit,
                                disabled: *submitting.read(),
                                { if *submitting.read() { t(language, "withdraw.submitting") } else { t(language, "withdraw.submit") } }
                            }
                            if let Some(msg) = status_message.read().clone() {
                                div { class: "alert alert-success", style: "margin-top: 0.75rem;", "{msg}" }
                            }
                            if let Some(err) = error_message.read().clone() {
                                div { class: "alert alert-danger", style: "margin-top: 0.75rem;", "{err}" }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section reveal-on-scroll",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { { t(language, "history.title") } }
                    }
                    if history_rows.is_empty() {
                        p { class: "form-hint", { t(language, "history.empty") } }
                    } else {
                        div { style: "overflow-x: auto;",
                            table { style: "width: 100%; border-collapse: collapse; color: var(--text-light);",
                                thead {
                                    tr { style: "text-align: left; color: var(--text-muted);",
                                        th { style: "padding: 0.6rem 0.8rem;", { t(language, "history.requested") } }
                                        th { style: "padding: 0.6rem 0.8rem;", { t(language, "history.amount") } }
                                        th { style: "padding: 0.6rem 0.8rem;", { t(language, "history.method") } }
                                        th { style: "padding: 0.6rem 0.8rem;", { t(language, "history.destination") } }
                                        th { style: "padding: 0.6rem 0.8rem;", { t(language, "history.status") } }
                                        th { style: "padding: 0.6rem 0.8rem;", { t(language, "history.processed") } }
                                    }
                                }
                                tbody {
                                    for row in history_rows.iter() {
                                        tr { key: "{row.id}", style: "border-top: 1px solid rgba(255,255,255,0.08);",
                                            td { style: "padding: 0.6rem 0.8rem;", { format_short_date(&row.requested_at) } }
                                            td { style: "padding: 0.6rem 0.8rem;", { format_cents(row.amount_cents) } }
                                            td { style: "padding: 0.6rem 0.8rem;", { method_label(&row.method) } }
                                            td { style: "padding: 0.6rem 0.8rem;", { destination_label(&row.destination) } }
                                            td { style: "padding: 0.6rem 0.8rem;", StatusPill { status: row.status.clone() } }
                                            td { style: "padding: 0.6rem 0.8rem;", { row.processed_at.clone().map(|s| format_short_date(&s)).unwrap_or_else(|| "—".to_string()) } }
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

/// Renders the affiliate/reseller analytics block: monthly signups +
/// conversions line charts, a signup -> conversion -> active-subs funnel, a
/// tier donut, and conversion-rate / revenue tiles.
fn partner_analytics_section(a: &PartnerAnalytics) -> Element {
    let signup_pts: Vec<(f64, f64)> = a
        .monthly
        .iter()
        .enumerate()
        .map(|(i, m)| (i as f64, m.signups as f64))
        .collect();
    let conv_pts: Vec<(f64, f64)> = a
        .monthly
        .iter()
        .enumerate()
        .map(|(i, m)| (i as f64, m.conversions as f64))
        .collect();
    let funnel = vec![
        FunnelStage { label: "Signups".to_string(), value: a.totals.signups as f64 },
        FunnelStage { label: "Conversions".to_string(), value: a.totals.conversions as f64 },
        FunnelStage { label: "Active subs".to_string(), value: a.totals.active_subscriptions as f64 },
    ];
    let slices: Vec<DonutSlice> = a
        .tier_breakdown
        .iter()
        .map(|t| DonutSlice {
            label: if t.label.is_empty() { format!("Tier {}", t.tier) } else { t.label.clone() },
            value: t.customers as f64,
            color: None,
        })
        .collect();
    let total_customers: i64 = a.tier_breakdown.iter().map(|t| t.customers).sum();
    let conv_pct = format!("{:.1}%", a.totals.conversion_rate * 100.0);
    let revenue = format_cents(a.totals.revenue_cents);

    rsx! {
        section { class: "affiliate-section reveal-on-scroll",
            div { class: "container",
                div { class: "affiliate-section-title",
                    h2 { "Analytics" }
                    p { "Signups, conversions, and revenue from your referral link." }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1rem; margin-bottom: 1rem;",
                    div { class: "glass-card", style: "padding: 1rem 1.2rem; border-radius: 14px; border-left: 4px solid #10b981;",
                        div { style: "color: var(--text-muted); font-size: 0.85rem;", "Conversion rate" }
                        div { style: "color: var(--text-light); font-weight: 700; font-size: 1.6rem; margin-top: 0.3rem;", "{conv_pct}" }
                    }
                    div { class: "glass-card", style: "padding: 1rem 1.2rem; border-radius: 14px; border-left: 4px solid #3b82f6;",
                        div { style: "color: var(--text-muted); font-size: 0.85rem;", "Attributed revenue" }
                        div { style: "color: var(--text-light); font-weight: 700; font-size: 1.6rem; margin-top: 0.3rem;", "{revenue}" }
                    }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 0.85rem;",
                    LineChartSvg { points: signup_pts, title: Some("Monthly signups".to_string()), color: Some("#3b82f6".to_string()), height: Some(200), fill_area: Some(true) }
                    LineChartSvg { points: conv_pts, title: Some("Monthly conversions".to_string()), color: None, height: Some(200), fill_area: Some(true) }
                    FunnelSvg { stages: funnel, title: Some("Referral funnel".to_string()), height: Some(180) }
                    DonutChartSvg { slices: slices, title: Some("Customers by tier".to_string()), center_label: Some(format!("{}", total_customers)), height: Some(220) }
                }
            }
        }
    }
}

#[component]
fn BalanceCard(label: String, cents: i64, accent: String) -> Element {
    rsx! {
        div { class: "glass-card", style: "padding: 1rem 1.2rem; border-radius: 14px; border-left: 4px solid {accent};",
            div { style: "color: var(--text-muted); font-size: 0.85rem;", "{label}" }
            div { style: "color: var(--text-light); font-weight: 700; font-size: 1.6rem; margin-top: 0.3rem;", { format_cents(cents) } }
        }
    }
}

#[component]
fn StatusPill(status: String) -> Element {
    let (bg, fg) = match status.as_str() {
        "pending" => ("rgba(245, 158, 11, 0.15)", "#fbbf24"),
        "approved" => ("rgba(59, 130, 246, 0.15)", "#60a5fa"),
        "processing" => ("rgba(59, 130, 246, 0.25)", "#93c5fd"),
        "paid" => ("rgba(16, 185, 129, 0.15)", "#34d399"),
        "rejected" => ("rgba(239, 68, 68, 0.15)", "#f87171"),
        _ => ("rgba(148, 163, 184, 0.15)", "#94a3b8"),
    };
    rsx! {
        span { style: "display: inline-block; padding: 0.2rem 0.6rem; border-radius: 999px; background: {bg}; color: {fg}; font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.04em;", "{status}" }
    }
}

fn method_label(method: &str) -> &'static str {
    match method {
        "crypto" => "Crypto",
        "stripe_connect" => "Stripe Connect",
        "paypal" => "PayPal",
        _ => "Other",
    }
}

fn destination_label(dest: &PayoutDestination) -> String {
    match dest.method.as_str() {
        "crypto" => match (dest.wallet_address.as_ref(), dest.network.as_ref()) {
            (Some(addr), Some(net)) => format!("{} ({})", short_addr(addr), net),
            (Some(addr), None) => short_addr(addr),
            _ => "—".to_string(),
        },
        "stripe_connect" => dest
            .stripe_account_id
            .clone()
            .unwrap_or_else(|| "—".to_string()),
        _ => "—".to_string(),
    }
}

fn node_label(node: &DownlineNode) -> String {
    if let Some(name) = node.username.as_ref().filter(|s| !s.trim().is_empty()) {
        return name.clone();
    }
    short_addr(&node.affiliate_address)
}

fn short_addr(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.len() > 12 {
        format!("{}…{}", &trimmed[..6], &trimmed[trimmed.len() - 4..])
    } else {
        trimmed.to_string()
    }
}

fn format_short_date(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.len() >= 10 {
        trimmed[..10].to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_cents(cents: i64) -> String {
    let dollars = cents / 100;
    let remainder = (cents % 100).abs();
    format!("${}.{:02}", dollars, remainder)
}

#[cfg(target_arch = "wasm32")]
fn parse_amount_cents(value: &str) -> Option<i64> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed: f64 = trimmed.parse().ok()?;
    if parsed <= 0.0 || !parsed.is_finite() {
        return None;
    }
    Some((parsed * 100.0).round() as i64)
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_amount_cents(_value: &str) -> Option<i64> {
    None
}

#[cfg(target_arch = "wasm32")]
fn build_payload(
    language: Language,
    amount_cents: i64,
    method: &str,
    wallet: &str,
    network: &str,
    stripe: &str,
    paypal: &str,
    notes: &str,
) -> Result<serde_json::Value, String> {
    let mut payload = serde_json::json!({
        "amount_cents": amount_cents,
        "method": method,
    });
    match method {
        "crypto" => {
            if wallet.is_empty() {
                return Err(
                    crate::i18n::t(language, "errors.affiliate_earnings.wallet_required")
                        .to_string(),
                );
            }
            payload["wallet_address"] = serde_json::Value::String(wallet.to_string());
            if !network.is_empty() {
                payload["network"] = serde_json::Value::String(network.to_string());
            }
        }
        "paypal" => {
            if !paypal.contains('@') || !paypal.contains('.') {
                return Err(
                    crate::i18n::t(language, "errors.affiliate_earnings.paypal_email_required")
                        .to_string(),
                );
            }
            payload["paypal_email"] = serde_json::Value::String(paypal.to_string());
        }
        "stripe_connect" => {
            if !stripe.starts_with("acct_") {
                return Err(
                    crate::i18n::t(language, "errors.affiliate_earnings.stripe_account_prefix")
                        .to_string(),
                );
            }
            payload["stripe_account_id"] = serde_json::Value::String(stripe.to_string());
        }
        _ => {
            return Err(
                crate::i18n::t(language, "errors.affiliate_earnings.pick_payout_method")
                    .to_string(),
            )
        }
    }
    if !notes.is_empty() {
        payload["notes"] = serde_json::Value::String(notes.to_string());
    }
    Ok(payload)
}

#[cfg(not(target_arch = "wasm32"))]
fn build_payload(
    language: Language,
    _amount_cents: i64,
    _method: &str,
    _wallet: &str,
    _network: &str,
    _stripe: &str,
    _paypal: &str,
    _notes: &str,
) -> Result<(), String> {
    Err(crate::i18n::t(language, "errors.affiliate_earnings.web_only").to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_balance() -> Result<BalanceSummary, String> {
    grpc_json("GET", "/api/affiliate/payouts/balance", None)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_history() -> Result<Vec<PayoutRecord>, String> {
    grpc_json("GET", "/api/affiliate/payouts/history", None)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_downline() -> Result<DownlineResponse, String> {
    grpc_json("GET", "/api/affiliate/me/tree", None)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_analytics() -> Result<PartnerAnalytics, String> {
    grpc_json("GET", "/api/affiliate/me/analytics", None)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
async fn request_withdrawal(
    language: Language,
    payload: &serde_json::Value,
) -> Result<(), String> {
    grpc_text(
        "POST",
        "/api/affiliate/payouts/withdraw",
        Some(payload.to_string()),
    )
    .await
    .map(|_| ())
    .map_err(|e| {
        if e.contains("409") {
            crate::i18n::t(language, "errors.affiliate_earnings.pending_exists").to_string()
        } else if e.contains("400") {
            crate::i18n::t(language, "errors.affiliate_earnings.rejected").to_string()
        } else {
            crate::i18n::t(language, "errors.affiliate_earnings.failed").to_string()
        }
    })
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn back_to_affiliate_link(language: Language) -> Element {
    rsx! {
        Link {
            class: "btn btn-outline-custom",
            to: Route::AffiliateRoute { lang: language },
            { t(language, "back") }
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn back_to_affiliate_link(_language: Language) -> Element { rsx!() }
