#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use crate::grpc;
#[cfg(target_arch = "wasm32")]
use js_sys::Math;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{spawn_local, JsFuture};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::{
    decoded_query_param, encode_query_value, navigate_to_checkout_url, navigate_to_internal_path,
};
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
use serde::Deserialize;

use crate::{
    components::billing_cycle_selector::{BillingCycle, BillingCycleSelector},
    components::landing_visuals::{ArchNode, ArchitectureMap, RiskCurve, SecurityCrest, Stage, StageViz},
    components::live_candle_graph::{BotRealtimeSnapshot, DataSource, LiveCandleGraph},
    components::research_console::ResearchConsole,
    components::icon::Icon,
    components::validation_engine::ValidationEngine,
    i18n::{t, Language},
    seo::{apply_seo, home_seo},
};

const SUPPORTED_LIVE_DEMO_SYMBOLS: &[&str] = &[
    "BTCUSDT",
    "ETHUSDT",
    "SOLUSDT",
    "ADAUSDT",
    "DOGEUSDT",
    "XRPUSDT",
];
/// Pool the landing chart draws its pair from, at random, on every load and
/// every rotation. All liquid Binance spot pairs, so a one-second chart of any
/// of them has real movement in it rather than a row of flat dashes.
const HOME_DEFAULT_BOT_SYMBOLS: &[&str] = &[
    "BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "ADAUSDT", "XRPUSDT",
    "DOGEUSDT", "AVAXUSDT", "LINKUSDT", "LTCUSDT", "DOTUSDT", "TRXUSDT",
];
const HOME_BOT_ROTATION_MS: u32 = 25_000;
const HOME_MARKET_PULSE_COUNT: usize = 18;

