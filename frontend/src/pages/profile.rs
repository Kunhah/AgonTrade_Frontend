#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;
use serde::{Deserialize, Serialize};

use crate::app::Route;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, profile_seo};
use crate::utils::usage::UsageSnapshot;

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_request_bytes, rest_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::{navigate_to_checkout_url, navigate_to_internal_path};
#[cfg(target_arch = "wasm32")]
use crate::utils::usage::parse_usage_snapshot;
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
    PeruPen,
    ArgentinaUsd,
    CanadaCad,
    EurozoneEur,
    AustraliaAud,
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
        DisplayPricingRegion::PeruPen => {
            let cents = (amount * 100.0).round() as i64;
            format!("S/ {}", format_minor_units(cents, ',', '.', 2))
        }
        DisplayPricingRegion::ArgentinaUsd => {
            let cents = (amount * 100.0).round() as i64;
            format!("US$ {}", format_minor_units(cents, ',', '.', 2))
        }
        DisplayPricingRegion::CanadaCad => {
            let cents = (amount * 100.0).round() as i64;
            format!("CA$ {}", format_minor_units(cents, ',', '.', 2))
        }
        DisplayPricingRegion::EurozoneEur => {
            let cents = (amount * 100.0).round() as i64;
            format!("€{}", format_minor_units(cents, '.', ',', 2))
        }
        DisplayPricingRegion::AustraliaAud => {
            let cents = (amount * 100.0).round() as i64;
            format!("A$ {}", format_minor_units(cents, ',', '.', 2))
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn locale_country(locale: &str) -> &str {
    locale.rsplit(|c| c == '-' || c == '_').next().unwrap_or("")
}

#[cfg(target_arch = "wasm32")]
fn is_eurozone_country(code: &str) -> bool {
    // Eurozone (EU members using EUR) + Andorra, Monaco, San Marino,
    // Vatican, Montenegro, Kosovo (de facto EUR). Mirrors the backend
    // region_from_country_code in stripe_payment.rs.
    matches!(
        code,
        "at" | "be"
            | "hr"
            | "cy"
            | "ee"
            | "fi"
            | "fr"
            | "de"
            | "gr"
            | "ie"
            | "it"
            | "lv"
            | "lt"
            | "lu"
            | "mt"
            | "nl"
            | "pt"
            | "sk"
            | "si"
            | "es"
            | "ad"
            | "mc"
            | "sm"
            | "va"
            | "me"
            | "xk"
    )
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
    } else if locale.contains("es-pe")
        || locale.ends_with("-pe")
        || locale.ends_with("_pe")
        || timezone == "America/Lima"
    {
        DisplayPricingRegion::PeruPen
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
    } else if locale.ends_with("-ca")
        || locale.ends_with("_ca")
        || matches!(
            timezone.as_str(),
            "America/Toronto"
                | "America/Montreal"
                | "America/Vancouver"
                | "America/Edmonton"
                | "America/Winnipeg"
                | "America/Halifax"
                | "America/St_Johns"
                | "America/Regina"
                | "America/Whitehorse"
                | "America/Yellowknife"
                | "America/Iqaluit"
                | "America/Moncton"
                | "America/Goose_Bay"
                | "America/Glace_Bay"
                | "America/Thunder_Bay"
                | "America/Atikokan"
                | "America/Dawson"
                | "America/Dawson_Creek"
                | "America/Fort_Nelson"
                | "America/Creston"
                | "America/Blanc-Sablon"
                | "America/Swift_Current"
                | "America/Cambridge_Bay"
                | "America/Inuvik"
        )
    {
        DisplayPricingRegion::CanadaCad
    } else if locale.ends_with("-au")
        || locale.ends_with("_au")
        || matches!(
            timezone.as_str(),
            "Australia/Sydney"
                | "Australia/Melbourne"
                | "Australia/Brisbane"
                | "Australia/Perth"
                | "Australia/Adelaide"
                | "Australia/Hobart"
                | "Australia/Darwin"
                | "Australia/Currie"
                | "Australia/Broken_Hill"
                | "Australia/Lindeman"
                | "Australia/Lord_Howe"
                | "Australia/Eucla"
        )
    {
        DisplayPricingRegion::AustraliaAud
    } else if is_eurozone_country(locale_country(&locale))
        || matches!(
            timezone.as_str(),
            "Europe/Berlin"
                | "Europe/Paris"
                | "Europe/Madrid"
                | "Europe/Rome"
                | "Europe/Amsterdam"
                | "Europe/Brussels"
                | "Europe/Vienna"
                | "Europe/Lisbon"
                | "Europe/Dublin"
                | "Europe/Helsinki"
                | "Europe/Athens"
                | "Europe/Bratislava"
                | "Europe/Ljubljana"
                | "Europe/Tallinn"
                | "Europe/Riga"
                | "Europe/Vilnius"
                | "Europe/Luxembourg"
                | "Europe/Malta"
                | "Europe/Andorra"
                | "Europe/Monaco"
                | "Europe/Podgorica"
                | "Atlantic/Madeira"
                | "Atlantic/Azores"
                | "Atlantic/Canary"
        )
    {
        DisplayPricingRegion::EurozoneEur
    } else {
        DisplayPricingRegion::GlobalUsd
    }
}

fn profile_text(lang: Language, key: &'static str) -> &'static str {
    let full = match key {
        "title" => "profile.title",
        "subtitle" => "profile.subtitle",
        "sign_in_view" => "profile.sign_in_view",
        "sign_in" => "profile.sign_in",
        "loading" => "profile.loading",
        "tab.account" => "profile.tab.account",
        "tab.brokers" => "profile.tab.brokers",
        "tab.upgrade" => "profile.tab.upgrade",
        "username" => "profile.username",
        "email" => "profile.email",
        "email_status" => "profile.email_status",
        "verified" => "profile.verified",
        "unverified" => "profile.unverified",
        "current_plan" => "profile.current_plan",
        "two_factor" => "profile.two_factor",
        "enabled" => "profile.enabled",
        "disabled" => "profile.disabled",
        "security.title" => "profile.section.security.title",
        "security.body" => "profile.section.security.body",
        "security.email_verification" => "security.email_verification",
        "security.pending" => "security.pending",
        "security.two_factor" => "security.two_factor",
        "security.saving" => "security.saving",
        "upgrade.title" => "profile.upgrade.title",
        "upgrade.body" => "profile.upgrade.body",
        _ => key,
    };
    t(lang, full)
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
    bot_lifecycle_notifications: bool,
    drawdown_notifications: bool,
    price_alert_notifications: bool,
    pnl_gain_threshold_pct: String,
    pnl_loss_threshold_pct: String,
    drawdown_threshold_pct: String,
    report_frequency: String,
    market_alerts_enabled: bool,
    market_report_frequency: String,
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
            bot_lifecycle_notifications: true,
            drawdown_notifications: true,
            price_alert_notifications: true,
            pnl_gain_threshold_pct: String::new(),
            pnl_loss_threshold_pct: String::new(),
            drawdown_threshold_pct: String::new(),
            report_frequency: "off".to_string(),
            market_alerts_enabled: false,
            market_report_frequency: "off".to_string(),
        }
    }
}

