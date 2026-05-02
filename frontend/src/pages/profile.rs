#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;
use serde::{Deserialize, Serialize};

use crate::app::Route;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, profile_seo};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_request_bytes, rest_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::{navigate_to_checkout_url, navigate_to_internal_path};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use web_sys;

#[derive(Clone, Copy, PartialEq, Eq)]
enum DisplayPricingRegion {
    GlobalUsd,
    BrazilBrl,
    MexicoMxn,
    ColombiaCop,
    ChileClp,
    ArgentinaUsd,
}

fn format_minor_units(
    minor_units: i64,
    thousands_sep: char,
    decimal_sep: char,
    fraction_digits: usize,
) -> String {
    let divisor = 10_i64.pow(fraction_digits as u32);
    let abs_minor = minor_units.abs();
    let major = if divisor > 0 {
        abs_minor / divisor
    } else {
        abs_minor
    };
    let minor = if divisor > 0 { abs_minor % divisor } else { 0 };
    let digits = major.to_string();
    let mut grouped = String::new();
    for (index, ch) in digits.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            grouped.push(thousands_sep);
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    let sign = if minor_units < 0 { "-" } else { "" };
    if fraction_digits == 0 {
        format!("{sign}{grouped}")
    } else {
        format!(
            "{sign}{grouped}{decimal_sep}{minor:0width$}",
            width = fraction_digits
        )
    }
}

fn format_region_amount(amount: f64, region: DisplayPricingRegion) -> String {
    match region {
        DisplayPricingRegion::GlobalUsd => {
            let cents = (amount * 100.0).round() as i64;
            format!("${}", format_minor_units(cents, ',', '.', 2))
        }
        DisplayPricingRegion::BrazilBrl => {
            let cents = (amount * 100.0).round() as i64;
            format!("R$ {}", format_minor_units(cents, '.', ',', 2))
        }
        DisplayPricingRegion::MexicoMxn => {
            let cents = (amount * 100.0).round() as i64;
            format!("MX$ {}", format_minor_units(cents, ',', '.', 2))
        }
        DisplayPricingRegion::ColombiaCop => {
            let pesos = amount.round() as i64;
            format!("COP$ {}", format_minor_units(pesos, '.', ',', 0))
        }
        DisplayPricingRegion::ChileClp => {
            let pesos = amount.round() as i64;
            format!("CLP$ {}", format_minor_units(pesos, '.', ',', 0))
        }
        DisplayPricingRegion::ArgentinaUsd => {
            let cents = (amount * 100.0).round() as i64;
            format!("US$ {}", format_minor_units(cents, ',', '.', 2))
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_pricing_hints() -> (Option<String>, Option<String>) {
    let locale = web_sys::window()
        .map(|window| window.navigator())
        .and_then(|navigator| navigator.language())
        .filter(|value| !value.is_empty());
    let timezone = js_sys::Reflect::get(
        &js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new())
            .resolved_options(),
        &wasm_bindgen::JsValue::from_str("timeZone"),
    )
    .ok()
    .and_then(|value| value.as_string())
    .filter(|value| !value.is_empty());
    (locale, timezone)
}

#[cfg(target_arch = "wasm32")]
fn detect_display_pricing_region() -> DisplayPricingRegion {
    let (locale, timezone) = browser_pricing_hints();
    let locale = locale.unwrap_or_default().to_ascii_lowercase();
    let timezone = timezone.unwrap_or_default();
    if locale.contains("pt-br")
        || locale.ends_with("-br")
        || locale.ends_with("_br")
        || matches!(
            timezone.as_str(),
            "America/Sao_Paulo"
                | "America/Rio_Branco"
                | "America/Manaus"
                | "America/Cuiaba"
                | "America/Boa_Vista"
                | "America/Porto_Velho"
                | "America/Eirunepe"
                | "America/Belem"
                | "America/Fortaleza"
                | "America/Recife"
                | "America/Maceio"
                | "America/Bahia"
                | "America/Noronha"
                | "America/Araguaina"
        )
    {
        DisplayPricingRegion::BrazilBrl
    } else if locale.contains("es-mx")
        || locale.ends_with("-mx")
        || locale.ends_with("_mx")
        || matches!(
            timezone.as_str(),
            "America/Mexico_City"
                | "America/Cancun"
                | "America/Merida"
                | "America/Monterrey"
                | "America/Matamoros"
                | "America/Chihuahua"
                | "America/Ciudad_Juarez"
                | "America/Hermosillo"
                | "America/Tijuana"
                | "America/Bahia_Banderas"
                | "America/Mazatlan"
                | "America/Ojinaga"
        )
    {
        DisplayPricingRegion::MexicoMxn
    } else if locale.contains("es-co")
        || locale.ends_with("-co")
        || locale.ends_with("_co")
        || timezone == "America/Bogota"
    {
        DisplayPricingRegion::ColombiaCop
    } else if locale.contains("es-cl")
        || locale.ends_with("-cl")
        || locale.ends_with("_cl")
        || matches!(timezone.as_str(), "America/Santiago" | "Pacific/Easter")
    {
        DisplayPricingRegion::ChileClp
    } else if locale.contains("es-py")
        || locale.ends_with("-py")
        || locale.ends_with("_py")
        || timezone == "America/Asuncion"
    {
        DisplayPricingRegion::ArgentinaUsd
    } else if locale.contains("es-ar")
        || locale.ends_with("-ar")
        || locale.ends_with("_ar")
        || matches!(
            timezone.as_str(),
            "America/Argentina/Buenos_Aires"
                | "America/Argentina/Cordoba"
                | "America/Argentina/Salta"
                | "America/Argentina/Jujuy"
                | "America/Argentina/Tucuman"
                | "America/Argentina/Catamarca"
                | "America/Argentina/La_Rioja"
                | "America/Argentina/San_Juan"
                | "America/Argentina/Mendoza"
                | "America/Argentina/San_Luis"
                | "America/Argentina/Rio_Gallegos"
                | "America/Argentina/Ushuaia"
        )
    {
        DisplayPricingRegion::ArgentinaUsd
    } else {
        DisplayPricingRegion::GlobalUsd
    }
}

fn profile_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "title" => "Profile",
            "subtitle" => "Manage your account details",
            "sign_in_view" => "Sign in to view your profile.",
            "sign_in" => "Sign in",
            "loading" => "Loading profile...",
            "tab.account" => "Account",
            "tab.upgrade" => "Upgrade",
            "username" => "Username",
            "email" => "Email",
            "email_status" => "Email status",
            "verified" => "Verified",
            "unverified" => "Unverified",
            "current_plan" => "Current plan",
            "two_factor" => "2FA",
            "enabled" => "Enabled",
            "disabled" => "Disabled",
            "security.title" => "Security center",
            "security.body" => "Review login protection and the current verification state for this account.",
            "security.email_verification" => "Email verification",
            "security.pending" => "Pending",
            "security.two_factor" => "Two-factor auth",
            "security.recommended" => "Recommended posture",
            "security.protected" => "Protected",
            "security.turn_on_2fa" => "Turn on 2FA",
            "security.saving" => "Saving security settings...",
            "security.disable" => "Disable 2FA",
            "security.enable" => "Enable 2FA",
            "security.note" => "Login already supports OTP verification. This toggle controls whether the extra verification step is required for your account.",
            "upgrade.title" => "Upgrade your workspace",
            "upgrade.body" => "Choose a paid plan and continue to secure checkout. Pro is the default recommendation.",
            _ => key,
        },
        Language::PtBr => match key {
            "title" => "Perfil",
            "subtitle" => "Gerencie os detalhes da sua conta",
            "sign_in_view" => "Entre para ver seu perfil.",
            "sign_in" => "Entrar",
            "loading" => "Carregando perfil...",
            "tab.account" => "Conta",
            "tab.upgrade" => "Upgrade",
            "username" => "Usuario",
            "email" => "E-mail",
            "email_status" => "Status do e-mail",
            "verified" => "Verificado",
            "unverified" => "Nao verificado",
            "current_plan" => "Plano atual",
            "two_factor" => "2FA",
            "enabled" => "Ativado",
            "disabled" => "Desativado",
            "security.title" => "Central de seguranca",
            "security.body" => "Revise a protecao de login e o estado atual de verificacao desta conta.",
            "security.email_verification" => "Verificacao de e-mail",
            "security.pending" => "Pendente",
            "security.two_factor" => "Autenticacao em dois fatores",
            "security.recommended" => "Postura recomendada",
            "security.protected" => "Protegido",
            "security.turn_on_2fa" => "Ative o 2FA",
            "security.saving" => "Salvando configuracoes de seguranca...",
            "security.disable" => "Desativar 2FA",
            "security.enable" => "Ativar 2FA",
            "security.note" => "O login ja suporta verificacao OTP. Este controle define se a etapa extra de verificacao sera obrigatoria para sua conta.",
            "upgrade.title" => "Faça upgrade do workspace",
            "upgrade.body" => "Escolha um plano pago e continue para o checkout seguro. Pro e a recomendacao padrao.",
            _ => profile_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "title" => "Perfil",
            "subtitle" => "Gestiona los detalles de tu cuenta",
            "sign_in_view" => "Inicia sesion para ver tu perfil.",
            "sign_in" => "Ingresar",
            "loading" => "Cargando perfil...",
            "tab.account" => "Cuenta",
            "tab.upgrade" => "Upgrade",
            "username" => "Usuario",
            "email" => "Correo",
            "email_status" => "Estado del correo",
            "verified" => "Verificado",
            "unverified" => "No verificado",
            "current_plan" => "Plan actual",
            "two_factor" => "2FA",
            "enabled" => "Activado",
            "disabled" => "Desactivado",
            "security.title" => "Centro de seguridad",
            "security.body" => "Revisa la proteccion de acceso y el estado actual de verificacion de esta cuenta.",
            "security.email_verification" => "Verificacion de correo",
            "security.pending" => "Pendiente",
            "security.two_factor" => "Autenticacion de dos factores",
            "security.recommended" => "Postura recomendada",
            "security.protected" => "Protegido",
            "security.turn_on_2fa" => "Activa 2FA",
            "security.saving" => "Guardando configuracion de seguridad...",
            "security.disable" => "Desactivar 2FA",
            "security.enable" => "Activar 2FA",
            "security.note" => "El inicio de sesion ya soporta verificacion OTP. Este control define si el paso extra de verificacion sera obligatorio para tu cuenta.",
            "upgrade.title" => "Mejora tu workspace",
            "upgrade.body" => "Elige un plan de pago y continua al checkout seguro. Pro es la recomendacion por defecto.",
            _ => profile_text(Language::EnUs, key),
        },
    }
}

#[derive(Clone, Debug, Default)]
struct ProfileState {
    username: String,
    email: String,
    confirmed: bool,
    email_verified: bool,
    two_factor_enabled: bool,
    email_two_factor_enabled: bool,
    totp_enabled: bool,
    totp_setup_pending: bool,
    admin_mfa_required: bool,
    tier: i32,
}

#[derive(Clone, Debug, Default)]
struct TotpSetupState {
    secret: String,
    otpauth_url: String,
    verification_code: String,
}

#[derive(Clone, Debug)]
struct NotificationSettingsState {
    email_enabled: bool,
    telegram_enabled: bool,
    telegram_chat_id: String,
    discord_enabled: bool,
    discord_webhook_url: String,
    trial_notifications: bool,
    upgrade_notifications: bool,
    incident_notifications: bool,
    support_notifications: bool,
    bot_alert_notifications: bool,
    pnl_gain_threshold_pct: String,
    pnl_loss_threshold_pct: String,
}