/// The "idea to execution" cards: `(visual, name, meta, body, three bullets)`.
///
/// Ordered, and the order is the argument — this is the same sequence the
/// lifecycle gate in the backend enforces, so the section is a description of
/// the product rather than a marketing narrative laid over it.
#[allow(clippy::type_complexity)]
const PIPELINE_STAGES: [(Stage, &str, &str, &str, [&str; 3]); 5] = [
    (
        Stage::Backtest,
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
        Stage::MonteCarlo,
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
        Stage::WalkForward,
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
        Stage::Paper,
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
        Stage::Live,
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

/// Left-hand column of the architecture map — the research tooling that feeds
/// the engine: `(icon, label key, detail key)`.
const ARCH_INPUTS: [(&str, &str, &str); 4] = [
    ("flask", "home.arch.in_lab", "home.arch.in_lab_detail"),
    ("trending-up", "home.arch.in_backtest", "home.arch.in_backtest_detail"),
    ("shuffle", "home.arch.in_montecarlo", "home.arch.in_montecarlo_detail"),
    ("list", "home.arch.in_walkforward", "home.arch.in_walkforward_detail"),
];

/// Right-hand column — what the engine actually drives.
const ARCH_OUTPUTS: [(&str, &str, &str); 4] = [
    ("bot", "home.arch.out_bots", "home.arch.out_bots_detail"),
    ("repeat", "home.arch.out_arb", "home.arch.out_arb_detail"),
    ("grid", "home.arch.out_grid", "home.arch.out_grid_detail"),
    ("layers", "home.arch.out_dca", "home.arch.out_dca_detail"),
];

/// Exchange monograms in the key-custody panel. Deliberately letterforms
/// rather than brand marks: we are not licensed to reproduce exchange logos,
/// and a wall of third-party logos reads as endorsement we do not have.
const SAFETY_VENUES: [(&str, &str); 4] = [
    ("B", "Binance"),
    ("C", "Coinbase"),
    ("K", "Kraken"),
    ("BY", "Bybit"),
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

    let seo_content = home_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let live_symbol = use_signal(|| "btcusdt".to_string());
    let mut live_pair_display = use_signal(|| "BTC/USDT".to_string());
    let mut change_label = use_signal(|| "Waiting for backend bot data".to_string());
    let market_movers = use_signal(Vec::<MarketMover>::new);
    let landing_bot = use_signal(|| Option::<LandingBotContext>::None);
    let mut bot_snapshot = use_signal(BotRealtimeSnapshot::default);
    let mut chart_stats = use_signal(crate::components::live_candle_graph::CandleStats::default);
    let mut pricing_region = use_signal(|| {
        if matches!(language, Language::PtBr) {
            DisplayPricingRegion::BrazilBrl
        } else {
            DisplayPricingRegion::GlobalUsd
        }
    });
    #[cfg(target_arch = "wasm32")]
    let market_movers_loaded = use_signal(|| false);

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
                        rotate_landing_bot(&mut landing_bot, &mut live_symbol, &mut live_pair_display, &mut change_label, &mut bot_snapshot, None).await;
                        loop {
                            gloo_timers::future::TimeoutFuture::new(HOME_BOT_ROTATION_MS).await;
                            let current_id = landing_bot.read().as_ref().map(|bot| bot.id.clone());
                            rotate_landing_bot(&mut landing_bot, &mut live_symbol, &mut live_pair_display, &mut change_label, &mut bot_snapshot, current_id).await;
                        }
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

        use_effect({
            to_owned![market_movers, market_movers_loaded, live_symbol, live_pair_display, change_label, landing_bot];
            move || {
                if *market_movers_loaded.read() {
                    return;
                }
                market_movers_loaded.set(true);
                spawn_local(async move {
                    if let Some(movers) = fetch_market_movers().await {
                        let active_symbol = live_pair_display.read().clone();
                        if let Some(primary) = movers.iter().find(|mover| mover.symbol.eq_ignore_ascii_case(&active_symbol)) {
                            if let Some(bot) = landing_bot.read().clone() {
                                change_label.set(format!("{:+.2}% 24h • {}", primary.change_pct, bot.mode_label));
                            } else {
                                change_label.set(format!("{:+.2}% 24h", primary.change_pct));
                            }
                        } else if landing_bot.read().is_none() {
                            if let Some(primary) = movers.iter().find(|mover| {
                                SUPPORTED_LIVE_DEMO_SYMBOLS.contains(&normalize_binance_symbol(&mover.symbol).as_str())
                            }) {
                                live_symbol.set(normalize_binance_symbol(&primary.symbol).to_ascii_lowercase());
                                live_pair_display.set(primary.symbol.clone());
                                change_label.set(format!("{:+.2}% 24h", primary.change_pct));
                            }
                        }
                        market_movers.set(movers);
                    }
                });
            }
        });
    }

    let hero_chart_source = landing_bot.read().clone().map(|bot| {
        if bot.use_binance_stream {
            DataSource::Binance {
                symbol: normalize_binance_symbol(&bot.symbol),
                interval: if bot.binance_interval.is_empty() {
                    "1m".to_string()
                } else {
                    bot.binance_interval.clone()
                },
            }
        } else {
            DataSource::TradingBot {
                bot_id: bot.id.clone(),
                ws_url: bot.ws_url.clone(),
                symbol: Some(normalize_binance_symbol(&bot.symbol)),
                interval: Some(if bot.binance_interval.is_empty() {
                    "1m".to_string()
                } else {
                    bot.binance_interval.clone()
                }),
            }
        }
    });
    let bot_snapshot_value = bot_snapshot.read().clone();
    let signal_recommendation = bot_snapshot_value
        .signals
        .recommendation
        .clone()
        .unwrap_or_else(|| "Monitoring".to_string());
    let chart_stats_value = chart_stats.read().clone();
    let price_detail = format_optional_price(
        bot_snapshot_value.price.or(chart_stats_value.last_price),
    );
    let last_trade_detail =
        format_last_trade(bot_snapshot_value.trade_type.clone(), bot_snapshot_value.trade_quantity, bot_snapshot_value.trade_price);
    let buy_strength_detail = match bot_snapshot_value.signals.buy_strength {
        Some(value) => format_signal_strength(Some(value)),
        None => format_rsi_buy_strength(chart_stats_value.rsi),
    };
    let sell_strength_detail = match bot_snapshot_value.signals.sell_strength {
        Some(value) => format_signal_strength(Some(value)),
        None => format_rsi_sell_strength(chart_stats_value.rsi),
    };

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

    let platform_selling_points = vec![
        // Validation leads the grid on purpose: it is the one capability the
        // competing bot platforms do not have, and it is what the hero promises.
        ProductCapability {
            icon: "flask",
            title: t(language, "home.cap.validation.title"),
            body: t(language, "home.cap.validation.body"),
            points: vec![
                t(language, "home.cap.validation.p1"),
                t(language, "home.cap.validation.p2"),
                t(language, "home.cap.validation.p3"),
            ],
        },
        ProductCapability {
            icon: "repeat",
            title: t(language, "home.cap.exchange.title"),
            body: t(language, "home.cap.exchange.body"),
            points: vec![
                t(language, "home.cap.exchange.p1"),
                t(language, "home.cap.exchange.p2"),
                t(language, "home.cap.exchange.p3"),
            ],
        },
        ProductCapability {
            icon: "coins",
            title: t(language, "home.cap.pairs.title"),
            body: t(language, "home.cap.pairs.body"),
            points: vec![
                t(language, "home.cap.pairs.p1"),
                t(language, "home.cap.pairs.p2"),
                t(language, "home.cap.pairs.p3"),
            ],
        },
        ProductCapability {
            icon: "bot",
            title: t(language, "home.cap.strategy.title"),
            body: t(language, "home.cap.strategy.body"),
            points: vec![
                t(language, "home.cap.strategy.p1"),
                t(language, "home.cap.strategy.p2"),
                t(language, "home.cap.strategy.p3"),
            ],
        },
        ProductCapability {
            icon: "shield-check",
            title: t(language, "home.cap.controls.title"),
            body: t(language, "home.cap.controls.body"),
            points: vec![
                t(language, "home.cap.controls.p1"),
                t(language, "home.cap.controls.p2"),
                t(language, "home.cap.controls.p3"),
            ],
        },
    ];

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

    rsx! {
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div {
            class: "home-page",

            // OPENING — the live chart.
            //
            // The page opens on the instrument: a one-second Binance chart for
            // a randomly picked pair, with copy beside it that says what the
            // reader is looking at. It is the most persuasive thing on the
            // page, so it gets the fold; the coin scene that used to open the
            // page is now the pairs-and-exchanges section below.
            section { class: "agon-live-hero reveal-on-scroll", id: "live-desk",
                div { class: "container agon-live-hero__inner",
                    div { class: "agon-live-hero__copy reveal-item",
                        p { class: "hero-subtitle", { t(language, "home.live_hero.eyebrow") } }
                        h1 { class: "hero-title",
                            { t(language, "home.live_hero.title") }
                        }
                        p { class: "hero-description",
                            { t(language, "home.live_hero.subtitle") }
                        }
                        div { class: "d-flex flex-wrap gap-3 mb-2 hero-actions",
                            a { class: "btn btn-primary-custom mr-3 mb-2", href: "{register_href}", { t(language, "home.cta.start") } }
                            a { class: "btn btn-outline-custom mb-2", href: "#features", { t(language, "home.cta.learn") } }
                        }
                        p { class: "hero-cta-note", { t(language, "home.cta.note") } }
                        p { class: "agon-live-hero__rotate",
                            span { class: "hero-terminal__led" }
                            { t(language, "home.live_hero.rotate") }
                        }
                        div { class: "trust-badges",
                            p { class: "trust-badges__title", { t(language, "home.trust.title") } }
                            div { class: "trust-chip-row",
                                for (icon, key) in [
                                    ("flask", "home.trust.chip_test"),
                                    ("zap", "home.trust.chip_rust"),
                                    ("lock", "home.trust.chip_security"),
                                    ("repeat", "home.trust.chip_exchanges"),
                                ] {
                                    div { class: "trust-chip",
                                        i { class: icon }
                                        { t(language, key) }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "agon-live-hero__stage reveal-item",
                        // Instrument bezel. The live desk used to float as a bare
                        // rounded card; giving it window chrome and an inset screen
                        // frames it as a piece of equipment you are looking *into*,
                        // which is the whole positioning of the product.
                            div { class: "hero-terminal",
                              div { class: "hero-terminal__chrome",
                                  span { class: "hero-terminal__dots",
                                      span {} span {} span {}
                                  }
                                  span { class: "hero-terminal__name", { t(language, "home.hero.terminal") } }
                                  span { class: "hero-terminal__spacer" }
                                  span { class: "hero-terminal__mode",
                                      span { class: "hero-terminal__led" }
                                      { t(language, "home.hero.terminal_mode") }
                                  }
                              }
                              div { class: "hero-signal-card",
                                  div { class: "d-flex justify-content-between align-items-start hero-signal-header", style: "gap: 0.8rem; flex-wrap: wrap; margin-bottom: 0.65rem;",
                                      div { class: "hero-signal-copy",
                                          p { class: "hero-signal-kicker", style: "margin: 0 0 0.2rem 0; color: rgba(184,216,230,0.68); font-size: 0.72rem; letter-spacing: 0.12em; text-transform: uppercase;", { t(language, "home.hero.live_desk") } }
                                          h2 { class: "hero-signal-heading", style: "margin: 0; color: var(--text-light); font-size: clamp(1.55rem, 2.5vw, 2.15rem); line-height: 1.05;", "{live_pair_display.read()}" }
                                          p { style: "margin: 0.3rem 0 0 0; color: rgba(208,223,232,0.68); font-size: 0.82rem;",
                                              if let Some(bot) = landing_bot.read().clone() {
                                                  {format!("{} • {} • {}", bot.bot_name, bot.broker_label, bot.mode_label)}
                                              } else {
                                                  { t(language, "home.hero.waiting_stream") }
                                              }
                                          }
                                      }
                                      div { style: "display: flex; align-items: center; gap: 0.45rem; flex-wrap: wrap;",
                                          span { class: "hero-signal-change", style: "color: var(--accent-green); font-size: 0.78rem; font-weight: 700; background: rgba(0, 182, 133, 0.08); border: 1px solid rgba(0,182,133,0.22); padding: 0.32rem 0.62rem; border-radius: 999px;",
                                              Icon { name: "wave" }
                                              " "
                                              {change_label.read().clone()}
                                          }
                                          span { style: "color: rgba(245,250,252,0.9); font-size: 0.78rem; font-weight: 700; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08); padding: 0.32rem 0.62rem; border-radius: 999px;",
                                              Icon { name: "bot" }
                                              " "
                                              {signal_recommendation.clone()}
                                          }
                                      }
                                  }
                                  div { style: "display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.45rem; margin-bottom: 0.55rem;",
                                      { hero_stat_card(t(language, "home.hero.stat.price"), price_detail, t(language, "home.hero.stat.live_feed")) }
                                      { hero_stat_card(t(language, "home.hero.stat.buy_strength"), buy_strength_detail, t(language, "home.hero.stat.signal_engine")) }
                                      { hero_stat_card(t(language, "home.hero.stat.sell_strength"), sell_strength_detail, t(language, "home.hero.stat.signal_engine")) }
                                  }
                                  div { class: "hero-signal-chart", style: "margin-bottom: 0.55rem; height: 420px; contain: layout paint;",
                                      // Only mount the live chart once the landing bot has resolved into a
                                      // real data source. Mounting against `DataSource::Mock` (the old
                                      // `unwrap_or_default()`) rendered a throwaway mock chart first and then
                                      // re-mounted with the real source once `landing_bot` loaded async — the
                                      // visible "loads twice" flash. A skeleton keeps the slot stable until the
                                      // real source exists, so the chart loads exactly once.
                                      if let Some(source) = hero_chart_source.clone() {
                                          LiveCandleGraph {
                                              source,
                                              height: 292,
                                              on_bot_snapshot: move |snapshot: BotRealtimeSnapshot| {
                                                  if let Some(symbol) = snapshot.symbol.clone() {
                                                      live_pair_display.set(format_market_symbol(&symbol));
                                                  }
                                                  if let Some(change) = snapshot.change_24h {
                                                      change_label.set(format!("{change:+.2}% 24h • {signal_recommendation}", signal_recommendation = snapshot.signals.recommendation.clone().unwrap_or_else(|| "Monitoring".to_string())));
                                                  } else if let Some(bot) = landing_bot.read().clone() {
                                                      change_label.set(bot.status_label.clone());
                                                  }
                                                  let current_snapshot = bot_snapshot.read().clone();
                                                  bot_snapshot.set(merge_bot_snapshots(current_snapshot, snapshot));
                                              },
                                              on_candle_stats: move |stats: crate::components::live_candle_graph::CandleStats| {
                                                  chart_stats.set(stats);
                                              },
                                          }
                                      } else {
                                          // Not a spinner. Whenever no bot is streaming — backend
                                          // down, no active bots, first paint — the hero used to
                                          // sit on an empty "Loading…"/"Waiting" state, which is
                                          // the worst possible first impression. The pipeline
                                          // diagram needs no data, so the slot is always full and
                                          // always on-message; the live chart takes over the
                                          // moment a real source resolves.
                                          div { class: "hero-signal-chart__engine",
                                              ValidationEngine { lang: language, compact: true }
                                              span { class: "hero-signal-chart__engine-note",
                                                  { t(language, "home.engine.caption") }
                                              }
                                          }
                                      }
                                  }
                                  div { class: "hero-signal-stats", style: "display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.45rem;",
                                      if let Some(bot) = landing_bot.read().clone() {
                                          { hero_fact_block(HeroFact {
                                              title: t(language, "home.hero.fact.bot"),
                                              detail: bot.bot_name,
                                          }) }
                                          { hero_fact_block(HeroFact {
                                              title: t(language, "home.hero.fact.trades_pnl"),
                                              detail: format!("{} trades • {}", bot.total_trades, bot.profit_label),
                                          }) }
                                          { hero_fact_block(HeroFact {
                                              title: t(language, "home.hero.fact.last_trade"),
                                              detail: last_trade_detail,
                                          }) }
                                      } else {
                                          { hero_fact_block(HeroFact {
                                              title: t(language, "home.hero.fact.source"),
                                              detail: t(language, "home.hero.fact.source_detail").to_string(),
                                          }) }
                                          { hero_fact_block(HeroFact {
                                              title: t(language, "home.hero.fact.status"),
                                              detail: t(language, "home.hero.fact.status_detail").to_string(),
                                          }) }
                                      }
                                  }
                              }
                            }
                    }
                }
            }

            // PAIRS AND EXCHANGES — the orbit.
            //
            // `agon-fx.js` builds an orbital system inside the empty mount
            // below: the four exchanges on an inner ring and the pairs on an
            // outer one, circling the Agon chip. It is decorative and
            // aria-hidden; the exchange list in the copy says the same thing
            // in text, so nothing is lost with no JavaScript.
            section { class: "agon-venues reveal-on-scroll", id: "venues",
                div { class: "container agon-venues__inner",
                    div { class: "agon-venues__copy reveal-item",
                        p { class: "hero-subtitle", { t(language, "home.venues.eyebrow") } }
                        h2 { class: "hero-title", { t(language, "home.venues.title") } }
                        p { class: "hero-description", { t(language, "home.venues.subtitle") } }
                        ul { class: "agon-venues__list",
                            for name in ["Binance", "Coinbase", "Kraken", "Bybit"] {
                                li { class: "agon-venues__venue",
                                    span { class: "hero-terminal__led" }
                                    "{name}"
                                }
                            }
                        }
                        p { class: "agon-venues__note", { t(language, "home.venues.note") } }
                    }
                    div { class: "agon-venues__stage",
                        div { class: "agon-scene-mount", aria_hidden: "true", "data-agon-scene": "orbit" }
                    }
                }
            }

            // The Validation Engine — the page's signature idea, placed directly
            // under the hero because it is the argument everything else supports.
            section { class: "agon-section reveal-on-scroll agon-band agon-band--engine",
                div { class: "container",
                    div { class: "agon-index reveal-item",
                        span { class: "agon-index__rule" }
                        span { class: "agon-index__num", "01" }
                        span { { t(language, "home.engine.badge") } }
                        span { class: "agon-index__rule" }
                    }
                    div { class: "agon-section__header reveal-item",
                        h2 { class: "agon-display agon-display--xl", { t(language, "home.engine.title") } }
                        p { class: "agon-lede", { t(language, "home.engine.subtitle") } }
                    }
                    div { class: "engine-stage reveal-item",
                        ValidationEngine { lang: language }
                        p { class: "engine-stage__caption",
                            Icon { name: "info" }
                            { t(language, "home.engine.caption") }
                        }
                    }
                    // The four gates spelled out. Each one gets to end a strategy,
                    // so each gets its own explanation rather than a shared blurb.
                    div { class: "engine-gates",
                        for (position, (title_key, body_key)) in [
                            ("home.engine.gate1.title", "home.engine.gate1.body"),
                            ("home.engine.gate2.title", "home.engine.gate2.body"),
                            ("home.engine.gate3.title", "home.engine.gate3.body"),
                            ("home.engine.gate4.title", "home.engine.gate4.body"),
                        ].into_iter().enumerate() {
                            div { class: "engine-gate reveal-item",
                                span { class: "engine-gate__step", "{position + 1:02}" }
                                h3 { class: "engine-gate__title", { t(language, title_key) } }
                                p { class: "engine-gate__body", { t(language, body_key) } }
                            }
                        }
                    }
                    // The verdict is the output of the whole pipeline, so it gets a
                    // panel of its own with the three real outcomes shown as chips.
                    div { class: "engine-verdict reveal-item",
                        div { class: "engine-verdict__copy",
                            h3 { class: "agon-display agon-display--md", { t(language, "home.engine.verdict.title") } }
                            p { class: "engine-verdict__body", { t(language, "home.engine.verdict.body") } }
                        }
                        div { class: "engine-verdict__chips",
                            span { class: "engine-chip engine-chip--approved",
                                span { class: "engine-chip__led" }
                                { t(language, "home.engine.verdict.approved") }
                            }
                            span { class: "engine-chip engine-chip--rejected",
                                span { class: "engine-chip__led" }
                                { t(language, "home.engine.verdict.rejected") }
                            }
                            span { class: "engine-chip engine-chip--insufficient",
                                span { class: "engine-chip__led" }
                                { t(language, "home.engine.verdict.insufficient") }
                            }
                        }
                    }
                }
            }

            // From idea to execution. The engine section above makes the argument;
            // this one shows the machinery, one stage at a time, with the shape of
            // each stage's output drawn next to it. Numbered as a track rather than
            // laid out as a card grid because the order is load-bearing.
            section { class: "agon-section reveal-on-scroll agon-band agon-band--rail", id: "pipeline",
                div { class: "container",
                    div { class: "agon-index reveal-item",
                        span { class: "agon-index__rule" }
                        span { class: "agon-index__num", "02" }
                        span { { t(language, "home.pipeline.badge") } }
                        span { class: "agon-index__rule" }
                    }
                    div { class: "agon-section__header reveal-item",
                        h2 { class: "agon-display agon-display--xl", { t(language, "home.pipeline.title") } }
                        p { class: "agon-lede", { t(language, "home.pipeline.subtitle") } }
                    }
                    ol { class: "pipeline-track",
                        for (position, (stage, name_key, meta_key, body_key, points)) in PIPELINE_STAGES.into_iter().enumerate() {
                            li { class: "pipeline-card reveal-item",
                                style: "--pipeline-delay: {position as f32 * 0.08}s;",
                                div { class: "pipeline-card__head",
                                    span { class: "pipeline-card__step", "{position + 1:02}" }
                                    div { class: "pipeline-card__heading",
                                        h3 { class: "pipeline-card__title", { t(language, name_key) } }
                                        span { class: "pipeline-card__meta", { t(language, meta_key) } }
                                    }
                                }
                                div { class: "pipeline-card__viz",
                                    StageViz { stage }
                                }
                                p { class: "pipeline-card__body", { t(language, body_key) } }
                                ul { class: "pipeline-card__points",
                                    for point_key in points {
                                        li { { t(language, point_key) } }
                                    }
                                }
                            }
                        }
                    }
                    p { class: "agon-figure-note",
                        Icon { name: "info" }
                        { t(language, "home.pipeline.caption") }
                    }
                }
            }

            // The product itself. Everything above is an argument about method;
            // this is the surface that method is carried out on, so it gets the
            // full container width rather than being squeezed beside the copy.
            section { class: "agon-section reveal-on-scroll agon-band agon-band--mesh", id: "research",
                div { class: "container",
                    div { class: "agon-index reveal-item",
                        span { class: "agon-index__rule" }
                        span { class: "agon-index__num", "03" }
                        span { { t(language, "home.research.badge") } }
                        span { class: "agon-index__rule" }
                    }
                    div { class: "research-head",
                        div { class: "research-head__copy reveal-item",
                            h2 { class: "agon-display agon-display--xl", { t(language, "home.research.title") } }
                            p { class: "agon-lede agon-lede--left", { t(language, "home.research.subtitle") } }
                        }
                        ul { class: "research-checklist reveal-item",
                            for point_key in [
                                "home.research.p1",
                                "home.research.p2",
                                "home.research.p3",
                                "home.research.p4",
                                "home.research.p5",
                                "home.research.p6",
                            ] {
                                li {
                                    Icon { name: "check" }
                                    { t(language, point_key) }
                                }
                            }
                        }
                    }
                    div { class: "research-console-slot reveal-item",
                        ResearchConsole { lang: language }
                    }
                    p { class: "agon-figure-note",
                        Icon { name: "info" }
                        { t(language, "home.research.caption") }
                    }
                }
            }

            // Market pulse /// TODO: Re implement fetching from other places, and add to the copywriting that this is just a small part that the user can trade on
            section { class: "agon-section agon-section--tight reveal-on-scroll agon-band agon-band--tape",
                div { class: "container market-pulse-section",
                    div { class: "agon-index reveal-item",
                        span { class: "agon-index__rule" }
                        span { class: "agon-index__num", "04" }
                        span { { t(language, "home.marketpulse.badge") } }
                        span { class: "agon-index__rule" }
                    }
                    div { class: "agon-section__header reveal-item",
                        h2 { class: "agon-display agon-display--lg", { t(language, "home.marketpulse.title") } }
                        p { class: "agon-lede", { t(language, "home.marketpulse.subtitle") } }
                    }
                    // One console frame instead of a floating caption strip above a
                    // bare grid — the legend bar and the tiles belong to the same
                    // instrument, so they share an edge.
                    div { class: "market-console reveal-item",
                        div { class: "market-console__bar",
                            p { class: "market-console__caption", { t(language, "home.marketpulse.caption") } }
                            span { class: "agon-pill agon-pill--accent agon-live",
                                { t(language, "home.marketpulse.live") }
                            }
                        }
                        div { class: "market-console__body",
                    if market_movers.read().is_empty() {
                        div { class: "market-console__empty",
                            p { class: "agon-kicker agon-kicker--center", { t(language, "home.marketpulse.connecting") } }
                            p { class: "agon-lede", style: "margin-top: 0.25rem;", { t(language, "home.marketpulse.connecting_detail") } }
                        }
                    } else {
                        div { class: "market-pulse-grid",
                            for mover in market_movers.read().iter().take(HOME_MARKET_PULSE_COUNT) {
                                {
                                    // Only the accent hue varies per card. The surface itself stays
                                    // neutral and is tinted from that hue in CSS — eighteen fully
                                    // colour-washed tiles read as noise rather than as a market view.
                                    let positive = mover.change_pct >= 0.0;
                                    let change_color = if positive { "#28e4a4" } else { "#ff7a7a" };
                                    let sign = if positive { "+" } else { "" };
                                    let change_text = format!("{sign}{:.2}%", mover.change_pct);
                                    let direction_class = if positive {
                                        "market-mover-card reveal-item market-mover-card--up"
                                    } else {
                                        "market-mover-card reveal-item market-mover-card--down"
                                    };
                                    let direction_icon = if positive { "chevron-up" } else { "chevron-down" };
                                    rsx! {
                                        div {
                                            class: direction_class,
                                            style: format!("--mover-accent:{change_color};"),
                                            div { class: "market-mover-top",
                                                p { class: "market-mover-symbol", "{mover.symbol}" }
                                                span { class: "market-mover-window", "24h" }
                                            }
                                            p { class: "market-mover-change",
                                                Icon { name: direction_icon }
                                                " {change_text}"
                                            }
                                            if let Some(price) = mover.price {
                                                {
                                                    let price_text = format!("${:.2}", price);
                                                    rsx! {
                                                        p { class: "market-mover-price", "{price_text}" }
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

            // Features
            section { class: "agon-section reveal-on-scroll agon-band agon-band--mesh", id: "features",
                div { class: "container",
                    div { class: "agon-index reveal-item",
                        span { class: "agon-index__rule" }
                        span { class: "agon-index__num", "05" }
                        span { { t(language, "home.cap.section_badge") } }
                        span { class: "agon-index__rule" }
                    }
                    div { class: "agon-section__header reveal-item",
                        h2 { class: "agon-display agon-display--xl", { t(language, "home.cap.section_title") } }
                        p { class: "agon-lede", { t(language, "home.cap.section_subtitle") } }
                    }
                    // How the pieces connect, before the list of what they are.
                    // The grid below reads as four unrelated capabilities without
                    // this; with it, they are visibly two ends of one engine.
                    ArchitectureMap {
                        inputs: ARCH_INPUTS.iter().map(|(icon, label, detail)| ArchNode {
                            icon,
                            label: t(language, label).to_string(),
                            detail: t(language, detail).to_string(),
                        }).collect::<Vec<_>>(),
                        outputs: ARCH_OUTPUTS.iter().map(|(icon, label, detail)| ArchNode {
                            icon,
                            label: t(language, label).to_string(),
                            detail: t(language, detail).to_string(),
                        }).collect::<Vec<_>>(),
                        hub_label: t(language, "home.arch.hub").to_string(),
                        hub_detail: t(language, "home.arch.hub_detail").to_string(),
                        footnote: t(language, "home.arch.foot").to_string(),
                    }
                    div { class: "agon-grid agon-grid--capabilities",
                        for (position, capability) in platform_selling_points.into_iter().enumerate() {
                            // The validation card leads and spans two columns: it is
                            // the capability the competing platforms lack, and it
                            // makes five cards resolve to a clean 2+1 / 1+1+1 grid
                            // instead of stranding the fifth on its own row.
                            div {
                                class: if position == 0 { "agon-feature agon-feature--lead reveal-item" } else { "agon-feature reveal-item" },
                                div { class: "agon-feature__icon",
                                    i { class: capability.icon }
                                }
                                div {
                                    h3 { class: "agon-feature__title", "{capability.title}" }
                                    p { class: "agon-feature__body", "{capability.body}" }
                                    if !capability.points.is_empty() {
                                        ul { class: "agon-feature__list",
                                            for point in capability.points {
                                                li { "{point}" }
                                            }
                                        }
                                    }
                                }
                                // Watermark index. Numbering the capabilities gives the
                                // grid a reading order instead of four interchangeable
                                // boxes; kept decorative so screen readers skip it.
                                span { class: "agon-feature__index", aria_hidden: "true", "{position + 1:02}" }
                            }
                        }
                    }
                }
            }

            // Live candle preview
            // section { class: "features-section", id: "live-candles",
            //     div { class: "container",
            //         h2 { class: "section-title", { t(language, "home.live.title") } }
            //         p { class: "section-subtitle", { t(language, "home.live.subtitle") } }
            //         div { class: "glass-card feature-card", style: "padding: 1.5rem;",
            //             CandleGraph {
            //                 pair: "BTC/USDT".to_string(),
            //                 timeframe: "1m".to_string(),
            //                 data: candles.read().clone(),
            //                 height: 320,
            //             }
            //             p { class: "mt-3", style: "color: rgba(255,255,255,0.6); font-size: 0.95rem;", { t(language, "home.live.caption") } }
            //         }
            //     }
            // }

            // Custody and risk. These are one section rather than two because they
            // answer the same question — "what stops this from hurting me" — from
            // opposite ends: the keys nobody can move, and the exposure something
            // else cuts before you have to.
            section { class: "agon-section reveal-on-scroll agon-band agon-band--vault", id: "safety",
                div { class: "container",
                    div { class: "agon-index reveal-item",
                        span { class: "agon-index__rule" }
                        span { class: "agon-index__num", "06" }
                        span { { t(language, "home.safety.badge") } }
                        span { class: "agon-index__rule" }
                    }
                    div { class: "agon-section__header reveal-item",
                        h2 { class: "agon-display agon-display--xl", { t(language, "home.safety.title") } }
                        p { class: "agon-lede", { t(language, "home.safety.subtitle") } }
                    }
                    div { class: "safety-split",

                        // ---- Custody -------------------------------------------
                        div { class: "agon-panel safety-panel reveal-item",
                            h3 { class: "agon-display agon-display--md", { t(language, "home.safety.keys.title") } }
                            p { class: "safety-panel__lede", { t(language, "home.safety.keys.body") } }
                            div { class: "safety-keys",
                                div { class: "safety-venues",
                                    span { class: "safety-venues__label", { t(language, "home.safety.keys.venues") } }
                                    for (monogram, name) in SAFETY_VENUES {
                                        div { class: "safety-venue",
                                            span { class: "safety-venue__mark", "{monogram}" }
                                            span { class: "safety-venue__name", "{name}" }
                                        }
                                    }
                                }
                                div { class: "safety-crest-slot",
                                    SecurityCrest {}
                                }
                                ul { class: "safety-facts",
                                    for fact_key in SAFETY_FACTS {
                                        li {
                                            Icon { name: "check" }
                                            { t(language, fact_key) }
                                        }
                                    }
                                }
                            }
                        }

                        // ---- Risk ----------------------------------------------
                        div { class: "agon-panel safety-panel reveal-item",
                            h3 { class: "agon-display agon-display--md", { t(language, "home.safety.risk.title") } }
                            p { class: "safety-panel__lede", { t(language, "home.safety.risk.body") } }
                            div { class: "risk-phases",
                                for (modifier, key) in [
                                    ("risk-phase--loss", "home.safety.risk.phase_uncontrolled"),
                                    ("risk-phase--trip", "home.safety.risk.phase_breaker"),
                                    ("risk-phase--safe", "home.safety.risk.phase_preserved"),
                                ] {
                                    span { class: "risk-phase {modifier}",
                                        span { class: "risk-phase__led" }
                                        { t(language, key) }
                                    }
                                }
                            }
                            div { class: "risk-curve-slot",
                                RiskCurve {}
                            }
                            div { class: "risk-controls",
                                for (icon, key) in RISK_CONTROLS {
                                    div { class: "risk-control",
                                        span { class: "risk-control__icon", i { class: icon } }
                                        span { class: "risk-control__label", { t(language, key) } }
                                    }
                                }
                            }
                            p { class: "agon-figure-note agon-figure-note--flush",
                                Icon { name: "info" }
                                { t(language, "home.safety.risk.caption") }
                            }
                        }
                    }
                }
            }

            // Pricing
            section { class: "pricing-section agon-section reveal-on-scroll agon-band agon-band--plate", id: "pricing",
                div { class: "container",
                    div { class: "agon-index reveal-item",
                        span { class: "agon-index__rule" }
                        span { class: "agon-index__num", "07" }
                        span { { t(language, "home_extra.pricing") } }
                        span { class: "agon-index__rule" }
                    }
                    div { class: "agon-section__header reveal-item",
                        h2 { class: "agon-display agon-display--xl", { t(language, "home.pricing.title") } }
                        p { class: "agon-lede", { t(language, "home.pricing.subtitle") } }
                    }
                    if let Some(offer) = reseller_offer.read().clone() {
                        div { class: "agon-panel agon-panel--accent agon-panel--tight reveal-item",
                            style: "margin-top: 1rem;",
                            p { class: "agon-kicker", { t(language, "home.checkout.reseller_detected") } }
                            p { style: "margin: 0; color: var(--agon-body-ink);",
                                "Tier "
                                strong { style: "color: var(--text-light);", "{offer.tier.to_uppercase()}" }
                                "  •  Billing "
                                strong { style: "color: var(--text-light);", "{offer.billing_period}" }
                                "  •  Price "
                                strong { style: "color: var(--accent-green-light);", {format!("${:.2}", offer.price_cents as f64 / 100.0)} }
                            }
                        }
                    }
                    if let Some(err) = reseller_error.read().clone() {
                        div { class: "alert alert-warning", style: "margin-top: 1rem;", "{err}" }
                    }
                    div {
                        class: "d-flex justify-content-center",
                        style: "margin-top: 1.5rem;",
                        div {
                            class: "agon-panel agon-panel--tight agon-panel--no-crosshair reveal-item pricing-cycle-shell",
                            style: "width: 100%; max-width: 520px;",
                            BillingCycleSelector {
                                lang: language,
                                selected: current_billing,
                                on_change: move |value| billing_period.set(value),
                                title: t(language, "billing_cycle.title"),
                                monthly_label: t(language, "billing_cycle.monthly"),
                                annual_upfront_label: t(language, "billing_cycle.annual_upfront"),
                                annual_installments_label: t(language, "billing_cycle.annual_installments"),
                                helper_text: Some(t(language, "billing_cycle.helper")),
                                show_annual_upfront: reseller_offer.read().is_some(),
                            }
                        }
                    }
                    // Six cards side by side forced a six-way comparison before the
                    // visitor knew what any of them meant. The three that cover most
                    // people lead; the rest stay one click away rather than gone, so
                    // nobody has to hunt for VIP or Enterprise.
                    div { class: "mt-5 pricing-grid pricing-grid--primary",
                        for plan in plans.iter().filter(|p| PRIMARY_PLAN_IDS.contains(&p.id)).cloned() {
                            { pricing_card(plan, lang_path.clone(), current_billing, current_pricing_region, language, selected_plan) }
                        }
                    }
                    if *show_all_plans.read() {
                        div { class: "pricing-grid pricing-grid--secondary",
                            for plan in plans.iter().filter(|p| !PRIMARY_PLAN_IDS.contains(&p.id)).cloned() {
                                { pricing_card(plan, lang_path.clone(), current_billing, current_pricing_region, language, selected_plan) }
                            }
                        }
                    }
                    div { class: "pricing-toggle-row",
                        button {
                            r#type: "button",
                            class: "pricing-toggle",
                            aria_expanded: if *show_all_plans.read() { "true" } else { "false" },
                            onclick: move |_| {
                                let current = *show_all_plans.read();
                                show_all_plans.set(!current);
                            },
                            if *show_all_plans.read() {
                                { t(language, "home.pricing.show_fewer") }
                                Icon { name: "chevron-up" }
                            } else {
                                { t(language, "home.pricing.show_all") }
                                Icon { name: "chevron-down" }
                            }
                        }
                    }
                    // Trade-volume plan — a SEPARATE billing model, not a fee on top of the
                    // flat plans above. Pay a % of volume instead of a monthly subscription;
                    // the rate drops and the capabilities rise as monthly volume grows.
                    div {
                        class: "agon-panel reveal-item pricing-volume-plan",
                        style: "margin-top: 2rem;",
                        div { class: "pricing-volume-head",
                            div {
                                span { class: "agon-pill agon-pill--accent pricing-volume-pill", { t(language, "home.volume_plan.badge") } }
                                h3 { class: "agon-display agon-display--md pricing-volume-title",
                                    { t(language, "home.volume_plan.title") }
                                }
                                p { class: "pricing-volume-blurb",
                                    { t(language, "home.volume_plan.blurb") }
                                }
                            }
                            if !VOLUME_PLAN_ENABLED {
                                span { class: "pricing-volume-soon", { t(language, "home.volume_plan.coming_soon") } }
                            }
                        }
                        div { class: "pricing-volume-grid",
                            for tier in VOLUME_TIERS.iter() {
                                div { class: "pricing-volume-rung",
                                    div { class: "pricing-volume-rate", "{tier.rate}" }
                                    div { class: "pricing-volume-band",
                                        match tier.up_to {
                                            Some(cap) => rsx! {
                                                { t(language, "home.volume_plan.up_to") }
                                                " {cap}"
                                                span { class: "pricing-volume-per", { t(language, "home.volume_plan.per_month") } }
                                            },
                                            None => rsx! {
                                                "{VOLUME_TOP_FLOOR}+"
                                                span { class: "pricing-volume-per", { t(language, "home.volume_plan.per_month") } }
                                            },
                                        }
                                    }
                                    div { class: "pricing-volume-equiv",
                                        { t(language, "home.volume_plan.includes") }
                                        " "
                                        strong { { t(language, tier.equivalent_tier_key) } }
                                    }
                                }
                            }
                            div { class: "pricing-volume-rung",
                                div { class: "pricing-volume-rate pricing-volume-rate--muted", { t(language, "home.volume_plan.negotiated") } }
                                div { class: "pricing-volume-band", { t(language, "home.volume_plan.unlimited") } }
                                div { class: "pricing-volume-equiv",
                                    { t(language, "home.volume_plan.includes") }
                                    " "
                                    strong { { t(language, "home.pricing.enterprise.tier") } }
                                }
                            }
                        }
                        p { class: "pricing-volume-foot",
                            Icon { name: "info" }
                            if VOLUME_PLAN_ENABLED {
                                { t(language, "home.volume_plan.foot_enabled") }
                            } else {
                                { t(language, "home.volume_plan.foot_coming") }
                            }
                        }
                    }
                    if let Some((selection, selected_amount, selected_suffix, detail_text)) = selected_summary {
                        div {
                            class: "agon-panel agon-panel--accent mt-4 reveal-item pricing-selection-shell",
                            p { class: "agon-kicker", style: "margin-bottom: 0.5rem;", { t(language, "home.checkout.selected_plan") } }
                            div { class: "d-flex flex-wrap align-items-baseline justify-content-between pricing-selection-header",
                                style: "gap: 1rem; margin-bottom: 0.6rem;",
                                h3 { class: "agon-display agon-display--md", "{selection.tier}" }
                                h3 { class: "agon-display agon-display--md",
                                    "{selected_amount}"
                                    span { style: "font-size: 1rem; color: var(--text-muted); margin-left: 0.3rem; font-weight: 500;", "{selected_suffix}" }
                                }
                            }
                            p { style: "color: var(--agon-body-ink); margin: 0 0 1rem;", "{detail_text}" }
                            if let Some(offer) = reseller_offer.read().clone() {
                                div { class: "agon-pill agon-pill--accent", style: "margin-bottom: 1rem;",
                                    { t(language, "home.checkout.reseller_price") }
                                    strong { {format!("${:.2}", offer.price_cents as f64 / 100.0)} }
                                }
                            }
                            hr { class: "agon-hairline", style: "margin: 1rem 0;" }
                            p { class: "agon-kicker", style: "margin-bottom: 0.5rem;", { t(language, "home.checkout.coupon_code") } }
                            div { class: "d-flex pricing-coupon-row", style: "gap: 0.5rem; align-items: center; margin-bottom: 1rem;",
                                input {
                                    class: "form-control pricing-coupon-input",
                                    r#type: "text",
                                    placeholder: "AGONTRADE10",
                                    value: "{coupon_code.read()}",
                                    oninput: move |evt| coupon_code.set(evt.value()),
                                    style: "max-width: 260px;",
                                }
                                span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "home.checkout.optional") } }
                            }
                            p { class: "agon-kicker", style: "margin-bottom: 0.5rem;", { t(language, "home.checkout.payment_method") } }
                            div { class: "payment-method-grid", style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.65rem;",
                                for method in payment_methods.clone() {
                                    button {
                                        r#type: "button",
                                        class: if current_payment == method.id { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                        style: "width: 100%; text-align: left; border-radius: 12px; padding: 0.65rem 0.8rem;",
                                        onclick: move |_| selected_payment.set(method.id.to_string()),
                                        div { style: "font-weight: 700;", "{method.label}" }
                                        p { style: "margin: 0; color: rgba(255,255,255,0.7); font-size: 0.9rem;", "{method.detail}" }
                                    }
                                }
                            }
                            p { style: "margin: 0.75rem 0 0; color: var(--text-muted); font-size: 0.85rem;", { t(language, "home.checkout.methods_note") } }
                            button {
                                r#type: "button",
                                class: "btn btn-primary-custom mt-3",
                                style: "width: 100%; padding: 0.85rem; border-radius: 12px;",
                                disabled: *checkout_pending.read(),
                                onclick: move |_| {
                                    if *checkout_pending.read() {
                                        return;
                                    }
                                    checkout_pending.set(true);
                                    checkout_error.set(None);
                                    #[cfg(target_arch = "wasm32")]
                                    {
                                        let billing_value = match current_billing {
                                            BillingCycle::AnnualUpfront => "annual",
                                            BillingCycle::AnnualInstallments => "annual_installments",
                                            BillingCycle::Monthly => "monthly",
                                        };
                                        let payment_pref = current_payment.clone();
                                        let plan_id = selection.id.clone();
                                        let coupon_value = coupon_code.read().trim().to_string();
                                        let coupon = if coupon_value.is_empty() {
                                            None
                                        } else {
                                            Some(coupon_value)
                                        };
                                        let reseller_token = reseller_token.read().clone();
                                        wasm_bindgen_futures::spawn_local(async move {
                                            let result = start_checkout(
                                                &plan_id,
                                                billing_value,
                                                &payment_pref,
                                                coupon,
                                                reseller_token,
                                                language.as_path(),
                                            )
                                            .await;
                                            // On success the tab navigates to the gateway; on
                                            // error we surface it and re-enable the button.
                                            if let Err(err) = result {
                                                web_sys::console::error_1(&JsValue::from_str(&err));
                                                checkout_error.set(Some(err));
                                            }
                                            checkout_pending.set(false);
                                        });
                                    }
                                },
                                if *checkout_pending.read() {
                                    Icon { name: "loader", class: "is-spinning".to_string() }
                                    { t(language, "home.checkout.starting") }
                                } else {
                                    { t(language, "home.checkout.proceed") }
                                }
                            }
                            if let Some(err) = checkout_error.read().clone() {
                                p { style: "margin: 0.75rem 0 0; color: #ff8a8a; font-size: 0.85rem;", "{err}" }
                            }
                        }
                    }
                }
            }

            // CTA
            section { class: "agon-section cta-section reveal-on-scroll agon-band agon-band--glow",
                div { class: "container",
                    div { class: "agon-cta reveal-item",
                        p { class: "agon-kicker agon-kicker--center", { t(language, "home.cta.kicker") } }
                        h2 { class: "agon-display agon-display--xl", style: "margin-bottom: 1rem;", { t(language, "home.cta.title") } }
                        p { class: "agon-lede", style: "margin: 0 auto 2rem;", { t(language, "home.cta.subtitle") } }
                        div { class: "d-flex justify-content-center flex-wrap cta-actions",
                            a { class: "btn btn-primary-custom btn-lg mr-3 mb-2", href: "{register_href}", { t(language, "home.cta.trial") } }
                            a { class: "btn btn-outline-custom btn-lg mb-2", href: format!("/{}/pricing", lang_path), { t(language, "home.cta.view_pricing") } }
                        }
                        p { style: "margin: 1.5rem 0 0; color: var(--text-muted); font-size: 0.85rem;", { t(language, "home.cta.note") } }
                    }
                }
            }

            // Talk to the founder
            section { class: "agon-section agon-section--tight reveal-on-scroll agon-band agon-band--quiet",
                div { class: "container",
                    div { class: "founder-contact reveal-item",
                        p { class: "agon-kicker agon-kicker--center", { t(language, "home.founder.kicker") } }
                        h2 { class: "agon-display agon-display--lg", style: "margin-bottom: 0.75rem;",
                            { t(language, "home.founder.title") }
                        }
                        p { class: "agon-lede", style: "margin: 0 auto 2rem;",
                            { t(language, "home.founder.subtitle") }
                        }
                        div { class: "founder-contact__links",
                            a {
                                class: "founder-contact__link",
                                href: "https://wa.me/5548984256517",
                                target: "_blank",
                                rel: "noopener noreferrer",
                                Icon { name: "phone" }
                                span { class: "founder-contact__label", "WhatsApp" }
                                span { class: "founder-contact__value", "+55 (48) 98425-6517" }
                            }
                            a {
                                class: "founder-contact__link",
                                href: "https://t.me/Kunhah127",
                                target: "_blank",
                                rel: "noopener noreferrer",
                                Icon { name: "send" }
                                span { class: "founder-contact__label", "Telegram" }
                                span { class: "founder-contact__value", "@Kunhah127" }
                            }
                            div {
                                class: "founder-contact__link",
                                Icon { name: "message" }
                                span { class: "founder-contact__label", "Discord" }
                                span { class: "founder-contact__value", "kunhah" }
                            }
                        }
                    }
                }
            }

            // Footer
            footer { class: "footer reveal-on-scroll",
                div { class: "container",
                    div { class: "row",
                        div { class: "col-lg-4 mb-4",
                            h3 { class: "mb-3", style: "color: var(--accent-green); font-weight: 700;",
                                Icon { name: "trending-up" }
                                span { style: "margin-left: 0.5rem;", { t(language, "brand.name") } }
                            }
                            p { style: "color: rgba(255,255,255,0.6); line-height: 1.7;",
                                { t(language, "home.footer.description") }
                            }
                            div { class: "social-links mt-4",
                                a { href: format!("/{}/business-request", lang_path), aria_label: t(language, "home.footer.social.contact"), title: t(language, "home.footer.social.contact"), Icon { name: "mail" } }
                                a { href: format!("/{}/affiliate", lang_path), aria_label: t(language, "home.footer.social.affiliate"), title: t(language, "home.footer.social.affiliate"), Icon { name: "users" } }
                                a { href: format!("/{}/blog", lang_path), aria_label: t(language, "home.footer.social.blog"), title: t(language, "home.footer.social.blog"), Icon { name: "newspaper" } }
                                a { href: format!("/{}/privacy", lang_path), aria_label: t(language, "home.footer.social.privacy"), title: t(language, "home.footer.social.privacy"), Icon { name: "shield-check" } }
                            }
                        }
                        { footer_col(t(language, "home.footer.product"), vec![
                            ("#features".to_string(), t(language, "home.nav.features")),
                            (format!("/{}/pricing", lang_path), t(language, "home.nav.pricing")),
                            (format!("/{}/dashboard", lang_path), t(language, "dashboard.title")),
                            (format!("/{}/analytics", lang_path), t(language, "home.footer.api_docs")),
                            // Crawl entry point for the ~200 asset/exchange
                            // landing pages, which are otherwise reachable only
                            // from the sitemap.
                            (format!("/{}/trade", lang_path), t(language, "home.footer.markets")),
                        ]) }
                        { footer_col(t(language, "home.footer.company"), vec![
                            ("#features".to_string(), t(language, "home.footer.about")),
                            (format!("/{}/blog", lang_path), t(language, "home.footer.blog")),
                            (format!("/{}/register", lang_path), t(language, "home.footer.careers")),
                            (format!("/{}/business-request", lang_path), t(language, "home.footer.contact")),
                        ]) }
                        { footer_col(t(language, "home.footer.resources"), vec![
                            (format!("/{}/bot-json-guide", lang_path), t(language, "home.footer.resources.bot_json")),
                            (format!("/{}/support", lang_path), t(language, "nav.support")),
                            (format!("/{}/affiliate", lang_path), t(language, "home.footer.refer")),
                            (format!("/{}/pricing", lang_path), t(language, "home.footer.guide")),
                            (format!("/{}/compare", lang_path), t(language, "home.footer.compare")),
                            (format!("/{}/privacy", lang_path), t(language, "home.footer.security")),
                        ]) }
                        { footer_col(t(language, "home.footer.legal"), vec![
                            (format!("/{}/privacy", lang_path), t(language, "home.footer.privacy")),
                            (format!("/{}/terms", lang_path), t(language, "home.footer.terms")),
                            (format!("/{}/privacy", lang_path), t(language, "home.footer.cookie")),
                            (format!("/{}/terms", lang_path), t(language, "home.footer.compliance")),
                        ]) }
                    }
                    hr { style: "border-color: rgba(255,255,255,0.1); margin: 3rem 0 2rem;" }
                    div { class: "row",
                        div { class: "col-md-6 text-center text-md-left",
                            p { style: "color: rgba(255,255,255,0.5); margin: 0;", { t(language, "home.footer.copyright") } }
                        }
                        div { class: "col-md-6 text-center text-md-right",
                            p { style: "color: rgba(255,255,255,0.5); margin: 0;",
                                { t(language, "home.footer.made_with_pre") }
                                Icon { name: "heart" }
                                { t(language, "home.footer.made_with_post") }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn hero_fact_block(fact: HeroFact) -> Element {
    rsx! {
        div { class: "hero-fact-card reveal-item", style: "min-width: 0; padding: 0.48rem 0.55rem; border-radius: 10px; background: rgba(255,255,255,0.025); border: 1px solid rgba(255,255,255,0.045); text-align: left;",
            div { class: "hero-fact-title", style: "font-size: 0.6rem; text-transform: uppercase; letter-spacing: 0.08em; color: rgba(184,216,230,0.56); margin-bottom: 0.18rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;", "{fact.title}" }
            div { class: "hero-fact-detail", style: "color: rgba(245,250,252,0.88); font-size: 0.74rem; font-weight: 600; line-height: 1.25; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;", "{fact.detail}" }
            }
    }
}

fn hero_stat_card(title: &'static str, value: String, subtitle: &'static str) -> Element {
    rsx! {
        div { title: "{subtitle}", style: "min-width: 0; padding: 0.42rem 0.5rem; border-radius: 10px; background: rgba(0,182,133,0.045); border: 1px solid rgba(0,182,133,0.08);",
            p { style: "margin: 0 0 0.1rem 0; color: rgba(184,216,230,0.62); font-size: 0.58rem; text-transform: uppercase; letter-spacing: 0.07em; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;", "{title}" }
            p { style: "margin: 0; color: var(--text-light); font-size: 0.82rem; font-weight: 750; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;", "{value}" }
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
// what the Solana `agon_swap` program and the EVM `ArbitrageExecutor` enforce on-chain.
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
            div { class: format!("{bg_class} reveal-item lift-hover"), style: format!("height: 100%; display: flex; flex-direction: column;{}", if is_selected { " box-shadow: 0 0 0 2px rgba(0,182,133,0.35);" } else { "" }),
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
        div { class: "col-lg-2 col-md-6 mb-4",
            p { class: "agon-kicker", style: "margin-bottom: 0.9rem;", "{title}" }
            ul { class: "footer-links",
                for (href, label) in links {
                    li { a { href: "{href}", "{label}" } }
                }
            }
        }
    }
}

#[derive(Clone)]
struct HeroFact {
    title: &'static str,
    detail: String,
}

#[derive(Clone)]
struct ProductCapability {
    icon: &'static str,
    title: &'static str,
    body: &'static str,
    points: Vec<&'static str>,
}

#[derive(Clone)]
struct MarketMover {
    symbol: String,
    change_pct: f64,
    price: Option<f64>,
}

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

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct PublicCopySource {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    broker: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    simulation_mode: bool,
    #[serde(default)]
    total_trades: i32,
    #[serde(default)]
    profit: f64,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_market_movers() -> Option<Vec<MarketMover>> {
    let value: Value = match grpc_json("GET", "/api/public/prices", None).await.ok() {
        Some(value) => value,
        None => fetch_binance_market_movers().await?,
    };
    let arr = value.as_array()?;
    if arr.is_empty() {
        let fallback = fetch_binance_market_movers().await?;
        if fallback.as_array().map(|items| items.is_empty()).unwrap_or(true) {
            return None;
        }
        return parse_market_movers(&fallback);
    }

    parse_market_movers(&value)
}

#[cfg(target_arch = "wasm32")]
fn parse_market_movers(value: &Value) -> Option<Vec<MarketMover>> {
    let arr = value.as_array()?;
    let mut movers: Vec<MarketMover> = arr
        .iter()
        .filter_map(|entry| {
            let raw_symbol = entry
                .get("symbol")
                .and_then(|v| v.as_str())
                .unwrap_or("BTCUSDT");
            let symbol = format_market_symbol(raw_symbol);
            let change_pct = extract_change_pct(entry).unwrap_or(0.0);
            let price = extract_price(entry);
            Some(MarketMover {
                symbol,
                change_pct,
                price,
            })
        })
        .collect();

    movers.sort_by(|a, b| b.change_pct.abs().total_cmp(&a.change_pct.abs()));
    Some(movers)
}

#[cfg(target_arch = "wasm32")]
async fn fetch_binance_market_movers() -> Option<Value> {
    let window = web_sys::window()?;
    let resp_value = JsFuture::from(window.fetch_with_str(
        "https://api.binance.com/api/v3/ticker/24hr",
    ))
    .await
    .ok()?;
    let resp: web_sys::Response = resp_value.dyn_into().ok()?;
    if !resp.ok() {
        return None;
    }
    let json = JsFuture::from(resp.json().ok()?).await.ok()?;
    json.into_serde().ok()
}

#[cfg(target_arch = "wasm32")]
fn extract_change_pct(entry: &Value) -> Option<f64> {
    // Accept multiple backend field conventions.
    for key in [
        "change_24h_pct",
        "change_24h_percent",
        "change_percent_24h",
        "price_change_percent_24h",
        "price_change_percentage_24h",
        "percent_change_24h",
        "priceChangePercent",
        "change_24h",
    ] {
        if let Some(value) = entry.get(key).and_then(parse_json_number) {
            return Some(value);
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn extract_price(entry: &Value) -> Option<f64> {
    entry
        .get("price")
        .and_then(parse_json_number)
        .or_else(|| entry.get("current_price").and_then(parse_json_number))
        .or_else(|| entry.get("lastPrice").and_then(parse_json_number))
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

#[cfg(target_arch = "wasm32")]
async fn ensure_landing_bot_context() -> Option<LandingBotContext> {
    if let Some(sources) = fetch_public_copy_sources().await {
        if let Some(source) = random_public_copy_source(&sources) {
            return Some(build_public_copy_source_context(&source));
        }
    }

    let snapshot = grpc::get_dashboard_snapshot().await.ok()?;
    if let Some(bot) = snapshot
        .bots
        .iter()
        .filter(|bot| bot.is_active && prefers_copy_trading_bot(&bot.name))
        .max_by_key(|bot| landing_bot_rank(bot))
    {
        return Some(build_landing_bot_context(bot, false));
    }

    if let Some(bot) = snapshot
        .bots
        .iter()
        .filter(|bot| !bot.is_active && prefers_copy_trading_bot(&bot.name))
        .max_by_key(|bot| landing_bot_rank(bot))
    {
        let auto_started = grpc::start_bot(&bot.id).await.is_ok();
        return Some(build_landing_bot_context(bot, auto_started));
    }

    if let Some(bot) = snapshot
        .bots
        .iter()
        .filter(|bot| bot.is_active)
        .max_by_key(|bot| landing_bot_rank(bot))
    {
        return Some(build_landing_bot_context(bot, false));
    }

    let bot = snapshot.bots.iter().max_by_key(|bot| landing_bot_rank(bot))?;
    let auto_started = grpc::start_bot(&bot.id).await.is_ok();
    Some(build_landing_bot_context(bot, auto_started))
}

#[cfg(target_arch = "wasm32")]
async fn fetch_public_copy_sources() -> Option<Vec<PublicCopySource>> {
    grpc_json("GET", "/api/public/trading-presets/sources", None)
        .await
        .ok()
}

#[cfg(target_arch = "wasm32")]
fn random_public_copy_source(sources: &[PublicCopySource]) -> Option<PublicCopySource> {
    let active_sources: Vec<&PublicCopySource> = sources
        .iter()
        .filter(|source| source.is_active && !source.bot_id.trim().is_empty())
        .collect();
    if active_sources.is_empty() {
        return None;
    }
    let index = (Math::random() * active_sources.len() as f64).floor() as usize;
    active_sources.get(index).map(|source| (*source).clone())
}

fn build_public_copy_source_context(source: &PublicCopySource) -> LandingBotContext {
    let mode_label = if source.simulation_mode {
        "Simulation".to_string()
    } else {
        "Live".to_string()
    };
    let broker_label = prettify_broker_label(&source.broker);
    LandingBotContext {
        id: source.bot_id.clone(),
        ws_url: format!("/ws/public-copy/{}", source.bot_id),
        bot_name: if source.name.trim().is_empty() {
            "Public copy source".to_string()
        } else {
            source.name.clone()
        },
        broker_label: broker_label.clone(),
        symbol: source.symbol.clone(),
        mode_label: mode_label.clone(),
        total_trades: source.total_trades,
        profit_label: format_profit_label(source.profit),
        auto_started: false,
        status_label: format!("Public copy source • {broker_label} • {mode_label}"),
        use_binance_stream: false,
        binance_interval: String::new(),
    }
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
fn build_landing_bot_context(
    bot: &grpc::agontrade_bot::BotSummary,
    auto_started: bool,
) -> LandingBotContext {
    let mode_label = if bot.simulation_mode {
        "Simulation".to_string()
    } else {
        "Live".to_string()
    };
    let broker_label = prettify_broker_label(&bot.broker);
    let status_label = if auto_started && prefers_copy_trading_bot(&bot.name) {
        format!("Starting default copy bot • {broker_label} • {mode_label}")
    } else if auto_started {
        format!("Starting default bot • {broker_label} • {mode_label}")
    } else if bot.is_active {
        format!("{broker_label} • {mode_label}")
    } else {
        format!("Selected bot • {broker_label} • {mode_label}")
    };

    LandingBotContext {
        id: bot.id.clone(),
        ws_url: format!("/ws/{}", bot.id),
        bot_name: if bot.name.trim().is_empty() {
            "Active trading bot".to_string()
        } else {
            bot.name.clone()
        },
        broker_label,
        symbol: bot.symbol.clone(),
        mode_label,
        total_trades: bot.total_trades,
        profit_label: format_profit_label(bot.profit),
        auto_started,
        status_label,
        use_binance_stream: false,
        binance_interval: String::new(),
    }
}

#[cfg(target_arch = "wasm32")]
fn landing_bot_rank(bot: &grpc::agontrade_bot::BotSummary) -> (u8, u8, i32, i64) {
    (
        prefers_copy_trading_bot(&bot.name) as u8,
        (!bot.simulation_mode) as u8,
        bot.total_trades,
        bot.created_at,
    )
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

#[cfg(target_arch = "wasm32")]
fn prefers_copy_trading_bot(name: &str) -> bool {
    name.to_ascii_lowercase().contains("copy")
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

fn format_optional_price(value: Option<f64>) -> String {
    value
        .map(|value| {
            if value >= 1000.0 {
                format!("${value:.2}")
            } else if value >= 1.0 {
                format!("${value:.4}")
            } else {
                format!("${value:.6}")
            }
        })
        .unwrap_or_else(|| "Waiting".to_string())
}

fn format_compact_number(value: f64) -> String {
    let abs = value.abs();
    if abs >= 1_000_000_000.0 {
        format!("{:.2}B", value / 1_000_000_000.0)
    } else if abs >= 1_000_000.0 {
        format!("{:.2}M", value / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{:.2}K", value / 1_000.0)
    } else {
        format!("{value:.2}")
    }
}

fn format_signal_strength(value: Option<f64>) -> String {
    value
        .map(|value| format!("{:.0}%", (value * 100.0).clamp(0.0, 999.0)))
        .unwrap_or_else(|| "Waiting".to_string())
}

fn format_rsi_buy_strength(rsi: Option<f64>) -> String {
    match rsi {
        Some(rsi) => {
            let value = ((50.0 - rsi) / 50.0).clamp(0.0, 1.0);
            format!("{:.0}%", value * 100.0)
        }
        None => "Waiting".to_string(),
    }
}

fn format_rsi_sell_strength(rsi: Option<f64>) -> String {
    match rsi {
        Some(rsi) => {
            let value = ((rsi - 50.0) / 50.0).clamp(0.0, 1.0);
            format!("{:.0}%", value * 100.0)
        }
        None => "Waiting".to_string(),
    }
}

fn format_last_trade(kind: Option<String>, quantity: Option<f64>, price: Option<f64>) -> String {
    match (kind, quantity, price) {
        (Some(kind), Some(quantity), Some(price)) => {
            format!("{} {} @ {}", kind.to_ascii_uppercase(), format_compact_number(quantity), format_optional_price(Some(price)))
        }
        _ => "No fills yet".to_string(),
    }
}

fn prettify_broker_label(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "binance" | "binance_spot" => "Binance".to_string(),
        "coinbase" | "coinbase_spot" => "Coinbase".to_string(),
        "kraken" => "Kraken".to_string(),
        "bybit" => "Bybit".to_string(),
        other if other.is_empty() => "Unknown broker".to_string(),
        other => other
            .split('_')
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn format_profit_label(value: f64) -> String {
    format!("{value:+.2}")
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
