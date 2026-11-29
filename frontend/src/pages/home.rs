#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use js_sys::Math;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::{
    decoded_query_param, encode_query_value, navigate_to_checkout_url, navigate_to_internal_path,
};
use serde::Deserialize;

use crate::{
    components::billing_cycle_selector::{BillingCycle, BillingCycleSelector},
    components::icon::Icon,
    components::live_candle_graph::{BotRealtimeSnapshot, DataSource, LiveCandleGraph},
    i18n::{t, Language},
    seo::{apply_seo, home_seo},
};

/// The five pipeline gates: `(name, meta, body, three checks)`.
///
/// Ordered, and the order is the argument — this is the same sequence the
/// lifecycle gate in the backend enforces, so the section is a description of
/// the product rather than a marketing narrative laid over it.
#[allow(clippy::type_complexity)]
const PIPELINE_STAGES: [(&str, &str, &str, [&str; 3]); 5] = [
    (
        "home.pipeline.backtest.name",
        "home.pipeline.backtest.meta",
        "home.pipeline.backtest.body",
        [
            "home.pipeline.backtest.p1",
            "home.pipeline.backtest.p2",
            "home.pipeline.backtest.p3",
        ],
    ),
    (
        "home.pipeline.montecarlo.name",
        "home.pipeline.montecarlo.meta",
        "home.pipeline.montecarlo.body",
        [
            "home.pipeline.montecarlo.p1",
            "home.pipeline.montecarlo.p2",
            "home.pipeline.montecarlo.p3",
        ],
    ),
    (
        "home.pipeline.walkforward.name",
        "home.pipeline.walkforward.meta",
        "home.pipeline.walkforward.body",
        [
            "home.pipeline.walkforward.p1",
            "home.pipeline.walkforward.p2",
            "home.pipeline.walkforward.p3",
        ],
    ),
    (
        "home.pipeline.paper.name",
        "home.pipeline.paper.meta",
        "home.pipeline.paper.body",
        [
            "home.pipeline.paper.p1",
            "home.pipeline.paper.p2",
            "home.pipeline.paper.p3",
        ],
    ),
    (
        "home.pipeline.live.name",
        "home.pipeline.live.meta",
        "home.pipeline.live.body",
        [
            "home.pipeline.live.p1",
            "home.pipeline.live.p2",
            "home.pipeline.live.p3",
        ],
    ),
];

/// The exchanges a user can connect trade-only keys for: one per backend
/// `*_connect` module. Plain names, not logos: we are not licensed to
/// reproduce exchange marks, and a logo wall reads as endorsement.
const SAFETY_VENUES: [&str; 9] = [
    "Binance", "Bybit", "OKX", "Bitget", "KuCoin", "MEXC", "Coinbase", "Kraken", "BloFin",
];

/// The custody guarantees, as i18n keys.
const SAFETY_FACTS: [&str; 4] = [
    "home.safety.fact_encryption",
    "home.safety.fact_hash",
    "home.safety.fact_withdrawal",
    "home.safety.fact_scoped",
];

/// The risk controls that sit under the drawdown chart: `(icon, label key)`.
const RISK_CONTROLS: [(&str, &str); 6] = [
    ("hand", "home.safety.control_stop"),
    ("target", "home.safety.control_take"),
    ("move-horizontal", "home.safety.control_trailing"),
    ("percent", "home.safety.control_portfolio"),
    ("zap", "home.safety.control_breaker"),
    ("clock", "home.safety.control_time"),
];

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
    let major = if divisor > 0 { abs_minor / divisor } else { abs_minor };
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