impl Default for NotificationSettingsState {
    fn default() -> Self {
        Self {
            email_enabled: true,
            telegram_enabled: false,
            telegram_chat_id: String::new(),
            discord_enabled: false,
            discord_webhook_url: String::new(),
            trial_notifications: true,
            upgrade_notifications: true,
            incident_notifications: true,
            support_notifications: true,
            bot_alert_notifications: true,
            pnl_gain_threshold_pct: String::new(),
            pnl_loss_threshold_pct: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct UsageItem {
    label: &'static str,
    used: i64,
    limit: i64,
}

#[derive(Clone, Debug, Default)]
struct UsageSnapshot {
    tier_label: String,
    resets_at: Option<String>,
    items: Vec<UsageItem>,
}

#[derive(Clone, Debug, Default)]
struct RecentInvoice {
    invoice_id: String,
    chain: String,
    token_symbol: String,
    amount_display: String,
    recipient: String,
    status_url: String,
    expires_at: String,
}

#[derive(Clone, Debug, Default)]
struct IncidentSummary {
    title: String,
    message: String,
    severity: String,
    status: String,
    created_at: String,
}

#[derive(Clone, Copy)]
struct UpgradePlan {
    id: &'static str,
    name: &'static str,
    monthly_price: &'static str,
    summary: &'static str,
    tier_value: i32,
    featured: bool,
}

#[component]
pub fn ProfilePage(lang: Language) -> Element {
    let language = lang;
    let seo_content = profile_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let profile = use_signal(ProfileState::default);
    let loading = use_signal(|| false);
    let error = use_signal(|| Option::<String>::None);
    let is_authed = use_signal(|| false);
    let mut active_tab = use_signal(initial_profile_tab);
    let mut billing_period = use_signal(|| "monthly".to_string());
    let mut payment_method = use_signal(|| "stripe".to_string());
    let mut pricing_region = use_signal(|| {
        if matches!(language, Language::PtBr) {
            DisplayPricingRegion::BrazilBrl
        } else {
            DisplayPricingRegion::GlobalUsd
        }
    });
    let mut selected_upgrade_plan = use_signal(|| Option::<String>::None);
    let checkout_loading = use_signal(|| false);
    let checkout_status = use_signal(|| Option::<String>::None);
    let billing_portal_loading = use_signal(|| false);
    let annual_installment_status = use_signal(AnnualInstallmentStatus::default);
    let annual_installment_loading = use_signal(|| false);
    let annual_installment_error = use_signal(|| Option::<String>::None);
    let security_loading = use_signal(|| false);
    let mut totp_setup = use_signal(TotpSetupState::default);
    let export_loading = use_signal(|| false);
    let delete_loading = use_signal(|| false);
    let usage_snapshot = use_signal(UsageSnapshot::default);
    let usage_loading = use_signal(|| false);
    let recent_invoices = use_signal(Vec::<RecentInvoice>::new);
    let mut notification_settings = use_signal(NotificationSettingsState::default);
    let notification_status = use_signal(|| Option::<String>::None);
    let notification_loading = use_signal(|| false);
    let incidents = use_signal(Vec::<IncidentSummary>::new);
    let current_pricing_region = *pricing_region.read();
    let mut plans = upgrade_plans();
    if matches!(current_pricing_region, DisplayPricingRegion::BrazilBrl) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "R$ 97,70/mês",
                "pro" => plan.monthly_price = "R$ 247,70/mês",
                "advanced" => plan.monthly_price = "R$ 497,70/mês",
                "vip" => plan.monthly_price = "R$ 847,70/mês",
                "fund" => plan.monthly_price = "R$ 1.497,70/mês",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::MexicoMxn) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "MX$ 397.00/mo",
                "pro" => plan.monthly_price = "MX$ 997.00/mo",
                "advanced" => plan.monthly_price = "MX$ 1,997.00/mo",
                "vip" => plan.monthly_price = "MX$ 3,497.00/mo",
                "fund" => plan.monthly_price = "MX$ 5,997.00/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ColombiaCop) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "COP$ 97.700/mo",
                "pro" => plan.monthly_price = "COP$ 247.700/mo",
                "advanced" => plan.monthly_price = "COP$ 497.700/mo",
                "vip" => plan.monthly_price = "COP$ 847.700/mo",
                "fund" => plan.monthly_price = "COP$ 1.497.700/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ChileClp) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "CLP$ 18.997/mo",
                "pro" => plan.monthly_price = "CLP$ 47.997/mo",
                "advanced" => plan.monthly_price = "CLP$ 96.997/mo",
                "vip" => plan.monthly_price = "CLP$ 164.997/mo",
                "fund" => plan.monthly_price = "CLP$ 289.997/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ArgentinaUsd) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "US$ 17.70/mo",
                "pro" => plan.monthly_price = "US$ 47.70/mo",
                "advanced" => plan.monthly_price = "US$ 97.70/mo",
                "vip" => plan.monthly_price = "US$ 167.70/mo",
                "fund" => plan.monthly_price = "US$ 287.70/mo",
                _ => {}
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![pricing_region];
            move || {
                pricing_region.set(detect_display_pricing_region());
            }
        });

        use_effect({
            to_owned![
                profile,
                loading,
                error,
                is_authed,
                usage_snapshot,
                usage_loading,
                recent_invoices,
                notification_settings,
                incidents,
                totp_setup
            ];
            move || {
                loading.set(true);
                spawn_local(async move {
                    match fetch_current_user().await {
                        Ok(current) => {
                            is_authed.set(true);
                            profile.set(ProfileState {
                                username: current.username,
                                email: current.email,
                                confirmed: current.confirmed,
                                email_verified: current.email_verified,
                                two_factor_enabled: current.two_factor_enabled,
                                email_two_factor_enabled: current.email_two_factor_enabled,
                                totp_enabled: current.totp_enabled,
                                totp_setup_pending: current.totp_setup_pending,
                                admin_mfa_required: current.admin_mfa_required,
                                tier: current.tier,
                            });
                            if !current.totp_setup_pending {
                                totp_setup.set(TotpSetupState::default());
                            }
                            usage_loading.set(true);
                            if let Ok(snapshot) = fetch_tier_usage().await {
                                usage_snapshot.set(snapshot);
                            }
                            if let Ok(settings) = fetch_notification_preferences().await {
                                notification_settings
                                    .set(NotificationSettingsState::from(settings));
                            }
                            if let Ok(items) = fetch_notification_incidents().await {
                                incidents.set(items);
                            }
                            usage_loading.set(false);
                            recent_invoices.set(load_recent_invoices());
                        }
                        Err(err) => {
                            is_authed.set(false);
                            error.set(Some(err));
                        }
                    }
                    loading.set(false);
                });
            }
        });