// Usage snapshot parsing/formatting is shared with the Dashboard's "Plan usage" panel —
// see `crate::utils::usage`. It used to be duplicated here with a shorter key list, which
// is how several enforced limits ended up invisible on both screens.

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
    let mut price_alerts = use_signal(Vec::<PriceAlertRow>::new);
    let mut price_alert_form = use_signal(PriceAlertFormState::default);
    let price_alert_status = use_signal(|| Option::<String>::None);
    let incidents = use_signal(Vec::<IncidentSummary>::new);
    let broker_options = use_signal(Vec::<BrokerOption>::new);
    let credentials = use_signal(Vec::<CredentialRow>::new);
    let mut broker_form = use_signal(BrokerFormState::default);
    let mut rotate_form = use_signal(RotateFormState::default);
    let broker_status = use_signal(|| Option::<String>::None);
    let broker_loading = use_signal(|| false);
    let credentials_loading = use_signal(|| false);
    let current_pricing_region = *pricing_region.read();
    let mut plans = upgrade_plans();
    if matches!(current_pricing_region, DisplayPricingRegion::BrazilBrl) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "R$ 39,70/mês",
                "pro" => plan.monthly_price = "R$ 94,70/mês",
                "advanced" => plan.monthly_price = "R$ 189,70/mês",
                "vip" => plan.monthly_price = "R$ 269,70/mês",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::MexicoMxn) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "MX$ 169/mo",
                "pro" => plan.monthly_price = "MX$ 389/mo",
                "advanced" => plan.monthly_price = "MX$ 779/mo",
                "vip" => plan.monthly_price = "MX$ 1,109/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ColombiaCop) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "COP$ 27.900/mo",
                "pro" => plan.monthly_price = "COP$ 63.900/mo",
                "advanced" => plan.monthly_price = "COP$ 128.900/mo",
                "vip" => plan.monthly_price = "COP$ 183.900/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ChileClp) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "CLP$ 8.990/mo",
                "pro" => plan.monthly_price = "CLP$ 21.490/mo",
                "advanced" => plan.monthly_price = "CLP$ 42.990/mo",
                "vip" => plan.monthly_price = "CLP$ 61.490/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::PeruPen) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "S/ 27.70/mo",
                "pro" => plan.monthly_price = "S/ 64.70/mo",
                "advanced" => plan.monthly_price = "S/ 129.70/mo",
                "vip" => plan.monthly_price = "S/ 189.70/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ArgentinaUsd) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "US$ 6.70/mo",
                "pro" => plan.monthly_price = "US$ 15.70/mo",
                "advanced" => plan.monthly_price = "US$ 31.70/mo",
                "vip" => plan.monthly_price = "US$ 44.70/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::CanadaCad) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "CA$ 19.70/mo",
                "pro" => plan.monthly_price = "CA$ 47.70/mo",
                "advanced" => plan.monthly_price = "CA$ 94.70/mo",
                "vip" => plan.monthly_price = "CA$ 136.70/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::EurozoneEur) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "€13,70/mo",
                "pro" => plan.monthly_price = "€31,70/mo",
                "advanced" => plan.monthly_price = "€63,70/mo",
                "vip" => plan.monthly_price = "€91,70/mo",
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::AustraliaAud) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => plan.monthly_price = "A$ 21.70/mo",
                "pro" => plan.monthly_price = "A$ 49.70/mo",
                "advanced" => plan.monthly_price = "A$ 99.70/mo",
                "vip" => plan.monthly_price = "A$ 143.70/mo",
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
                            if let Ok(snapshot) = fetch_tier_usage(language).await {
                                usage_snapshot.set(snapshot);
                            }
                            if let Ok(settings) = fetch_notification_preferences().await {
                                notification_settings
                                    .set(NotificationSettingsState::from(settings));
                            }
                            if let Ok(items) = fetch_notification_incidents().await {
                                incidents.set(items);
                            }
                            if let Ok(items) = fetch_price_alerts().await {
                                price_alerts.set(items);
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

        use_effect({
            to_owned![broker_options, credentials, credentials_loading];
            move || {
                spawn_local(async move {
                    if let Ok(list) = fetch_broker_list().await {
                        broker_options.set(list);
                    }
                    credentials_loading.set(true);
                    if let Ok(items) = fetch_broker_credentials().await {
                        credentials.set(items);
                    }
                    credentials_loading.set(false);
                });
            }
        });
    }

    rsx! {
        div { class: "dashboard-page",
            // The `main` landmark is owned by AppShell (app.rs), which renders it once
            // around the router Outlet and uses it as the skip-link target. A second
            // `main` here would nest the element (invalid HTML) and give the document
            // two `main` landmarks. This keeps the layout, drops the duplicate role.
            div { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    div { class: "card", style: "margin-bottom: 1.5rem; padding: 1.4rem 1.6rem; border: 1px solid rgba(0, 178, 252, 0.154); background: linear-gradient(135deg, rgba(0, 178, 252, 0.07) 0%, rgba(13,16,22,0.92) 60%); border-radius: 22px;",
                        if !*is_authed.read() {
                            div { style: "display: flex; flex-direction: column; gap: 0.85rem;",
                                h3 { style: "margin: 0; color: var(--text-light);", { t(language, "profile.title") } }
                                p { style: "margin: 0; color: var(--text-muted);", { t(language, "profile.sign_in_view") } }
                                Link { class: "btn btn-primary-custom", to: Route::LoginRoute { lang: language }, style: "align-self: flex-start;", { t(language, "profile.sign_in") } }
                            }
                        } else if *loading.read() {
                            div { class: "loading", { t(language, "profile.loading") } }
                        } else if let Some(msg) = error.read().clone() {
                            div { class: "alert alert-danger", style: "margin-top: 0.75rem;", "{msg}" }
                        } else {
                            {
                                let username = profile.read().username.clone();
                                let email = profile.read().email.clone();
                                let initials: String = username
                                    .split_whitespace()
                                    .filter_map(|w| w.chars().next())
                                    .take(2)
                                    .collect::<String>()
                                    .to_uppercase();
                                let initials = if initials.is_empty() {
                                    username
                                        .chars()
                                        .next()
                                        .map(|c| c.to_uppercase().to_string())
                                        .unwrap_or_else(|| "U".to_string())
                                } else {
                                    initials
                                };
                                let tier_value = profile.read().tier;
                                let tier_str = tier_label(tier_value);
                                let email_ok = profile.read().email_verified || profile.read().confirmed;
                                let totp_on = profile.read().totp_enabled;
                                let email_2fa_on = profile.read().email_two_factor_enabled;
                                rsx! {
                                    div { style: "display: flex; flex-wrap: wrap; align-items: center; gap: 1.1rem;",
                                        div {
                                            style: "width: 4.2rem; height: 4.2rem; border-radius: 22px; background: linear-gradient(135deg, rgba(0, 178, 252, 0.85), rgba(0,124,90,0.65)); display: inline-flex; align-items: center; justify-content: center; color: #04140f; font-weight: 800; font-size: 1.6rem; letter-spacing: 0.04em; border: 1px solid rgba(0, 178, 252, 0.315); box-shadow: 0 12px 30px rgba(0, 178, 252, 0.126);",
                                            "{initials}"
                                        }
                                        div { style: "flex: 1 1 240px; display: grid; gap: 0.2rem;",
                                            div { style: "color: var(--text-muted); font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.08em;", { t(language, "profile.title") } }
                                            div { style: "color: var(--text-light); font-size: 1.45rem; font-weight: 800; line-height: 1.1;", "{username}" }
                                            div { style: "color: var(--text-muted); font-size: 0.92rem;", "{email}" }
                                        }
                                        div { style: "display: flex; flex-wrap: wrap; gap: 0.45rem; align-items: center;",
                                            span {
                                                style: "display: inline-flex; align-items: center; gap: 0.35rem; padding: 0.35rem 0.75rem; border-radius: 999px; background: rgba(0, 178, 252, 0.105); border: 1px solid rgba(0, 178, 252, 0.245); color: var(--accent-brand); font-weight: 700; font-size: 0.82rem;",
                                                span { style: "width: 0.5rem; height: 0.5rem; border-radius: 999px; background: var(--accent-brand);" }
                                                "{tier_str}"
                                            }
                                            span {
                                                style: format!(
                                                    "padding: 0.32rem 0.7rem; border-radius: 999px; font-size: 0.78rem; font-weight: 700; border: 1px solid {}; background: {}; color: {};",
                                                    if email_ok { "rgba(0, 178, 252, 0.224)" } else { "rgba(241,178,80,0.45)" },
                                                    if email_ok { "rgba(0, 178, 252, 0.084)" } else { "rgba(58,38,8,0.55)" },
                                                    if email_ok { "var(--accent-brand)" } else { "#f1b250" },
                                                ),
                                                { if email_ok { t(language, "profile.verified") } else { t(language, "profile.unverified") } }
                                            }
                                            span {
                                                style: format!(
                                                    "padding: 0.32rem 0.7rem; border-radius: 999px; font-size: 0.78rem; font-weight: 700; border: 1px solid {}; background: {}; color: {};",
                                                    if totp_on || email_2fa_on { "rgba(0, 178, 252, 0.224)" } else { "rgba(248,113,113,0.45)" },
                                                    if totp_on || email_2fa_on { "rgba(0, 178, 252, 0.084)" } else { "rgba(64,12,12,0.55)" },
                                                    if totp_on || email_2fa_on { "var(--accent-brand)" } else { "#fecaca" },
                                                ),
                                                "2FA · "
                                                { if totp_on || email_2fa_on { t(language, "profile.enabled") } else { t(language, "profile.disabled") } }
                                            }
                                        }
                                    }
                                    p { style: "margin: 1rem 0 0; color: var(--text-muted); font-size: 0.92rem;", { t(language, "profile.subtitle") } }
                                }
                            }
                        }
                    }
                    if *is_authed.read() && !*loading.read() && error.read().is_none() {
                            div { class: "profile-tabs", role: "tablist",
                                button {
                                    class: if *active_tab.read() == "account" { "profile-tab active" } else { "profile-tab" },
                                    role: "tab",
                                    "aria-selected": (*active_tab.read() == "account").to_string(),
                                    onclick: move |_| active_tab.set("account".to_string()),
                                    { t(language, "profile.tab.account") }
                                }
                                button {
                                    class: if *active_tab.read() == "brokers" { "profile-tab active" } else { "profile-tab" },
                                    role: "tab",
                                    "aria-selected": (*active_tab.read() == "brokers").to_string(),
                                    onclick: move |_| active_tab.set("brokers".to_string()),
                                    { t(language, "profile.tab.brokers") }
                                }
                                // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                // button {
                                    // class: if *active_tab.read() == "upgrade" { "profile-tab active" } else { "profile-tab" },
                                    // role: "tab",
                                    // "aria-selected": (*active_tab.read() == "upgrade").to_string(),
                                    // onclick: move |_| active_tab.set("upgrade".to_string()),
                                    // { t(language, "profile.tab.upgrade") }
                                // }
                            }
                    }
                    div { class: "card", style: "margin-bottom: 1.5rem; border: 1px solid rgba(255,255,255,0.06); background: rgba(13,16,22,0.55); border-radius: 20px;",
                        if !*is_authed.read() || *loading.read() || error.read().is_some() {
                            div { style: "display: none;" }
                        } else {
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
                                        class: "card profile-section",
                                        h4 { class: "profile-section-title", { profile_text(language, "security.title") } }
                                        p { class: "profile-section-body", { profile_text(language, "security.body") } }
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
                                                div { style: "color: var(--text-light); font-weight: 700; margin-top: 0.2rem;", { t(language, "security.email_mfa.required") } }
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
                                                style: "margin: 0 0 0.9rem; padding: 0.85rem 1rem; border-radius: 12px; border: 1px solid rgba(0, 178, 252, 0.28); background: rgba(8, 34, 28, 0.55); color: var(--text-light);",
                                                div { style: "font-weight: 700; margin-bottom: 0.25rem;", { t(language, "security.totp_pending.title") } }
                                                { t(language, "security.totp_pending.body") }
                                            }
                                        } else if profile.read().admin_mfa_required {
                                            div { class: "alert alert-info", style: "margin: 0 0 0.9rem;",
                                                { t(language, "security.admin_full_mfa") }
                                            }
                                        }
                                        div {
                                            style: "margin: 0 0 0.9rem; padding: 0.85rem 1rem; border-radius: 12px; border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.03); color: var(--text-light);",
                                            div { style: "font-weight: 700; margin-bottom: 0.2rem;", { t(language, "security.email_mfa.required") } }
                                            p { style: "margin: 0; color: var(--text-muted); line-height: 1.5;", { t(language, "security.email_mfa.mandatory") } }
                                        }
                                        div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: center;" ,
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
                                            div { style: "margin-top: 1rem; padding: 1rem; border-radius: 14px; border: 1px solid rgba(0, 178, 252, 0.126); background: rgba(8,34,28,0.55);" ,
                                                h5 { style: "margin: 0 0 0.75rem; color: var(--text-light);", { t(language, "security.totp.setup.title") } }
                                                div { style: "margin-bottom: 0.85rem;",
                                                    div { style: "display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.25rem;",
                                                        span { class: "mfa-step-badge", "1" }
                                                        div { style: "color: var(--accent-brand); font-weight: 700; font-size: 0.85rem;", { t(language, "security.totp.setup.step1") } }
                                                    }
                                                    p { style: "margin: 0 0 0.55rem; color: var(--text-muted); line-height: 1.5;", { t(language, "security.totp.setup.step1.body") } }
                                                    div { style: "display: flex; gap: 0.65rem; flex-wrap: wrap; align-items: center; margin-bottom: 0.55rem;" ,
                                                        button {
                                                            class: "btn btn-primary-custom",
                                                            r#type: "button",
                                                            onclick: {
                                                                let mut checkout_status = checkout_status.clone();
                                                                let totp_setup = totp_setup.clone();
                                                                move |_| {
                                                                    let status = match open_totp_setup_link(&totp_setup.read().otpauth_url) {
                                                                        Ok(_) => t(language, "security.status.totp_link_opened").to_string(),
                                                                        Err(err) => err,
                                                                    };
                                                                    checkout_status.set(Some(status));
                                                                }
                                                            },
                                                            { t(language, "security.totp.setup.open_link") }
                                                        }
                                                        button {
                                                            class: "btn btn-outline-custom",
                                                            r#type: "button",
                                                            onclick: {
                                                                let mut checkout_status = checkout_status.clone();
                                                                let totp_setup = totp_setup.clone();
                                                                move |_| {
                                                                    let status = match copy_to_clipboard(&totp_setup.read().secret) {
                                                                        Ok(_) => t(language, "security.status.secret_copied").to_string(),
                                                                        Err(err) => err,
                                                                    };
                                                                    checkout_status.set(Some(status));
                                                                }
                                                            },
                                                            { t(language, "security.totp.setup.copy_secret") }
                                                        }
                                                        button {
                                                            class: "btn btn-outline-custom",
                                                            r#type: "button",
                                                            onclick: {
                                                                let mut checkout_status = checkout_status.clone();
                                                                let totp_setup = totp_setup.clone();
                                                                move |_| {
                                                                    let status = match copy_to_clipboard(&totp_setup.read().otpauth_url) {
                                                                        Ok(_) => t(language, "security.status.totp_link_copied").to_string(),
                                                                        Err(err) => err,
                                                                    };
                                                                    checkout_status.set(Some(status));
                                                                }
                                                            },
                                                            { t(language, "security.totp.setup.copy_uri") }
                                                        }
                                                    }
                                                    p { style: "margin: 0; color: var(--text-muted); font-size: 0.9rem; line-height: 1.5;", { t(language, "security.totp.setup.manual_help") } }
                                                    details {
                                                        style: "margin-top: 0.75rem;",
                                                        summary { style: "cursor: pointer; color: var(--text-light); font-weight: 600;", { t(language, "security.totp.setup.advanced") } }
                                                        div { style: "font-size: 0.78rem; color: var(--text-muted); margin-top: 0.6rem;", { t(language, "security.totp.secret_label") } }
                                                        div { style: "color: var(--text-light); font-weight: 700; word-break: break-all; font-family: monospace;", "{totp_setup.read().secret}" }
                                                        div { style: "font-size: 0.78rem; color: var(--text-muted); margin-top: 0.4rem;", { t(language, "security.totp.uri_label") } }
                                                        div { style: "color: var(--text-muted); font-size: 0.85rem; word-break: break-all; font-family: monospace;", "{totp_setup.read().otpauth_url}" }
                                                    }
                                                }
                                                div {
                                                    div { style: "display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.25rem;",
                                                        span { class: "mfa-step-badge", "2" }
                                                        div { style: "color: var(--accent-brand); font-weight: 700; font-size: 0.85rem;", { t(language, "security.totp.setup.step2") } }
                                                    }
                                                    p { style: "margin: 0 0 0.55rem; color: var(--text-muted); line-height: 1.5;", { t(language, "security.totp.setup.step2.body") } }
                                                    div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end;" ,
                                                        div { style: "flex: 1 1 220px;",
                                                            label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", { t(language, "security.totp.code_label") } }
                                                            input {
                                                                class: "form-control otp-code-input",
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
                                        class: "card profile-section",
                                        h4 { class: "profile-section-title", { t(language, "profile.section.notifications.title") } }
                                        p { class: "profile-section-body", { t(language, "profile.section.notifications.body") } }
                                        if let Some(msg) = notification_status.read().clone() {
                                            div { class: "alert alert-info", style: "margin: 0 0 0.9rem;", "{msg}" }
                                        }
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.8rem; margin-bottom: 0.9rem;" ,
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().email_enabled, onchange: move |evt| notification_settings.with_mut(|s| s.email_enabled = event_checked(&evt)) }
                                                { t(language, "profile.section.notifications.email") }
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().telegram_enabled, onchange: move |evt| notification_settings.with_mut(|s| s.telegram_enabled = event_checked(&evt)) }
                                                { t(language, "profile.section.notifications.telegram") }
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().discord_enabled, onchange: move |evt| notification_settings.with_mut(|s| s.discord_enabled = event_checked(&evt)) }
                                                { t(language, "profile.section.notifications.discord") }
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().trial_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.trial_notifications = event_checked(&evt)) }
                                                { t(language, "profile.section.notifications.trial") }
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().upgrade_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.upgrade_notifications = event_checked(&evt)) }
                                                { t(language, "profile.section.notifications.upgrade") }
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().incident_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.incident_notifications = event_checked(&evt)) }
                                                { t(language, "profile.section.notifications.incident") }
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().support_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.support_notifications = event_checked(&evt)) }
                                                { t(language, "profile.section.notifications.support") }
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().bot_alert_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.bot_alert_notifications = event_checked(&evt)) }
                                                { t(language, "profile.section.notifications.bot_alerts") }
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().bot_lifecycle_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.bot_lifecycle_notifications = event_checked(&evt)) }
                                                "Bot lifecycle (start/stop)"
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().drawdown_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.drawdown_notifications = event_checked(&evt)) }
                                                "Drawdown warnings"
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().price_alert_notifications, onchange: move |evt| notification_settings.with_mut(|s| s.price_alert_notifications = event_checked(&evt)) }
                                                "Price alerts"
                                            }
                                            label { class: "profile-toggle-row",
                                                input { r#type: "checkbox", checked: notification_settings.read().market_alerts_enabled, onchange: move |evt| notification_settings.with_mut(|s| s.market_alerts_enabled = event_checked(&evt)) }
                                                "Market intelligence alerts (free)"
                                            }
                                        }
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.8rem; margin-bottom: 0.9rem;",
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", { t(language, "profile.section.notifications.telegram_chat") } }
                                                input {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().telegram_chat_id}",
                                                    placeholder: t(language, "profile.section.notifications.telegram_placeholder"),
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.telegram_chat_id = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", { t(language, "profile.section.notifications.discord_webhook") } }
                                                input {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().discord_webhook_url}",
                                                    placeholder: t(language, "profile.section.notifications.discord_placeholder"),
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.discord_webhook_url = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", { t(language, "profile.section.notifications.gain_threshold") } }
                                                input {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().pnl_gain_threshold_pct}",
                                                    placeholder: t(language, "profile.section.notifications.gain_placeholder"),
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.pnl_gain_threshold_pct = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", { t(language, "profile.section.notifications.loss_threshold") } }
                                                input {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().pnl_loss_threshold_pct}",
                                                    placeholder: t(language, "profile.section.notifications.loss_placeholder"),
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.pnl_loss_threshold_pct = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Drawdown warning threshold (%)" }
                                                input {
                                                    class: "form-control",
                                                    r#type: "number",
                                                    value: "{notification_settings.read().drawdown_threshold_pct}",
                                                    placeholder: "20",
                                                    oninput: move |evt| notification_settings.with_mut(|s| s.drawdown_threshold_pct = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Scheduled performance report" }
                                                select {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().report_frequency}",
                                                    onchange: move |evt| notification_settings.with_mut(|s| s.report_frequency = evt.value()),
                                                    option { value: "off", "Off" }
                                                    option { value: "daily", "Daily" }
                                                    option { value: "weekly", "Weekly" }
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Market intelligence brief (free)" }
                                                select {
                                                    class: "form-control",
                                                    value: "{notification_settings.read().market_report_frequency}",
                                                    onchange: move |evt| notification_settings.with_mut(|s| s.market_report_frequency = evt.value()),
                                                    option { value: "off", "Off" }
                                                    option { value: "daily", "Daily" }
                                                    option { value: "weekly", "Weekly" }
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
                                                    move |_| launch_notification_preferences_save(language, notification_settings, notification_loading, notification_status)
                                                },
                                                { if *notification_loading.read() { t(language, "profile.section.notifications.saving") } else { t(language, "profile.section.notifications.save") } }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                disabled: *notification_loading.read(),
                                                onclick: {
                                                    let notification_loading = notification_loading.clone();
                                                    let notification_status = notification_status.clone();
                                                    move |_| launch_notification_test(language, notification_loading, notification_status)
                                                },
                                                { t(language, "profile.section.notifications.test") }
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
                                        class: "card profile-section",
                                        h4 { class: "profile-section-title", "Price alerts" }
                                        p { class: "profile-section-body", "Get notified across your enabled channels when a symbol crosses a target price." }
                                        if let Some(msg) = price_alert_status.read().clone() {
                                            div { class: "alert alert-info", style: "margin: 0 0 0.9rem;", "{msg}" }
                                        }
                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 0.6rem; align-items: end; margin-bottom: 0.9rem;",
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Symbol" }
                                                input {
                                                    class: "form-control",
                                                    value: "{price_alert_form.read().symbol}",
                                                    placeholder: "BTCUSDT",
                                                    oninput: move |evt| price_alert_form.with_mut(|f| f.symbol = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Direction" }
                                                select {
                                                    class: "form-control",
                                                    value: "{price_alert_form.read().direction}",
                                                    onchange: move |evt| price_alert_form.with_mut(|f| f.direction = evt.value()),
                                                    option { value: "above", "Rises above" }
                                                    option { value: "below", "Falls below" }
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Target price" }
                                                input {
                                                    class: "form-control",
                                                    r#type: "number",
                                                    value: "{price_alert_form.read().target_price}",
                                                    placeholder: "65000",
                                                    oninput: move |evt| price_alert_form.with_mut(|f| f.target_price = evt.value()),
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Note (optional)" }
                                                input {
                                                    class: "form-control",
                                                    value: "{price_alert_form.read().note}",
                                                    placeholder: "Take profit",
                                                    oninput: move |evt| price_alert_form.with_mut(|f| f.note = evt.value()),
                                                }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                onclick: move |_| launch_price_alert_create(price_alert_form, price_alerts, price_alert_status, price_alert_form),
                                                "Add alert"
                                            }
                                        }
                                        if price_alerts.read().is_empty() {
                                            p { style: "margin: 0; color: var(--text-muted);", "No price alerts yet." }
                                        } else {
                                            div { style: "display: grid; gap: 0.5rem;",
                                                for alert in price_alerts.read().iter().cloned() {
                                                    div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; padding: 0.7rem 0.85rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.02);",
                                                        div {
                                                            div { style: "color: var(--text-light); font-weight: 700;",
                                                                "{alert.symbol} {alert.direction} {alert.target_price}"
                                                                if !alert.active { span { style: "color: var(--text-muted); font-weight: 400;", " · triggered" } }
                                                            }
                                                            if let Some(note) = alert.note.clone().filter(|n| !n.trim().is_empty()) {
                                                                div { style: "color: var(--text-muted); font-size: 0.82rem;", "{note}" }
                                                            }
                                                        }
                                                        button {
                                                            class: "btn btn-outline-custom",
                                                            onclick: {
                                                                let id = alert.id.clone();
                                                                move |_| launch_price_alert_delete(id.clone(), price_alerts, price_alert_status)
                                                            },
                                                            "Remove"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    div {
                                        class: "card profile-section",
                                        h4 { class: "profile-section-title", { t(language, "profile.section.usage.title") } }
                                        p { class: "profile-section-body", { t(language, "profile.section.usage.body") } }
                                        if *usage_loading.read() {
                                            p { style: "margin: 0; color: var(--text-muted);", { t(language, "profile.section.usage.loading") } }
                                        } else {
                                            if !usage_snapshot.read().tier_label.is_empty() {
                                                p { style: "margin: 0 0 0.75rem; color: var(--text-muted);", { t(language, "profile.section.usage.tier_snapshot") } ": {usage_snapshot.read().tier_label}" }
                                            }
                                            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 0.8rem;" ,
                                                for item in usage_snapshot.read().items.iter() {
                                                    div {
                                                        style: "padding: 0.8rem; border-radius: 16px; border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.02);",
                                                        div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em;", "{item.label}" }
                                                        // Remaining leads, because "how much have I got left" is the
                                                        // question this panel exists to answer. The consumed figure
                                                        // stays underneath so the ratio is still legible.
                                                        div {
                                                            style: "font-size: 1.15rem; font-weight: 700; color: var(--text-light); margin-top: 0.25rem;",
                                                            { item.headline(language) }
                                                        }
                                                        if let Some(fraction) = item.fraction_used() {
                                                            div {
                                                                style: "margin-top: 0.4rem; height: 4px; border-radius: 999px; background: rgba(255,255,255,0.08); overflow: hidden;",
                                                                div {
                                                                    style: format!(
                                                                        "height: 100%; width: {:.1}%; border-radius: 999px; background: {};",
                                                                        fraction * 100.0,
                                                                        if fraction >= 0.9 { "#f87171" } else if fraction >= 0.75 { "#fbbf24" } else { "var(--accent-brand)" },
                                                                    ),
                                                                }
                                                            }
                                                            div { style: "margin-top: 0.3rem; font-size: 0.76rem; color: var(--text-muted);", { item.used_line(language) } }
                                                        }
                                                        if let Some(caption) = usage_snapshot.read().reset_caption(language, item) {
                                                            div { style: "margin-top: 0.2rem; font-size: 0.74rem; color: var(--text-muted);", "{caption}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    // Rendered for every tier, not just paid: a
                                    // free user is exactly who the promo is for.
                                    // The panel self-hides when the promo is off.
                                    crate::components::blofin_promo_panel::BlofinPromoPanel { lang: language }
                                    crate::components::login_methods_panel::LoginMethodsPanel { lang: language }
                                    crate::components::developer_api_keys_panel::DeveloperApiKeysPanel { lang: language, paid: profile.read().tier > 0 }
                                    if profile.read().tier > 0 {
                                        div {
                                            class: "card profile-section",
                                            h4 { class: "profile-section-title", { t(language, "profile.section.subscription.title") } }
                                            p { class: "profile-section-body", { t(language, "profile.section.subscription.body") } }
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
                                                        t(language, "profile.section.subscription.opening_portal")
                                                    } else {
                                                        t(language, "profile.section.subscription.manage")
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
                                        class: "card profile-section",
                                        h4 { class: "profile-section-title", { t(language, "profile.section.billing.title") } }
                                        p { class: "profile-section-body", { t(language, "profile.section.billing.body") } }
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
                                                        t(language, "profile.section.subscription.opening_portal")
                                                    } else {
                                                        t(language, "profile.section.billing.open_portal")
                                                    }
                                                }
                                            }
                                        }
                                        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                        // if recent_invoices.read().is_empty() {
                                            // p { style: "margin: 0; color: var(--text-muted);", { t(language, "profile.section.billing.no_invoices") } }
                                        // } else {
                                            // div { style: "display: grid; gap: 0.7rem;" ,
                                                // for invoice in recent_invoices.read().iter() {
                                                    // a {
                                                        // href: format!("/{}/payment/crypto/{}", language.as_path(), invoice.invoice_id),
                                                        // style: "display: block; padding: 0.85rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.02); text-decoration: none;",
                                                        // div { style: "display: flex; justify-content: space-between; gap: 1rem; flex-wrap: wrap;" ,
                                                            // div {
                                                                // div { style: "color: var(--text-light); font-weight: 700;", "{invoice.token_symbol} on {invoice.chain}" }
                                                                // div { style: "color: var(--text-muted); margin-top: 0.2rem;", "{invoice.amount_display}" }
                                                            // }
                                                            // div { style: "color: var(--text-muted); font-size: 0.9rem;", "{invoice.invoice_id}" }
                                                        // }
                                                        // div { style: "color: var(--text-muted); margin-top: 0.45rem; font-size: 0.9rem;", { t(language, "profile.section.billing.recipient") } ": {invoice.recipient}" }
                                                        // div { style: "color: var(--text-muted); margin-top: 0.2rem; font-size: 0.9rem;", { t(language, "profile.section.billing.expires") } ": {invoice.expires_at}" }
                                                    // }
                                                // }
                                            // }
                                        // }
                                    }
                                    div {
                                        class: "card profile-section",
                                        h4 { class: "profile-section-title", { t(language, "profile.section.privacy.title") } }
                                        p { class: "profile-section-body", { t(language, "profile.section.privacy.body") } }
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
                                                        t(language, "profile.section.privacy.exporting")
                                                    } else {
                                                        t(language, "profile.section.privacy.export")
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
                                                        t(language, "profile.section.privacy.deleting")
                                                    } else {
                                                        t(language, "profile.section.privacy.delete")
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if *active_tab.read() == "brokers" {
                                {
                                    let credentials_snapshot = credentials.read().clone();
                                    let broker_options_snapshot = broker_options.read().clone();
                                    let rotate_target = rotate_form.read().credential_id.clone();
                                    rsx! {
                                        div { style: "display: grid; gap: 1rem;",
                                            crate::components::connect_to_trade::ConnectToTradePanel { lang: language }
                                            div {
                                                style: "padding: 1.1rem 1.2rem; border-radius: 18px; border: 1px solid rgba(0, 178, 252, 0.126); background: linear-gradient(135deg, rgba(0, 178, 252, 0.07), rgba(13,16,22,0.9));",
                                                div { style: "display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: 0.85rem;",
                                                    div { style: "max-width: 620px;",
                                                        h4 { style: "margin: 0 0 0.3rem; color: var(--text-light);", { t(language, "profile.brokers.title") } }
                                                        p { style: "margin: 0; color: var(--text-muted); line-height: 1.5;", { t(language, "profile.brokers.subtitle") } }
                                                    }
                                                    a {
                                                        href: format!("/{}/broker-api-guide", language.as_path()),
                                                        target: "_blank",
                                                        rel: "noopener noreferrer",
                                                        style: "color: var(--accent-brand); font-weight: 700; text-decoration: none; font-size: 0.9rem; white-space: nowrap;",
                                                        { t(language, "profile.brokers.guide_link") }
                                                    }
                                                }
                                            }

                                            if let Some(msg) = broker_status.read().clone() {
                                                div { class: "alert alert-info", style: "margin: 0; border-radius: 14px;", "{msg}" }
                                            }

                                            div {
                                                class: "card",
                                                style: "padding: 1.1rem 1.2rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78); border-radius: 18px;",
                                                h5 { style: "margin: 0 0 0.85rem; color: var(--text-light);", { t(language, "profile.brokers.add_title") } }
                                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.8rem;",
                                                    div {
                                                        label { style: "display: block; font-size: 0.78rem; color: var(--text-muted); margin-bottom: 0.3rem; font-weight: 600; letter-spacing: 0.02em;", { t(language, "profile.brokers.broker") } }
                                                        select {
                                                            class: "form-control",
                                                            value: "{broker_form.read().broker}",
                                                            onchange: move |evt| broker_form.with_mut(|s| s.broker = evt.value()),
                                                            option { value: "", { t(language, "profile.brokers.broker_placeholder") } }
                                                            for opt in broker_options_snapshot.iter() {
                                                                option { value: "{opt.slug}", "{opt.name}" }
                                                            }
                                                        }
                                                    }
                                                    div {
                                                        label { style: "display: block; font-size: 0.78rem; color: var(--text-muted); margin-bottom: 0.3rem; font-weight: 600; letter-spacing: 0.02em;", { t(language, "profile.brokers.label") } }
                                                        input {
                                                            class: "form-control",
                                                            r#type: "text",
                                                            placeholder: t(language, "profile.brokers.label_placeholder"),
                                                            value: "{broker_form.read().label}",
                                                            oninput: move |evt| broker_form.with_mut(|s| s.label = evt.value()),
                                                        }
                                                    }
                                                    div {
                                                        label { style: "display: block; font-size: 0.78rem; color: var(--text-muted); margin-bottom: 0.3rem; font-weight: 600; letter-spacing: 0.02em;", { t(language, "profile.brokers.api_key") } }
                                                        input {
                                                            class: "form-control",
                                                            r#type: "password",
                                                            placeholder: t(language, "profile.brokers.api_key_placeholder"),
                                                            autocomplete: "off",
                                                            value: "{broker_form.read().api_key}",
                                                            oninput: move |evt| broker_form.with_mut(|s| s.api_key = evt.value()),
                                                        }
                                                    }
                                                    div {
                                                        label { style: "display: block; font-size: 0.78rem; color: var(--text-muted); margin-bottom: 0.3rem; font-weight: 600; letter-spacing: 0.02em;", { t(language, "profile.brokers.secret_key") } }
                                                        input {
                                                            class: "form-control",
                                                            r#type: "password",
                                                            placeholder: t(language, "profile.brokers.secret_key_placeholder"),
                                                            autocomplete: "off",
                                                            value: "{broker_form.read().secret_key}",
                                                            oninput: move |evt| broker_form.with_mut(|s| s.secret_key = evt.value()),
                                                        }
                                                    }
                                                    div {
                                                        label { style: "display: block; font-size: 0.78rem; color: var(--text-muted); margin-bottom: 0.3rem; font-weight: 600; letter-spacing: 0.02em;", { t(language, "profile.brokers.passphrase") } }
                                                        input {
                                                            class: "form-control",
                                                            r#type: "password",
                                                            placeholder: t(language, "profile.brokers.passphrase_placeholder"),
                                                            autocomplete: "off",
                                                            value: "{broker_form.read().passphrase}",
                                                            oninput: move |evt| broker_form.with_mut(|s| s.passphrase = evt.value()),
                                                        }
                                                    }
                                                    label {
                                                        style: "display: flex; gap: 0.5rem; align-items: flex-start; cursor: pointer; font-size: 0.78rem; color: var(--text-muted); margin-top: 0.2rem;",
                                                        input {
                                                            r#type: "checkbox",
                                                            checked: broker_form.read().is_testnet,
                                                            onchange: move |_| broker_form.with_mut(|s| s.is_testnet = !s.is_testnet),
                                                        }
                                                        span { "Testnet / sandbox keys — route this bot's orders to the exchange testnet (e.g. Binance testnet). Leave off for real (mainnet) trading." }
                                                    }
                                                }
                                                div { style: "display: flex; gap: 0.65rem; flex-wrap: wrap; margin-top: 1rem; align-items: center;",
                                                    button {
                                                        class: "btn btn-primary-custom",
                                                        disabled: *broker_loading.read(),
                                                        onclick: {
                                                            let broker_form = broker_form.clone();
                                                            let credentials = credentials.clone();
                                                            let broker_loading = broker_loading.clone();
                                                            let broker_status = broker_status.clone();
                                                            move |_| launch_create_broker_credential(
                                                                language,
                                                                broker_form,
                                                                credentials,
                                                                broker_loading,
                                                                broker_status,
                                                            )
                                                        },
                                                        { if *broker_loading.read() { t(language, "profile.brokers.saving") } else { t(language, "profile.brokers.save") } }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-custom",
                                                        disabled: *credentials_loading.read(),
                                                        onclick: {
                                                            let credentials = credentials.clone();
                                                            let credentials_loading = credentials_loading.clone();
                                                            let broker_status = broker_status.clone();
                                                            move |_| launch_refresh_broker_credentials(
                                                                language,
                                                                credentials,
                                                                credentials_loading,
                                                                broker_status,
                                                            )
                                                        },
                                                        { if *credentials_loading.read() { t(language, "profile.brokers.refreshing") } else { t(language, "profile.brokers.refresh") } }
                                                    }
                                                }
                                            }

                                            div {
                                                class: "card",
                                                style: "padding: 1.1rem 1.2rem; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78); border-radius: 18px;",
                                                h5 { style: "margin: 0 0 0.85rem; color: var(--text-light);", { t(language, "profile.brokers.list_title") } }
                                                if credentials_snapshot.is_empty() {
                                                    p { style: "margin: 0; color: var(--text-muted);", { t(language, "profile.brokers.empty") } }
                                                } else {
                                                    div { style: "display: grid; gap: 0.7rem;",
                                                        for item in credentials_snapshot.iter() {
                                                            {
                                                                let credential_id = item.credential_id.clone();
                                                                let is_active = item.is_active;
                                                                let broker_label = item.broker.clone();
                                                                let label_text = item.label.clone();
                                                                let cid_for_rotate = credential_id.clone();
                                                                let cid_for_revoke = credential_id.clone();
                                                                let is_rotating_target = rotate_target == credential_id;
                                                                rsx! {
                                                                    div {
                                                                        style: format!(
                                                                            "padding: 0.85rem 1rem; border-radius: 14px; border: 1px solid {}; background: {};",
                                                                            if is_rotating_target { "rgba(0, 178, 252, 0.315)" } else { "rgba(255,255,255,0.08)" },
                                                                            if is_rotating_target { "rgba(8,34,28,0.55)" } else { "rgba(255,255,255,0.02)" },
                                                                        ),
                                                                        div { style: "display: flex; flex-wrap: wrap; gap: 0.7rem; align-items: center; justify-content: space-between;",
                                                                            div { style: "display: flex; flex-direction: column; gap: 0.15rem; min-width: 220px;",
                                                                                div { style: "display: flex; gap: 0.55rem; align-items: center; flex-wrap: wrap;",
                                                                                    span { style: "color: var(--text-light); font-weight: 700; font-size: 1rem;", "{label_text}" }
                                                                                    span {
                                                                                        style: format!(
                                                                                            "padding: 0.18rem 0.55rem; border-radius: 999px; font-size: 0.72rem; font-weight: 700; border: 1px solid {}; background: {}; color: {};",
                                                                                            if is_active { "rgba(0, 178, 252, 0.224)" } else { "rgba(248,113,113,0.45)" },
                                                                                            if is_active { "rgba(0, 178, 252, 0.084)" } else { "rgba(64,12,12,0.55)" },
                                                                                            if is_active { "var(--accent-brand)" } else { "#fecaca" },
                                                                                        ),
                                                                                        { if is_active { t(language, "profile.brokers.active") } else { t(language, "profile.brokers.revoked") } }
                                                                                    }
                                                                                }
                                                                                div { style: "color: var(--text-muted); font-size: 0.86rem;", "{broker_label} · {credential_id}" }
                                                                            }
                                                                            if is_active {
                                                                                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                                                                    button {
                                                                                        class: "btn btn-outline-custom",
                                                                                        style: "padding: 0.45rem 0.85rem; font-size: 0.85rem;",
                                                                                        disabled: *broker_loading.read(),
                                                                                        onclick: {
                                                                                            let cid = cid_for_rotate.clone();
                                                                                            let mut rotate_form = rotate_form.clone();
                                                                                            move |_| {
                                                                                                rotate_form.set(RotateFormState {
                                                                                                    credential_id: cid.clone(),
                                                                                                    api_key: String::new(),
                                                                                                    secret_key: String::new(),
                                                                                                    passphrase: String::new(),
                                                                                                });
                                                                                            }
                                                                                        },
                                                                                        { t(language, "profile.brokers.rotate") }
                                                                                    }
                                                                                    button {
                                                                                        class: "btn btn-outline-custom",
                                                                                        style: "padding: 0.45rem 0.85rem; font-size: 0.85rem; border-color: rgba(248,113,113,0.45); color: #fecaca;",
                                                                                        disabled: *broker_loading.read(),
                                                                                        onclick: {
                                                                                            let cid = cid_for_revoke.clone();
                                                                                            let credentials = credentials.clone();
                                                                                            let broker_loading = broker_loading.clone();
                                                                                            let broker_status = broker_status.clone();
                                                                                            move |_| launch_revoke_broker_credential(
                                                                                                language,
                                                                                                cid.clone(),
                                                                                                credentials,
                                                                                                broker_loading,
                                                                                                broker_status,
                                                                                            )
                                                                                        },
                                                                                        { t(language, "profile.brokers.revoke") }
                                                                                    }
                                                                                }
                                                                            }
                                                                        }
                                                                        if is_rotating_target {
                                                                            div { style: "margin-top: 0.85rem; padding-top: 0.85rem; border-top: 1px dashed rgba(0, 178, 252, 0.175);",
                                                                                div { style: "color: var(--accent-brand); font-weight: 700; font-size: 0.85rem; margin-bottom: 0.3rem;", { t(language, "profile.brokers.rotate_title") } }
                                                                                p { style: "margin: 0 0 0.65rem; color: var(--text-muted); line-height: 1.5; font-size: 0.88rem;", { t(language, "profile.brokers.rotate_body") } }
                                                                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.65rem;",
                                                                                    input {
                                                                                        class: "form-control",
                                                                                        r#type: "password",
                                                                                        placeholder: t(language, "profile.brokers.api_key_placeholder"),
                                                                                        autocomplete: "off",
                                                                                        value: "{rotate_form.read().api_key}",
                                                                                        oninput: move |evt| rotate_form.with_mut(|s| s.api_key = evt.value()),
                                                                                    }
                                                                                    input {
                                                                                        class: "form-control",
                                                                                        r#type: "password",
                                                                                        placeholder: t(language, "profile.brokers.secret_key_placeholder"),
                                                                                        autocomplete: "off",
                                                                                        value: "{rotate_form.read().secret_key}",
                                                                                        oninput: move |evt| rotate_form.with_mut(|s| s.secret_key = evt.value()),
                                                                                    }
                                                                                    input {
                                                                                        class: "form-control",
                                                                                        r#type: "password",
                                                                                        placeholder: t(language, "profile.brokers.passphrase_placeholder"),
                                                                                        autocomplete: "off",
                                                                                        value: "{rotate_form.read().passphrase}",
                                                                                        oninput: move |evt| rotate_form.with_mut(|s| s.passphrase = evt.value()),
                                                                                    }
                                                                                }
                                                                                div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap; margin-top: 0.85rem;",
                                                                                    button {
                                                                                        class: "btn btn-primary-custom",
                                                                                        disabled: *broker_loading.read(),
                                                                                        onclick: {
                                                                                            let rotate_form = rotate_form.clone();
                                                                                            let credentials = credentials.clone();
                                                                                            let broker_loading = broker_loading.clone();
                                                                                            let broker_status = broker_status.clone();
                                                                                            move |_| launch_rotate_broker_credential(
                                                                                                language,
                                                                                                rotate_form,
                                                                                                credentials,
                                                                                                broker_loading,
                                                                                                broker_status,
                                                                                            )
                                                                                        },
                                                                                        { if *broker_loading.read() { t(language, "profile.brokers.rotating") } else { t(language, "profile.brokers.rotate_save") } }
                                                                                    }
                                                                                    button {
                                                                                        class: "btn btn-outline-custom",
                                                                                        onclick: {
                                                                                            let mut rotate_form = rotate_form.clone();
                                                                                            move |_| rotate_form.set(RotateFormState::default())
                                                                                        },
                                                                                        { t(language, "profile.brokers.cancel") }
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
                                }
                            }
                            // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                            // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                            // } else {
                                // {
                                    // let cycle_str = billing_period.read().clone();
                                    // let payment_str = payment_method.read().clone();
                                    // let active_monthly = cycle_str == "monthly";
                                    // let active_annual = cycle_str == "annual";
                                    // let active_inst = cycle_str == "annual_installments";
                                    // let active_stripe = payment_str == "stripe";
                                    // let active_crypto = payment_str == "crypto";
                                    // // Performance-based payment method temporarily hidden in the UI.
                                    // let _active_perf = payment_str == "performance";
                                    // let cycle_label = match cycle_str.as_str() {
                                        // "annual" => "Yearly upfront",
                                        // "annual_installments" => "Yearly · monthly installments",
                                        // _ => "Monthly",
                                    // };
                                    // let payment_label = match payment_str.as_str() {
                                        // "crypto" => "Crypto",
                                        // "performance" => "Performance-based",
                                        // _ => "Credit or debit card",
                                    // };
                                    // let selected_id_opt = selected_upgrade_plan.read().clone();
                                    // let selected_plan_full: Option<UpgradePlan> = selected_id_opt
                                        // .as_ref()
                                        // .and_then(|id| plans.iter().find(|p| p.id == id.as_str()).copied());
                                    // let summary_price = selected_plan_full
                                        // .map(|p| display_upgrade_price(p, cycle_str.as_str(), current_pricing_region))
                                        // .unwrap_or_default();
                                    // let current_tier = profile.read().tier;
                                    // rsx! {
                                        // div { style: "display: grid; gap: 1.1rem;",
                                            // div {
                                                // style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78); display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.75rem;",
                                                // div {
                                                    // h4 { style: "margin: 0 0 0.2rem; color: var(--text-light);", { profile_text(language, "upgrade.title") } }
                                                    // p { style: "margin: 0; color: var(--text-muted);", { profile_text(language, "upgrade.body") } }
                                                // }
                                                // div { style: "display: flex; align-items: center; gap: 0.5rem; padding: 0.4rem 0.85rem; border-radius: 999px; background: rgba(0, 178, 252, 0.084); border: 1px solid rgba(0, 178, 252, 0.224); color: var(--accent-brand); font-weight: 700; font-size: 0.86rem;",
                                                    // span { style: "width: 0.55rem; height: 0.55rem; border-radius: 999px; background: var(--accent-brand);" }
                                                    // "Current plan: {tier_label(current_tier)}"
                                                // }
                                            // }

                                            // div {
                                                // style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                                // div { style: "display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.6rem; margin-bottom: 0.85rem;",
                                                    // div {
                                                        // div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.08em;", "Step 1" }
                                                        // h5 { style: "margin: 0.15rem 0 0; color: var(--text-light);", "Choose billing cycle" }
                                                    // }
                                                    // span { style: "color: var(--text-muted); font-size: 0.88rem;", "Yearly options save ~17%." }
                                                // }
                                                // div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.7rem;",
                                                    // button {
                                                        // r#type: "button",
                                                        // onclick: move |_| billing_period.set("monthly".to_string()),
                                                        // style: select_card_style(active_monthly),
                                                        // div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.5rem;",
                                                            // strong { style: "color: var(--text-light);", "Monthly" }
                                                            // if active_monthly { span { style: "color: var(--accent-brand); font-weight: 800;", "✓" } }
                                                        // }
                                                        // p { style: "margin: 0.3rem 0 0; color: var(--text-muted); font-size: 0.86rem; line-height: 1.4;", "Flexible. Cancel anytime." }
                                                    // }
                                                    // button {
                                                        // r#type: "button",
                                                        // onclick: move |_| billing_period.set("annual".to_string()),
                                                        // style: select_card_style(active_annual),
                                                        // div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.5rem;",
                                                            // strong { style: "color: var(--text-light);", "Yearly upfront" }
                                                            // span { style: "font-size: 0.7rem; font-weight: 700; padding: 0.15rem 0.5rem; border-radius: 999px; background: rgba(0, 178, 252, 0.126); color: var(--accent-brand); border: 1px solid rgba(0, 178, 252, 0.224);", "Save ~17%" }
                                                        // }
                                                        // p { style: "margin: 0.3rem 0 0; color: var(--text-muted); font-size: 0.86rem; line-height: 1.4;", "Pay 12 months upfront. Lowest total cost." }
                                                        // if active_annual { div { style: "margin-top: 0.4rem; color: var(--accent-brand); font-size: 0.85rem;", "✓ Selected" } }
                                                    // }
                                                    // button {
                                                        // r#type: "button",
                                                        // onclick: move |_| billing_period.set("annual_installments".to_string()),
                                                        // style: select_card_style(active_inst),
                                                        // div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.5rem;",
                                                            // strong { style: "color: var(--text-light);", "Yearly · monthly" }
                                                            // span { style: "font-size: 0.7rem; font-weight: 700; padding: 0.15rem 0.5rem; border-radius: 999px; background: rgba(0, 178, 252, 0.126); color: var(--accent-brand); border: 1px solid rgba(0, 178, 252, 0.224);", "Save ~17%" }
                                                        // }
                                                        // p { style: "margin: 0.3rem 0 0; color: var(--text-muted); font-size: 0.86rem; line-height: 1.4;", "Same yearly discount, paid in 12 monthly installments." }
                                                        // if active_inst { div { style: "margin-top: 0.4rem; color: var(--accent-brand); font-size: 0.85rem;", "✓ Selected" } }
                                                    // }
                                                // }
                                            // }

                                            // div {
                                                // style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                                // div { style: "display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.6rem; margin-bottom: 0.85rem;",
                                                    // div {
                                                        // div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.08em;", "Step 2" }
                                                        // h5 { style: "margin: 0.15rem 0 0; color: var(--text-light);", "Choose payment method" }
                                                    // }
                                                    // span { style: "color: var(--text-muted); font-size: 0.88rem;", "Encrypted in transit and at rest." }
                                                // }
                                                // div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75rem;",
                                                    // button {
                                                        // r#type: "button",
                                                        // onclick: move |_| payment_method.set("stripe".to_string()),
                                                        // style: select_card_style(active_stripe),
                                                        // div { style: "display: flex; align-items: center; gap: 0.65rem;",
                                                            // span { style: "display: inline-flex; align-items: center; justify-content: center; width: 2.1rem; height: 2.1rem; border-radius: 12px; background: rgba(99,102,241,0.18); color: #a5b4fc; font-weight: 800;", "💳" }
                                                            // div { style: "display: grid; gap: 0.1rem;",
                                                                // strong { style: "color: var(--text-light);", "Credit or debit card" }
                                                                // span { style: "color: var(--text-muted); font-size: 0.82rem;", "Visa, Mastercard, Amex" }
                                                            // }
                                                            // if active_stripe { span { style: "margin-left: auto; color: var(--accent-brand); font-weight: 800;", "✓" } }
                                                        // }
                                                        // p { style: "margin: 0.45rem 0 0; color: var(--text-muted); font-size: 0.85rem; line-height: 1.4;", "Instant access. Apple Pay & Google Pay supported." }
                                                    // }
                                                    // button {
                                                        // r#type: "button",
                                                        // onclick: move |_| payment_method.set("crypto".to_string()),
                                                        // style: select_card_style(active_crypto),
                                                        // div { style: "display: flex; align-items: center; gap: 0.65rem;",
                                                            // span { style: "display: inline-flex; align-items: center; justify-content: center; width: 2.1rem; height: 2.1rem; border-radius: 12px; background: rgba(245,158,11,0.18); color: #fbbf24; font-weight: 800;", "₿" }
                                                            // div { style: "display: grid; gap: 0.1rem;",
                                                                // strong { style: "color: var(--text-light);", "Crypto" }
                                                                // span { style: "color: var(--text-muted); font-size: 0.82rem;", "USDT, USDC, BTC, ETH" }
                                                            // }
                                                            // if active_crypto { span { style: "margin-left: auto; color: var(--accent-brand); font-weight: 800;", "✓" } }
                                                        // }
                                                        // p { style: "margin: 0.45rem 0 0; color: var(--text-muted); font-size: 0.85rem; line-height: 1.4;", "Pay from your wallet on multiple chains. Invoice-based." }
                                                    // }
                                                    // // Performance-based payment method temporarily removed from the
                                                    // // frontend. Re-enable this button to restore "pay only when your
                                                    // // bots make money" billing (backend "performance" path unchanged).
                                                    // /*
                                                    // button {
                                                        // r#type: "button",
                                                        // onclick: move |_| payment_method.set("performance".to_string()),
                                                        // style: select_card_style(active_perf),
                                                        // div { style: "display: flex; align-items: center; gap: 0.65rem;",
                                                            // span { style: "display: inline-flex; align-items: center; justify-content: center; width: 2.1rem; height: 2.1rem; border-radius: 12px; background: rgba(0, 178, 252, 0.126); color: var(--accent-brand); font-weight: 800;", "📈" }
                                                            // div { style: "display: grid; gap: 0.1rem;",
                                                                // strong { style: "color: var(--text-light);", "Performance" }
                                                                // span { style: "color: var(--text-muted); font-size: 0.82rem;", "Tied to bot PnL" }
                                                            // }
                                                            // if active_perf { span { style: "margin-left: auto; color: var(--accent-brand); font-weight: 800;", "✓" } }
                                                        // }
                                                        // p { style: "margin: 0.45rem 0 0; color: var(--text-muted); font-size: 0.85rem; line-height: 1.4;", "Pay only when your bots make money. Capped at the plan price." }
                                                    // }
                                                    // */
                                                // }
                                            // }

                                            // if let Some(msg) = checkout_status.read().clone() {
                                                // div { class: "alert alert-info", style: "margin: 0;", "{msg}" }
                                            // }

                                            // div {
                                                // style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.08); background: rgba(13,16,22,0.78);",
                                                // div { style: "display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.6rem; margin-bottom: 0.85rem;",
                                                    // div {
                                                        // div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.08em;", "Step 3" }
                                                        // h5 { style: "margin: 0.15rem 0 0; color: var(--text-light);", "Pick your tier" }
                                                    // }
                                                    // span { style: "color: var(--text-muted); font-size: 0.88rem;", "All plans include the public trading presets pool." }
                                                // }
                                                // div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 1rem;" ,
                                                    // for plan in plans.clone() {
                                                        // {
                                                            // let mut selected_upgrade_plan = selected_upgrade_plan;
                                                            // let cycle_str_inner = cycle_str.clone();
                                                            // let is_selected = selected_upgrade_plan
                                                                // .read()
                                                                // .as_ref()
                                                                // .map(|value| value == plan.id)
                                                                // .unwrap_or(false);
                                                            // let is_current = current_tier == plan.tier_value;
                                                            // let price_text = display_upgrade_price(plan, cycle_str_inner.as_str(), current_pricing_region);
                                                            // let show_savings = (cycle_str_inner == "annual" || cycle_str_inner == "annual_installments") && plan.id != "enterprise";
                                                            // rsx! {
                                                                // div {
                                                                    // onclick: move |_| selected_upgrade_plan.set(Some(plan.id.to_string())),
                                                                    // style: format!(
                                                                        // "position: relative; border-radius: 22px; padding: 1.05rem 1rem 1rem; min-height: 240px; border: 1.5px solid {}; background: {}; display: flex; flex-direction: column; gap: 0.55rem; cursor: pointer; transition: transform 0.15s ease, box-shadow 0.15s ease; {}",
                                                                        // if is_selected { "rgba(0, 178, 252, 0.7)" } else if plan.featured { "rgba(0, 178, 252, 0.315)" } else { "rgba(255,255,255,0.08)" },
                                                                        // if plan.featured { "linear-gradient(180deg, rgba(12,33,31,0.96), rgba(10,16,22,0.94))" } else { "rgba(13,16,22,0.82)" },
                                                                        // if is_selected { "box-shadow: 0 0 0 3px rgba(0, 178, 252, 0.196); transform: translateY(-1px);" } else { "" },
                                                                    // ),
                                                                    // div { style: "position: absolute; top: 0.85rem; right: 0.9rem; display: flex; gap: 0.35rem; align-items: center;",
                                                                        // if show_savings {
                                                                            // span { style: "font-size: 0.68rem; font-weight: 700; letter-spacing: 0.04em; border-radius: 999px; padding: 0.18rem 0.5rem; color: var(--accent-brand); background: rgba(0, 178, 252, 0.112); border: 1px solid rgba(0, 178, 252, 0.224);", "Save ~17%" }
                                                                        // }
                                                                        // if plan.featured {
                                                                            // span { style: "font-size: 0.68rem; font-weight: 800; letter-spacing: 0.07em; border-radius: 999px; padding: 0.18rem 0.55rem; color: #04140f; background: #33d69f; border: 1px solid rgba(255,255,255,0.24);", "MOST POPULAR" }
                                                                        // }
                                                                        // if is_selected {
                                                                            // span { style: "display: inline-flex; align-items: center; justify-content: center; width: 1.35rem; height: 1.35rem; border-radius: 999px; background: var(--accent-brand); color: #04140f; font-weight: 800; font-size: 0.78rem;", "✓" }
                                                                        // }
                                                                    // }
                                                                    // div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.06em;", "Plan" }
                                                                    // h4 { style: "margin: 0; color: var(--text-light);", "{plan.name}" }
                                                                    // div { style: "font-size: 1.45rem; font-weight: 800; color: var(--accent-brand); line-height: 1.1;", "{price_text}" }
                                                                    // if cycle_str_inner == "annual" && plan.id != "enterprise" {
                                                                        // p { style: "margin: 0; color: rgba(148,163,184,0.9); font-size: 0.86rem; line-height: 1.35;", "Yearly upfront — 12 months for the price of 10." }
                                                                    // } else if cycle_str_inner == "annual_installments" && plan.id != "enterprise" {
                                                                        // p { style: "margin: 0; color: rgba(148,163,184,0.9); font-size: 0.86rem; line-height: 1.35;", "Same yearly total split across 12 monthly installments." }
                                                                    // }
                                                                    // p { style: "margin: 0; color: var(--text-muted); line-height: 1.45;", "{plan.summary}" }
                                                                    // div { style: "margin-top: auto; display: flex; flex-direction: column; gap: 0.45rem;",
                                                                        // if is_current {
                                                                            // button { class: "btn btn-outline-custom", disabled: true, style: "width: 100%; opacity: 0.72;", "Current plan" }
                                                                        // } else if plan.id == "enterprise" {
                                                                            // a { class: "btn btn-outline-custom", href: format!("/{}/business/request", language.as_path()), style: "width: 100%;", "Talk to sales" }
                                                                        // } else {
                                                                            // button {
                                                                                // class: if is_selected { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                                                                // disabled: *checkout_loading.read(),
                                                                                // style: "width: 100%;",
                                                                                // onclick: move |_| {
                                                                                    // selected_upgrade_plan.set(Some(plan.id.to_string()));
                                                                                    // let tier = plan.id.to_string();
                                                                                    // let billing = billing_period.read().clone();
                                                                                    // let payment = payment_method.read().clone();
                                                                                    // launch_profile_checkout(
                                                                                        // tier,
                                                                                        // billing,
                                                                                        // payment,
                                                                                        // language,
                                                                                        // checkout_loading,
                                                                                        // checkout_status,
                                                                                        // plan.name,
                                                                                    // );
                                                                                // },
                                                                                // {
                                                                                    // if *checkout_loading.read() { "Opening checkout..." }
                                                                                    // else if is_selected { "Continue to checkout →" }
                                                                                    // else if plan.tier_value > current_tier { "Select & upgrade" }
                                                                                    // else { "Select & switch" }
                                                                                // }
                                                                            // }
                                                                        // }
                                                                    // }
                                                                // }
                                                            // }
                                                        // }
                                                    // }
                                                // }
                                            // }

                                            // {
                                                // if let Some(plan) = selected_plan_full {
                                                    // let plan_is_current = current_tier == plan.tier_value;
                                                    // rsx! {
                                                        // div { style: "padding: 1rem 1.1rem; border-radius: 18px; border: 1px solid rgba(0, 178, 252, 0.224); background: linear-gradient(160deg, rgba(0, 178, 252, 0.07), rgba(13,16,22,0.86)); display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.85rem;",
                                                            // div { style: "display: grid; gap: 0.25rem; min-width: 220px;",
                                                                // div { style: "font-size: 0.78rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.08em;", "Order summary" }
                                                                // div { style: "color: var(--text-light); font-weight: 700;", "{plan.name} · {cycle_label} · {payment_label}" }
                                                                // div { style: "color: var(--accent-brand); font-weight: 800; font-size: 1.15rem;", "{summary_price}" }
                                                            // }
                                                            // div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                                                // if plan.id == "enterprise" {
                                                                    // a { class: "btn btn-primary-custom", href: format!("/{}/business/request", language.as_path()), "Talk to sales" }
                                                                // } else if plan_is_current {
                                                                    // button { class: "btn btn-outline-custom", disabled: true, "Already your plan" }
                                                                // } else {
                                                                    // button {
                                                                        // class: "btn btn-primary-custom",
                                                                        // disabled: *checkout_loading.read(),
                                                                        // onclick: move |_| {
                                                                            // let tier = plan.id.to_string();
                                                                            // let billing = billing_period.read().clone();
                                                                            // let payment = payment_method.read().clone();
                                                                            // launch_profile_checkout(
                                                                                // tier,
                                                                                // billing,
                                                                                // payment,
                                                                                // language,
                                                                                // checkout_loading,
                                                                                // checkout_status,
                                                                                // plan.name,
                                                                            // );
                                                                        // },
                                                                        // { if *checkout_loading.read() { "Opening checkout..." } else { "Continue to checkout" } }
                                                                    // }
                                                                // }
                                                            // }
                                                        // }
                                                    // }
                                                // } else {
                                                    // rsx! {
                                                        // div { style: "padding: 0.9rem 1.1rem; border-radius: 18px; border: 1px dashed rgba(255,255,255,0.12); background: rgba(13,16,22,0.6); color: var(--text-muted); text-align: center; font-size: 0.92rem;",
                                                            // "Select a tier above to see your order summary."
                                                        // }
                                                    // }
                                                // }
                                            // }
                                        // }
                                    // }
                                // }
                            // }
                        }
                    }

                    div { class: "card affiliate-card",
                        div { class: "card-header",
                            h3 { class: "card-title", { t(language, "profile.section.affiliate.title") } }
                            span { style: "color: var(--text-muted);", { t(language, "profile.section.affiliate.subtitle") } }
                        }
                        p { style: "margin: 0 0 1rem; color: var(--text-muted);",
                            { t(language, "profile.section.affiliate.body") }
                        }
                        { affiliate_program_cta(language) }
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

/// Default for opt-OUT notification toggles. These are ON by default (see
/// `NotificationSettingsState::default`), so a MISSING field — e.g. during a
/// rolling deploy where an older gateway omits a newly-added key — must
/// deserialize to `true`, not `false`. With a plain `#[serde(default)]` the
/// UI would render the toggle unchecked and a subsequent Save would persist
/// `false`, silently disabling a notification the user never turned off. An
/// explicit `false` from the gateway is still honored (default only fills the
/// absent case).
fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, Serialize)]
struct NotificationPreferencesResponse {
    #[serde(default = "default_true")]
    email_enabled: bool,
    // Channel opt-ins stay default-false: never enable a channel the user
    // hasn't configured just because the field was absent.
    #[serde(default)]
    telegram_enabled: bool,
    #[serde(default)]
    telegram_chat_id: Option<String>,
    #[serde(default)]
    discord_enabled: bool,
    #[serde(default)]
    discord_webhook_url: Option<String>,
    #[serde(default = "default_true")]
    trial_notifications: bool,
    #[serde(default = "default_true")]
    upgrade_notifications: bool,
    #[serde(default = "default_true")]
    incident_notifications: bool,
    #[serde(default = "default_true")]
    support_notifications: bool,
    #[serde(default = "default_true")]
    bot_alert_notifications: bool,
    #[serde(default = "default_true")]
    bot_lifecycle_notifications: bool,
    #[serde(default = "default_true")]
    drawdown_notifications: bool,
    #[serde(default = "default_true")]
    price_alert_notifications: bool,
    #[serde(default)]
    pnl_gain_threshold_pct: Option<f64>,
    #[serde(default)]
    pnl_loss_threshold_pct: Option<f64>,
    #[serde(default)]
    drawdown_threshold_pct: Option<f64>,
    #[serde(default)]
    report_frequency: Option<String>,
    #[serde(default)]
    market_alerts_enabled: bool,
    #[serde(default)]
    market_report_frequency: Option<String>,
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
            bot_lifecycle_notifications: value.bot_lifecycle_notifications,
            drawdown_notifications: value.drawdown_notifications,
            price_alert_notifications: value.price_alert_notifications,
            pnl_gain_threshold_pct: value
                .pnl_gain_threshold_pct
                .map(|value| value.to_string())
                .unwrap_or_default(),
            pnl_loss_threshold_pct: value
                .pnl_loss_threshold_pct
                .map(|value| value.to_string())
                .unwrap_or_default(),
            drawdown_threshold_pct: value
                .drawdown_threshold_pct
                .map(|value| value.to_string())
                .unwrap_or_default(),
            report_frequency: value.report_frequency.unwrap_or_else(|| "off".to_string()),
            market_alerts_enabled: value.market_alerts_enabled,
            market_report_frequency: value
                .market_report_frequency
                .unwrap_or_else(|| "off".to_string()),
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
            bot_lifecycle_notifications: self.bot_lifecycle_notifications,
            drawdown_notifications: self.drawdown_notifications,
            price_alert_notifications: self.price_alert_notifications,
            pnl_gain_threshold_pct: parse_optional_threshold(&self.pnl_gain_threshold_pct),
            pnl_loss_threshold_pct: parse_optional_threshold(&self.pnl_loss_threshold_pct),
            drawdown_threshold_pct: parse_optional_threshold(&self.drawdown_threshold_pct),
            report_frequency: Some(self.report_frequency.clone()),
            market_alerts_enabled: self.market_alerts_enabled,
            market_report_frequency: Some(self.market_report_frequency.clone()),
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
async fn fetch_tier_usage(lang: Language) -> Result<UsageSnapshot, String> {
    let value: serde_json::Value = grpc_json("GET", "/api/tier/usage", None).await?;
    Ok(parse_usage_snapshot(lang, &value))
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_tier_usage(_lang: Language) -> Result<UsageSnapshot, String> {
    Ok(UsageSnapshot::default())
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
    let identities: serde_json::Value = crate::utils::http::rest_json(
        "GET",
        "/api/users/me/identities",
        None,
    )
    .await?;
    let has_wallet = identities
        .get("identities")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|items| items.iter().any(|item| {
            item.get("provider").and_then(serde_json::Value::as_str) == Some("wallet_evm")
        }));
    let body = if has_wallet {
        let proof = crate::utils::wallet_auth::authorize_sensitive_action("totp_disable").await?;
        Some(serde_json::json!({ "wallet_proof": proof }).to_string())
    } else {
        None
    };
    grpc_json("DELETE", "/api/users/me/mfa/totp", body).await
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
fn launch_begin_totp_setup(
    language: Language,
    mut security_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    mut totp_setup: Signal<TotpSetupState>,
) {
    security_loading.set(true);
    checkout_status.set(Some(
        t(language, "security.status.preparing_totp").to_string(),
    ));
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
    checkout_status.set(Some(
        t(language, "security.status.verifying_totp").to_string(),
    ));
    spawn_local(async move {
        match verify_totp_setup(&code).await {
            Ok(next) => {
                apply_profile_update(next, profile, totp_setup);
                checkout_status.set(Some(
                    t(language, "security.status.totp_enabled").to_string(),
                ));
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
    checkout_status.set(Some(
        t(language, "security.status.disabling_totp").to_string(),
    ));
    spawn_local(async move {
        match disable_totp().await {
            Ok(next) => {
                apply_profile_update(next, profile, totp_setup);
                checkout_status.set(Some(
                    t(language, "security.status.totp_disabled").to_string(),
                ));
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
fn open_totp_setup_link(url: &str) -> Result<(), String> {
    let window = web_sys::window()
        .ok_or_else(|| t(Language::EnUs, "security.status.web_only_totp").to_string())?;
    window
        .location()
        .set_href(url)
        .map_err(|_| t(Language::EnUs, "security.status.totp_link_open_failed").to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn open_totp_setup_link(_url: &str) -> Result<(), String> {
    Err("Authenticator-app setup is only available in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let window = web_sys::window()
        .ok_or_else(|| t(Language::EnUs, "security.status.clipboard_unavailable").to_string())?;
    let navigator = window.navigator();
    let clipboard = navigator.clipboard();
    let promise = clipboard.write_text(text);
    wasm_bindgen_futures::spawn_local(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    });
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_to_clipboard(_text: &str) -> Result<(), String> {
    Err("Clipboard is only available in the web build.".to_string())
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
        let result = async {
            let identities: serde_json::Value = crate::utils::http::rest_json(
                "GET",
                "/api/users/me/identities",
                None,
            )
            .await?;
            let has_wallet = identities
                .get("identities")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|items| items.iter().any(|item| {
                    item.get("provider").and_then(serde_json::Value::as_str)
                        == Some("wallet_evm")
                }));
            let proof = if has_wallet {
                Some(crate::utils::wallet_auth::authorize_sensitive_action("account_deletion").await?)
            } else {
                None
            };
            delete_current_account(language, proof.as_deref()).await
        }
        .await;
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
        .set_attribute("download", "agontrade-account-export.json")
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
async fn delete_current_account(language: Language, wallet_proof: Option<&str>) -> Result<(), String> {
    let body = wallet_proof.map(|proof| serde_json::json!({ "wallet_proof": proof }).to_string());
    let _ = rest_text("DELETE", "/api/users/me", body).await?;
    navigate_to_internal_path(&format!("/{}/login", language.as_path()))?;
    Ok(())
}

fn event_checked(evt: &Event<FormData>) -> bool {
    evt.checked()
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BrokerOption {
    #[serde(default)]
    slug: String,
    #[serde(default)]
    name: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct CredentialRow {
    #[serde(default)]
    credential_id: String,
    #[serde(default)]
    broker: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    is_active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CredentialCreatePayload {
    broker: String,
    label: String,
    api_key: String,
    secret_key: String,
    passphrase: Option<String>,
    is_testnet: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CredentialRotatePayload {
    api_key: String,
    secret_key: String,
    passphrase: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct BrokerFormState {
    broker: String,
    label: String,
    api_key: String,
    secret_key: String,
    passphrase: String,
    is_testnet: bool,
}

#[derive(Clone, Debug, Default)]
struct RotateFormState {
    credential_id: String,
    api_key: String,
    secret_key: String,
    passphrase: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_broker_list() -> Result<Vec<BrokerOption>, String> {
    let list = crate::grpc::list_brokers().await?;
    Ok(list
        .into_iter()
        .map(|broker| BrokerOption {
            slug: broker.slug,
            name: broker.name,
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_broker_list() -> Result<Vec<BrokerOption>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_broker_credentials() -> Result<Vec<CredentialRow>, String> {
    grpc_json("GET", "/api/credentials", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_broker_credentials() -> Result<Vec<CredentialRow>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn create_broker_credential(payload: CredentialCreatePayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _ = crate::utils::grpc_proxy::grpc_text("POST", "/api/credentials", Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_broker_credential(_payload: CredentialCreatePayload) -> Result<(), String> {
    Err("Broker key management is only available in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn rotate_broker_credential(
    credential_id: &str,
    payload: CredentialRotatePayload,
) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let url = format!("/api/credentials/{credential_id}/rotate");
    let _ = crate::utils::grpc_proxy::grpc_text("POST", &url, Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn rotate_broker_credential(
    _credential_id: &str,
    _payload: CredentialRotatePayload,
) -> Result<(), String> {
    Err("Broker key management is only available in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn revoke_broker_credential(credential_id: &str) -> Result<(), String> {
    let url = format!("/api/credentials/{credential_id}");
    let _ = crate::utils::grpc_proxy::grpc_text("DELETE", &url, None).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn revoke_broker_credential(_credential_id: &str) -> Result<(), String> {
    Err("Broker key management is only available in the web build.".to_string())
}

fn optional_passphrase(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
fn launch_create_broker_credential(
    language: Language,
    mut form: Signal<BrokerFormState>,
    mut credentials: Signal<Vec<CredentialRow>>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    let snapshot = form.read().clone();
    if snapshot.broker.trim().is_empty() {
        status.set(Some(
            t(language, "profile.brokers.error.broker_required").to_string(),
        ));
        return;
    }
    if snapshot.label.trim().is_empty() {
        status.set(Some(
            t(language, "profile.brokers.error.label_required").to_string(),
        ));
        return;
    }
    if snapshot.api_key.trim().is_empty() || snapshot.secret_key.trim().is_empty() {
        status.set(Some(
            t(language, "profile.brokers.error.keys_required").to_string(),
        ));
        return;
    }
    let payload = CredentialCreatePayload {
        broker: snapshot.broker.trim().to_string(),
        label: snapshot.label.trim().to_string(),
        api_key: snapshot.api_key.trim().to_string(),
        secret_key: snapshot.secret_key.trim().to_string(),
        passphrase: optional_passphrase(&snapshot.passphrase),
        is_testnet: snapshot.is_testnet,
    };
    loading.set(true);
    status.set(Some(t(language, "profile.brokers.saving").to_string()));
    spawn_local(async move {
        match create_broker_credential(payload).await {
            Ok(()) => {
                if let Ok(items) = fetch_broker_credentials().await {
                    credentials.set(items);
                }
                form.set(BrokerFormState::default());
                status.set(Some(t(language, "profile.brokers.saved").to_string()));
            }
            Err(err) => status.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_create_broker_credential(
    language: Language,
    _form: Signal<BrokerFormState>,
    _credentials: Signal<Vec<CredentialRow>>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(false);
    status.set(Some(t(language, "profile.brokers.web_only").to_string()));
}

#[cfg(target_arch = "wasm32")]
fn launch_refresh_broker_credentials(
    language: Language,
    mut credentials: Signal<Vec<CredentialRow>>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(true);
    status.set(Some(t(language, "profile.brokers.refreshing").to_string()));
    spawn_local(async move {
        match fetch_broker_credentials().await {
            Ok(items) => {
                credentials.set(items);
                status.set(None);
            }
            Err(err) => status.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_refresh_broker_credentials(
    language: Language,
    _credentials: Signal<Vec<CredentialRow>>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(false);
    status.set(Some(t(language, "profile.brokers.web_only").to_string()));
}

#[cfg(target_arch = "wasm32")]
fn launch_rotate_broker_credential(
    language: Language,
    mut form: Signal<RotateFormState>,
    mut credentials: Signal<Vec<CredentialRow>>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    let snapshot = form.read().clone();
    if snapshot.api_key.trim().is_empty() || snapshot.secret_key.trim().is_empty() {
        status.set(Some(
            t(language, "profile.brokers.error.keys_required").to_string(),
        ));
        return;
    }
    let credential_id = snapshot.credential_id.clone();
    let payload = CredentialRotatePayload {
        api_key: snapshot.api_key.trim().to_string(),
        secret_key: snapshot.secret_key.trim().to_string(),
        passphrase: optional_passphrase(&snapshot.passphrase),
    };
    loading.set(true);
    status.set(Some(t(language, "profile.brokers.rotating").to_string()));
    spawn_local(async move {
        match rotate_broker_credential(&credential_id, payload).await {
            Ok(()) => {
                if let Ok(items) = fetch_broker_credentials().await {
                    credentials.set(items);
                }
                form.set(RotateFormState::default());
                status.set(Some(
                    t(language, "profile.brokers.rotated_status").to_string(),
                ));
            }
            Err(err) => status.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_rotate_broker_credential(
    language: Language,
    _form: Signal<RotateFormState>,
    _credentials: Signal<Vec<CredentialRow>>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(false);
    status.set(Some(t(language, "profile.brokers.web_only").to_string()));
}

#[cfg(target_arch = "wasm32")]
fn launch_revoke_broker_credential(
    language: Language,
    credential_id: String,
    mut credentials: Signal<Vec<CredentialRow>>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    let confirmed = web_sys::window()
        .and_then(|window| {
            window
                .confirm_with_message(t(language, "profile.brokers.revoke_confirm"))
                .ok()
        })
        .unwrap_or(false);
    if !confirmed {
        status.set(Some(
            t(language, "profile.brokers.revoke_canceled").to_string(),
        ));
        return;
    }
    loading.set(true);
    status.set(Some(t(language, "profile.brokers.revoking").to_string()));
    spawn_local(async move {
        match revoke_broker_credential(&credential_id).await {
            Ok(()) => {
                if let Ok(items) = fetch_broker_credentials().await {
                    credentials.set(items);
                }
                status.set(Some(
                    t(language, "profile.brokers.revoked_status").to_string(),
                ));
            }
            Err(err) => status.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_revoke_broker_credential(
    language: Language,
    _credential_id: String,
    _credentials: Signal<Vec<CredentialRow>>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(false);
    status.set(Some(t(language, "profile.brokers.web_only").to_string()));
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
        bot_lifecycle_notifications: true,
        drawdown_notifications: true,
        price_alert_notifications: true,
        pnl_gain_threshold_pct: None,
        pnl_loss_threshold_pct: None,
        drawdown_threshold_pct: None,
        report_frequency: Some("off".to_string()),
        market_alerts_enabled: false,
        market_report_frequency: Some("off".to_string()),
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
        "title": "AgonTrade notification test",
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
    language: Language,
    mut settings: Signal<NotificationSettingsState>,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(true);
    status.set(Some(
        t(language, "profile.section.notifications.saving_status").to_string(),
    ));
    let payload = settings.read().clone().to_request();
    spawn_local(async move {
        match save_notification_preferences(&payload).await {
            Ok(saved) => {
                settings.set(NotificationSettingsState::from(saved));
                status.set(Some(
                    t(language, "profile.section.notifications.saved_status").to_string(),
                ));
            }
            Err(err) => status.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_notification_preferences_save(
    _language: Language,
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
fn launch_notification_test(
    language: Language,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(true);
    status.set(Some(
        t(language, "profile.section.notifications.sending_test").to_string(),
    ));
    spawn_local(async move {
        match send_notification_test().await {
            Ok(()) => status.set(Some(
                t(language, "profile.section.notifications.test_sent").to_string(),
            )),
            Err(err) => status.set(Some(err)),
        }
        loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_notification_test(
    _language: Language,
    mut loading: Signal<bool>,
    mut status: Signal<Option<String>>,
) {
    loading.set(false);
    status.set(Some(
        "Notification testing is only available in the web build.".to_string(),
    ));
}

#[derive(Clone, Debug, Deserialize)]
struct PriceAlertRow {
    id: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    direction: String,
    #[serde(default)]
    target_price: f64,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    active: bool,
}

#[derive(Clone, Debug)]
struct PriceAlertFormState {
    symbol: String,
    direction: String,
    target_price: String,
    note: String,
}

impl Default for PriceAlertFormState {
    fn default() -> Self {
        Self {
            symbol: String::new(),
            direction: "above".to_string(),
            target_price: String::new(),
            note: String::new(),
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_price_alerts() -> Result<Vec<PriceAlertRow>, String> {
    grpc_json("GET", "/api/notifications/price-alerts", None)
        .await
        .map_err(|_| "Failed to fetch price alerts".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_price_alerts() -> Result<Vec<PriceAlertRow>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn create_price_alert(form: &PriceAlertFormState) -> Result<PriceAlertRow, String> {
    let target: f64 = form
        .target_price
        .trim()
        .parse()
        .map_err(|_| "Target price must be a number".to_string())?;
    let body = serde_json::json!({
        "symbol": form.symbol.trim(),
        "direction": form.direction,
        "target_price": target,
        "note": if form.note.trim().is_empty() { serde_json::Value::Null } else { serde_json::Value::String(form.note.trim().to_string()) },
    });
    grpc_json(
        "POST",
        "/api/notifications/price-alerts",
        Some(body.to_string()),
    )
    .await
    .map_err(|err| format!("Failed to create price alert: {err}"))
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_price_alert(_form: &PriceAlertFormState) -> Result<PriceAlertRow, String> {
    Err("Price alerts are only available in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn delete_price_alert(id: &str) -> Result<(), String> {
    let _: serde_json::Value = grpc_json(
        "DELETE",
        &format!("/api/notifications/price-alerts/{id}"),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_price_alert(_id: &str) -> Result<(), String> {
    Err("Price alerts are only available in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
fn launch_price_alert_create(
    form: Signal<PriceAlertFormState>,
    mut alerts: Signal<Vec<PriceAlertRow>>,
    mut status: Signal<Option<String>>,
    mut form_reset: Signal<PriceAlertFormState>,
) {
    let payload = form.read().clone();
    spawn_local(async move {
        match create_price_alert(&payload).await {
            Ok(_) => {
                status.set(Some("Price alert created.".to_string()));
                form_reset.set(PriceAlertFormState::default());
                if let Ok(items) = fetch_price_alerts().await {
                    alerts.set(items);
                }
            }
            Err(err) => status.set(Some(err)),
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_price_alert_create(
    _form: Signal<PriceAlertFormState>,
    _alerts: Signal<Vec<PriceAlertRow>>,
    mut status: Signal<Option<String>>,
    _form_reset: Signal<PriceAlertFormState>,
) {
    status.set(Some(
        "Price alerts are only available in the web build.".to_string(),
    ));
}

#[cfg(target_arch = "wasm32")]
fn launch_price_alert_delete(
    id: String,
    mut alerts: Signal<Vec<PriceAlertRow>>,
    mut status: Signal<Option<String>>,
) {
    spawn_local(async move {
        match delete_price_alert(&id).await {
            Ok(()) => {
                status.set(Some("Price alert removed.".to_string()));
                if let Ok(items) = fetch_price_alerts().await {
                    alerts.set(items);
                }
            }
            Err(err) => status.set(Some(err)),
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_price_alert_delete(
    _id: String,
    _alerts: Signal<Vec<PriceAlertRow>>,
    mut status: Signal<Option<String>>,
) {
    status.set(Some(
        "Price alerts are only available in the web build.".to_string(),
    ));
}

fn initial_profile_tab() -> String {
    query_param("tab")
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // .filter(|value| matches!(value.as_str(), "account" | "brokers" | "upgrade"))
        .filter(|value| matches!(value.as_str(), "account" | "brokers"))
        .unwrap_or_else(|| "account".to_string())
}

fn select_card_style(active: bool) -> String {
    format!(
        "text-align: left; padding: 0.85rem 1rem; border-radius: 16px; border: 1.5px solid {}; background: {}; color: var(--text-light); cursor: pointer; transition: transform 0.15s ease, box-shadow 0.15s ease; display: block; width: 100%; {}",
        if active { "rgba(0, 178, 252, 0.7)" } else { "rgba(255,255,255,0.08)" },
        if active { "linear-gradient(160deg, rgba(0, 178, 252, 0.112), rgba(13,16,22,0.86))" } else { "rgba(13,16,22,0.86)" },
        if active { "box-shadow: 0 0 0 3px rgba(0, 178, 252, 0.175);" } else { "" },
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
            monthly_price: "$14.70/mo",
            summary: "Six bots, more backtests, and a stronger starter operating range. Monthly trading volume: $25,000.",
            tier_value: 1,
            featured: false,
        },
        UpgradePlan {
            id: "pro",
            name: "Pro",
            monthly_price: "$34.70/mo",
            summary: "The most balanced plan for active users. More bots, more simulations, and better execution depth. Monthly trading volume: $100,000.",
            tier_value: 2,
            featured: true,
        },
        UpgradePlan {
            id: "advanced",
            name: "Advanced",
            monthly_price: "$69.70/mo",
            summary: "Higher throughput, stronger research limits, and better support posture. Monthly trading volume: $250,000.",
            tier_value: 3,
            featured: false,
        },
        UpgradePlan {
            id: "vip",
            name: "VIP",
            monthly_price: "$99.70/mo",
            summary: "Large-scale retail access with premium limits and expanded operational headroom. Monthly trading volume: $750,000.",
            tier_value: 4,
            featured: false,
        },
        // Fund (tier 5) is intentionally NOT listed as a self-serve
        // upgrade option. It still exists as a backend tier and gets
        // every Business workspace feature (the dashboard gate is
        // `tier >= 5`, so Fund accounts see the same panels as
        // Enterprise). Provisioning is sales-assisted or done by an
        // operator — same path the user takes for Enterprise.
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
        ("basic", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 399,70/ano".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(399.70 / 12.0, pricing_region)
            )
        }
        ("pro", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 969,70/ano".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(969.70 / 12.0, pricing_region)
            )
        }
        ("advanced", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 1.929,70/ano".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(1929.70 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::BrazilBrl) => "R$ 2.749,70/ano".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::BrazilBrl) => {
            format!(
                "{}/mês",
                format_region_amount(2749.70 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 1,699/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!("{}/mo", format_region_amount(1699.0 / 12.0, pricing_region))
        }
        ("pro", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 3,899/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!("{}/mo", format_region_amount(3899.0 / 12.0, pricing_region))
        }
        ("advanced", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 7,899/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!("{}/mo", format_region_amount(7899.0 / 12.0, pricing_region))
        }
        ("vip", "annual", DisplayPricingRegion::MexicoMxn) => "MX$ 11,299/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::MexicoMxn) => {
            format!(
                "{}/mo",
                format_region_amount(11299.0 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::ColombiaCop) => "COP$ 283.900/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(283900.0 / 12.0, pricing_region)
            )
        }
        ("pro", "annual", DisplayPricingRegion::ColombiaCop) => "COP$ 649.900/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(649900.0 / 12.0, pricing_region)
            )
        }
        ("advanced", "annual", DisplayPricingRegion::ColombiaCop) => {
            "COP$ 1.313.900/yr".to_string()
        }
        ("advanced", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(1313900.0 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::ColombiaCop) => "COP$ 1.875.900/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::ColombiaCop) => {
            format!(
                "{}/mo",
                format_region_amount(1875900.0 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 90.990/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(90990.0 / 12.0, pricing_region)
            )
        }
        ("pro", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 218.990/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(218990.0 / 12.0, pricing_region)
            )
        }
        ("advanced", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 437.990/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(437990.0 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::ChileClp) => "CLP$ 626.990/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::ChileClp) => {
            format!(
                "{}/mo",
                format_region_amount(626990.0 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::PeruPen) => "S/ 279.70/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::PeruPen) => {
            format!("{}/mo", format_region_amount(279.70 / 12.0, pricing_region))
        }
        ("pro", "annual", DisplayPricingRegion::PeruPen) => "S/ 659.70/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::PeruPen) => {
            format!("{}/mo", format_region_amount(659.70 / 12.0, pricing_region))
        }
        ("advanced", "annual", DisplayPricingRegion::PeruPen) => "S/ 1,319.70/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::PeruPen) => {
            format!(
                "{}/mo",
                format_region_amount(1319.70 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::PeruPen) => "S/ 1,929.70/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::PeruPen) => {
            format!(
                "{}/mo",
                format_region_amount(1929.70 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 69.70/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!("{}/mo", format_region_amount(69.70 / 12.0, pricing_region))
        }
        ("pro", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 159.70/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!("{}/mo", format_region_amount(159.70 / 12.0, pricing_region))
        }
        ("advanced", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 319.70/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!("{}/mo", format_region_amount(319.70 / 12.0, pricing_region))
        }
        ("vip", "annual", DisplayPricingRegion::ArgentinaUsd) => "US$ 459.70/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::ArgentinaUsd) => {
            format!("{}/mo", format_region_amount(459.70 / 12.0, pricing_region))
        }
        ("basic", "annual", DisplayPricingRegion::CanadaCad) => "CA$ 199.70/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::CanadaCad) => {
            format!("{}/mo", format_region_amount(199.70 / 12.0, pricing_region))
        }
        ("pro", "annual", DisplayPricingRegion::CanadaCad) => "CA$ 489.70/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::CanadaCad) => {
            format!("{}/mo", format_region_amount(489.70 / 12.0, pricing_region))
        }
        ("advanced", "annual", DisplayPricingRegion::CanadaCad) => "CA$ 969.70/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::CanadaCad) => {
            format!("{}/mo", format_region_amount(969.70 / 12.0, pricing_region))
        }
        ("vip", "annual", DisplayPricingRegion::CanadaCad) => "CA$ 1,389.70/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::CanadaCad) => {
            format!(
                "{}/mo",
                format_region_amount(1389.70 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::EurozoneEur) => "€139,70/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::EurozoneEur) => {
            format!("{}/mo", format_region_amount(139.70 / 12.0, pricing_region))
        }
        ("pro", "annual", DisplayPricingRegion::EurozoneEur) => "€319,70/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::EurozoneEur) => {
            format!("{}/mo", format_region_amount(319.70 / 12.0, pricing_region))
        }
        ("advanced", "annual", DisplayPricingRegion::EurozoneEur) => "€649,70/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::EurozoneEur) => {
            format!("{}/mo", format_region_amount(649.70 / 12.0, pricing_region))
        }
        ("vip", "annual", DisplayPricingRegion::EurozoneEur) => "€939,70/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::EurozoneEur) => {
            format!("{}/mo", format_region_amount(939.70 / 12.0, pricing_region))
        }
        ("basic", "annual", DisplayPricingRegion::AustraliaAud) => "A$ 219.70/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::AustraliaAud) => {
            format!("{}/mo", format_region_amount(219.70 / 12.0, pricing_region))
        }
        ("pro", "annual", DisplayPricingRegion::AustraliaAud) => "A$ 509.70/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::AustraliaAud) => {
            format!("{}/mo", format_region_amount(509.70 / 12.0, pricing_region))
        }
        ("advanced", "annual", DisplayPricingRegion::AustraliaAud) => "A$ 1,019.70/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::AustraliaAud) => {
            format!(
                "{}/mo",
                format_region_amount(1019.70 / 12.0, pricing_region)
            )
        }
        ("vip", "annual", DisplayPricingRegion::AustraliaAud) => "A$ 1,469.70/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::AustraliaAud) => {
            format!(
                "{}/mo",
                format_region_amount(1469.70 / 12.0, pricing_region)
            )
        }
        ("basic", "annual", DisplayPricingRegion::GlobalUsd) => "$149.70/yr".to_string(),
        ("basic", "annual_installments", DisplayPricingRegion::GlobalUsd) => {
            "$12.48/mo".to_string()
        }
        ("pro", "annual", DisplayPricingRegion::GlobalUsd) => "$349.70/yr".to_string(),
        ("pro", "annual_installments", DisplayPricingRegion::GlobalUsd) => "$29.14/mo".to_string(),
        ("advanced", "annual", DisplayPricingRegion::GlobalUsd) => "$709.70/yr".to_string(),
        ("advanced", "annual_installments", DisplayPricingRegion::GlobalUsd) => {
            "$59.14/mo".to_string()
        }
        ("vip", "annual", DisplayPricingRegion::GlobalUsd) => "$999.70/yr".to_string(),
        ("vip", "annual_installments", DisplayPricingRegion::GlobalUsd) => "$83.31/mo".to_string(),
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

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn affiliate_program_cta(language: Language) -> Element {
    rsx! {
        Link {
            class: "btn btn-primary-custom",
            to: Route::AffiliateRoute { lang: language },
            { t(language, "profile.section.affiliate.cta") }
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn affiliate_program_cta(_language: Language) -> Element {
    rsx!()
}