#[component]
pub fn HomePage(lang: Language) -> Element {
    let language = lang;
    let lang_path = language.as_path().to_string();
    let login_href = format!("/{}/login", lang_path);
    let register_href = format!("/{}/register", lang_path);
    // The hero's CTA: sign up, then land in the arbitrage terminal.
    let terminal_href = format!(
        "/{}/register?next={}",
        lang_path,
        crate::utils::post_login::ARBITRAGE
    );
    let preview = crate::components::terminal::preview::use_preview();
    let venue_count = match &*preview.read() {
        crate::components::terminal::preview::PreviewState::Ready(p) if p.venue_count > 0 => Some(p.venue_count),
        _ => None,
    };

    let seo_content = home_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    // The live paper-bot chart in the Bots section: one pair, drawn once
    // per visit, on the public exchange feed.
    let live_symbol = use_signal(|| "btcusdt".to_string());
    let mut live_pair_display = use_signal(|| "BTC/USDT".to_string());
    let mut change_label = use_signal(String::new);
    let landing_bot = use_signal(|| Option::<LandingBotContext>::None);
    let mut bot_snapshot = use_signal(BotRealtimeSnapshot::default);
    let mut pricing_region = use_signal(|| {
        if matches!(language, Language::PtBr) {
            DisplayPricingRegion::BrazilBrl
        } else {
            DisplayPricingRegion::GlobalUsd
        }
    });
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![pricing_region];
            move || {
                pricing_region.set(detect_display_pricing_region());
            }
        });

        use_effect({
            to_owned![landing_bot, live_symbol, live_pair_display, change_label, bot_snapshot];
            move || {
                spawn_local({
                    to_owned![landing_bot, live_symbol, live_pair_display, change_label, bot_snapshot];
                    async move {
                        // Drawn once per visit. It used to re-draw every 25 s,
                        // which moved content under the reader with no way to
                        // pause it (WCAG 2.2.2).
                        rotate_landing_bot(&mut landing_bot, &mut live_symbol, &mut live_pair_display, &mut change_label, &mut bot_snapshot, None).await;
                    }
                });
            }
        });

        use_effect({
            to_owned![landing_bot, bot_snapshot];
            move || {
                let Some(bot) = landing_bot.read().clone() else {
                    return;
                };
                if bot.use_binance_stream {
                    return;
                }
                spawn_local(async move {
                    if let Some(indicators) = fetch_landing_bot_indicators(&bot.id).await {
                        let current_snapshot = bot_snapshot.read().clone();
                        bot_snapshot.set(merge_bot_snapshots(current_snapshot, indicators));
                    }
                });
            }
        });
    }

    let hero_chart_source = landing_bot.read().clone().map(|bot| {
        let interval = if bot.binance_interval.is_empty() { "1m".to_string() } else { bot.binance_interval.clone() };
        if bot.use_binance_stream {
            DataSource::Binance { symbol: normalize_binance_symbol(&bot.symbol), interval }
        } else {
            DataSource::TradingBot {
                bot_id: bot.id.clone(),
                ws_url: bot.ws_url.clone(),
                symbol: Some(normalize_binance_symbol(&bot.symbol)),
                interval: Some(interval),
            }
        }
    });

    // Default to the "yearly, paid per month" cycle so the lower per-month price leads.
    // The pay-once "yearly upfront" option is hidden on the landing page (shown only when a
    // reseller offer that is billed annually is active — see the selector below).
    let mut billing_period = use_signal(|| BillingCycle::AnnualInstallments);
    // Whether the Basic / VIP / Enterprise cards are expanded. Collapsed by
    // default so the grid opens on a three-way choice, not a six-way one.
    let mut show_all_plans = use_signal(|| false);
    let mut selected_payment = use_signal(|| "stripe".to_string());
    let selected_plan = use_signal(|| None::<SelectedPlan>);
    let mut coupon_code = use_signal(String::new);
    let mut checkout_pending = use_signal(|| false);
    let mut checkout_error = use_signal(|| None::<String>);
    let reseller_token = use_signal(reseller_token_from_query);
    let reseller_offer = use_signal(|| Option::<ResellerOffer>::None);
    let reseller_error = use_signal(|| Option::<String>::None);
    let payment_methods = vec![
        PaymentMethod {
            id: "stripe",
            label: t(language, "home.pay.card.label"),
            detail: t(language, "home.pay.card.detail"),
        },
        PaymentMethod {
            id: "crypto",
            label: t(language, "home.pay.crypto.label"),
            detail: t(language, "home.pay.crypto.detail"),
        },
        PaymentMethod {
            id: "performance",
            label: t(language, "home.pay.performance.label"),
            detail: t(language, "home.pay.performance.detail"),
        },
    ];

    let current_pricing_region = *pricing_region.read();
    let mut plans: Vec<PricingPlan> = vec![
        PricingPlan {
            id: "free",
            tier: "Free",
            monthly_amount: "$0",
            monthly_value: Some(0.0),
            annual_amount: "$0",
            annual_value: Some(0.0),
            period: t(language, "home.pricing.free.period"),
            features: vec![
                t(language, "home.pricing.features.trial_pro"),
                t(language, "home.pricing.features.bot3"),
                t(language, "home.pricing.features.sim10"),
                t(language, "home.pricing.features.backtest10"),
                t(language, "home.pricing.features.wf5"),
                t(language, "home.pricing.features.sweep25"),
                t(language, "home.pricing.features.exchange1"),
                t(language, "home.pricing.features.datasets1"),
                t(language, "home.pricing.features.volume10000"),
            ],
            cta: t(language, "home.pricing.cta.start_free"),
            secondary_cta: None,
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "basic",
            tier: t(language, "home.pricing.basic.tier"),
            monthly_amount: "$14.70",
            monthly_value: Some(14.7),
            annual_amount: "$149.70",
            annual_value: Some(149.7),
            period: t(language, "home.pricing.basic.period"),
            features: vec![
                t(language, "home.pricing.features.bot6"),
                t(language, "home.pricing.features.sim25"),
                t(language, "home.pricing.features.backtest25"),
                t(language, "home.pricing.features.wf6"),
                t(language, "home.pricing.features.sweep60"),
                t(language, "home.pricing.features.exchange2"),
                t(language, "home.pricing.features.datasets3"),
                t(language, "home.pricing.features.volume25000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            secondary_cta: None,
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "pro",
            tier: t(language, "home.pricing.pro.tier"),
            monthly_amount: "$34.70",
            monthly_value: Some(34.7),
            annual_amount: "$349.70",
            annual_value: Some(349.7),
            period: t(language, "home.pricing.pro.period"),
            features: vec![
                t(language, "home.pricing.features.bot15"),
                t(language, "home.pricing.features.sim100"),
                t(language, "home.pricing.features.backtest100"),
                t(language, "home.pricing.features.wf8"),
                t(language, "home.pricing.features.sweep200"),
                t(language, "home.pricing.features.exchange3"),
                t(language, "home.pricing.features.datasets10"),
                t(language, "home.pricing.features.volume100000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            // The 14-day trial is a Pro trial, so it belongs on the Pro card as a
            // side-by-side alternative to buying outright.
            secondary_cta: Some(t(language, "home.pricing.cta.start_trial")),
            primary: true,
            featured: true,
            contact: false,
        },
        PricingPlan {
            id: "advanced",
            tier: t(language, "home.pricing.advanced.tier"),
            monthly_amount: "$69.70",
            monthly_value: Some(69.7),
            annual_amount: "$709.70",
            annual_value: Some(709.7),
            period: t(language, "home.pricing.advanced.period"),
            features: vec![
                t(language, "home.pricing.features.bot40"),
                t(language, "home.pricing.features.sim250"),
                t(language, "home.pricing.features.backtest250"),
                t(language, "home.pricing.features.wf10"),
                t(language, "home.pricing.features.sweep600"),
                t(language, "home.pricing.features.exchange5"),
                t(language, "home.pricing.features.datasets20"),
                t(language, "home.pricing.features.volume250000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            secondary_cta: None,
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "vip",
            tier: t(language, "home.pricing.vip.tier"),
            monthly_amount: "$99.70",
            monthly_value: Some(99.7),
            annual_amount: "$999.70",
            annual_value: Some(999.7),
            period: t(language, "home.pricing.vip.period"),
            features: vec![
                t(language, "home.pricing.features.bot75"),
                t(language, "home.pricing.features.sim1000"),
                t(language, "home.pricing.features.backtest1000"),
                t(language, "home.pricing.features.wf12"),
                t(language, "home.pricing.features.sweep1500"),
                t(language, "home.pricing.features.exchange8"),
                t(language, "home.pricing.features.datasets20"),
                t(language, "home.pricing.features.volume750000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            secondary_cta: None,
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "fund",
            tier: t(language, "home.pricing.fund.tier"),
            monthly_amount: "$169.70",
            monthly_value: Some(169.7),
            annual_amount: "$1,729.70",
            annual_value: Some(1729.7),
            period: t(language, "home.pricing.fund.period"),
            features: vec![
                t(language, "home.pricing.features.unlimited"),
                t(language, "home.pricing.features.sim1000"),
                t(language, "home.pricing.features.backtest1000"),
                t(language, "home.pricing.features.volume800000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            secondary_cta: None,
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "enterprise",
            tier: t(language, "home.pricing.enterprise.tier"),
            monthly_amount: t(language, "home.pricing.enterprise.amount"),
            monthly_value: None,
            annual_amount: t(language, "home.pricing.enterprise.amount"),
            annual_value: None,
            period: t(language, "home.pricing.enterprise.period"),
            features: vec![
                t(language, "home.pricing.features.fund_tools"),
                t(language, "home.pricing.features.custom_infra"),
                t(language, "home.pricing.features.dedicated_support"),
                t(language, "home.pricing.features.whitelabel_api"),
                t(language, "home.pricing.features.volume_unlimited"),
            ],
            cta: t(language, "home.pricing.cta.contact"),
            secondary_cta: None,
            primary: false,
            featured: false,
            contact: true,
        },
    ]
    .into_iter()
    .filter(|plan| {
        plan.id != "api_license"
            && plan.id != "fund"
            && !plan.tier.to_ascii_lowercase().contains("api license")
    })
    .collect();
    if matches!(current_pricing_region, DisplayPricingRegion::BrazilBrl) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "R$ 39,70";
                    plan.monthly_value = Some(39.7);
                    plan.annual_amount = "R$ 399,70";
                    plan.annual_value = Some(399.7);
                }
                "pro" => {
                    plan.monthly_amount = "R$ 94,70";
                    plan.monthly_value = Some(94.7);
                    plan.annual_amount = "R$ 969,70";
                    plan.annual_value = Some(969.7);
                }
                "advanced" => {
                    plan.monthly_amount = "R$ 189,70";
                    plan.monthly_value = Some(189.7);
                    plan.annual_amount = "R$ 1.929,70";
                    plan.annual_value = Some(1929.7);
                }
                "vip" => {
                    plan.monthly_amount = "R$ 269,70";
                    plan.monthly_value = Some(269.7);
                    plan.annual_amount = "R$ 2.749,70";
                    plan.annual_value = Some(2749.7);
                }
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::MexicoMxn) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "MX$ 169";
                    plan.monthly_value = Some(169.0);
                    plan.annual_amount = "MX$ 1,699";
                    plan.annual_value = Some(1699.0);
                }
                "pro" => {
                    plan.monthly_amount = "MX$ 389";
                    plan.monthly_value = Some(389.0);
                    plan.annual_amount = "MX$ 3,899";
                    plan.annual_value = Some(3899.0);
                }
                "advanced" => {
                    plan.monthly_amount = "MX$ 779";
                    plan.monthly_value = Some(779.0);
                    plan.annual_amount = "MX$ 7,899";
                    plan.annual_value = Some(7899.0);
                }
                "vip" => {
                    plan.monthly_amount = "MX$ 1,109";
                    plan.monthly_value = Some(1109.0);
                    plan.annual_amount = "MX$ 11,299";
                    plan.annual_value = Some(11299.0);
                }
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ColombiaCop) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "COP$ 27.900";
                    plan.monthly_value = Some(27_900.0);
                    plan.annual_amount = "COP$ 283.900";
                    plan.annual_value = Some(283900.0);
                }
                "pro" => {
                    plan.monthly_amount = "COP$ 63.900";
                    plan.monthly_value = Some(63_900.0);
                    plan.annual_amount = "COP$ 649.900";
                    plan.annual_value = Some(649900.0);
                }
                "advanced" => {
                    plan.monthly_amount = "COP$ 128.900";
                    plan.monthly_value = Some(128_900.0);
                    plan.annual_amount = "COP$ 1.313.900";
                    plan.annual_value = Some(1313900.0);
                }
                "vip" => {
                    plan.monthly_amount = "COP$ 183.900";
                    plan.monthly_value = Some(183_900.0);
                    plan.annual_amount = "COP$ 1.875.900";
                    plan.annual_value = Some(1875900.0);
                }
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ChileClp) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "CLP$ 8.990";
                    plan.monthly_value = Some(8_990.0);
                    plan.annual_amount = "CLP$ 90.990";
                    plan.annual_value = Some(90990.0);
                }
                "pro" => {
                    plan.monthly_amount = "CLP$ 21.490";
                    plan.monthly_value = Some(21_490.0);
                    plan.annual_amount = "CLP$ 218.990";
                    plan.annual_value = Some(218990.0);
                }
                "advanced" => {
                    plan.monthly_amount = "CLP$ 42.990";
                    plan.monthly_value = Some(42_990.0);
                    plan.annual_amount = "CLP$ 437.990";
                    plan.annual_value = Some(437990.0);
                }
                "vip" => {
                    plan.monthly_amount = "CLP$ 61.490";
                    plan.monthly_value = Some(61_490.0);
                    plan.annual_amount = "CLP$ 626.990";
                    plan.annual_value = Some(626990.0);
                }
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::PeruPen) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "S/ 27.70";
                    plan.monthly_value = Some(27.7);
                    plan.annual_amount = "S/ 279.70";
                    plan.annual_value = Some(279.7);
                }
                "pro" => {
                    plan.monthly_amount = "S/ 64.70";
                    plan.monthly_value = Some(64.7);
                    plan.annual_amount = "S/ 659.70";
                    plan.annual_value = Some(659.7);
                }
                "advanced" => {
                    plan.monthly_amount = "S/ 129.70";
                    plan.monthly_value = Some(129.7);
                    plan.annual_amount = "S/ 1,319.70";
                    plan.annual_value = Some(1319.7);
                }
                "vip" => {
                    plan.monthly_amount = "S/ 189.70";
                    plan.monthly_value = Some(189.7);
                    plan.annual_amount = "S/ 1,929.70";
                    plan.annual_value = Some(1929.7);
                }
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::ArgentinaUsd) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "US$ 6.70";
                    plan.monthly_value = Some(6.7);
                    plan.annual_amount = "US$ 69.70";
                    plan.annual_value = Some(69.7);
                }
                "pro" => {
                    plan.monthly_amount = "US$ 15.70";
                    plan.monthly_value = Some(15.7);
                    plan.annual_amount = "US$ 159.70";
                    plan.annual_value = Some(159.7);
                }
                "advanced" => {
                    plan.monthly_amount = "US$ 31.70";
                    plan.monthly_value = Some(31.7);
                    plan.annual_amount = "US$ 319.70";
                    plan.annual_value = Some(319.7);
                }
                "vip" => {
                    plan.monthly_amount = "US$ 44.70";
                    plan.monthly_value = Some(44.7);
                    plan.annual_amount = "US$ 459.70";
                    plan.annual_value = Some(459.7);
                }
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::CanadaCad) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "CA$ 19.70";
                    plan.monthly_value = Some(19.7);
                    plan.annual_amount = "CA$ 199.70";
                    plan.annual_value = Some(199.7);
                }
                "pro" => {
                    plan.monthly_amount = "CA$ 47.70";
                    plan.monthly_value = Some(47.7);
                    plan.annual_amount = "CA$ 489.70";
                    plan.annual_value = Some(489.7);
                }
                "advanced" => {
                    plan.monthly_amount = "CA$ 94.70";
                    plan.monthly_value = Some(94.7);
                    plan.annual_amount = "CA$ 969.70";
                    plan.annual_value = Some(969.7);
                }
                "vip" => {
                    plan.monthly_amount = "CA$ 136.70";
                    plan.monthly_value = Some(136.7);
                    plan.annual_amount = "CA$ 1,389.70";
                    plan.annual_value = Some(1389.7);
                }
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::EurozoneEur) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "€13,70";
                    plan.monthly_value = Some(13.7);
                    plan.annual_amount = "€139,70";
                    plan.annual_value = Some(139.7);
                }
                "pro" => {
                    plan.monthly_amount = "€31,70";
                    plan.monthly_value = Some(31.7);
                    plan.annual_amount = "€319,70";
                    plan.annual_value = Some(319.7);
                }
                "advanced" => {
                    plan.monthly_amount = "€63,70";
                    plan.monthly_value = Some(63.7);
                    plan.annual_amount = "€649,70";
                    plan.annual_value = Some(649.7);
                }
                "vip" => {
                    plan.monthly_amount = "€91,70";
                    plan.monthly_value = Some(91.7);
                    plan.annual_amount = "€939,70";
                    plan.annual_value = Some(939.7);
                }
                _ => {}
            }
        }
    } else if matches!(current_pricing_region, DisplayPricingRegion::AustraliaAud) {
        for plan in plans.iter_mut() {
            match plan.id {
                "basic" => {
                    plan.monthly_amount = "A$ 21.70";
                    plan.monthly_value = Some(21.7);
                    plan.annual_amount = "A$ 219.70";
                    plan.annual_value = Some(219.7);
                }
                "pro" => {
                    plan.monthly_amount = "A$ 49.70";
                    plan.monthly_value = Some(49.7);
                    plan.annual_amount = "A$ 509.70";
                    plan.annual_value = Some(509.7);
                }
                "advanced" => {
                    plan.monthly_amount = "A$ 99.70";
                    plan.monthly_value = Some(99.7);
                    plan.annual_amount = "A$ 1,019.70";
                    plan.annual_value = Some(1019.7);
                }
                "vip" => {
                    plan.monthly_amount = "A$ 143.70";
                    plan.monthly_value = Some(143.7);
                    plan.annual_amount = "A$ 1,469.70";
                    plan.annual_value = Some(1469.7);
                }
                _ => {}
            }
        }
    }

    let current_billing = *billing_period.read();
    let current_payment = selected_payment.read().clone();
    let chosen_plan = selected_plan.read().clone();
    let selected_summary = chosen_plan.as_ref().and_then(|selection| {
        plans.iter().find(|p| p.id == selection.id).map(|plan| {
            let (amount, suffix) = display_amount(plan, current_billing, current_pricing_region);
            let detail_text = billing_detail_text(plan, current_billing, current_pricing_region, language);
            (
                selection.clone(),
                amount,
                suffix,
                detail_text,
            )
        })
    });

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![reseller_token, reseller_offer, reseller_error, billing_period, selected_plan];
            let plans = plans.clone();
            move || {
                if let Some(token) = reseller_token.read().clone() {
                    let plans = plans.clone();
                    spawn_local(async move {
                        match fetch_reseller_offer(&token).await {
                            Ok(offer) => {
                                if offer.billing_period == "annual" {
                                    billing_period.set(BillingCycle::AnnualUpfront);
                                } else {
                                    billing_period.set(BillingCycle::Monthly);
                                }
                                if let Some(plan) = plans.iter().find(|p| p.id == offer.tier.as_str()) {
                                    selected_plan.set(Some(SelectedPlan {
                                        id: plan.id.to_string(),
                                        tier: plan.tier.to_string(),
                                    }));
                                }
                                reseller_offer.set(Some(offer));
                                reseller_error.set(None);
                            }
                            Err(err) => {
                                reseller_error.set(Some(err));
                            }
                        }
                    });
                }
            }
        });
    }

    // The hero float reads the same delayed snapshot as the terminal panel.
    let venue_status: Option<String> = match &*preview.read() {
        crate::components::terminal::preview::PreviewState::Ready(p) if !p.venues.is_empty() => Some(
            t(language, "home.arbp.venues")
                .replace("{n}", &p.venue_count.to_string())
                .replace("{ok}", &p.venues_ok.to_string()),
        ),
        _ => None,
    };
    let hero_title = match venue_count {
        Some(n) => t(language, "home.arbp.title").replace("{n}", &n.to_string()),
        None => t(language, "home.arbp.title_fallback").to_string(),
    };
    let hero_sub = match venue_count {
        Some(n) => t(language, "home.v2.hero.sub").replace("{n}", &n.to_string()),
        None => t(language, "home.v3.hero.sub_fallback").to_string(),
    };

    rsx! {
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks.
        div {
            class: "ag-home",

            // HERO: the pain, the fix, one action, and the object. The float is
            // the only live fact over the object: the feed status.
            section { class: "ag-hero", "data-eq-hero3d-host": "1",
                div { class: "ag-hero__field", aria_hidden: "true" }
                div { class: "ag-wrap ag-hero__grid",
                    div { class: "ag-hero__copy",
                        h1 { class: "ag-hero__title", "{hero_title}" }
                        p { class: "ag-hero__sub", "{hero_sub}" }
                        div { class: "ag-hero__actions",
                            a { class: "ag-btn ag-btn--primary", href: "{terminal_href}",
                                { t(language, "home.arbp.cta") }
                                Icon { name: "arrow-right", size: 16 }
                            }
                            a { class: "ag-btn ag-btn--ghost", href: "/{lang_path}/arbitrage-terminal/", { t(language, "home.v2.hero.cta2") } }
                        }
                        p { class: "ag-hero__note", { t(language, "home.cta.free_note") } }
                    }
                    div { class: "ag-hero__stage",
                        div { class: "ag-hero3d", "data-eq-hero3d": "1", aria_hidden: "true",
                            div { class: "ag-hero3d__still" }
                        }
                        div { class: "ag-float ag-float--a",
                            span { class: "ag-led" }
                            span {
                                match venue_status.clone() {
                                    Some(s) => rsx! { "{s}" },
                                    None => rsx! { { t(language, "home.v2.float.delayed") } },
                                }
                            }
                        }
                    }
                }
            }

            // THE AI AGENT (in development): it reads the web, news and posts on
            // X and makes the call, then faces the same tests as any bot. The tag
            // stays until it ships; nothing here describes a live result.
            section { class: "ag-ai", id: "ai",
                div { class: "ag-wrap",
                    div { class: "ag-head ag-head--split ag-ai__head",
                        div {
                            p { class: "ag-ai__tag", span { class: "ag-led" } { t(language, "home.ai.tag") } }
                            h2 { class: "ag-h2", { t(language, "home.ai.title") } }
                        }
                        p { class: "ag-lede", { t(language, "home.ai.sub") } }
                    }
                    ol { class: "ag-ai__steps",
                        for (num, title, body) in [
                            ("01", "home.ai.s1.title", "home.ai.s1.body"),
                            ("02", "home.ai.s2.title", "home.ai.s2.body"),
                            ("03", "home.ai.s3.title", "home.ai.s3.body"),
                        ] {
                            li { class: "ag-ai__step", key: "{num}",
                                span { class: "ag-ai__num", aria_hidden: "true", "{num}" }
                                h3 { class: "ag-h3", { t(language, title) } }
                                p { { t(language, body) } }
                            }
                        }
                    }
                }
            }

            // THE BOTS TERMINAL: the pitch beside a paper bot running on live
            // exchange prices. No P&L and no trade count: a number without the
            // same period's buy-and-hold beside it is not shown.
            section { class: "ag-section ag-desk", id: "bots",
                div { class: "ag-wrap ag-desk__grid",
                    div { class: "ag-desk__copy",
                        h2 { class: "ag-h2", { t(language, "home.live_hero.title") } }
                        p { class: "ag-lede", { t(language, "home.live_hero.subtitle") } }
                        div { class: "ag-desk__actions",
                            a { class: "ag-btn ag-btn--primary", href: "{register_href}",
                                { t(language, "home.cta.start") }
                                Icon { name: "arrow-right", size: 16 }
                            }
                            a { class: "ag-btn ag-btn--ghost", href: "#pipeline", { t(language, "home.cta.learn") } }
                        }
                    }
                    div { class: "ag-term",
                        div { class: "ag-term__bar",
                            span { class: "ag-term__name", "{live_pair_display.read()}" }
                            span { class: "ag-term__mode",
                                span { class: "ag-led" }
                                { t(language, "home.v3.live.mode") }
                            }
                        }
                        div { class: "ag-term__chart hero-signal-chart",
                            if let Some(source) = hero_chart_source.clone() {
                                LiveCandleGraph {
                                    source,
                                    height: 340,
                                    on_bot_snapshot: move |snapshot: BotRealtimeSnapshot| {
                                        if let Some(symbol) = snapshot.symbol.clone() {
                                            live_pair_display.set(format_market_symbol(&symbol));
                                        }
                                        if let Some(change) = snapshot.change_24h {
                                            change_label.set(format!("{change:+.2}% 24h"));
                                        }
                                        let current_snapshot = bot_snapshot.read().clone();
                                        bot_snapshot.set(merge_bot_snapshots(current_snapshot, snapshot));
                                    },
                                }
                            } else {
                                p { class: "ag-term__wait", { t(language, "home.v3.live.wait") } }
                            }
                        }
                        p { class: "ag-term__foot",
                            span { { t(language, "home.v3.live.foot") } }
                            span { class: "ag-term__change", "{change_label.read()}" }
                        }
                    }
                }
            }

            // THE LEDGER: what our own research found, failures included.
            // Numbers come verbatim from the research record: never round or
            // improve them.
            section { class: "ag-section ag-proof", id: "ledger",
                div { class: "ag-wrap",
                    div { class: "ag-head ag-head--split",
                        h2 { class: "ag-h2", { t(language, "home.ledger.title") } }
                        p { class: "ag-lede", { t(language, "home.ledger.subtitle") } }
                    }
                    div { class: "ag-ledger",
                        table { class: "ag-ledger__t",
                            caption { class: "sr-only", { t(language, "home.ledger.title") } }
                            thead { tr {
                                th { scope: "col", { t(language, "home.ledger.col.test") } }
                                th { scope: "col", { t(language, "home.ledger.col.result") } }
                                th { scope: "col", { t(language, "home.ledger.col.sample") } }
                                th { scope: "col", { t(language, "home.ledger.col.fails") } }
                            } }
                            tbody {
                                for (row, pending) in [("r1", false), ("r2", false), ("r3", false), ("r4", false), ("r5", true)] {
                                    tr {
                                        th { scope: "row", "data-label": t(language, "home.ledger.col.test"), { t(language, ledger_key(row, "test")) } }
                                        td { class: if pending { "ag-ledger__result is-pending" } else { "ag-ledger__result" }, "data-label": t(language, "home.ledger.col.result"), { t(language, ledger_key(row, "result")) } }
                                        td { class: "ag-ledger__sample", "data-label": t(language, "home.ledger.col.sample"), { t(language, ledger_key(row, "sample")) } }
                                        td { "data-label": t(language, "home.ledger.col.fails"), { t(language, ledger_key(row, "fails")) } }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "ag-ledger__foot",
                        p { class: "ag-note", Icon { name: "info", size: 14 } { t(language, "home.ledger.caption") } }
                        a { class: "ag-btn ag-btn--ghost", href: "{register_href}", { t(language, "home.ledger.cta") } }
                    }
                }
            }

            // THE TESTING PIPELINE: the five gates in order, then the verdict
            // in one sentence. The step numbers stay because the order is the
            // point: nothing reaches live without passing the gates before.
            section { class: "ag-section ag-engine", id: "pipeline",
                div { class: "ag-wrap",
                    div { class: "ag-head ag-head--split",
                        h2 { class: "ag-h2", { t(language, "home.engine.title") } }
                        p { class: "ag-lede", { t(language, "home.engine.subtitle") } }
                    }
                    ol { class: "ag-rail",
                        for (position, (name_key, meta_key, body_key, points)) in PIPELINE_STAGES.into_iter().enumerate() {
                            li { class: "ag-rail__step",
                                div { class: "ag-rail__mark",
                                    span { class: "ag-rail__num", "{position + 1:02}" }
                                    span { class: "ag-rail__dot" }
                                }
                                h3 { class: "ag-rail__title", { t(language, name_key) } }
                                p { class: "ag-rail__meta", { t(language, meta_key) } }
                                p { class: "ag-rail__body", { t(language, body_key) } }
                                details { class: "ag-rail__more",
                                    summary { { t(language, "home.pipeline.checks") } Icon { name: "chevron-down", size: 14 } }
                                    ul {
                                        for point_key in points {
                                            li { { t(language, point_key) } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    p { class: "ag-engine__verdict", { t(language, "home.engine.verdict.body") } }
                }
            }

            // CUSTODY AND RISK: the last objection before the close. Plain
            // lists, no icon tiles.
            section { class: "ag-section ag-safety", id: "safety",
                div { class: "ag-wrap",
                    div { class: "ag-head ag-head--split",
                        h2 { class: "ag-h2", { t(language, "home.safety.title") } }
                        p { class: "ag-lede", { t(language, "home.safety.subtitle") } }
                    }
                    div { class: "ag-safety__grid",
                        div { class: "ag-safety__col",
                            h3 { class: "ag-h3", { t(language, "home.safety.keys.title") } }
                            p { class: "ag-card__lede", { t(language, "home.safety.keys.body") } }
                            ul { class: "ag-list",
                                for fact_key in SAFETY_FACTS {
                                    li { { t(language, fact_key) } }
                                }
                                li {
                                    { t(language, "home.safety.keys.venues") }
                                    " "
                                    { SAFETY_VENUES.join(", ") }
                                    "."
                                }
                            }
                        }
                        div { class: "ag-safety__col",
                            h3 { class: "ag-h3", { t(language, "home.safety.risk.title") } }
                            p { class: "ag-card__lede", { t(language, "home.safety.risk.body") } }
                            ul { class: "ag-list",
                                for (_, key) in RISK_CONTROLS {
                                    li { { t(language, key) } }
                                }
                            }
                        }
                    }
                }
            }

            // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
            // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
            // // Pricing
            // section { class: "pricing-section eq-section reveal-on-scroll eq-band eq-band--plate", id: "pricing",
                // div { class: "container",
                    // div { class: "eq-index reveal-item",
                        // span { class: "eq-index__rule" }
                        // span { class: "eq-index__num", "07" }
                        // span { { t(language, "home_extra.pricing") } }
                        // span { class: "eq-index__rule" }
                    // }
                    // div { class: "eq-section__header reveal-item",
                        // h2 { class: "eq-display eq-display--xl", { t(language, "home.pricing.title") } }
                        // p { class: "eq-lede", { t(language, "home.pricing.subtitle") } }
                    // }
                    // if let Some(offer) = reseller_offer.read().clone() {
                        // div { class: "eq-panel eq-panel--accent eq-panel--tight reveal-item",
                            // style: "margin-top: 1rem;",
                            // p { class: "eq-kicker", { t(language, "home.checkout.reseller_detected") } }
                            // p { style: "margin: 0; color: var(--eq-body-ink);",
                                // "Tier "
                                // strong { style: "color: var(--text-light);", "{offer.tier.to_uppercase()}" }
                                // "  •  Billing "
                                // strong { style: "color: var(--text-light);", "{offer.billing_period}" }
                                // "  •  Price "
                                // strong { style: "color: var(--accent-brand-light);", {format!("${:.2}", offer.price_cents as f64 / 100.0)} }
                            // }
                        // }
                    // }
                    // if let Some(err) = reseller_error.read().clone() {
                        // div { class: "alert alert-warning", style: "margin-top: 1rem;", "{err}" }
                    // }
                    // div {
                        // class: "d-flex justify-content-center",
                        // style: "margin-top: 1.5rem;",
                        // div {
                            // class: "eq-panel eq-panel--tight eq-panel--no-crosshair reveal-item pricing-cycle-shell",
                            // style: "width: 100%; max-width: 520px;",
                            // BillingCycleSelector {
                                // lang: language,
                                // selected: current_billing,
                                // on_change: move |value| billing_period.set(value),
                                // title: t(language, "billing_cycle.title"),
                                // monthly_label: t(language, "billing_cycle.monthly"),
                                // annual_upfront_label: t(language, "billing_cycle.annual_upfront"),
                                // annual_installments_label: t(language, "billing_cycle.annual_installments"),
                                // helper_text: Some(t(language, "billing_cycle.helper")),
                                // show_annual_upfront: reseller_offer.read().is_some(),
                            // }
                        // }
                    // }
                    // // Six cards side by side forced a six-way comparison before the
                    // // visitor knew what any of them meant. The three that cover most
                    // // people lead; the rest stay one click away rather than gone, so
                    // // nobody has to hunt for VIP or Enterprise.
                    // div { class: "mt-5 pricing-grid pricing-grid--primary",
                        // for plan in plans.iter().filter(|p| PRIMARY_PLAN_IDS.contains(&p.id)).cloned() {
                            // { pricing_card(plan, lang_path.clone(), current_billing, current_pricing_region, language, selected_plan) }
                        // }
                    // }
                    // if *show_all_plans.read() {
                        // div { class: "pricing-grid pricing-grid--secondary",
                            // for plan in plans.iter().filter(|p| !PRIMARY_PLAN_IDS.contains(&p.id)).cloned() {
                                // { pricing_card(plan, lang_path.clone(), current_billing, current_pricing_region, language, selected_plan) }
                            // }
                        // }
                    // }
                    // div { class: "pricing-toggle-row",
                        // button {
                            // r#type: "button",
                            // class: "pricing-toggle",
                            // aria_expanded: if *show_all_plans.read() { "true" } else { "false" },
                            // onclick: move |_| {
                                // let current = *show_all_plans.read();
                                // show_all_plans.set(!current);
                            // },
                            // if *show_all_plans.read() {
                                // { t(language, "home.pricing.show_fewer") }
                                // Icon { name: "chevron-up" }
                            // } else {
                                // { t(language, "home.pricing.show_all") }
                                // Icon { name: "chevron-down" }
                            // }
                        // }
                    // }
                    // // Trade-volume plan — a SEPARATE billing model, not a fee on top of the
                    // // flat plans above. Pay a % of volume instead of a monthly subscription;
                    // // the rate drops and the capabilities rise as monthly volume grows.
                    // div {
                        // class: "eq-panel reveal-item pricing-volume-plan",
                        // style: "margin-top: 2rem;",
                        // div { class: "pricing-volume-head",
                            // div {
                                // span { class: "eq-pill eq-pill--accent pricing-volume-pill", { t(language, "home.volume_plan.badge") } }
                                // h3 { class: "eq-display eq-display--md pricing-volume-title",
                                    // { t(language, "home.volume_plan.title") }
                                // }
                                // p { class: "pricing-volume-blurb",
                                    // { t(language, "home.volume_plan.blurb") }
                                // }
                            // }
                            // if !VOLUME_PLAN_ENABLED {
                                // span { class: "pricing-volume-soon", { t(language, "home.volume_plan.coming_soon") } }
                            // }
                        // }
                        // div { class: "pricing-volume-grid",
                            // for tier in VOLUME_TIERS.iter() {
                                // div { class: "pricing-volume-rung",
                                    // div { class: "pricing-volume-rate", "{tier.rate}" }
                                    // div { class: "pricing-volume-band",
                                        // match tier.up_to {
                                            // Some(cap) => rsx! {
                                                // { t(language, "home.volume_plan.up_to") }
                                                // " {cap}"
                                                // span { class: "pricing-volume-per", { t(language, "home.volume_plan.per_month") } }
                                            // },
                                            // None => rsx! {
                                                // "{VOLUME_TOP_FLOOR}+"
                                                // span { class: "pricing-volume-per", { t(language, "home.volume_plan.per_month") } }
                                            // },
                                        // }
                                    // }
                                    // div { class: "pricing-volume-equiv",
                                        // { t(language, "home.volume_plan.includes") }
                                        // " "
                                        // strong { { t(language, tier.equivalent_tier_key) } }
                                    // }
                                // }
                            // }
                            // div { class: "pricing-volume-rung",
                                // div { class: "pricing-volume-rate pricing-volume-rate--muted", { t(language, "home.volume_plan.negotiated") } }
                                // div { class: "pricing-volume-band", { t(language, "home.volume_plan.unlimited") } }
                                // div { class: "pricing-volume-equiv",
                                    // { t(language, "home.volume_plan.includes") }
                                    // " "
                                    // strong { { t(language, "home.pricing.enterprise.tier") } }
                                // }
                            // }
                        // }
                        // p { class: "pricing-volume-foot",
                            // Icon { name: "info" }
                            // if VOLUME_PLAN_ENABLED {
                                // { t(language, "home.volume_plan.foot_enabled") }
                            // } else {
                                // { t(language, "home.volume_plan.foot_coming") }
                            // }
                        // }
                    // }
                    // if let Some((selection, selected_amount, selected_suffix, detail_text)) = selected_summary {
                        // div {
                            // class: "eq-panel eq-panel--accent mt-4 reveal-item pricing-selection-shell",
                            // p { class: "eq-kicker", style: "margin-bottom: 0.5rem;", { t(language, "home.checkout.selected_plan") } }
                            // div { class: "d-flex flex-wrap align-items-baseline justify-content-between pricing-selection-header",
                                // style: "gap: 1rem; margin-bottom: 0.6rem;",
                                // h3 { class: "eq-display eq-display--md", "{selection.tier}" }
                                // h3 { class: "eq-display eq-display--md",
                                    // "{selected_amount}"
                                    // span { style: "font-size: 1rem; color: var(--text-muted); margin-left: 0.3rem; font-weight: 500;", "{selected_suffix}" }
                                // }
                            // }
                            // p { style: "color: var(--eq-body-ink); margin: 0 0 1rem;", "{detail_text}" }
                            // if let Some(offer) = reseller_offer.read().clone() {
                                // div { class: "eq-pill eq-pill--accent", style: "margin-bottom: 1rem;",
                                    // { t(language, "home.checkout.reseller_price") }
                                    // strong { {format!("${:.2}", offer.price_cents as f64 / 100.0)} }
                                // }
                            // }
                            // hr { class: "eq-hairline", style: "margin: 1rem 0;" }
                            // p { class: "eq-kicker", style: "margin-bottom: 0.5rem;", { t(language, "home.checkout.coupon_code") } }
                            // div { class: "d-flex pricing-coupon-row", style: "gap: 0.5rem; align-items: center; margin-bottom: 1rem;",
                                // input {
                                    // class: "form-control pricing-coupon-input",
                                    // r#type: "text",
                                    // placeholder: "agontrade10",
                                    // value: "{coupon_code.read()}",
                                    // oninput: move |evt| coupon_code.set(evt.value()),
                                    // style: "max-width: 260px;",
                                // }
                                // span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "home.checkout.optional") } }
                            // }
                            // p { class: "eq-kicker", style: "margin-bottom: 0.5rem;", { t(language, "home.checkout.payment_method") } }
                            // div { class: "payment-method-grid", style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.65rem;",
                                // for method in payment_methods.clone() {
                                    // button {
                                        // r#type: "button",
                                        // class: if current_payment == method.id { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                        // style: "width: 100%; text-align: left; border-radius: 12px; padding: 0.65rem 0.8rem;",
                                        // onclick: move |_| selected_payment.set(method.id.to_string()),
                                        // div { style: "font-weight: 700;", "{method.label}" }
                                        // p { style: "margin: 0; color: rgba(255,255,255,0.7); font-size: 0.9rem;", "{method.detail}" }
                                    // }
                                // }
                            // }
                            // p { style: "margin: 0.75rem 0 0; color: var(--text-muted); font-size: 0.85rem;", { t(language, "home.checkout.methods_note") } }
                            // button {
                                // r#type: "button",
                                // class: "btn btn-primary-custom mt-3",
                                // style: "width: 100%; padding: 0.85rem; border-radius: 12px;",
                                // disabled: *checkout_pending.read(),
                                // onclick: move |_| {
                                    // if *checkout_pending.read() {
                                        // return;
                                    // }
                                    // checkout_pending.set(true);
                                    // checkout_error.set(None);
                                    // #[cfg(target_arch = "wasm32")]
                                    // {
                                        // let billing_value = match current_billing {
                                            // BillingCycle::AnnualUpfront => "annual",
                                            // BillingCycle::AnnualInstallments => "annual_installments",
                                            // BillingCycle::Monthly => "monthly",
                                        // };
                                        // let payment_pref = current_payment.clone();
                                        // let plan_id = selection.id.clone();
                                        // let coupon_value = coupon_code.read().trim().to_string();
                                        // let coupon = if coupon_value.is_empty() {
                                            // None
                                        // } else {
                                            // Some(coupon_value)
                                        // };
                                        // let reseller_token = reseller_token.read().clone();
                                        // wasm_bindgen_futures::spawn_local(async move {
                                            // let result = start_checkout(
                                                // &plan_id,
                                                // billing_value,
                                                // &payment_pref,
                                                // coupon,
                                                // reseller_token,
                                                // language.as_path(),
                                            // )
                                            // .await;
                                            // // On success the tab navigates to the gateway; on
                                            // // error we surface it and re-enable the button.
                                            // if let Err(err) = result {
                                                // web_sys::console::error_1(&JsValue::from_str(&err));
                                                // checkout_error.set(Some(err));
                                            // }
                                            // checkout_pending.set(false);
                                        // });
                                    // }
                                // },
                                // if *checkout_pending.read() {
                                    // Icon { name: "loader", class: "is-spinning".to_string() }
                                    // { t(language, "home.checkout.starting") }
                                // } else {
                                    // { t(language, "home.checkout.proceed") }
                                // }
                            // }
                            // if let Some(err) = checkout_error.read().clone() {
                                // p { style: "margin: 0.75rem 0 0; color: #ff8a8a; font-size: 0.85rem;", "{err}" }
                            // }
                        // }
                    // }
                // }
            // }

            // THE CLOSE: one action, on a horizon of light, then a person to
            // write to. The email is the real team address. Telegram and Discord
            // links were removed on 2026-11-05: the Telegram handle used before
            // was not owned by the team and the Discord invite was a placeholder.
            // Add them back here only once the official team channels exist.
            section { class: "ag-final",
                div { class: "ag-wrap",
                    div { class: "ag-final__panel",
                        div { class: "ag-final__horizon", aria_hidden: "true" }
                        h2 { class: "ag-final__title", { t(language, "home.cta.title") } }
                        p { class: "ag-final__sub", { t(language, "home.cta.subtitle") } }
                        div { class: "ag-final__actions",
                            a { class: "ag-btn ag-btn--primary ag-btn--lg", href: "{terminal_href}",
                                { t(language, "home.arbp.cta") }
                                Icon { name: "arrow-right", size: 16 }
                            }
                            a { class: "ag-btn ag-btn--ghost ag-btn--lg", href: "{register_href}", { t(language, "home.cta.start") } }
                            // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                            // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                            // a { class: "btn btn-outline-custom btn-lg mb-2", href: format!("/{}/pricing", lang_path), { t(language, "home.cta.view_pricing") } }
                        }
                    }
                    div { class: "ag-contact",
                        div {
                            h2 { class: "ag-contact__title", { t(language, "home.contact.title") } }
                            p { { t(language, "home.contact.subtitle") } }
                        }
                        a { class: "ag-contact__link", href: "mailto:contato@agontrade.io",
                            Icon { name: "mail", size: 18 }
                            span { class: "sr-only", { t(language, "home.contact.email") } }
                            span { "contato@agontrade.io" }
                            Icon { name: "arrow-right", size: 16 }
                        }
                    }
                }
            }

            footer { class: "ag-footer",
                div { class: "ag-wrap",
                    div { class: "ag-footer__top",
                        div { class: "ag-footer__brand",
                            a { class: "ag-footer__logo", href: "/{lang_path}/",
                                img { src: "/images/AgonTradeLogoV3(nobg).svg", alt: "", width: "28", height: "28" }
                                span { { t(language, "brand.name") } }
                            }
                            p { { t(language, "home.footer.description") } }
                            div { class: "ag-footer__social",
                                a { href: format!("/{}/business-request", lang_path), aria_label: t(language, "home.footer.social.contact"), title: t(language, "home.footer.social.contact"), Icon { name: "mail", size: 16 } }
                                a { href: format!("/{}/affiliate", lang_path), aria_label: t(language, "home.footer.social.affiliate"), title: t(language, "home.footer.social.affiliate"), Icon { name: "users", size: 16 } }
                                a { href: format!("/{}/answers", lang_path), aria_label: t(language, "home.footer.social.blog"), title: t(language, "home.footer.social.blog"), Icon { name: "newspaper", size: 16 } }
                                a { href: format!("/{}/privacy", lang_path), aria_label: t(language, "home.footer.social.privacy"), title: t(language, "home.footer.social.privacy"), Icon { name: "shield-check", size: 16 } }
                            }
                        }
                        div { class: "ag-footer__cols",
                            { footer_col(t(language, "home.footer.product"), vec![
                                (format!("/{}/tools", lang_path), t(language, "home.nav.features")),
                                // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                // (format!("/{}/pricing", lang_path), t(language, "home.nav.pricing")),
                                (format!("/{}/dashboard", lang_path), t(language, "dashboard.title")),
                                (format!("/{}/analytics", lang_path), t(language, "home.footer.api_docs")),
                                // Crawl entry point for the ~200 asset/exchange
                                // landing pages, which are otherwise reachable only
                                // from the sitemap.
                                (format!("/{}/trade", lang_path), t(language, "home.footer.markets")),
                            ]) }
                            { footer_col(t(language, "home.footer.company"), vec![
                                (format!("/{}/answers", lang_path), t(language, "nav.answers")),
                                (format!("/{}/business-request", lang_path), t(language, "home.footer.contact")),
                            ]) }
                            { footer_col(t(language, "home.footer.resources"), {
                                let mut links = vec![
                                (format!("/{}/bot-json-guide", lang_path), t(language, "home.footer.resources.bot_json")),
                                (format!("/{}/support", lang_path), t(language, "nav.support")),
                                (format!("/{}/affiliate", lang_path), t(language, "home.footer.social.affiliate")),
                                // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                // (format!("/{}/pricing", lang_path), t(language, "home.footer.guide")),
                                ];
                                // The comparison pages exist in English only (`render_comparison_landing_pages`
                                // in ssg.rs), so pt-br and es don't link to them until they are translated
                                // (owner, 2026-11-29; audit AG-053).
                                if language == Language::EnUs {
                                    links.push((format!("/{}/compare", lang_path), t(language, "home.footer.compare")));
                                }
                                links.push(("#safety".to_string(), t(language, "home.footer.security")));
                                links
                            }) }
                            { footer_col(t(language, "home.footer.legal"), vec![
                                (format!("/{}/privacy", lang_path), t(language, "home.footer.privacy")),
                                (format!("/{}/terms", lang_path), t(language, "home.footer.terms")),
                                ("#cookie-preferences".to_string(), t(language, "home.footer.cookie")),
                                (format!("/{}/copyright", lang_path), t(language, "home.footer.copyright_report")),
                            ]) }
                        }
                    }
                    div { class: "ag-footer__bottom",
                        p { { t(language, "home.footer.copyright") } }
                    }
                }
            }
        }
    }
}

/// The plans shown before the visitor asks for more. Free anchors the bottom,
/// Pro is the recommendation, Advanced is the obvious step up from it — the
/// three that answer "which one do I want?" for most people. Basic, VIP and
/// Enterprise are real plans and stay one click away, not hidden.
const PRIMARY_PLAN_IDS: &[&str] = &["free", "pro", "advanced"];

#[derive(Clone)]
struct PricingPlan {
    id: &'static str,
    tier: &'static str,
    monthly_amount: &'static str,
    monthly_value: Option<f64>,
    annual_amount: &'static str,
    /// Numeric counterpart of `annual_amount` — the real yearly total we charge,
    /// which is NOT `monthly_value * 12` (annual is discounted) nor a clean
    /// multiple of the monthly price (the totals are charm-rounded, e.g. Pro is
    /// $349.70, not $353.94). Every displayed yearly figure derives from this, so
    /// it must stay equal to `annual_amount` and to the Stripe annual Price.
    annual_value: Option<f64>,
    period: &'static str,
    features: Vec<&'static str>,
    cta: &'static str,
    /// Optional trial hint shown as a small text link under the main CTA (Pro only). It is an
    /// *alternative way into Pro*, not a plan of its own, so it is deliberately not a second
    /// full button — that made the button row look mismatched card-to-card.
    secondary_cta: Option<&'static str>,
    primary: bool,
    featured: bool,
    contact: bool,
}

// --- Trade-volume plan ----------------------------------------------------------------------
//
// A SEPARATE billing model, NOT a fee added on top of the flat monthly plans. Instead of a
// fixed monthly subscription, you pay a small percentage of the notional you trade, and the
// rate FALLS as your monthly volume rises. Each volume band also unlocks the same
// capabilities as the flat tier it maps to — so a heavy trader on the volume plan gets
// Pro/Advanced/VIP-equivalent features without a flat subscription.
//
// Rates mirror `AgonTrade_Bot/src/api/billing_tiers.rs` (tier -> bps) and the volume
// thresholds mirror `trading.rs::default_monthly_trade_volume_cap_for_tier`. Both are also
// what the Solana `epochal_swap` program and the EVM `ArbitrageExecutor` enforce on-chain.
// KEEP IN SYNC with those. Duplicated here (not fetched) because the pricing section is
// pre-rendered by the SSG with no backend available at build time.

/// Whether the trade-volume plan can be selected today. Mirrors
/// `billing_tiers::VOLUME_FEES_ENABLED`. While `false` the plan is shown as an upcoming
/// option (so the model is explained) but without a "choose it" CTA, because the backend
/// won't route or bill it yet.
const VOLUME_PLAN_ENABLED: bool = false;

/// One rung of the trade-volume ladder.
struct VolumeTier {
    /// Percentage of traded notional charged in this band (the price).
    rate: &'static str,
    /// Upper bound of monthly traded volume for the band (`None` = top band, no ceiling).
    up_to: Option<&'static str>,
    /// i18n key for the flat tier whose capabilities this band unlocks.
    equivalent_tier_key: &'static str,
}

/// Lower bound printed for the open-ended top band ("$750,000+"): it begins where VIP's
/// band ends (`default_monthly_trade_volume_cap_for_tier(4)`).
const VOLUME_TOP_FLOOR: &str = "$750,000";

/// The ladder, entry band first. Lower down = more monthly volume, lower rate, richer
/// capabilities — the inversion is the whole point of the plan.
const VOLUME_TIERS: &[VolumeTier] = &[
    VolumeTier { rate: "0.25%", up_to: Some("$10,000"),  equivalent_tier_key: "home.pricing.free.tier" },
    VolumeTier { rate: "0.20%", up_to: Some("$25,000"),  equivalent_tier_key: "home.pricing.basic.tier" },
    VolumeTier { rate: "0.15%", up_to: Some("$100,000"), equivalent_tier_key: "home.pricing.pro.tier" },
    VolumeTier { rate: "0.10%", up_to: Some("$250,000"), equivalent_tier_key: "home.pricing.advanced.tier" },
    VolumeTier { rate: "0.06%", up_to: Some("$750,000"), equivalent_tier_key: "home.pricing.vip.tier" },
    VolumeTier { rate: "0.03%", up_to: None,             equivalent_tier_key: "home.pricing.fund.tier" },
];

#[derive(Clone, Copy)]
struct PaymentMethod {
    id: &'static str,
    label: &'static str,
    detail: &'static str,
}

#[derive(Clone)]
struct SelectedPlan {
    id: String,
    tier: String,
}

fn display_amount(
    plan: &PricingPlan,
    billing_period: BillingCycle,
    pricing_region: DisplayPricingRegion,
) -> (String, &'static str) {
    match billing_period {
        BillingCycle::Monthly => (plan.monthly_amount.to_string(), "/mo"),
        BillingCycle::AnnualUpfront => (plan.annual_amount.to_string(), "/yr"),
        // "Yearly, paid monthly" bills the real yearly total in 12 installments
        // (backend: annual_installments divides the annual Stripe price by 12), so
        // the headline must be annual_value / 12. Deriving it from the monthly
        // price instead understates what we actually charge.
        BillingCycle::AnnualInstallments => match plan.annual_value {
            Some(annual_total) => (
                format_region_amount(annual_total / 12.0, pricing_region),
                "/mo",
            ),
            None => (plan.monthly_amount.to_string(), "/mo"),
        },
    }
}

/// `(regular_yearly_total, savings, savings_pct)` for the annual cycles, or
/// `None` when there is nothing meaningful to compare — free and contact-sales
/// plans, where a "Save $0.00 (0.0%)" badge is just noise.
fn annual_savings(plan: &PricingPlan) -> Option<(f64, f64, f64)> {
    let monthly = plan.monthly_value?;
    let annual_total = plan.annual_value?;
    let regular_total = monthly * 12.0;
    if regular_total <= 0.0 || annual_total >= regular_total {
        return None;
    }
    let savings = regular_total - annual_total;
    Some((regular_total, savings, (savings / regular_total) * 100.0))
}

/// Sub-heading under the headline price, for the active billing cycle.
///
/// This used to read a `yearly_hint` baked onto every plan for every region —
/// 44 literals like `"$12.48/mo billed annually"`, all written in English. A
/// pt-BR or es visitor anywhere outside Brazil/Colombia/Chile/Peru therefore
/// got English copy in the middle of a translated page, and every price change
/// had to be mirrored by hand in a second place.
///
/// The per-month figure is just `annual_value / 12`, so it is computed here and
/// formatted for the visitor's region, with only the wording coming from the
/// translation table. One source of truth, and no language can leak.
fn billing_detail_text(
    plan: &PricingPlan,
    billing_period: BillingCycle,
    pricing_region: DisplayPricingRegion,
    lang: Language,
) -> String {
    match billing_period {
        BillingCycle::AnnualUpfront => match plan.annual_value {
            Some(annual_total) => format!(
                "{}{}",
                format_region_amount(annual_total / 12.0, pricing_region),
                t(lang, "home.pricing.hint.billed_annually")
            ),
            // Free and contact-sales plans have no yearly total to divide.
            None => t(lang, "home.pricing.detail.annual_upfront").to_string(),
        },
        BillingCycle::AnnualInstallments => {
            t(lang, "home.pricing.detail.annual_installments").to_string()
        }
        BillingCycle::Monthly => plan.period.to_string(),
    }
}

fn pricing_card(
    plan: PricingPlan,
    lang_path: String,
    billing_period: BillingCycle,
    pricing_region: DisplayPricingRegion,
    lang: Language,
    // Read-only now that the CTA links straight to /register. Still needed for the selected
    // highlight, which the reseller-offer path drives.
    selected_plan: Signal<Option<SelectedPlan>>,
) -> Element {
    let bg_class = if plan.featured { "glass-card pricing-card featured" } else { "glass-card pricing-card" };
    let plan_id = plan.id;
    let is_contact = plan.contact;
    let register_href = format!("/{}/register", lang_path);
    let (display_amount, display_suffix) = display_amount(&plan, billing_period, pricing_region);
    let detail_text = billing_detail_text(&plan, billing_period, pricing_region, lang);
    let is_selected = selected_plan
        .read()
        .as_ref()
        .map(|p| p.id == plan_id)
        .unwrap_or(false);

    // Every card gets exactly ONE call-to-action, styled identically (see the
    // `.pricing-cta` rule in landing.css) — filled on the featured card, outlined on the
    // rest. The Pro trial rides along as a small text link beneath its button rather than
    // a second full-width button, which is what made the row look uneven card-to-card.
    let cta_class = if plan.featured {
        "btn btn-primary-custom pricing-cta"
    } else {
        "btn btn-outline-custom pricing-cta"
    };
    let cta_href = if is_contact {
        format!("/{}/business/request", lang_path)
    } else {
        register_href.clone()
    };
    let trial_cta = plan.secondary_cta;

    rsx! {
        div { style: "width: 100%;",
            div { class: format!("{bg_class} reveal-item lift-hover"), style: format!("height: 100%; display: flex; flex-direction: column;{}", if is_selected { " box-shadow: 0 0 0 2px rgba(0, 178, 252, 0.245);" } else { "" }),
                if plan.featured {
                    div { class: "pricing-badge", { t(lang, "home.pricing.badge.popular") } }
                }
                p { class: "pricing-tier", "{plan.tier}" }
                h3 { class: "pricing-amount", "{display_amount}", span { style: "font-size: 1.5rem;", "{display_suffix}" } }
                p { class: "pricing-period", "{detail_text}" }
                if matches!(billing_period, BillingCycle::AnnualUpfront | BillingCycle::AnnualInstallments) {
                    if let Some((regular_total, savings, savings_pct)) = annual_savings(&plan) {
                        p { class: "pricing-savings",
                            { t(lang, "home.pricing.save_prefix") }
                            {format_region_amount(savings, pricing_region)}
                            " ("
                            {format!("{savings_pct:.1}%")}
                            ")"
                            { t(lang, "home.pricing.save_vs") }
                            span { class: "pricing-savings__was", {format!("{}/yr", format_region_amount(regular_total, pricing_region))} }
                        }
                    }
                    p { class: "pricing-cycle-note",
                        if matches!(billing_period, BillingCycle::AnnualUpfront) {
                            // The exact saving is on the badge above; the yearly totals are
                            // charm-rounded to ~10.1 monthly payments, so don't claim a flat 10.
                            { t(lang, "home.pricing.note.annual_upfront") }
                        } else {
                            { t(lang, "home.pricing.note.annual_installments") }
                        }
                    }
                }
                ul { class: "pricing-features",
                    for feat in plan.features {
                        li { Icon { name: "check" } " {feat}" }
                    }
                }
                // One uniform CTA per card, pinned to the bottom so buttons line up across
                // cards of different heights. All non-contact cards go straight to /register.
                div { class: "pricing-cta-wrap", style: "margin-top: auto;",
                    a { class: cta_class, href: "{cta_href}", { plan.cta } }
                    if let Some(trial) = trial_cta {
                        a { class: "pricing-cta-trial", href: "{register_href}", { trial } }
                    }
                }
            }
        }
    }
}

fn footer_col(title: &'static str, links: Vec<(String, &'static str)>) -> Element {
    rsx! {
        div { class: "ag-footer__col",
            p { class: "ag-footer__h", "{title}" }
            ul {
                for (href, label) in links {
                    li { a { href: "{href}", "{label}" } }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn start_checkout(
    tier: &str,
    billing: &str,
    payment_method: &str,
    coupon_code: Option<String>,
    reseller_token: Option<String>,
    lang_path: &str,
) -> Result<(), String> {
    let (pricing_locale_hint, pricing_timezone_hint) = browser_pricing_hints();
    let body = if let Some(code) = coupon_code.clone() {
        serde_json::json!({
            "tier": tier,
            "billing_period": billing,
            "payment_method": payment_method,
            "coupon_code": code,
            "reseller_token": reseller_token,
            "user_username": "",
            "pricing_locale_hint": pricing_locale_hint,
            "pricing_timezone_hint": pricing_timezone_hint,
        })
    } else {
        serde_json::json!({
            "tier": tier,
            "billing_period": billing,
            "payment_method": payment_method,
            "reseller_token": reseller_token,
            "user_username": "",
            "pricing_locale_hint": pricing_locale_hint,
            "pricing_timezone_hint": pricing_timezone_hint,
        })
    };
    let value: serde_json::Value = match grpc_json("POST", "/api/payment/create", Some(body.to_string())).await {
        Ok(val) => val,
        Err(err) => {
            let lower = err.to_lowercase();
            if lower.contains("authentication required")
                || lower.contains("http 401")
                || lower.contains("unauthorized")
            {
                let mut target = format!(
                    "/{}/register?tier={}&billing={}&payment_method={}",
                    lang_path.trim_start_matches('/'),
                    encode_query_value(tier),
                    encode_query_value(billing),
                    encode_query_value(payment_method)
                );
                if let Some(code) = coupon_code.clone().filter(|value| !value.trim().is_empty()) {
                    target.push_str("&coupon=");
                    target.push_str(&encode_query_value(&code));
                }
                if let Some(token) = reseller_token.clone().filter(|value| !value.trim().is_empty()) {
                    target.push_str("&reseller=");
                    target.push_str(&encode_query_value(&token));
                }
                if navigate_to_internal_path(&target).is_ok() {
                    return Ok(());
                }
            }
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&err) {
                if let Some(msg) = parsed.get("error").and_then(|v| v.as_str()) {
                    return Err(msg.to_string());
                }
            }
            return Err(err);
        }
    };
    if let Some(gateway) = value.get("gateway").and_then(|v| v.as_str()) {
        if gateway == "crypto" {
            if let Some(invoice) = value.get("crypto_invoice") {
                if let Some(invoice_id) = invoice.get("invoice_id").and_then(|v| v.as_str()) {
                    store_crypto_invoice(invoice_id, invoice)?;
                    let target = format!("/{}/payment/crypto/{}", lang_path.trim_start_matches('/'), invoice_id);
                    navigate_to_internal_path(&target)?;
                    return Ok(());
                }
            }
        }
    }
    if let Some(url) = value.get("url").and_then(|v: &serde_json::Value| v.as_str()) {
        navigate_to_checkout_url(url)?;
    }
    Ok(())
}

 

#[cfg(target_arch = "wasm32")]
fn store_crypto_invoice(invoice_id: &str, invoice: &serde_json::Value) -> Result<(), String> {
    let window = web_sys::window().ok_or("No window")?;
    let storage = window.local_storage().ok().flatten().ok_or("No storage")?;
    let key = format!("crypto_invoice_{invoice_id}");
    let raw = serde_json::to_string(invoice).map_err(|e| format!("{e:?}"))?;
    storage.set_item(&key, &raw).map_err(|_| "Failed to store invoice".to_string())?;
    Ok(())
}

#[derive(Clone)]
struct ResellerOffer {
    price_cents: i64,
    tier: String,
    billing_period: String,
}

#[cfg(target_arch = "wasm32")]
#[derive(Deserialize)]
struct ResellerDecodeResponse {
    price_cents: i64,
    tier: String,
    billing_period: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_offer(token: &str) -> Result<ResellerOffer, String> {
    let url = format!("/api/reseller/decode?token={}", encode_query_value(token));
    let value: ResellerDecodeResponse = grpc_json("GET", &url, None).await?;
    Ok(ResellerOffer {
        price_cents: value.price_cents,
        tier: value.tier,
        billing_period: value.billing_period,
    })
}

fn reseller_token_from_query() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        decoded_query_param("r").filter(|value| !value.is_empty())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// `home.ledger.r1.test` and friends; the ledger rows are fixed keys.
fn ledger_key(row: &str, field: &str) -> &'static str {
    match (row, field) {
        ("r1", "test") => "home.ledger.r1.test",
        ("r1", "result") => "home.ledger.r1.result",
        ("r1", "sample") => "home.ledger.r1.sample",
        ("r1", "fails") => "home.ledger.r1.fails",
        ("r2", "test") => "home.ledger.r2.test",
        ("r2", "result") => "home.ledger.r2.result",
        ("r2", "sample") => "home.ledger.r2.sample",
        ("r2", "fails") => "home.ledger.r2.fails",
        ("r3", "test") => "home.ledger.r3.test",
        ("r3", "result") => "home.ledger.r3.result",
        ("r3", "sample") => "home.ledger.r3.sample",
        ("r3", "fails") => "home.ledger.r3.fails",
        ("r4", "test") => "home.ledger.r4.test",
        ("r4", "result") => "home.ledger.r4.result",
        ("r4", "sample") => "home.ledger.r4.sample",
        ("r4", "fails") => "home.ledger.r4.fails",
        ("r5", "test") => "home.ledger.r5.test",
        ("r5", "result") => "home.ledger.r5.result",
        ("r5", "sample") => "home.ledger.r5.sample",
        _ => "home.ledger.r5.fails",
    }
}

// --- Live paper-bot chart (Bots Terminal section) ---------------------------

/// Pool the landing chart draws its pair from, at random, on every load and
/// every rotation. All liquid Binance spot pairs, so a one-second chart of any
/// of them has real movement in it rather than a row of flat dashes.
const HOME_DEFAULT_BOT_SYMBOLS: &[&str] = &[
    "BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "ADAUSDT", "XRPUSDT",
    "DOGEUSDT", "AVAXUSDT", "LINKUSDT", "LTCUSDT", "DOTUSDT", "TRXUSDT",
];

#[derive(Clone)]
struct LandingBotContext {
    id: String,
    ws_url: String,
    bot_name: String,
    broker_label: String,
    symbol: String,
    mode_label: String,
    total_trades: i32,
    profit_label: String,
    auto_started: bool,
    status_label: String,
    use_binance_stream: bool,
    binance_interval: String,
}

#[cfg(target_arch = "wasm32")]
fn parse_json_number(value: &Value) -> Option<f64> {
    if let Some(v) = value.as_f64() {
        return Some(v);
    }
    value.as_str()?.parse::<f64>().ok()
}

fn format_market_symbol(raw: &str) -> String {
    let symbol = raw.to_ascii_uppercase().replace('-', "").replace('_', "").replace('/', "");
    for quote in ["USDT", "USDC", "USD", "BTC", "ETH"] {
        if symbol.ends_with(quote) && symbol.len() > quote.len() {
            let base = &symbol[..symbol.len() - quote.len()];
            return format!("{}/{}", base, quote);
        }
    }
    symbol
}

fn build_binance_fallback_context(symbol: &str) -> LandingBotContext {
    LandingBotContext {
        id: format!("binance:{}", symbol.to_ascii_uppercase()),
        ws_url: String::new(),
        bot_name: format!("{} Demo Feed", format_market_symbol(symbol)),
        broker_label: "Binance".to_string(),
        symbol: symbol.to_string(),
        mode_label: "Live market".to_string(),
        total_trades: 0,
        profit_label: "--".to_string(),
        auto_started: false,
        status_label: format!("{} • Binance market feed", format_market_symbol(symbol)),
        use_binance_stream: true,
        // One-second candles, so the opening chart visibly moves while
        // someone is reading the copy next to it.
        binance_interval: "1s".to_string(),
    }
}

#[cfg(target_arch = "wasm32")]
fn pick_fallback_symbol(avoid_id: Option<&str>) -> &'static str {
    let current_symbol = avoid_id.and_then(|id| id.strip_prefix("binance:"));
    let filtered: Vec<&'static str> = HOME_DEFAULT_BOT_SYMBOLS
        .iter()
        .copied()
        .filter(|s| {
            current_symbol
                .map(|cur| !cur.eq_ignore_ascii_case(s))
                .unwrap_or(true)
        })
        .collect();
    let pool: Vec<&'static str> = if filtered.is_empty() {
        HOME_DEFAULT_BOT_SYMBOLS.iter().copied().collect()
    } else {
        filtered
    };
    let index = (Math::random() * pool.len() as f64).floor() as usize;
    pool.get(index.min(pool.len().saturating_sub(1)))
        .copied()
        .unwrap_or("BTCUSDT")
}

#[cfg(target_arch = "wasm32")]
async fn rotate_landing_bot(
    landing_bot: &mut Signal<Option<LandingBotContext>>,
    live_symbol: &mut Signal<String>,
    live_pair_display: &mut Signal<String>,
    change_label: &mut Signal<String>,
    bot_snapshot: &mut Signal<BotRealtimeSnapshot>,
    avoid_id: Option<String>,
) {
    let next = pick_next_landing_bot(avoid_id.as_deref()).await;
    live_symbol.set(normalize_binance_symbol(&next.symbol).to_ascii_lowercase());
    live_pair_display.set(format_market_symbol(&next.symbol));
    change_label.set(next.status_label.clone());
    bot_snapshot.set(BotRealtimeSnapshot::default());
    landing_bot.set(Some(next));
}

// The landing chart is always the public Binance feed for a random pair. A
// public copy-trading bot used to take precedence here, which pinned the chart
// to whatever pair that bot trades and to its one-minute candles.
#[cfg(target_arch = "wasm32")]
async fn pick_next_landing_bot(avoid_id: Option<&str>) -> LandingBotContext {
    let symbol = pick_fallback_symbol(avoid_id);
    build_binance_fallback_context(symbol)
}

#[cfg(target_arch = "wasm32")]
async fn fetch_landing_bot_indicators(bot_id: &str) -> Option<BotRealtimeSnapshot> {
    let value: Value = grpc_json("GET", &format!("/api/bots/{bot_id}/technical-indicators"), None)
        .await
        .ok()?;
    let signals = value.get("signals").cloned().unwrap_or(Value::Null);
    let ichimoku = value.get("ichimoku").cloned().unwrap_or(Value::Null);

    Some(BotRealtimeSnapshot {
        rsi: value.get("rsi").and_then(parse_json_number),
        vwap: value.get("vwap").and_then(parse_json_number),
        macd: value.get("macd").and_then(parse_json_number),
        signal: value.get("signal").and_then(parse_json_number),
        ema_short: value
            .get("ema_short")
            .or_else(|| value.get("short_ema"))
            .and_then(parse_json_number),
        ema_long: value.get("ema_long").and_then(parse_json_number),
        bollinger_upper: value.get("bollinger_upper").and_then(parse_json_number),
        bollinger_lower: value.get("bollinger_lower").and_then(parse_json_number),
        ichimoku: crate::components::live_candle_graph::BotIchimokuSnapshot {
            tenkan_sen: ichimoku.get("tenkan_sen").and_then(parse_json_number),
            kijun_sen: ichimoku.get("kijun_sen").and_then(parse_json_number),
            senkou_span_a: ichimoku.get("senkou_span_a").and_then(parse_json_number),
            senkou_span_b: ichimoku.get("senkou_span_b").and_then(parse_json_number),
        },
        signals: crate::components::live_candle_graph::BotSignalSnapshot {
            buy_strength: signals
                .get("buy_strength")
                .or_else(|| value.get("buy_signals"))
                .and_then(parse_json_number),
            sell_strength: signals
                .get("sell_strength")
                .or_else(|| value.get("sell_signals"))
                .and_then(parse_json_number),
            recommendation: signals
                .get("recommendation")
                .or_else(|| value.get("recommendation"))
                .and_then(|item| item.as_str())
                .map(|item| item.to_string()),
        },
        ..Default::default()
    })
}

fn merge_bot_snapshots(current: BotRealtimeSnapshot, incoming: BotRealtimeSnapshot) -> BotRealtimeSnapshot {
    BotRealtimeSnapshot {
        msg_type: incoming.msg_type.or(current.msg_type),
        symbol: incoming.symbol.or(current.symbol),
        price: incoming.price.or(current.price),
        volume: incoming.volume.or(current.volume),
        change_24h: incoming.change_24h.or(current.change_24h),
        rsi: incoming.rsi.or(current.rsi),
        vwap: incoming.vwap.or(current.vwap),
        macd: incoming.macd.or(current.macd),
        signal: incoming.signal.or(current.signal),
        ema_short: incoming.ema_short.or(current.ema_short),
        ema_long: incoming.ema_long.or(current.ema_long),
        bollinger_upper: incoming.bollinger_upper.or(current.bollinger_upper),
        bollinger_lower: incoming.bollinger_lower.or(current.bollinger_lower),
        ichimoku: crate::components::live_candle_graph::BotIchimokuSnapshot {
            tenkan_sen: incoming.ichimoku.tenkan_sen.or(current.ichimoku.tenkan_sen),
            kijun_sen: incoming.ichimoku.kijun_sen.or(current.ichimoku.kijun_sen),
            senkou_span_a: incoming.ichimoku.senkou_span_a.or(current.ichimoku.senkou_span_a),
            senkou_span_b: incoming.ichimoku.senkou_span_b.or(current.ichimoku.senkou_span_b),
        },
        signals: crate::components::live_candle_graph::BotSignalSnapshot {
            buy_strength: incoming.signals.buy_strength.or(current.signals.buy_strength),
            sell_strength: incoming.signals.sell_strength.or(current.signals.sell_strength),
            recommendation: incoming.signals.recommendation.or(current.signals.recommendation),
        },
        trade_type: incoming.trade_type.or(current.trade_type),
        trade_quantity: incoming.trade_quantity.or(current.trade_quantity),
        trade_price: incoming.trade_price.or(current.trade_price),
    }
}

fn normalize_binance_symbol(raw: &str) -> String {
    let compact = raw
        .to_ascii_uppercase()
        .replace('/', "")
        .replace('-', "")
        .replace('_', "");

    if compact.ends_with("USDT")
        || compact.ends_with("USDC")
        || compact.ends_with("BTC")
        || compact.ends_with("ETH")
    {
        return compact;
    }

    if compact.ends_with("USD") && compact.len() > 3 {
        return format!("{}USDT", compact.trim_end_matches("USD"));
    }

    "BTCUSDT".to_string()
}