        use_effect({
            to_owned![annual_installment_status, annual_installment_error];
            move || {
                spawn_local(async move {
                    match fetch_annual_installment_status().await {
                        Ok(status) => annual_installment_status.set(status),
                        Err(_) => {
                            // Silent — most users will not have an annual_installments
                            // plan, and the endpoint returns has_active_plan=false in
                            // that case. Only surface real errors via the explicit
                            // cancel/resume actions below.
                            annual_installment_error.set(None);
                        }
                    }
                });
            }
        });
    }

    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    div { class: "card", style: "margin-bottom: 1.5rem;",
                        div { class: "card-header",
                            h3 { class: "card-title", { profile_text(language, "title") } }
                            span { style: "color: var(--text-muted);", { profile_text(language, "subtitle") } }
                        }
                        if !*is_authed.read() {
                            div { class: "loading", { profile_text(language, "sign_in_view") } }
                            Link { class: "btn btn-primary-custom", to: Route::LoginRoute { lang: language }, { profile_text(language, "sign_in") } }
                        } else if *loading.read() {
                            div { class: "loading", { profile_text(language, "loading") } }
                        } else if let Some(msg) = error.read().clone() {
                            div { class: "alert alert-danger", style: "margin-top: 0.75rem;", "{msg}" }
                        } else {
                            div { style: "display: flex; flex-wrap: wrap; gap: 0.75rem; margin-bottom: 1rem;",
                                button {
                                    class: "btn",
                                    style: format!(
                                        "padding: 0.7rem 1rem; border-radius: 999px; border: 1px solid {}; background: {}; color: {}; font-weight: 600;",
                                        if *active_tab.read() == "account" { "rgba(0,182,133,0.55)" } else { "rgba(255,255,255,0.08)" },
                                        if *active_tab.read() == "account" { "rgba(10,64,55,0.9)" } else { "rgba(13,16,22,0.78)" },
                                        if *active_tab.read() == "account" { "var(--accent-green)" } else { "var(--text-muted)" },
                                    ),
                                    onclick: move |_| active_tab.set("account".to_string()),
                                    { profile_text(language, "tab.account") }
                                }
                                button {
                                    class: "btn",
                                    style: format!(
                                        "padding: 0.7rem 1rem; border-radius: 999px; border: 1px solid {}; background: {}; color: {}; font-weight: 600;",
                                        if *active_tab.read() == "upgrade" { "rgba(0,182,133,0.55)" } else { "rgba(255,255,255,0.08)" },
                                        if *active_tab.read() == "upgrade" { "rgba(10,64,55,0.9)" } else { "rgba(13,16,22,0.78)" },
                                        if *active_tab.read() == "upgrade" { "var(--accent-green)" } else { "var(--text-muted)" },
                                    ),
                                    onclick: move |_| active_tab.set("upgrade".to_string()),
                                    { profile_text(language, "tab.upgrade") }
                                }
                            }
                            if *active_tab.read() == "account" {
                                div { style: "display: grid; gap: 1rem;" ,
                                    div { class: "indicator-grid",
                                        div { class: "indicator",
                                            div { class: "indicator-label", { profile_text(language, "username") } }
                                            div { class: "indicator-value", "{profile.read().username}" }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", { profile_text(language, "email") } }
                                            div { class: "indicator-value", "{profile.read().email}" }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", { profile_text(language, "email_status") } }
                                            div { class: "indicator-value",
                                                { if profile.read().email_verified || profile.read().confirmed { profile_text(language, "verified") } else { profile_text(language, "unverified") } }
                                            }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", { profile_text(language, "current_plan") } }
                                            div { class: "indicator-value", "{tier_label(profile.read().tier)}" }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", { profile_text(language, "two_factor") } }
                                            div { class: "indicator-value",
                                                { if profile.read().two_factor_enabled { profile_text(language, "enabled") } else { profile_text(language, "disabled") } }
                                            }
                                        }
                                    }
                                    div {
                                        class: "card",
                                        style: "padding: 1rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                        h4 { style: "margin: 0 0 0.3rem; color: var(--text-light);", { profile_text(language, "security.title") } }
                                        p { style: "margin: 0 0 0.9rem; color: var(--text-muted);", { profile_text(language, "security.body") } }
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.8rem; margin-bottom: 0.9rem;" ,
                                            div {
                                                div { style: "font-size: 0.8rem; color: var(--text-muted);", { profile_text(language, "security.email_verification") } }
                                                div { style: "color: var(--text-light); font-weight: 700; margin-top: 0.2rem;", { if profile.read().email_verified || profile.read().confirmed { profile_text(language, "verified") } else { profile_text(language, "security.pending") } } }
                                            }
                                            div {
                                                div { style: "font-size: 0.8rem; color: var(--text-muted);", { profile_text(language, "security.two_factor") } }
                                                div { style: "color: var(--text-light); font-weight: 700; margin-top: 0.2rem;", { if profile.read().two_factor_enabled { profile_text(language, "enabled") } else { profile_text(language, "disabled") } } }
                                            }
                                            div {
                                                div { style: "font-size: 0.8rem; color: var(--text-muted);", { t(language, "security.email_code") } }
                                                div { style: "color: var(--text-light); font-weight: 700; margin-top: 0.2rem;", { if profile.read().email_two_factor_enabled { profile_text(language, "enabled") } else { profile_text(language, "disabled") } } }
                                            }
                                            div {
                                                div { style: "font-size: 0.8rem; color: var(--text-muted);", { t(language, "security.authenticator_app") } }
                                                div { style: "color: var(--text-light); font-weight: 700; margin-top: 0.2rem;", { if profile.read().totp_enabled { profile_text(language, "enabled") } else if profile.read().totp_setup_pending { t(language, "security.pending_verification") } else { profile_text(language, "disabled") } } }
                                            }
                                        }
                                        if profile.read().admin_mfa_required && !profile.read().totp_enabled && !profile.read().totp_setup_pending {
                                            div { class: "alert alert-warning",
                                                style: "margin: 0 0 0.9rem; padding: 0.85rem 1rem; border-radius: 12px; border: 1px solid rgba(241, 178, 80, 0.45); background: rgba(58, 38, 8, 0.55); color: var(--text-light);",
                                                div { style: "font-weight: 700; margin-bottom: 0.25rem;", { t(language, "security.admin_totp_required.title") } }
                                                { t(language, "security.admin_totp_required.body") }
                                            }
                                        } else if profile.read().admin_mfa_required && profile.read().totp_setup_pending {
                                            div { class: "alert alert-info",
                                                style: "margin: 0 0 0.9rem; padding: 0.85rem 1rem; border-radius: 12px; border: 1px solid rgba(0, 182, 133, 0.4); background: rgba(8, 34, 28, 0.55); color: var(--text-light);",
                                                div { style: "font-weight: 700; margin-bottom: 0.25rem;", { t(language, "security.totp_pending.title") } }
                                                { t(language, "security.totp_pending.body") }
                                            }
                                        } else if profile.read().admin_mfa_required {
                                            div { class: "alert alert-info", style: "margin: 0 0 0.9rem;",
                                                { t(language, "security.admin_full_mfa") }
                                            }
                                        }
                                        div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: center;" ,
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *security_loading.read(),
                                                onclick: {
                                                    let security_loading = security_loading.clone();
                                                    let checkout_status = checkout_status.clone();
                                                    let profile = profile.clone();
                                                    let totp_setup = totp_setup.clone();
                                                    move |_| launch_email_two_factor_update(
                                                        language,
                                                        !profile.read().email_two_factor_enabled,
                                                        security_loading,
                                                        checkout_status,
                                                        profile,
                                                        totp_setup,
                                                    )
                                                },
                                                {
                                                    if *security_loading.read() {
                                                        { profile_text(language, "security.saving") }
                                                    } else if profile.read().email_two_factor_enabled && !profile.read().admin_mfa_required {
                                                        t(language, "security.email_mfa.disable")
                                                    } else if profile.read().email_two_factor_enabled {
                                                        t(language, "security.email_mfa.required")
                                                    } else {
                                                        t(language, "security.email_mfa.enable")
                                                    }
                                                }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *security_loading.read(),
                                                onclick: {
                                                    let security_loading = security_loading.clone();
                                                    let checkout_status = checkout_status.clone();
                                                    let totp_setup = totp_setup.clone();
                                                    move |_| launch_begin_totp_setup(language, security_loading, checkout_status, totp_setup)
                                                },
                                                { if profile.read().totp_enabled { t(language, "security.totp.rotate") } else { t(language, "security.totp.setup") } }
                                            }
                                            if profile.read().totp_enabled && !profile.read().admin_mfa_required {
                                                button {
                                                    class: "btn btn-outline-custom",
                                                    disabled: *security_loading.read(),
                                                    onclick: {
                                                        let security_loading = security_loading.clone();
                                                        let checkout_status = checkout_status.clone();
                                                        let profile = profile.clone();
                                                        let totp_setup = totp_setup.clone();
                                                        move |_| launch_disable_totp(language, security_loading, checkout_status, profile, totp_setup)
                                                    },
                                                    { t(language, "security.totp.disable") }
                                                }
                                            }
                                        }
                                        if !totp_setup.read().secret.is_empty() {
                                            div { style: "margin-top: 1rem; padding: 1rem; border-radius: 14px; border: 1px solid rgba(0,182,133,0.18); background: rgba(8,34,28,0.55);" ,
                                                h5 { style: "margin: 0 0 0.75rem; color: var(--text-light);", { t(language, "security.totp.setup.title") } }
                                                div { style: "margin-bottom: 0.85rem;",
                                                    div { style: "color: var(--accent-green); font-weight: 700; font-size: 0.85rem; margin-bottom: 0.25rem;", { t(language, "security.totp.setup.step1") } }
                                                    p { style: "margin: 0 0 0.55rem; color: var(--text-muted); line-height: 1.5;", { t(language, "security.totp.setup.step1.body") } }
                                                    div { style: "font-size: 0.78rem; color: var(--text-muted); margin-top: 0.4rem;", { t(language, "security.totp.secret_label") } }
                                                    div { style: "color: var(--text-light); font-weight: 700; word-break: break-all; font-family: monospace;", "{totp_setup.read().secret}" }
                                                    div { style: "font-size: 0.78rem; color: var(--text-muted); margin-top: 0.4rem;", { t(language, "security.totp.uri_label") } }
                                                    div { style: "color: var(--text-muted); font-size: 0.85rem; word-break: break-all; font-family: monospace;", "{totp_setup.read().otpauth_url}" }
                                                }
                                                div {
                                                    div { style: "color: var(--accent-green); font-weight: 700; font-size: 0.85rem; margin-bottom: 0.25rem;", { t(language, "security.totp.setup.step2") } }
                                                    p { style: "margin: 0 0 0.55rem; color: var(--text-muted); line-height: 1.5;", { t(language, "security.totp.setup.step2.body") } }
                                                    div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end;" ,
                                                        div { style: "flex: 1 1 220px;",
                                                            label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", { t(language, "security.totp.code_label") } }
                                                            input {
                                                                class: "form-control",
                                                                r#type: "text",
                                                                inputmode: "numeric",
                                                                maxlength: "6",
                                                                autocomplete: "one-time-code",
                                                                value: "{totp_setup.read().verification_code}",
                                                                placeholder: "123456",
                                                                oninput: move |evt| totp_setup.with_mut(|state| state.verification_code = evt.value()),
                                                            }
                                                        }
                                                        button {
                                                            class: "btn btn-primary-custom",
                                                            disabled: *security_loading.read() || totp_setup.read().verification_code.trim().len() < 6,
                                                            onclick: {
                                                                let security_loading = security_loading.clone();
                                                                let checkout_status = checkout_status.clone();
                                                                let profile = profile.clone();
                                                                let totp_setup = totp_setup.clone();
                                                                move |_| launch_verify_totp_setup(
                                                                    language,
                                                                    totp_setup.read().verification_code.clone(),
                                                                    security_loading,
                                                                    checkout_status,
                                                                    profile,
                                                                    totp_setup,
                                                                )
                                                            },
                                                            { t(language, "security.totp.confirm") }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    div {
                                        class: "card",
                                        style: "padding: 1rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                        h4 { style: "margin: 0 0 0.3rem; color: var(--text-light);", "Notifications and support" }
                                        p { style: "margin: 0 0 0.9rem; color: var(--text-muted);", "Choose where trial updates, upgrade confirmations, incidents, and support messages should reach you." }
                                        if let Some(msg) = notification_status.read().clone() {
                                            div { class: "alert alert-info", style: "margin: 0 0 0.9rem;", "{msg}" }
                                        }
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.8rem; margin-bottom: 0.9rem;" ,
                                            label { style: "display: flex; gap: 0.55rem; align-items: center; color: var(--text-light);",
                                                input { r#type: "checkbox", checked: notification_settings.read().email_enabled, onchange: move |evt| notification_settings.with_mut(|s| s.email_enabled = event_checked(&evt)) }
                                                "Email"
                                            }
                                            label { style: "display: flex; gap: 0.55rem; align-items: center; color: var(--text-light);",
                                                input { r#type: "checkbox", checked: notification_settings.read().telegram_enabled, onchange: move |evt| notification_settings.with_mut(|s| s.telegram_enabled = event_checked(&evt)) }
                                                "Telegram"
                                            }
                                            label { style: "display: flex; gap: 0.55rem; align-items: center; color: var(--text-light);",
                                                input { r#type: "checkbox", checked: notification_settings.read().discord_enabled, onchange: move |evt| notification_settings.with_mut(|s| s.discord_enabled = event_checked(&evt)) }
                                                "Discord"
                                            }
                                            label { style: "display: flex; gap: 0.55rem; align-items: center; color: var(--text-light);",
                                                input { r#type: "checkbox", checked: notification_settings.read().trial_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.trial_notifications = event_checked(&evt)) }
                                                "Trial nudges"
                                            }
                                            label { style: "display: flex; gap: 0.55rem; align-items: center; color: var(--text-light);",
                                                input { r#type: "checkbox", checked: notification_settings.read().upgrade_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.upgrade_notifications = event_checked(&evt)) }
                                                "Upgrade alerts"
                                            }
                                            label { style: "display: flex; gap: 0.55rem; align-items: center; color: var(--text-light);",
                                                input { r#type: "checkbox", checked: notification_settings.read().incident_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.incident_notifications = event_checked(&evt)) }
                                                "Incident updates"
                                            }
                                            label { style: "display: flex; gap: 0.55rem; align-items: center; color: var(--text-light);",
                                                input { r#type: "checkbox", checked: notification_settings.read().support_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.support_notifications = event_checked(&evt)) }
                                                "Support messages"
                                            }
                                            label { style: "display: flex; gap: 0.55rem; align-items: center; color: var(--text-light);",
                                                input { r#type: "checkbox", checked: notification_settings.read().bot_alert_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.bot_alert_notifications = event_checked(&evt)) }
                                                "Bot alerts"
                                            }
                                        }
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.8rem; margin-bottom: 0.9rem;",
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Telegram chat ID" }
                                                input {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().telegram_chat_id}",
                                                    placeholder: "e.g. 123456789",
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.telegram_chat_id = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Discord webhook URL" }
                                                input {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().discord_webhook_url}",
                                                    placeholder: "https://discord.com/api/webhooks/...",
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.discord_webhook_url = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "PnL gain threshold %" }
                                                input {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().pnl_gain_threshold_pct}",
                                                    placeholder: "e.g. 5",
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.pnl_gain_threshold_pct = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "PnL loss threshold %" }
                                                input {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().pnl_loss_threshold_pct}",
                                                    placeholder: "e.g. 3",
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.pnl_loss_threshold_pct = evt.value()),
                                                }
                                            }
                                        }
                                        div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: center;",
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *notification_loading.read(),
                                                onclick: {
                                                    let notification_loading = notification_loading.clone();
                                                    let notification_status = notification_status.clone();
                                                    let notification_settings = notification_settings.clone();
                                                    move |_| launch_notification_preferences_save(notification_settings, notification_loading, notification_status)
                                                },
                                                { if *notification_loading.read() { "Saving..." } else { "Save notification settings" } }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *notification_loading.read(),
                                                onclick: {
                                                    let notification_loading = notification_loading.clone();
                                                    let notification_status = notification_status.clone();
                                                    move |_| launch_notification_test(notification_loading, notification_status)
                                                },
                                                "Send test notification"
                                            }
                                        }
                                        if !incidents.read().is_empty() {
                                            div { style: "margin-top: 1rem; display: grid; gap: 0.7rem;",
                                                for item in incidents.read().iter().take(4) {
                                                    div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.02);",
                                                        div { style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                                            div { style: "color: var(--text-light); font-weight: 700;", "{item.title}" }
                                                            div { style: "color: var(--text-muted); font-size: 0.85rem;", "{item.severity} · {item.status}" }
                                                        }
                                                        div { style: "color: var(--text-muted); margin-top: 0.3rem;", "{item.message}" }
                                                        div { style: "color: var(--text-muted); margin-top: 0.25rem; font-size: 0.82rem;", "{item.created_at}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    div {
                                        class: "card",
                                        style: "padding: 1rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                        h4 { style: "margin: 0 0 0.3rem; color: var(--text-light);", "Plan usage and limits" }
                                        p { style: "margin: 0 0 0.9rem; color: var(--text-muted);", "See how close this workspace is to the current tier limits. Resets happen daily for usage-based counters." }
                                        if *usage_loading.read() {
                                            p { style: "margin: 0; color: var(--text-muted);", "Loading usage..." }
                                        } else {
                                            if !usage_snapshot.read().tier_label.is_empty() {
                                                p { style: "margin: 0 0 0.75rem; color: var(--text-muted);", "Tier snapshot: {usage_snapshot.read().tier_label}" }
                                            }
                                            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.8rem;" ,
                                                for item in usage_snapshot.read().items.iter() {
                                                    div {
                                                        style: "padding: 0.8rem; border-radius: 16px; border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.02);",
                                                        div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em;", "{item.label}" }
                                                        div { style: "font-size: 1.15rem; font-weight: 700; color: var(--text-light); margin-top: 0.25rem;", "{item.used} / {item.limit}" }
                                                    }
                                                }
                                            }
                                            if let Some(resets_at) = usage_snapshot.read().resets_at.clone() {
                                                p { style: "margin: 0.85rem 0 0; color: var(--text-muted); font-size: 0.9rem;", "Resets at {resets_at}" }
                                            }
                                        }
                                    }
                                    if profile.read().tier > 0 {
                                        div {
                                            class: "card",
                                            style: "padding: 1rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                            h4 { style: "margin: 0 0 0.3rem; color: var(--text-light);", "Subscription" }
                                            p { style: "margin: 0 0 0.9rem; color: var(--text-muted);", "Open billing settings to manage payment details or cancel your subscription." }
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *billing_portal_loading.read(),
                                                onclick: {
                                                    let billing_portal_loading = billing_portal_loading.clone();
                                                    let checkout_status = checkout_status.clone();
                                                    move |_| {
                                                        launch_billing_portal(
                                                            billing_portal_loading,
                                                            checkout_status,
                                                        );
                                                    }
                                                },
                                                {
                                                    if *billing_portal_loading.read() {
                                                        "Opening billing portal..."
                                                    } else {
                                                        "Manage or cancel subscription"
                                                    }
                                                }
                                            }
                                            if annual_installment_status.read().has_active_plan {
                                                {
                                                    let status = annual_installment_status.read().clone();
                                                    let cancellation_requested = status.cancellation_requested;
                                                    let commitment_end_label = status
                                                        .cancel_at
                                                        .or(status.commitment_end)
                                                        .map(format_unix_timestamp_local)
                                                        .unwrap_or_default();
                                                    rsx! {
                                                        div { style: "margin-top: 1rem; padding-top: 0.9rem; border-top: 1px dashed rgba(255,255,255,0.08);",
                                                            h5 { style: "margin: 0 0 0.3rem; color: var(--text-light);", "12-month plan auto-renewal" }
                                                            p { style: "margin: 0 0 0.6rem; color: var(--text-muted); font-size: 0.92rem;",
                                                                if cancellation_requested {
                                                                    "Auto-renewal is OFF. You will continue paying the remaining monthly installments until {commitment_end_label}, then the plan ends."
                                                                } else {
                                                                    "Auto-renewal is ON. Cancelling stops the next 12-month renewal — you still complete your current commitment ending around {commitment_end_label}."
                                                                }
                                                            }
                                                            if let Some(err) = annual_installment_error.read().clone() {
                                                                div { class: "alert alert-warning", style: "margin: 0 0 0.5rem;", "{err}" }
                                                            }
                                                            button {
                                                                class: if cancellation_requested { "btn btn-outline-custom" } else { "btn btn-outline-danger" },
                                                                disabled: *annual_installment_loading.read(),
                                                                onclick: {
                                                                    let status = annual_installment_status.clone();
                                                                    let loading = annual_installment_loading.clone();
                                                                    let error = annual_installment_error.clone();
                                                                    move |_| {
                                                                        // !cancellation_requested → user is asking to cancel
                                                                        launch_annual_installments_toggle(
                                                                            !cancellation_requested,
                                                                            status,
                                                                            loading,
                                                                            error,
                                                                        );
                                                                    }
                                                                },
                                                                {
                                                                    if *annual_installment_loading.read() {
                                                                        "Working..."
                                                                    } else if cancellation_requested {
                                                                        "Resume auto-renewal"
                                                                    } else {
                                                                        "Cancel auto-renewal"
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    div {
                                        class: "card",
                                        style: "padding: 1rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                        h4 { style: "margin: 0 0 0.3rem; color: var(--text-light);", "Billing history and invoices" }
                                        p { style: "margin: 0 0 0.9rem; color: var(--text-muted);", "Open the billing portal for full card history. Recent crypto invoices created in this browser are listed below for quick access." }
                                        div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 1rem;" ,
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *billing_portal_loading.read(),
                                                onclick: {
                                                    let billing_portal_loading = billing_portal_loading.clone();
                                                    let checkout_status = checkout_status.clone();
                                                    move |_| {
                                                        launch_billing_portal(
                                                            billing_portal_loading,
                                                            checkout_status,
                                                        );
                                                    }
                                                },
                                                {
                                                    if *billing_portal_loading.read() {
                                                        "Opening billing portal..."
                                                    } else {
                                                        "Open billing portal"
                                                    }
                                                }
                                            }
                                        }
                                        if recent_invoices.read().is_empty() {
                                            p { style: "margin: 0; color: var(--text-muted);", "No recent local crypto invoices found in this browser yet." }
                                        } else {
                                            div { style: "display: grid; gap: 0.7rem;" ,
                                                for invoice in recent_invoices.read().iter() {
                                                    a {
                                                        href: format!("/{}/payment/crypto/{}", language.as_path(), invoice.invoice_id),
                                                        style: "display: block; padding: 0.85rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.02); text-decoration: none;",
                                                        div { style: "display: flex; justify-content: space-between; gap: 1rem; flex-wrap: wrap;" ,
                                                            div {
                                                                div { style: "color: var(--text-light); font-weight: 700;", "{invoice.token_symbol} on {invoice.chain}" }
                                                                div { style: "color: var(--text-muted); margin-top: 0.2rem;", "{invoice.amount_display}" }
                                                            }
                                                            div { style: "color: var(--text-muted); font-size: 0.9rem;", "{invoice.invoice_id}" }
                                                        }
                                                        div { style: "color: var(--text-muted); margin-top: 0.45rem; font-size: 0.9rem;", "Recipient: {invoice.recipient}" }
                                                        div { style: "color: var(--text-muted); margin-top: 0.2rem; font-size: 0.9rem;", "Expires at: {invoice.expires_at}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    div {
                                        class: "card",
                                        style: "padding: 1rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                        h4 { style: "margin: 0 0 0.3rem; color: var(--text-light);", "Privacy controls" }
                                        p { style: "margin: 0 0 0.9rem; color: var(--text-muted);", "Export a copy of your account data or permanently delete your account and stored bot records." }
                                        div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap;",
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *export_loading.read(),
                                                onclick: {
                                                    let export_loading = export_loading.clone();
                                                    let checkout_status = checkout_status.clone();
                                                    move |_| launch_account_export(export_loading, checkout_status)
                                                },
                                                {
                                                    if *export_loading.read() {
                                                        "Preparing export..."
                                                    } else {
                                                        "Download account export"
                                                    }
                                                }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *delete_loading.read(),
                                                style: "border-color: rgba(248,113,113,0.45); color: #fecaca;",
                                                onclick: {
                                                    let delete_loading = delete_loading.clone();
                                                    let checkout_status = checkout_status.clone();
                                                    let language = language;
                                                    move |_| launch_account_delete(language, delete_loading, checkout_status)
                                                },
                                                {
                                                    if *delete_loading.read() {
                                                        "Deleting account..."
                                                    } else {
                                                        "Delete account"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else {
                                {
                                    let cycle_str = billing_period.read().clone();
                                    let payment_str = payment_method.read().clone();
                                    let active_monthly = cycle_str == "monthly";
                                    let active_annual = cycle_str == "annual";
                                    let active_inst = cycle_str == "annual_installments";
                                    let active_stripe = payment_str == "stripe";
                                    let active_crypto = payment_str == "crypto";
                                    let active_perf = payment_str == "performance";
                                    let cycle_label = match cycle_str.as_str() {
                                        "annual" => "Yearly upfront",
                                        "annual_installments" => "Yearly · monthly installments",
                                        _ => "Monthly",
                                    };
                                    let payment_label = match payment_str.as_str() {
                                        "crypto" => "Crypto",
                                        "performance" => "Performance-based",
                                        _ => "Card via Stripe",
                                    };
                                    let selected_id_opt = selected_upgrade_plan.read().clone();
                                    let selected_plan_full: Option<UpgradePlan> = selected_id_opt
                                        .as_ref()
                                        .and_then(|id| plans.iter().find(|p| p.id == id.as_str()).copied());
                                    let summary_price = selected_plan_full
                                        .map(|p| display_upgrade_price(p, cycle_str.as_str(), current_pricing_region))
                                        .unwrap_or_default();
                                    let current_tier = profile.read().tier;
                                    rsx! {
                                        div { style: "display: grid; gap: 1.1rem;",
                                            div {
                                                style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78); display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.75rem;",
                                                div {
                                                    h4 { style: "margin: 0 0 0.2rem; color: var(--text-light);", { profile_text(language, "upgrade.title") } }
                                                    p { style: "margin: 0; color: var(--text-muted);", { profile_text(language, "upgrade.body") } }
                                                }
                                                div { style: "display: flex; align-items: center; gap: 0.5rem; padding: 0.4rem 0.85rem; border-radius: 999px; background: rgba(0,182,133,0.12); border: 1px solid rgba(0,182,133,0.32); color: var(--accent-green); font-weight: 700; font-size: 0.86rem;",
                                                    span { style: "width: 0.55rem; height: 0.55rem; border-radius: 999px; background: var(--accent-green);" }
                                                    "Current plan: {tier_label(current_tier)}"
                                                }
                                            }

                                            div {
                                                style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                                div { style: "display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.6rem; margin-bottom: 0.85rem;",
                                                    div {
                                                        div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.08em;", "Step 1" }
                                                        h5 { style: "margin: 0.15rem 0 0; color: var(--text-light);", "Choose billing cycle" }
                                                    }
                                                    span { style: "color: var(--text-muted); font-size: 0.88rem;", "Yearly options save ~17%." }
                                                }
                                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.7rem;",
                                                    button {
                                                        r#type: "button",
                                                        onclick: move |_| billing_period.set("monthly".to_string()),
                                                        style: select_card_style(active_monthly),
                                                        div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.5rem;",
                                                            strong { style: "color: var(--text-light);", "Monthly" }
                                                            if active_monthly { span { style: "color: var(--accent-green); font-weight: 800;", "✓" } }
                                                        }
                                                        p { style: "margin: 0.3rem 0 0; color: var(--text-muted); font-size: 0.86rem; line-height: 1.4;", "Flexible. Cancel anytime." }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        onclick: move |_| billing_period.set("annual".to_string()),
                                                        style: select_card_style(active_annual),
                                                        div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.5rem;",
                                                            strong { style: "color: var(--text-light);", "Yearly upfront" }
                                                            span { style: "font-size: 0.7rem; font-weight: 700; padding: 0.15rem 0.5rem; border-radius: 999px; background: rgba(0,182,133,0.18); color: var(--accent-green); border: 1px solid rgba(0,182,133,0.32);", "Save ~17%" }
                                                        }
                                                        p { style: "margin: 0.3rem 0 0; color: var(--text-muted); font-size: 0.86rem; line-height: 1.4;", "Pay 12 months upfront. Lowest total cost." }
                                                        if active_annual { div { style: "margin-top: 0.4rem; color: var(--accent-green); font-size: 0.85rem;", "✓ Selected" } }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        onclick: move |_| billing_period.set("annual_installments".to_string()),
                                                        style: select_card_style(active_inst),
                                                        div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.5rem;",
                                                            strong { style: "color: var(--text-light);", "Yearly · monthly" }
                                                            span { style: "font-size: 0.7rem; font-weight: 700; padding: 0.15rem 0.5rem; border-radius: 999px; background: rgba(0,182,133,0.18); color: var(--accent-green); border: 1px solid rgba(0,182,133,0.32);", "Save ~17%" }
                                                        }
                                                        p { style: "margin: 0.3rem 0 0; color: var(--text-muted); font-size: 0.86rem; line-height: 1.4;", "Same yearly discount, paid in 12 monthly installments." }
                                                        if active_inst { div { style: "margin-top: 0.4rem; color: var(--accent-green); font-size: 0.85rem;", "✓ Selected" } }
                                                    }
                                                }
                                            }

                                            div {
                                                style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                                div { style: "display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.6rem; margin-bottom: 0.85rem;",
                                                    div {
                                                        div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.08em;", "Step 2" }
                                                        h5 { style: "margin: 0.15rem 0 0; color: var(--text-light);", "Choose payment method" }
                                                    }
                                                    span { style: "color: var(--text-muted); font-size: 0.88rem;", "Encrypted in transit and at rest." }
                                                }
                                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem;",
                                                    button {
                                                        r#type: "button",
                                                        onclick: move |_| payment_method.set("stripe".to_string()),
                                                        style: select_card_style(active_stripe),
                                                        div { style: "display: flex; align-items: center; gap: 0.65rem;",
                                                            span { style: "display: inline-flex; align-items: center; justify-content: center; width: 2.1rem; height: 2.1rem; border-radius: 12px; background: rgba(99,102,241,0.18); color: #a5b4fc; font-weight: 800;", "💳" }
                                                            div { style: "display: grid; gap: 0.1rem;",
                                                                strong { style: "color: var(--text-light);", "Card · Stripe" }
                                                                span { style: "color: var(--text-muted); font-size: 0.82rem;", "Visa, Mastercard, Amex" }
                                                            }
                                                            if active_stripe { span { style: "margin-left: auto; color: var(--accent-green); font-weight: 800;", "✓" } }
                                                        }
                                                        p { style: "margin: 0.45rem 0 0; color: var(--text-muted); font-size: 0.85rem; line-height: 1.4;", "Instant access. Apple Pay & Google Pay supported." }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        onclick: move |_| payment_method.set("crypto".to_string()),
                                                        style: select_card_style(active_crypto),
                                                        div { style: "display: flex; align-items: center; gap: 0.65rem;",
                                                            span { style: "display: inline-flex; align-items: center; justify-content: center; width: 2.1rem; height: 2.1rem; border-radius: 12px; background: rgba(245,158,11,0.18); color: #fbbf24; font-weight: 800;", "₿" }
                                                            div { style: "display: grid; gap: 0.1rem;",
                                                                strong { style: "color: var(--text-light);", "Crypto" }
                                                                span { style: "color: var(--text-muted); font-size: 0.82rem;", "USDT, USDC, BTC, ETH" }
                                                            }
                                                            if active_crypto { span { style: "margin-left: auto; color: var(--accent-green); font-weight: 800;", "✓" } }
                                                        }
                                                        p { style: "margin: 0.45rem 0 0; color: var(--text-muted); font-size: 0.85rem; line-height: 1.4;", "Pay from your wallet on multiple chains. Invoice-based." }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        onclick: move |_| payment_method.set("performance".to_string()),
                                                        style: select_card_style(active_perf),
                                                        div { style: "display: flex; align-items: center; gap: 0.65rem;",
                                                            span { style: "display: inline-flex; align-items: center; justify-content: center; width: 2.1rem; height: 2.1rem; border-radius: 12px; background: rgba(0,182,133,0.18); color: var(--accent-green); font-weight: 800;", "📈" }
                                                            div { style: "display: grid; gap: 0.1rem;",
                                                                strong { style: "color: var(--text-light);", "Performance" }
                                                                span { style: "color: var(--text-muted); font-size: 0.82rem;", "Tied to bot PnL" }
                                                            }
                                                            if active_perf { span { style: "margin-left: auto; color: var(--accent-green); font-weight: 800;", "✓" } }
                                                        }
                                                        p { style: "margin: 0.45rem 0 0; color: var(--text-muted); font-size: 0.85rem; line-height: 1.4;", "Pay only when your bots make money. Capped at the plan price." }
                                                    }
                                                }
                                            }

                                            if let Some(msg) = checkout_status.read().clone() {
                                                div { class: "alert alert-info", style: "margin: 0;", "{msg}" }
                                            }

                                            div {
                                                style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                                div { style: "display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.6rem; margin-bottom: 0.85rem;",
                                                    div {
                                                        div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.08em;", "Step 3" }
                                                        h5 { style: "margin: 0.15rem 0 0; color: var(--text-light);", "Pick your tier" }
                                                    }
                                                    span { style: "color: var(--text-muted); font-size: 0.88rem;", "All plans include the public copy-trading pool." }
                                                }
                                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1rem;" ,
                                                    for plan in plans.clone() {
                                                        {
                                                            let mut selected_upgrade_plan = selected_upgrade_plan;
                                                            let cycle_str_inner = cycle_str.clone();
                                                            let is_selected = selected_upgrade_plan
                                                                .read()
                                                                .as_ref()
                                                                .map(|value| value == plan.id)
                                                                .unwrap_or(false);
                                                            let is_current = current_tier == plan.tier_value;
                                                            let price_text = display_upgrade_price(plan, cycle_str_inner.as_str(), current_pricing_region);
                                                            let show_savings = (cycle_str_inner == "annual" || cycle_str_inner == "annual_installments") && plan.id != "enterprise";
                                                            rsx! {
                                                                div {
                                                                    onclick: move |_| selected_upgrade_plan.set(Some(plan.id.to_string())),
                                                                    style: format!(
                                                                        "position: relative; border-radius: 22px; padding: 1.05rem 1rem 1rem; min-height: 240px; border: 1.5px solid {}; background: {}; display: flex; flex-direction: column; gap: 0.55rem; cursor: pointer; transition: transform 0.15s ease, box-shadow 0.15s ease; {}",
                                                                        if is_selected { "rgba(0,182,133,0.7)" } else if plan.featured { "rgba(0,182,133,0.45)" } else { "rgba(255,255,255,0.08)" },
                                                                        if plan.featured { "linear-gradient(180deg, rgba(12,33,31,0.96), rgba(10,16,22,0.94))" } else { "rgba(13,16,22,0.82)" },
                                                                        if is_selected { "box-shadow: 0 0 0 3px rgba(0,182,133,0.28); transform: translateY(-1px);" } else { "" },
                                                                    ),
                                                                    div { style: "position: absolute; top: 0.85rem; right: 0.9rem; display: flex; gap: 0.35rem; align-items: center;",
                                                                        if show_savings {
                                                                            span { style: "font-size: 0.68rem; font-weight: 700; letter-spacing: 0.04em; border-radius: 999px; padding: 0.18rem 0.5rem; color: var(--accent-green); background: rgba(0,182,133,0.16); border: 1px solid rgba(0,182,133,0.32);", "Save ~17%" }
                                                                        }
                                                                        if plan.featured {
                                                                            span { style: "font-size: 0.68rem; font-weight: 800; letter-spacing: 0.07em; border-radius: 999px; padding: 0.18rem 0.55rem; color: #04140f; background: #33d69f; border: 1px solid rgba(255,255,255,0.24);", "MOST POPULAR" }
                                                                        }
                                                                        if is_selected {
                                                                            span { style: "display: inline-flex; align-items: center; justify-content: center; width: 1.35rem; height: 1.35rem; border-radius: 999px; background: var(--accent-green); color: #04140f; font-weight: 800; font-size: 0.78rem;", "✓" }
                                                                        }
                                                                    }
                                                                    div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.06em;", "Plan" }
                                                                    h4 { style: "margin: 0; color: var(--text-light);", "{plan.name}" }
                                                                    div { style: "font-size: 1.45rem; font-weight: 800; color: var(--accent-green); line-height: 1.1;", "{price_text}" }
                                                                    if cycle_str_inner == "annual" && plan.id != "enterprise" {
                                                                        p { style: "margin: 0; color: rgba(148,163,184,0.9); font-size: 0.86rem; line-height: 1.35;", "Yearly upfront — 12 months for the price of 10." }
                                                                    } else if cycle_str_inner == "annual_installments" && plan.id != "enterprise" {
                                                                        p { style: "margin: 0; color: rgba(148,163,184,0.9); font-size: 0.86rem; line-height: 1.35;", "Same yearly total split across 12 monthly installments." }
                                                                    }
                                                                    p { style: "margin: 0; color: var(--text-muted); line-height: 1.45;", "{plan.summary}" }
                                                                    div { style: "margin-top: auto; display: flex; flex-direction: column; gap: 0.45rem;",
                                                                        if is_current {
                                                                            button { class: "btn btn-outline-custom", disabled: true, style: "width: 100%; opacity: 0.72;", "Current plan" }
                                                                        } else if plan.id == "enterprise" {
                                                                            a { class: "btn btn-outline-custom", href: format!("/{}/business/request", language.as_path()), style: "width: 100%;", "Talk to sales" }
                                                                        } else {
                                                                            button {
                                                                                class: if is_selected { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                                                                disabled: *checkout_loading.read(),
                                                                                style: "width: 100%;",
                                                                                onclick: move |_| {
                                                                                    selected_upgrade_plan.set(Some(plan.id.to_string()));
                                                                                    let tier = plan.id.to_string();
                                                                                    let billing = billing_period.read().clone();
                                                                                    let payment = payment_method.read().clone();
                                                                                    launch_profile_checkout(
                                                                                        tier,
                                                                                        billing,
                                                                                        payment,
                                                                                        language,
                                                                                        checkout_loading,
                                                                                        checkout_status,
                                                                                        plan.name,
                                                                                    );
                                                                                },
                                                                                {
                                                                                    if *checkout_loading.read() { "Opening checkout..." }
                                                                                    else if is_selected { "Continue to checkout →" }
                                                                                    else if plan.tier_value > current_tier { "Select & upgrade" }
                                                                                    else { "Select & switch" }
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

                                            {
                                                if let Some(plan) = selected_plan_full {
                                                    let plan_is_current = current_tier == plan.tier_value;
                                                    rsx! {
                                                        div { style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(0,182,133,0.32); background: linear-gradient(160deg, rgba(0,182,133,0.10), rgba(13,16,22,0.86)); display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.85rem;",
                                                            div { style: "display: grid; gap: 0.25rem; min-width: 220px;",
                                                                div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.08em;", "Order summary" }
                                                                div { style: "color: var(--text-light); font-weight: 700;", "{plan.name} · {cycle_label} · {payment_label}" }
                                                                div { style: "color: var(--accent-green); font-weight: 800; font-size: 1.15rem;", "{summary_price}" }
                                                            }
                                                            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                                                if plan.id == "enterprise" {
                                                                    a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), "Talk to sales" }
                                                                } else if plan_is_current {
                                                                    button { class: "btn btn-outline-custom", disabled: true, "Already your plan" }
                                                                } else {
                                                                    button {
                                                                        class: "btn btn-primary-custom",
                                                                        disabled: *checkout_loading.read(),
                                                                        onclick: move |_| {
                                                                            let tier = plan.id.to_string();
                                                                            let billing = billing_period.read().clone();
                                                                            let payment = payment_method.read().clone();
                                                                            launch_profile_checkout(
                                                                                tier,
                                                                                billing,
                                                                                payment,
                                                                                language,
                                                                                checkout_loading,
                                                                                checkout_status,
                                                                                plan.name,
                                                                            );
                                                                        },
                                                                        { if *checkout_loading.read() { "Opening checkout..." } else { "Continue to checkout" } }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                } else {
                                                    rsx! {
                                                        div { style: "padding: 0.9rem 1.1rem; border-radius: 18px; border: 1px dashed rgba(255,255,255,0.12); background: rgba(13,16,22,0.6); color: var(--text-muted); text-align: center; font-size: 0.92rem;",
                                                            "Select a tier above to see your order summary."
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

                    div { class: "card affiliate-card",
                        div { class: "card-header",
                            h3 { class: "card-title", "Earn by referring traders" }
                            span { style: "color: var(--text-muted);", "Launch your affiliate link in minutes." }
                        }
                        p { style: "margin: 0 0 1rem; color: var(--text-muted);",
                            "Share your referral code and collect 60%, 10%, and 5% recurring commissions."
                        }
                        Link { class: "btn btn-primary-custom", to: Route::AffiliateRoute { lang: language }, "Become an affiliate" }
                    }
                }
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct CurrentUserResponse {
    #[serde(default)]
    username: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    two_factor_enabled: bool,
    #[serde(default)]
    email_two_factor_enabled: bool,
    #[serde(default)]
    totp_enabled: bool,
    #[serde(default)]
    totp_setup_pending: bool,
    #[serde(default)]
    admin_mfa_required: bool,
    #[serde(default)]
    tier: i32,
}

#[derive(Debug, Deserialize)]
struct TotpSetupResponse {
    #[serde(default)]
    secret: String,
    #[serde(default)]
    otpauth_url: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct NotificationPreferencesResponse {
    #[serde(default)]
    email_enabled: bool,
    #[serde(default)]
    telegram_enabled: bool,
    #[serde(default)]
    telegram_chat_id: Option<String>,
    #[serde(default)]
    discord_enabled: bool,
    #[serde(default)]
    discord_webhook_url: Option<String>,
    #[serde(default)]
    trial_notifications: bool,
    #[serde(default)]
    upgrade_notifications: bool,
    #[serde(default)]
    incident_notifications: bool,
    #[serde(default)]
    support_notifications: bool,
    #[serde(default)]
    bot_alert_notifications: bool,
    #[serde(default)]
    pnl_gain_threshold_pct: Option<f64>,
    #[serde(default)]
    pnl_loss_threshold_pct: Option<f64>,
}

impl From<NotificationPreferencesResponse> for NotificationSettingsState {
    fn from(value: NotificationPreferencesResponse) -> Self {
        Self {
            email_enabled: value.email_enabled,
            telegram_enabled: value.telegram_enabled,
            telegram_chat_id: value.telegram_chat_id.unwrap_or_default(),
            discord_enabled: value.discord_enabled,
            discord_webhook_url: value.discord_webhook_url.unwrap_or_default(),
            trial_notifications: value.trial_notifications,
            upgrade_notifications: value.upgrade_notifications,
            incident_notifications: value.incident_notifications,
            support_notifications: value.support_notifications,
            bot_alert_notifications: value.bot_alert_notifications,
            pnl_gain_threshold_pct: value
                .pnl_gain_threshold_pct
                .map(|value| value.to_string())
                .unwrap_or_default(),
            pnl_loss_threshold_pct: value
                .pnl_loss_threshold_pct
                .map(|value| value.to_string())
                .unwrap_or_default(),
        }
    }
}

impl NotificationSettingsState {
    fn to_request(&self) -> NotificationPreferencesResponse {
        NotificationPreferencesResponse {
            email_enabled: self.email_enabled,
            telegram_enabled: self.telegram_enabled,
            telegram_chat_id: if self.telegram_chat_id.trim().is_empty() {
                None
            } else {
                Some(self.telegram_chat_id.trim().to_string())
            },
            discord_enabled: self.discord_enabled,
            discord_webhook_url: if self.discord_webhook_url.trim().is_empty() {
                None
            } else {
                Some(self.discord_webhook_url.trim().to_string())
            },
            trial_notifications: self.trial_notifications,
            upgrade_notifications: self.upgrade_notifications,
            incident_notifications: self.incident_notifications,
            support_notifications: self.support_notifications,
            bot_alert_notifications: self.bot_alert_notifications,
            pnl_gain_threshold_pct: parse_optional_threshold(&self.pnl_gain_threshold_pct),
            pnl_loss_threshold_pct: parse_optional_threshold(&self.pnl_loss_threshold_pct),
        }
    }
}

#[derive(Debug, Deserialize)]
struct IncidentResponse {
    #[serde(default)]
    title: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    severity: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    created_at: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    grpc_json("GET", "/api/users/me", None)
        .await
        .map_err(|_| "Failed to fetch profile".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_tier_usage() -> Result<UsageSnapshot, String> {
    let value: serde_json::Value = grpc_json("GET", "/api/tier/usage", None).await?;
    Ok(parse_usage_snapshot(&value))
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_tier_usage() -> Result<UsageSnapshot, String> {
    Ok(UsageSnapshot::default())
}

#[cfg(target_arch = "wasm32")]
fn parse_usage_snapshot(value: &serde_json::Value) -> UsageSnapshot {
    let mut items = Vec::new();
    if let Some(usage) = value.get("usage").and_then(|item| item.as_object()) {
        for (key, label) in [
            ("active_bots", "Active bots"),
            ("api_calls_today", "API calls"),
            ("backtests_today", "Backtests"),
            ("copy_trading_wallets", "Copy wallets"),
            ("limit_orders", "Limit orders"),
            ("dca_strategies", "DCA strategies"),
            ("sniper_configs", "Sniper configs"),
            ("trading_calls", "Trade calls"),
        ] {
            if let Some(entry) = usage.get(key) {
                items.push(UsageItem {
                    label,
                    used: entry.get("used").and_then(json_to_i64).unwrap_or_default(),
                    limit: entry.get("limit").and_then(json_to_i64).unwrap_or_default(),
                });
            }
        }
    }
    UsageSnapshot {
        tier_label: value
            .get("tier")
            .and_then(|item| item.as_str())
            .unwrap_or_default()
            .to_string(),
        resets_at: value
            .get("resets_at")
            .and_then(|item| item.as_str())
            .map(|item| item.to_string()),
        items,
    }
}

#[cfg(target_arch = "wasm32")]
fn load_recent_invoices() -> Vec<RecentInvoice> {
    let Some(window) = web_sys::window() else {
        return Vec::new();
    };
    let Some(storage) = window.local_storage().ok().flatten() else {
        return Vec::new();
    };
    let length = storage.length().ok().unwrap_or(0);
    let mut invoices = Vec::new();
    for idx in 0..length {
        let Some(key) = storage.key(idx).ok().flatten() else {
            continue;
        };
        if !key.starts_with("crypto_invoice_") {
            continue;
        }
        let Some(raw) = storage.get_item(&key).ok().flatten() else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        invoices.push(RecentInvoice {
            invoice_id: key.trim_start_matches("crypto_invoice_").to_string(),
            chain: value
                .get("chain")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
            token_symbol: value
                .get("token_symbol")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
            amount_display: value
                .get("amount_display")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
            recipient: value
                .get("recipient")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
            status_url: value
                .get("status_url")
                .and_then(|item| item.as_str())
                .unwrap_or_default()
                .to_string(),
            expires_at: value
                .get("expires_at")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
        });
    }
    invoices.sort_by(|a, b| b.expires_at.cmp(&a.expires_at));
    invoices
}

#[cfg(not(target_arch = "wasm32"))]
fn load_recent_invoices() -> Vec<RecentInvoice> {
    Vec::new()
}

#[cfg(target_arch = "wasm32")]
async fn update_email_two_factor_enabled(enabled: bool) -> Result<CurrentUserResponse, String> {
    let body = serde_json::json!({
        "email_two_factor_enabled": enabled,
    });
    grpc_json("PUT", "/api/users/me", Some(body.to_string())).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_email_two_factor_enabled(_enabled: bool) -> Result<CurrentUserResponse, String> {
    Err("Two-factor settings are only supported in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn begin_totp_setup() -> Result<TotpSetupResponse, String> {
    grpc_json(
        "POST",
        "/api/users/me/mfa/totp/setup",
        Some("{}".to_string()),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn begin_totp_setup() -> Result<TotpSetupResponse, String> {
    Err("Authenticator-app setup is only supported in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn verify_totp_setup(code: &str) -> Result<CurrentUserResponse, String> {
    let body = serde_json::json!({ "code": code });
    grpc_json(
        "POST",
        "/api/users/me/mfa/totp/verify",
        Some(body.to_string()),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn verify_totp_setup(_code: &str) -> Result<CurrentUserResponse, String> {
    Err("Authenticator-app setup is only supported in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn disable_totp() -> Result<CurrentUserResponse, String> {
    grpc_json("DELETE", "/api/users/me/mfa/totp", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn disable_totp() -> Result<CurrentUserResponse, String> {
    Err("Authenticator-app setup is only supported in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn start_profile_checkout(
    tier: &str,
    billing_period: &str,
    payment_method: &str,
    language: Language,
) -> Result<(), String> {
    let (pricing_locale_hint, pricing_timezone_hint) = browser_pricing_hints();
    let body = serde_json::json!({
        "tier": tier,
        "billing_period": billing_period,
        "payment_method": payment_method,
        "pricing_locale_hint": pricing_locale_hint,
        "pricing_timezone_hint": pricing_timezone_hint,
    });
    let value: serde_json::Value =
        grpc_json("POST", "/api/payment/create", Some(body.to_string())).await?;
    if let Some(gateway) = value.get("gateway").and_then(|v| v.as_str()) {
        if gateway == "crypto" {
            if let Some(invoice) = value.get("crypto_invoice") {
                if let Some(invoice_id) = invoice.get("invoice_id").and_then(|v| v.as_str()) {
                    let target = format!("/{}/payment/crypto/{}", language.as_path(), invoice_id);
                    navigate_to_internal_path(&target)?;
                    return Ok(());
                }
            }
        }
    }
    if let Some(url) = value.get("url").and_then(|v| v.as_str()) {
        navigate_to_checkout_url(url)?;
        return Ok(());
    }
    Err("Missing checkout url".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn open_billing_portal() -> Result<(), String> {
    let value: serde_json::Value = grpc_json(
        "POST",
        "/api/payment/customer-portal",
        Some("{}".to_string()),
    )
    .await?;
    if let Some(url) = value.get("url").and_then(|v| v.as_str()) {
        navigate_to_checkout_url(url)?;
        return Ok(());
    }
    Err("Missing billing portal url".to_string())
}

#[cfg(target_arch = "wasm32")]
fn launch_profile_checkout(
    tier: String,
    billing: String,
    payment: String,
    language: Language,
    mut checkout_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    plan_name: &'static str,
) {
    checkout_loading.set(true);
    checkout_status.set(Some(format!("Starting {} checkout...", plan_name)));
    spawn_local(async move {
        let result = start_profile_checkout(&tier, &billing, &payment, language).await;
        if let Err(err) = result {
            checkout_status.set(Some(err));
        }
        checkout_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_profile_checkout(
    _tier: String,
    _billing: String,
    _payment: String,
    _language: Language,
    mut checkout_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    _plan_name: &'static str,
) {
    checkout_loading.set(false);
    checkout_status.set(Some(
        "Checkout is only available in the web build.".to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn launch_billing_portal(
    mut billing_portal_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
) {
    billing_portal_loading.set(true);
    checkout_status.set(Some("Opening billing portal...".to_string()));
    spawn_local(async move {
        let result = open_billing_portal().await;
        if let Err(err) = result {
            checkout_status.set(Some(err));
        }
        billing_portal_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_billing_portal(
    mut billing_portal_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
) {
    billing_portal_loading.set(false);
    checkout_status.set(Some(
        "Billing portal is only available in the web build.".to_string(),
    ));
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct AnnualInstallmentStatus {
    #[serde(default)]
    pub has_active_plan: bool,
    #[serde(default)]
    pub commitment_end: Option<i64>,
    #[serde(default)]
    pub cancel_at: Option<i64>,
    #[serde(default)]
    pub cancellation_requested: bool,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_annual_installment_status() -> Result<AnnualInstallmentStatus, String> {
    grpc_json("GET", "/api/payment/annual-installments/status", None).await
}

#[cfg(target_arch = "wasm32")]
async fn cancel_annual_installments_request() -> Result<AnnualInstallmentStatus, String> {
    grpc_json(
        "POST",
        "/api/payment/annual-installments/cancel",
        Some("{}".to_string()),
    )
    .await
}

#[cfg(target_arch = "wasm32")]
async fn resume_annual_installments_request() -> Result<AnnualInstallmentStatus, String> {
    grpc_json(
        "POST",
        "/api/payment/annual-installments/resume",
        Some("{}".to_string()),
    )
    .await
}

/// Renders a Unix timestamp from the server in the user's local time. We
/// purposely keep this lightweight (no chrono on the wasm side) — the
/// JavaScript Date constructor formats it correctly.
#[cfg(target_arch = "wasm32")]
fn format_unix_timestamp_local(unix_seconds: i64) -> String {
    let date = js_sys::Date::new(&((unix_seconds * 1000) as f64).into());
    date.to_locale_string("en-US", &wasm_bindgen::JsValue::UNDEFINED)
        .as_string()
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn format_unix_timestamp_local(_unix_seconds: i64) -> String {
    String::new()
}

/// Toggles the user's annual_installments cancellation. `cancel=true` requests
/// cancellation at the next 12-month commitment boundary; `cancel=false`
/// resumes auto-renewal. The wasm/non-wasm split mirrors `launch_billing_portal`
/// so the rsx! body stays free of `cfg` blocks.
#[cfg(target_arch = "wasm32")]
fn launch_annual_installments_toggle(
    cancel: bool,
    mut status: Signal<AnnualInstallmentStatus>,
    mut loading: Signal<bool>,
    mut error: Signal<Option<String>>,
) {
    loading.set(true);
    error.set(None);
    spawn_local(async move {
        let result = if cancel {
            cancel_annual_installments_request().await
        } else {
            resume_annual_installments_request().await
        };
        match result {
            Ok(next) => status.set(next),
            Err(err) => error.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_annual_installments_toggle(
    _cancel: bool,
    _status: Signal<AnnualInstallmentStatus>,
    mut loading: Signal<bool>,
    mut error: Signal<Option<String>>,
) {
    loading.set(false);
    error.set(Some(
        "Cancellation is only available in the web build.".to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn apply_profile_update(
    next: CurrentUserResponse,
    mut profile: Signal<ProfileState>,
    mut totp_setup: Signal<TotpSetupState>,
) {
    if !next.totp_setup_pending {
        totp_setup.set(TotpSetupState::default());
    }
    profile.set(ProfileState {
        username: next.username,
        email: next.email,
        confirmed: next.confirmed,
        email_verified: next.email_verified,
        two_factor_enabled: next.two_factor_enabled,
        email_two_factor_enabled: next.email_two_factor_enabled,
        totp_enabled: next.totp_enabled,
        totp_setup_pending: next.totp_setup_pending,
        admin_mfa_required: next.admin_mfa_required,
        tier: next.tier,
    });
}

#[cfg(target_arch = "wasm32")]
fn launch_email_two_factor_update(
    language: Language,
    enabled: bool,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    mut profile: Signal<ProfileState>,
    totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(true);
    checkout_status.set(Some(if enabled {
        t(language, "security.status.enabling_email_mfa").to_string()
    } else {
        t(language, "security.status.disabling_email_mfa").to_string()
    }));
    spawn_local(async move {
        match update_email_two_factor_enabled(enabled).await {
            Ok(next) => {
                apply_profile_update(next, profile, totp_setup);
                checkout_status.set(Some(if enabled {
                    t(language, "security.status.email_mfa_enabled").to_string()
                } else {
                    t(language, "security.status.email_mfa_disabled").to_string()
                }));
            }
            Err(err) => checkout_status.set(Some(err)),
        }
        security_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_email_two_factor_update(
    language: Language,
    _enabled: bool,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    _profile: Signal<ProfileState>,
    _totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(false);
    checkout_status.set(Some(
        t(language, "security.status.web_only_2fa").to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn launch_begin_totp_setup(
    language: Language,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    mut totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(true);
    checkout_status.set(Some(t(language, "security.status.preparing_totp").to_string()));
    spawn_local(async move {
        match begin_totp_setup().await {
            Ok(next) => {
                totp_setup.set(TotpSetupState {
                    secret: next.secret,
                    otpauth_url: next.otpauth_url,
                    verification_code: String::new(),
                });
                checkout_status.set(Some(
                    t(language, "security.status.totp_setup_created").to_string(),
                ));
            }
            Err(err) => checkout_status.set(Some(err)),
        }
        security_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_begin_totp_setup(
    language: Language,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    _totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(false);
    checkout_status.set(Some(
        t(language, "security.status.web_only_totp").to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn launch_verify_totp_setup(
    language: Language,
    code: String,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    profile: Signal<ProfileState>,
    totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(true);
    checkout_status.set(Some(t(language, "security.status.verifying_totp").to_string()));
    spawn_local(async move {
        match verify_totp_setup(&code).await {
            Ok(next) => {
                apply_profile_update(next, profile, totp_setup);
                checkout_status.set(Some(t(language, "security.status.totp_enabled").to_string()));
            }
            Err(err) => checkout_status.set(Some(err)),
        }
        security_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_verify_totp_setup(
    language: Language,
    _code: String,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    _profile: Signal<ProfileState>,
    _totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(false);
    checkout_status.set(Some(
        t(language, "security.status.web_only_totp").to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn launch_disable_totp(
    language: Language,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    profile: Signal<ProfileState>,
    totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(true);
    checkout_status.set(Some(t(language, "security.status.disabling_totp").to_string()));
    spawn_local(async move {
        match disable_totp().await {
            Ok(next) => {
                apply_profile_update(next, profile, totp_setup);
                checkout_status.set(Some(t(language, "security.status.totp_disabled").to_string()));
            }
            Err(err) => checkout_status.set(Some(err)),
        }
        security_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_disable_totp(
    language: Language,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    _profile: Signal<ProfileState>,
    _totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(false);
    checkout_status.set(Some(
        t(language, "security.status.web_only_totp").to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn launch_account_export(
    mut export_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
) {
    export_loading.set(true);
    checkout_status.set(Some("Preparing account export...".to_string()));
    spawn_local(async move {
        let result = download_account_export().await;
        match result {
            Ok(()) => checkout_status.set(Some("Account export downloaded.".to_string())),
            Err(err) => checkout_status.set(Some(err)),
        }
        export_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_account_export(
    mut export_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
) {
    export_loading.set(false);
    checkout_status.set(Some(
        "Account export is only available in the web build.".to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn launch_account_delete(
    language: Language,
    mut delete_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
) {
    let confirmed = web_sys::window()
        .and_then(|window| {
            window
                .confirm_with_message(
                    "Delete your account permanently? This also removes your stored bot records.",
                )
                .ok()
        })
        .unwrap_or(false);
    if !confirmed {
        checkout_status.set(Some("Account deletion canceled.".to_string()));
        return;
    }
    delete_loading.set(true);
    checkout_status.set(Some("Deleting account...".to_string()));
    spawn_local(async move {
        let result = delete_current_account(language).await;
        if let Err(err) = result {
            checkout_status.set(Some(err));
        }
        delete_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_account_delete(
    _language: Language,
    mut delete_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
) {
    delete_loading.set(false);
    checkout_status.set(Some(
        "Account deletion is only available in the web build.".to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
async fn download_account_export() -> Result<(), String> {
    use wasm_bindgen::JsCast;

    let bytes = rest_request_bytes("GET", "/api/users/me/export", None).await?;
    let array = js_sys::Uint8Array::from(bytes.as_slice());
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts)
        .map_err(|_| "Failed to prepare export file".to_string())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "Failed to prepare export download".to_string())?;
    let window = web_sys::window().ok_or("No window".to_string())?;
    let document = window.document().ok_or("No document".to_string())?;
    let anchor = document
        .create_element("a")
        .map_err(|_| "Failed to create download element".to_string())?;
    anchor
        .set_attribute("href", &url)
        .map_err(|_| "Failed to create download link".to_string())?;
    anchor
        .set_attribute("download", "epochalquant-account-export.json")
        .map_err(|_| "Failed to name export file".to_string())?;
    let body = document.body().ok_or("No document body".to_string())?;
    body.append_child(&anchor)
        .map_err(|_| "Failed to attach download link".to_string())?;
    let anchor: web_sys::HtmlElement = anchor
        .dyn_into()
        .map_err(|_| "Failed to cast download link".to_string())?;
    anchor.click();
    let _ = body.remove_child(&anchor);
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn delete_current_account(language: Language) -> Result<(), String> {
    let _ = rest_text("DELETE", "/api/users/me", None).await?;
    navigate_to_internal_path(&format!("/{}/login", language.as_path()))?;
    Ok(())
}

fn event_checked(evt: &Event<FormData>) -> bool {
    evt.checked()
}

fn parse_optional_threshold(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        trimmed
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && *value >= 0.0)
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_notification_preferences() -> Result<NotificationPreferencesResponse, String> {
    grpc_json("GET", "/api/notifications/preferences", None)
        .await
        .map_err(|_| "Failed to fetch notification preferences".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_notification_preferences() -> Result<NotificationPreferencesResponse, String> {
    Ok(NotificationPreferencesResponse {
        email_enabled: true,
        telegram_enabled: false,
        telegram_chat_id: None,
        discord_enabled: false,
        discord_webhook_url: None,
        trial_notifications: true,
        upgrade_notifications: true,
        incident_notifications: true,
        support_notifications: true,
        bot_alert_notifications: true,
        pnl_gain_threshold_pct: None,
        pnl_loss_threshold_pct: None,
    })
}

#[cfg(target_arch = "wasm32")]
async fn save_notification_preferences(
    payload: &NotificationPreferencesResponse,
) -> Result<NotificationPreferencesResponse, String> {
    grpc_json(
        "PUT",
        "/api/notifications/preferences",
        Some(
            serde_json::to_string(payload)
                .map_err(|_| "Failed to encode notification preferences".to_string())?,
        ),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn save_notification_preferences(
    _payload: &NotificationPreferencesResponse,
) -> Result<NotificationPreferencesResponse, String> {
    Err("Notification settings are only available in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn send_notification_test() -> Result<(), String> {
    let body = serde_json::json!({
        "title": "EpochalQuant notification test",
        "message": "This test verifies your current notification channels.",
    });
    let _: serde_json::Value =
        grpc_json("POST", "/api/notifications/test", Some(body.to_string())).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_notification_test() -> Result<(), String> {
    Err("Notification testing is only available in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_notification_incidents() -> Result<Vec<IncidentSummary>, String> {
    let items: Vec<IncidentResponse> =
        grpc_json("GET", "/api/notifications/incidents", None).await?;
    Ok(items
        .into_iter()
        .map(|item| IncidentSummary {
            title: item.title,
            message: item.message,
            severity: item.severity,
            status: item.status,
            created_at: item.created_at,
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_notification_incidents() -> Result<Vec<IncidentSummary>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
fn launch_notification_preferences_save(
    mut settings: Signal<NotificationSettingsState>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(true);
    status.set(Some("Saving notification settings...".to_string()));
    let payload = settings.read().clone().to_request();
    spawn_local(async move {
        match save_notification_preferences(&payload).await {
            Ok(saved) => {
                settings.set(NotificationSettingsState::from(saved));
                status.set(Some("Notification settings saved.".to_string()));
            }
            Err(err) => status.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_notification_preferences_save(
    _settings: Signal<NotificationSettingsState>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(false);
    status.set(Some(
        "Notification settings are only available in the web build.".to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn launch_notification_test(mut loading: Signal<bool>, mut status: Signal<Option<String>>) {
    loading.set(true);
    status.set(Some("Sending test notification...".to_string()));
    spawn_local(async move {
        match send_notification_test().await {
            Ok(()) => status.set(Some("Test notification sent.".to_string())),
            Err(err) => status.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_notification_test(mut loading: Signal<bool>, mut status: Signal<Option<String>>) {
    loading.set(false);
    status.set(Some(
        "Notification testing is only available in the web build.".to_string(),
    ));
}

fn initial_profile_tab() -> String {
    query_param("tab")
        .filter(|value| matches!(value.as_str(), "account" | "upgrade"))
        .unwrap_or_else(|| "account".to_string())
}

fn select_card_style(active: bool) -> String {
    format!(
        "text-align: left; padding: 0.85rem 1rem; border-radius: 16px; border: 1.5px solid {}; background: {}; color: var(--text-light); cursor: pointer; transition: transform 0.15s ease, box-shadow 0.15s ease; display: block; width: 100%; {}",
        if active { "rgba(0,182,133,0.7)" } else { "rgba(255,255,255,0.08)" },
        if active { "linear-gradient(160deg, rgba(0,182,133,0.16), rgba(13,16,22,0.86))" } else { "rgba(13,16,22,0.86)" },
        if active { "box-shadow: 0 0 0 3px rgba(0,182,133,0.25);" } else { "" },
    )
}

fn tier_label(tier: i32) -> &'static str {
    match tier {
        1 => "Basic",
        2 => "Pro",
        3 => "Advanced",
        4 => "VIP",
        5 => "Fund",
        6 => "Enterprise",
        _ => "Starter",
    }
}

#[cfg(target_arch = "wasm32")]
fn json_to_i64(value: &serde_json::Value) -> Option<i64> {
    match value {
        serde_json::Value::Number(number) => number.as_i64(),
        serde_json::Value::String(text) => text.parse::<i64>().ok(),
        _ => None,
    }
}

fn upgrade_plans() -> Vec<UpgradePlan> {
    vec![
        UpgradePlan {
            id: "basic",
            name: "Basic",
            monthly_price: "$27.70/mo",
            summary: "Three bots, more backtests, and a stronger starter operating range. Monthly trading volume: $10,000.",
            tier_value: 1,
            featured: false,
        },
        UpgradePlan {
            id: "pro",
            name: "Pro",
            monthly_price: "$77.70/mo",
            summary: "The most balanced plan for active users. More bots, more simulations, and better execution depth. Monthly trading volume: $35,000.",
            tier_value: 2,
            featured: true,
        },
        UpgradePlan {
            id: "advanced",
            name: "Advanced",
            monthly_price: "$147.70/mo",
            summary: "Higher throughput, stronger research limits, and better support posture. Monthly trading volume: $100,000.",
            tier_value: 3,
            featured: false,
        },
        UpgradePlan {
            id: "vip",
            name: "VIP",
            monthly_price: "$277.70/mo",
            summary: "Large-scale retail access with premium limits and expanded operational headroom. Monthly trading volume: $350,000.",
            tier_value: 4,
            featured: false,
        },
        UpgradePlan {
            id: "fund",
            name: "Fund",
            monthly_price: "$477.70/mo",
            summary: "Fund-level trading capacity with highest allowance and support. Monthly trading volume: $800,000.",
            tier_value: 5,
            featured: false,
        },
        UpgradePlan {
            id: "enterprise",
            name: "Enterprise",
            monthly_price: "Custom",
            summary: "Custom infrastructure, negotiated billing, and sales-assisted onboarding. Monthly trading volume: Unlimited.",
            tier_value: 6,
            featured: false,
        },
    ]
}

fn display_upgrade_price(
    plan: UpgradePlan,
    billing_period: &str,
    pricing_region: DisplayPricingRegion,
) -> String {
    match (plan.id, billing_period, pricing_region) {
        ("basic", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 996,54/ano".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(996.54 / 12.0, pricing_region)
            )
        }
        ("pro", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 2.526,54/ano".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(2526.54 / 12.0, pricing_region)
            )
        }
        ("advanced", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 5.076,54/ano".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(5076.54 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 8.646,54/ano".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(8646.54 / 12.0, pricing_region)
            )
        }
        ("fund", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 15.276,54/ano".to_string(),
        ("fund", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(15276.54 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 4,049.40/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!(
                "{}/mo",
                format_region_amount(4049.40 / 12.0, pricing_region)
            )
        }
        ("pro", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 10,169.40/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!(
                "{}/mo",
                format_region_amount(10169.40 / 12.0, pricing_region)
            )
        }
        ("advanced", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 20,369.40/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!(
                "{}/mo",
                format_region_amount(20369.40 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 35,669.40/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!(
                "{}/mo",
                format_region_amount(35669.40 / 12.0, pricing_region)
            )
        }
        ("fund", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 61,169.40/yr".to_string(),
        ("fund", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!(
                "{}/mo",
                format_region_amount(61169.40 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::ColombiaCop) => "COP$ 996.540/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(996540.0 / 12.0, pricing_region)
            )
        }
        ("pro", "annual", DisplayPricingRegion::ColombiaCop) => "COP$ 2.526.540/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(2526540.0 / 12.0, pricing_region)
            )
        }
        ("advanced", "annual", DisplayPricingRegion::ColombiaCop) => {
            "COP$ 5.076.540/yr".to_string()
        }
        ("advanced", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(5076540.0 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::ColombiaCop) => "COP$ 8.646.540/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(8646540.0 / 12.0, pricing_region)
            )
        }
        ("fund", "annual", DisplayPricingRegion::ColombiaCop) => "COP$ 15.276.540/yr".to_string(),
        ("fund", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(15276540.0 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 193.769/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(193769.0 / 12.0, pricing_region)
            )
        }
        ("pro", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 489.569/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(489569.0 / 12.0, pricing_region)
            )
        }
        ("advanced", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 989.369/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(989369.0 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 1.682.969/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(1682969.0 / 12.0, pricing_region)
            )
        }
        ("fund", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 2.957.969/yr".to_string(),
        ("fund", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(2957969.0 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 180.54/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!("{}/mo", format_region_amount(180.54 / 12.0, pricing_region))
        }
        ("pro", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 486.54/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!("{}/mo", format_region_amount(486.54 / 12.0, pricing_region))
        }
        ("advanced", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 996.54/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!("{}/mo", format_region_amount(996.54 / 12.0, pricing_region))
        }
        ("vip", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 1,710.54/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!(
                "{}/mo",
                format_region_amount(1710.54 / 12.0, pricing_region)
            )
        }
        ("fund", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 2,934.54/yr".to_string(),
        ("fund", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!(
                "{}/mo",
                format_region_amount(2934.54 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::GlobalUsd) => "$282.54/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::GlobalUsd) => {
            "$23.08/mo".to_string()
        }
        ("pro", "annual", DisplayPricingRegion::GlobalUsd) => "$792.54/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::GlobalUsd) => "$64.75/mo".to_string(),
        ("advanced", "annual", DisplayPricingRegion::GlobalUsd) => "$1,506.54/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::GlobalUsd) => {
            "$123.08/mo".to_string()
        }
        ("vip", "annual", DisplayPricingRegion::GlobalUsd) => "$2,832.54/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::GlobalUsd) => "$231.42/mo".to_string(),
        ("fund", "annual", DisplayPricingRegion::GlobalUsd) => "$4,872.54/yr".to_string(),
        ("fund", "annual_installments", DisplayPricingRegion::GlobalUsd) => {
            "$398.08/mo".to_string()
        }
        _ => plan.monthly_price.to_string(),
    }
}

#[cfg(target_arch = "wasm32")]
fn query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let location = window.location();
    let search = location.search().ok()?;
    let trimmed = search.trim_start_matches('?');
    for pair in trimmed.split('&') {
        let mut parts = pair.splitn(2, '=');
        if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
            if key == name && !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn query_param(_name: &str) -> Option<String> {
    None
}
