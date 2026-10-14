#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::app::Route;
use crate::components::bot_form::BotForm;
use crate::components::risk_disclosure::RiskDisclosureBanner;
use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use serde_json::{Map, Value, json};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

fn marketplace_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "title_required" => "Title is required",
            "published" => "Strategy published successfully!",
            "saved" => "Strategy snapshot saved to your marketplace library.",
            "rating_submitted" => "Rating submitted!",
            "updated" => "Strategy updated.",
            "removed" => "Strategy removed.",
            "title" => "Strategy Marketplace",
            "subtitle" => "Discover, share, and copy community trading configurations. Listings do not display self-reported performance claims.",
            "cancel" => "Cancel",
            "publish" => "Publish Strategy",
            "all_strategies" => "All Strategies",
            "my_strategies" => "My Strategies",
            "sign_in_publish" => "Sign in to publish",
            "dismiss" => "Dismiss",
            "publish_form" => "Publish Your Strategy",
            "field.title" => "Title",
            "field.description" => "Description",
            "field.pair" => "Trading Pair",
            "field.exchange" => "Exchange",
            "field.timeframe" => "Timeframe",
            "field.strategy_type" => "Strategy Type",
            "field.risk" => "Risk Level",
            "field.config" => "Configuration JSON",
            "publish_note" => "Performance claims are not accepted in marketplace listings. Share the configuration and strategy description only.",
            "publishing" => "Publishing...",
            "search_placeholder" => "Search strategies, authors...",
            "search" => "Search",
            "all_exchanges" => "All Exchanges",
            "all_pairs" => "All Pairs",
            "all_types" => "All Types",
            "all_risk" => "All Risk Levels",
            "stats.strategies" => "Strategies",
            "loading" => "Loading strategies...",
            "empty.title" => "No strategies found",
            "empty.body" => "Be the first to publish a trading strategy!",
            _ => key,
        },
        Language::PtBr => match key {
            "title_required" => "O titulo e obrigatorio",
            "published" => "Estrategia publicada com sucesso!",
            "saved" => "Snapshot da estrategia salvo na sua biblioteca do marketplace.",
            "rating_submitted" => "Avaliacao enviada!",
            "updated" => "Estrategia atualizada.",
            "removed" => "Estrategia removida.",
            "title" => "Marketplace de Estrategias",
            "subtitle" => "Descubra, compartilhe e copie configuracoes de trading da comunidade. Os anuncios nao exibem alegacoes de performance auto-reportadas.",
            "cancel" => "Cancelar",
            "publish" => "Publicar estrategia",
            "all_strategies" => "Todas as estrategias",
            "my_strategies" => "Minhas estrategias",
            "sign_in_publish" => "Entre para publicar",
            "dismiss" => "Fechar",
            "publish_form" => "Publique sua estrategia",
            "field.title" => "Titulo",
            "field.description" => "Descricao",
            "field.pair" => "Par de trading",
            "field.exchange" => "Corretora",
            "field.timeframe" => "Timeframe",
            "field.strategy_type" => "Tipo de estrategia",
            "field.risk" => "Nivel de risco",
            "field.config" => "JSON de configuracao",
            "publish_note" => "Alegacoes de performance nao sao aceitas nas listagens do marketplace. Compartilhe apenas a configuracao e a descricao da estrategia.",
            "publishing" => "Publicando...",
            "search_placeholder" => "Buscar estrategias, autores...",
            "search" => "Buscar",
            "all_exchanges" => "Todas as corretoras",
            "all_pairs" => "Todos os pares",
            "all_types" => "Todos os tipos",
            "all_risk" => "Todos os niveis de risco",
            "stats.strategies" => "Estrategias",
            "loading" => "Carregando estrategias...",
            "empty.title" => "Nenhuma estrategia encontrada",
            "empty.body" => "Seja o primeiro a publicar uma estrategia de trading!",
            _ => marketplace_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "title_required" => "El titulo es obligatorio",
            "published" => "Estrategia publicada con exito!",
            "saved" => "Snapshot de la estrategia guardado en tu biblioteca del marketplace.",
            "rating_submitted" => "Resena enviada!",
            "updated" => "Estrategia actualizada.",
            "removed" => "Estrategia eliminada.",
            "title" => "Marketplace de Estrategias",
            "subtitle" => "Descubre, comparte y copia configuraciones de trading de la comunidad. Las fichas no muestran afirmaciones de rendimiento auto-reportadas.",
            "cancel" => "Cancelar",
            "publish" => "Publicar estrategia",
            "all_strategies" => "Todas las estrategias",
            "my_strategies" => "Mis estrategias",
            "sign_in_publish" => "Inicia sesion para publicar",
            "dismiss" => "Cerrar",
            "publish_form" => "Publica tu estrategia",
            "field.title" => "Titulo",
            "field.description" => "Descripcion",
            "field.pair" => "Par de trading",
            "field.exchange" => "Exchange",
            "field.timeframe" => "Timeframe",
            "field.strategy_type" => "Tipo de estrategia",
            "field.risk" => "Nivel de riesgo",
            "field.config" => "JSON de configuracion",
            "publish_note" => "Las afirmaciones de rendimiento no se aceptan en los listados del marketplace. Comparte solo la configuracion y la descripcion de la estrategia.",
            "publishing" => "Publicando...",
            "search_placeholder" => "Buscar estrategias, autores...",
            "search" => "Buscar",
            "all_exchanges" => "Todos los exchanges",
            "all_pairs" => "Todos los pares",
            "all_types" => "Todos los tipos",
            "all_risk" => "Todos los niveles de riesgo",
            "stats.strategies" => "Estrategias",
            "loading" => "Cargando estrategias...",
            "empty.title" => "No se encontraron estrategias",
            "empty.body" => "Se el primero en publicar una estrategia de trading!",
            _ => marketplace_text(Language::EnUs, key),
        },
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct Strategy {
    id: String,
    author_username: String,
    title: String,
    description: String,
    pair: String,
    exchange: String,
    timeframe: String,
    strategy_type: String,
    risk_level: String,
    config_json: String,
    tags: Vec<String>,
    is_public: bool,
    price_cents: i64,
    avg_rating: f64,
    total_ratings: i64,
    total_copies: i64,
    performance_source: String,
    performance_data_origin: String,
    monthly_return_pct: Option<f64>,
    max_drawdown_pct: Option<f64>,
    win_rate_pct: Option<f64>,
    total_trades: Option<i64>,
    license_kind: String,
    allow_modifications: bool,
    allow_redistribution: bool,
    allow_commercial_use: bool,
    moderation_status: String,
    created_at: String,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct StrategyListResponse {
    strategies: Vec<Strategy>,
    total: i64,
    page: i64,
    per_page: i64,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct StrategyRating {
    rating: i32,
    review: Option<String>,
    usage_type: String,
    duration_days: Option<i32>,
    verified: bool,
    created_at: String,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct CurrentUser {
    username: String,
    email: String,
    is_admin: bool,
}

#[cfg(target_arch = "wasm32")]
fn strategy_pair_to_symbol(pair: &str) -> String {
    pair.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase()
}

/// Inverse of `strategy_pair_to_symbol`: turn an exchange symbol like
/// `BTCUSDT` into a listing pair like `BTC/USDT`. Splits on the first known
/// quote asset; falls back to the raw (uppercased) symbol when none matches,
/// which the reverse round-trip (`strategy_pair_to_symbol`) still tolerates.
#[cfg(target_arch = "wasm32")]
fn symbol_to_strategy_pair(symbol: &str) -> String {
    let s = symbol.trim().to_uppercase();
    if s.contains('/') {
        return s;
    }
    for quote in ["USDT", "USDC", "BUSD", "USD", "BTC", "ETH", "EUR"] {
        if s.len() > quote.len() && s.ends_with(quote) {
            let base = &s[..s.len() - quote.len()];
            return format!("{base}/{quote}");
        }
    }
    s
}

#[cfg(target_arch = "wasm32")]
fn merge_strategy_into_bot_payload(strategy: &StrategyItem) -> Value {
    let parsed = serde_json::from_str::<Value>(&strategy.config_json).unwrap_or(Value::Null);
    let mut body = match parsed {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    body.entry("name".to_string())
        .or_insert_with(|| Value::String(format!("{} Copy", strategy.title.trim())));
    body.insert(
        "broker".to_string(),
        Value::String(strategy.exchange.trim().to_string()),
    );
    body.insert(
        "symbol".to_string(),
        Value::String(strategy_pair_to_symbol(&strategy.pair)),
    );
    body.insert("timeframe".to_string(), Value::String(strategy.timeframe.clone()));
    body.insert("strategy_id".to_string(), Value::String(strategy.id.clone()));
    body.entry("quantity".to_string()).or_insert_with(|| json!(1.0));
    body.entry("simulation_mode".to_string())
        .or_insert_with(|| Value::Bool(true));
    body.entry("watchlist".to_string()).or_insert(Value::Null);
    Value::Object(body)
}

#[component]
pub fn MarketplacePage(lang: Language) -> Element {
    let language = lang;

    let mut strategies: Signal<Vec<StrategyItem>> = use_signal(Vec::new);
    let mut total_count = use_signal(|| 0i64);
    let mut current_page = use_signal(|| 1i64);
    let mut loading = use_signal(|| true);
    let mut error_msg: Signal<Option<String>> = use_signal(|| None);
    let mut success_msg: Signal<Option<String>> = use_signal(|| None);

    let mut search_query = use_signal(String::new);
    let mut filter_exchange = use_signal(String::new);
    let mut filter_pair = use_signal(String::new);
    let mut filter_type = use_signal(String::new);
    let mut filter_risk = use_signal(String::new);
    let mut sort_by = use_signal(|| "popular".to_string());

    let mut show_publish = use_signal(|| false);
    let mut selected_strategy: Signal<Option<String>> = use_signal(|| None);
    let mut detail_strategy: Signal<Option<StrategyItem>> = use_signal(|| None);
    let mut show_my_strategies = use_signal(|| false);

    let mut pub_title = use_signal(String::new);
    let mut pub_description = use_signal(String::new);
    let mut pub_type = use_signal(|| "grid".to_string());
    let mut pub_risk = use_signal(|| "medium".to_string());
    // Listing price in whole-dollar form (empty / "0" = free). Converted to
    // cents and clamped server-side (`sanitize_price_cents`, max $5,000).
    let mut pub_price = use_signal(String::new);

    let mut rating_value = use_signal(|| 5i32);
    let mut rating_review = use_signal(String::new);
    let mut rating_usage_type = use_signal(|| "paper".to_string());
    let mut rating_duration_days = use_signal(String::new);
    let mut show_ratings: Signal<Option<String>> = use_signal(|| None);
    let mut ratings_list: Signal<Vec<RatingItem>> = use_signal(Vec::new);

    let mut is_logged_in = use_signal(|| false);
    let mut is_admin = use_signal(|| false);
    let mut admin_edit_strategy: Signal<Option<StrategyItem>> = use_signal(|| None);
    let mut admin_edit_title = use_signal(String::new);
    let mut admin_edit_description = use_signal(String::new);
    let mut admin_edit_config = use_signal(String::new);
    let mut admin_edit_public = use_signal(|| true);
    let mut admin_edit_moderation = use_signal(|| "active".to_string());
    let mut admin_edit_performance_source = use_signal(|| "self_reported".to_string());
    let mut admin_edit_data_origin = use_signal(|| "user_upload".to_string());
    let mut admin_edit_return = use_signal(String::new);
    let mut admin_edit_drawdown = use_signal(String::new);
    let mut admin_edit_winrate = use_signal(String::new);
    let mut admin_edit_trades = use_signal(String::new);
    let mut admin_edit_license = use_signal(|| "personal_use".to_string());
    let mut admin_edit_allow_modifications = use_signal(|| false);
    let mut admin_edit_allow_redistribution = use_signal(|| false);
    let mut admin_edit_allow_commercial = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![is_logged_in, is_admin];
            move || {
                spawn_local(async move {
                    if let Ok(current) = rest_json::<CurrentUser>("GET", "/api/users/me", None).await {
                        is_logged_in.set(true);
                        is_admin.set(current.is_admin);
                    } else {
                        is_logged_in.set(false);
                        is_admin.set(false);
                    }
                });
            }
        });
    }

    let fetch_strategies = {
        to_owned![strategies, total_count, loading, error_msg, search_query, filter_exchange, filter_pair, filter_type, filter_risk, sort_by, current_page, show_my_strategies];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                loading.set(true);
                error_msg.set(None);
                spawn_local(async move {
                    let mut params = vec![
                        format!("page={}", current_page.read()),
                        format!("per_page=20"),
                        format!("sort_by={}", sort_by.read()),
                    ];
                    let sq = search_query.read().clone();
                    if !sq.is_empty() { params.push(format!("search={}", sq)); }
                    let fe = filter_exchange.read().clone();
                    if !fe.is_empty() { params.push(format!("exchange={}", fe)); }
                    let fp = filter_pair.read().clone();
                    if !fp.is_empty() { params.push(format!("pair={}", fp)); }
                    let ft = filter_type.read().clone();
                    if !ft.is_empty() { params.push(format!("strategy_type={}", ft)); }
                    let fr = filter_risk.read().clone();
                    if !fr.is_empty() { params.push(format!("risk_level={}", fr)); }
                    if *show_my_strategies.read() { params.push("mine=true".to_string()); }

                    let url = format!("/api/marketplace/strategies?{}", params.join("&"));
                    match grpc_text("GET", &url, None).await {
                        Ok(text) => {
                            if let Ok(resp) = serde_json::from_str::<StrategyListResponse>(&text) {
                                let items: Vec<StrategyItem> = resp.strategies.into_iter().map(|s| StrategyItem {
                                    id: s.id,
                                    author_username: s.author_username,
                                    title: s.title,
                                    description: s.description,
                                    pair: s.pair,
                                    exchange: s.exchange,
                                    timeframe: s.timeframe,
                                    strategy_type: s.strategy_type,
                                    risk_level: s.risk_level,
                                    config_json: s.config_json,
                                    tags: s.tags,
                                    price_cents: s.price_cents,
                                    avg_rating: s.avg_rating,
                                    total_ratings: s.total_ratings,
                                    total_copies: s.total_copies,
                                    performance_source: s.performance_source,
                                    performance_data_origin: s.performance_data_origin,
                                    monthly_return_pct: s.monthly_return_pct,
                                    max_drawdown_pct: s.max_drawdown_pct,
                                    win_rate_pct: s.win_rate_pct,
                                    total_trades: s.total_trades,
                                    license_kind: s.license_kind,
                                    allow_modifications: s.allow_modifications,
                                    allow_redistribution: s.allow_redistribution,
                                    allow_commercial_use: s.allow_commercial_use,
                                    moderation_status: s.moderation_status,
                                }).collect();
                                strategies.set(items);
                                total_count.set(resp.total);
                            }
                        }
                        Err(e) => error_msg.set(Some(e)),
                    }
                    loading.set(false);
                });
            }
        }
    };

    #[cfg(target_arch = "wasm32")]
    {
        let mut fetch = fetch_strategies.clone();
        use_effect(move || {
            fetch();
        });
    }

    let mut do_search = {
        let mut fetch = fetch_strategies.clone();
        move |_| {
            current_page.set(1);
            fetch();
        }
    };

    // Publish a preset from the embedded BotForm. The form hands us the exact
    // payload `create_bot` would send; we store it verbatim as `config_json`
    // and derive the listing's exchange/pair/timeframe from it so the listing
    // metadata always matches the real config. Title/description/type/risk come
    // from the page's own inputs above the form.
    let publish_strategy = {
        to_owned![pub_title, pub_description, pub_type, pub_risk, pub_price, show_publish, success_msg, error_msg];
        let fetch = fetch_strategies.clone();
        move |payload: serde_json::Value| {
            #[cfg(target_arch = "wasm32")]
            {
                let title = pub_title.read().trim().to_string();
                if title.is_empty() {
                    error_msg.set(Some(marketplace_text(language, "title_required").to_string()));
                    return;
                }
                let desc = pub_description.read().trim().to_string();
                let stype = pub_type.read().clone();
                let risk = pub_risk.read().clone();
                let exchange = payload
                    .get("broker")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("binance")
                    .to_string();
                let pair = payload
                    .get("symbol")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(symbol_to_strategy_pair)
                    .unwrap_or_else(|| "BTC/USDT".to_string());
                let timeframe = payload
                    .get("timeframe")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("1h")
                    .to_string();
                let config = payload.to_string();
                // Parse the dollar input into cents. Blank / unparseable / negative
                // → free (0). The server re-clamps to [0, $5,000].
                let price_cents: i64 = {
                    let raw = pub_price.read();
                    let trimmed = raw.trim().trim_start_matches('$').trim();
                    if trimmed.is_empty() {
                        0
                    } else {
                        match trimmed.parse::<f64>() {
                            Ok(dollars) if dollars > 0.0 => (dollars * 100.0).round() as i64,
                            _ => 0,
                        }
                    }
                };
                error_msg.set(None);
                let mut fetch = fetch.clone();

                spawn_local(async move {
                    let body = serde_json::json!({
                        "title": title,
                        "description": desc,
                        "pair": pair,
                        "exchange": exchange,
                        "timeframe": timeframe,
                        "strategy_type": stype,
                        "risk_level": risk,
                        "config_json": config,
                        "is_public": true,
                        "price_cents": price_cents,
                    });

                    match grpc_text("POST", "/api/marketplace/strategies", Some(body.to_string())).await {
                        Ok(_) => {
                            success_msg.set(Some(marketplace_text(language, "published").to_string()));
                            show_publish.set(false);
                            pub_title.set(String::new());
                            pub_description.set(String::new());
                            pub_price.set(String::new());
                            fetch();
                        }
                        Err(e) => error_msg.set(Some(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = payload;
        }
    };

    let copy_strategy = {
        to_owned![success_msg, error_msg];
        move |strategy_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let sid = strategy_id.clone();
                spawn_local(async move {
                    let url = format!("/api/marketplace/strategies/{}/copy", sid);
                    match grpc_text("POST", &url, Some("{}".to_string())).await {
                        Ok(_) => success_msg.set(Some(marketplace_text(language, "saved").to_string())),
                        Err(e) => error_msg.set(Some(e)),
                    }
                });
            }
        }
    };

    let create_bot_from_strategy = {
        to_owned![success_msg, error_msg];
        move |strategy: StrategyItem| {
            #[cfg(target_arch = "wasm32")]
            {
                spawn_local(async move {
                    let payload = merge_strategy_into_bot_payload(&strategy);
                    match grpc_text("POST", "/api/bots", Some(payload.to_string())).await {
                        Ok(text) => {
                            let _ = grpc_text(
                                "POST",
                                &format!("/api/marketplace/strategies/{}/copy", strategy.id),
                                Some("{}".to_string()),
                            )
                            .await;
                            let message = serde_json::from_str::<Value>(&text)
                                .ok()
                                .and_then(|value| {
                                    value
                                        .get("message")
                                        .and_then(|msg| msg.as_str())
                                        .map(|msg| msg.to_string())
                                })
                                .unwrap_or_else(|| {
                                    format!(
                                        "{} \"{}\" {}",
                                        t(language, "marketplace.bot_created_prefix"),
                                        strategy.title,
                                        t(language, "marketplace.bot_created_suffix")
                                    )
                                });
                            success_msg.set(Some(message));
                        }
                        Err(err) => error_msg.set(Some(err)),
                    }
                });
            }
        }
    };

    // Buy a paid strategy: open a pending purchase server-side, then redirect the
    // browser to the hosted checkout (Stripe / Paddle). On payment the provider
    // webhook calls `complete_purchase`, which grants the copy (unlocking the
    // config) and credits the creator. Free strategies never reach this path.
    let purchase_strategy = {
        to_owned![success_msg, error_msg];
        move |strategy_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let mut error_msg = error_msg.clone();
                let mut success_msg = success_msg.clone();
                spawn_local(async move {
                    let url = format!("/api/marketplace/strategies/{}/purchase", strategy_id);
                    match grpc_text("POST", &url, Some("{}".to_string())).await {
                        Ok(text) => {
                            let checkout_url = serde_json::from_str::<Value>(&text)
                                .ok()
                                .and_then(|v| {
                                    v.get("checkout_url")
                                        .and_then(|u| u.as_str())
                                        .map(|u| u.to_string())
                                });
                            match checkout_url {
                                Some(u) if !u.is_empty() => {
                                    success_msg.set(Some(t(language, "marketplace.redirecting_checkout").to_string()));
                                    if let Some(window) = web_sys::window() {
                                        let _ = window.location().set_href(&u);
                                    }
                                }
                                _ => error_msg.set(Some(
                                    t(language, "marketplace.checkout_no_url").to_string(),
                                )),
                            }
                        }
                        Err(e) => error_msg.set(Some(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = strategy_id;
        }
    };

    let submit_rating = {
        to_owned![rating_value, rating_review, rating_usage_type, rating_duration_days, success_msg, error_msg, selected_strategy];
        let fetch = fetch_strategies.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(sid) = selected_strategy.read().clone() {
                    let rv = *rating_value.read();
                    let rr = rating_review.read().clone();
                    let mut fetch = fetch.clone();
                    spawn_local(async move {
                        let body = serde_json::json!({
                            "rating": rv,
                            "review": if rr.is_empty() { None } else { Some(rr) },
                            "usage_type": rating_usage_type.read().clone(),
                            "duration_days": rating_duration_days.read().trim().parse::<i32>().ok(),
                        });
                        let url = format!("/api/marketplace/strategies/{}/rate", sid);
                        match grpc_text("POST", &url, Some(body.to_string())).await {
                            Ok(_) => {
                                success_msg.set(Some(marketplace_text(language, "rating_submitted").to_string()));
                                selected_strategy.set(None);
                                rating_review.set(String::new());
                                fetch();
                            }
                            Err(e) => error_msg.set(Some(e)),
                        }
                    });
                }
            }
        }
    };

    let load_ratings = {
        to_owned![show_ratings, ratings_list];
        move |strategy_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let sid = strategy_id.clone();
                show_ratings.set(Some(sid.clone()));
                spawn_local(async move {
                    let url = format!("/api/marketplace/strategies/{}/ratings", sid);
                    if let Ok(text) = grpc_text("GET", &url, None).await {
                        if let Ok(list) = serde_json::from_str::<Vec<StrategyRating>>(&text) {
                            let items: Vec<RatingItem> = list.into_iter().map(|r| RatingItem {
                                rating: r.rating,
                                review: r.review,
                                usage_type: r.usage_type,
                                duration_days: r.duration_days,
                                verified: r.verified,
                                created_at: r.created_at,
                            }).collect();
                            ratings_list.set(items);
                        }
                    }
                });
            }
        }
    };

    let load_detail = {
        to_owned![detail_strategy, strategies];
        move |strategy_id: String| {
            let all = strategies.read().clone();
            if let Some(s) = all.iter().find(|s| s.id == strategy_id) {
                detail_strategy.set(Some(s.clone()));
            }
        }
    };

    let open_admin_edit = {
        to_owned![
            admin_edit_strategy,
            admin_edit_title,
            admin_edit_description,
            admin_edit_config,
            admin_edit_public,
            admin_edit_moderation,
            admin_edit_performance_source,
            admin_edit_data_origin,
            admin_edit_return,
            admin_edit_drawdown,
            admin_edit_winrate,
            admin_edit_trades,
            admin_edit_license,
            admin_edit_allow_modifications,
            admin_edit_allow_redistribution,
            admin_edit_allow_commercial
        ];
        move |strategy: StrategyItem| {
            admin_edit_title.set(strategy.title.clone());
            admin_edit_description.set(strategy.description.clone());
            admin_edit_config.set(strategy.config_json.clone());
            admin_edit_public.set(true);
            admin_edit_moderation.set(strategy.moderation_status.clone());
            admin_edit_performance_source.set(strategy.performance_source.clone());
            admin_edit_data_origin.set(strategy.performance_data_origin.clone());
            admin_edit_return.set(strategy.monthly_return_pct.map(|v| format!("{v}")).unwrap_or_default());
            admin_edit_drawdown.set(strategy.max_drawdown_pct.map(|v| format!("{v}")).unwrap_or_default());
            admin_edit_winrate.set(strategy.win_rate_pct.map(|v| format!("{v}")).unwrap_or_default());
            admin_edit_trades.set(strategy.total_trades.map(|v| format!("{v}")).unwrap_or_default());
            admin_edit_license.set(strategy.license_kind.clone());
            admin_edit_allow_modifications.set(strategy.allow_modifications);
            admin_edit_allow_redistribution.set(strategy.allow_redistribution);
            admin_edit_allow_commercial.set(strategy.allow_commercial_use);
            admin_edit_strategy.set(Some(strategy));
        }
    };

    let save_admin_strategy = {
        to_owned![
            admin_edit_strategy,
            admin_edit_title,
            admin_edit_description,
            admin_edit_config,
            admin_edit_public,
            admin_edit_moderation,
            admin_edit_performance_source,
            admin_edit_data_origin,
            admin_edit_return,
            admin_edit_drawdown,
            admin_edit_winrate,
            admin_edit_trades,
            admin_edit_license,
            admin_edit_allow_modifications,
            admin_edit_allow_redistribution,
            admin_edit_allow_commercial,
            success_msg,
            error_msg
        ];
        let mut fetch = fetch_strategies.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let Some(strategy) = admin_edit_strategy.read().clone() else { return; };
                let body = serde_json::json!({
                    "title": admin_edit_title.read().clone(),
                    "description": admin_edit_description.read().clone(),
                    "config_json": admin_edit_config.read().clone(),
                    "is_public": *admin_edit_public.read(),
                    "moderation_status": admin_edit_moderation.read().clone(),
                    "performance_source": admin_edit_performance_source.read().clone(),
                    "performance_data_origin": admin_edit_data_origin.read().clone(),
                    "monthly_return_pct": admin_edit_return.read().trim().parse::<f64>().ok(),
                    "max_drawdown_pct": admin_edit_drawdown.read().trim().parse::<f64>().ok(),
                    "win_rate_pct": admin_edit_winrate.read().trim().parse::<f64>().ok(),
                    "total_trades": admin_edit_trades.read().trim().parse::<i64>().ok(),
                    "license_kind": admin_edit_license.read().clone(),
                    "allow_modifications": *admin_edit_allow_modifications.read(),
                    "allow_redistribution": *admin_edit_allow_redistribution.read(),
                    "allow_commercial_use": *admin_edit_allow_commercial.read()
                });
                let url = format!("/api/vault-9f3c7b/marketplace/strategies/{}", strategy.id);
                spawn_local(async move {
                    match grpc_text("PUT", &url, Some(body.to_string())).await {
                        Ok(_) => {
                            success_msg.set(Some(marketplace_text(language, "updated").to_string()));
                            admin_edit_strategy.set(None);
                            fetch();
                        }
                        Err(err) => error_msg.set(Some(err)),
                    }
                });
            }
        }
    };

    let delete_admin_strategy = {
        to_owned![admin_edit_strategy, success_msg, error_msg, detail_strategy];
        let mut fetch = fetch_strategies.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let Some(strategy) = admin_edit_strategy.read().clone() else { return; };
                let url = format!("/api/vault-9f3c7b/marketplace/strategies/{}", strategy.id);
                spawn_local(async move {
                    match grpc_text("DELETE", &url, None).await {
                        Ok(_) => {
                            success_msg.set(Some(marketplace_text(language, "removed").to_string()));
                            admin_edit_strategy.set(None);
                            detail_strategy.set(None);
                            fetch();
                        }
                        Err(err) => error_msg.set(Some(err)),
                    }
                });
            }
        }
    };

    rsx! {
        style { {MARKETPLACE_CSS} }
        div { class: "mp-container",
            RiskDisclosureBanner { lang: language }
            div { class: "mp-header",
                div { class: "mp-header-top",
                    h1 { class: "mp-title", { marketplace_text(language, "title") } }
                    p { class: "mp-subtitle", { marketplace_text(language, "subtitle") } }
                }
                div { class: "mp-header-actions",
                    if *is_logged_in.read() {
                        button {
                            class: "mp-btn mp-btn-primary",
                            onclick: move |_| {
                                let current = *show_publish.read();
                                show_publish.set(!current);
                            },
                            { if *show_publish.read() { marketplace_text(language, "cancel") } else { marketplace_text(language, "publish") } }
                        }
                        button {
                            class: if *show_my_strategies.read() { "mp-btn mp-btn-accent" } else { "mp-btn mp-btn-outline" },
                            onclick: {
                                let mut fetch = fetch_strategies.clone();
                                move |_| {
                                    let current = *show_my_strategies.read();
                                    show_my_strategies.set(!current);
                                    current_page.set(1);
                                    fetch();
                                }
                            },
                            { if *show_my_strategies.read() { marketplace_text(language, "all_strategies") } else { marketplace_text(language, "my_strategies") } }
                        }
                    } else {
                        dioxus_router::Link {
                            to: Route::LoginRoute { lang: language },
                            class: "mp-btn mp-btn-outline",
                            { marketplace_text(language, "sign_in_publish") }
                        }
                    }
                }
            }

            if let Some(ref msg) = *success_msg.read() {
                div { class: "mp-alert mp-alert-success",
                    span { "{msg}" }
                    button { class: "mp-alert-close", r#type: "button", aria_label: t(language, "marketplace.dismiss_success_aria"), onclick: move |_| success_msg.set(None), { marketplace_text(language, "dismiss") } }
                }
            }
            if let Some(ref msg) = *error_msg.read() {
                div { class: "mp-alert mp-alert-error",
                    span { "{msg}" }
                    button { class: "mp-alert-close", r#type: "button", aria_label: t(language, "marketplace.dismiss_error_aria"), onclick: move |_| error_msg.set(None), { marketplace_text(language, "dismiss") } }
                }
            }

            if *show_publish.read() {
                div { class: "mp-publish-form",
                    h2 { class: "mp-form-title", { marketplace_text(language, "publish_form") } }
                    div { class: "mp-form-grid",
                        div { class: "mp-form-group mp-form-full",
                            label { { marketplace_text(language, "field.title") } }
                            input {
                                r#type: "text",
                                placeholder: t(language, "marketplace.ph.title"),
                                value: "{pub_title}",
                                oninput: move |e| pub_title.set(e.value()),
                            }
                        }
                        div { class: "mp-form-group mp-form-full",
                            label { { marketplace_text(language, "field.description") } }
                            textarea {
                                placeholder: t(language, "marketplace.ph.description"),
                                rows: "4",
                                value: "{pub_description}",
                                oninput: move |e| pub_description.set(e.value()),
                            }
                        }
                        div { class: "mp-form-group",
                            label { { marketplace_text(language, "field.strategy_type") } }
                            select {
                                value: "{pub_type}",
                                onchange: move |e| pub_type.set(e.value()),
                                option { value: "grid", { t(language, "marketplace.type.grid") } }
                                option { value: "dca", { t(language, "marketplace.type.dca") } }
                                option { value: "scalping", { t(language, "marketplace.type.scalping") } }
                                option { value: "swing", { t(language, "marketplace.type.swing") } }
                                option { value: "momentum", { t(language, "marketplace.type.momentum") } }
                                option { value: "mean_reversion", { t(language, "marketplace.type.mean_reversion") } }
                                option { value: "breakout", { t(language, "marketplace.type.breakout") } }
                                option { value: "arbitrage", { t(language, "marketplace.type.arbitrage") } }
                            }
                        }
                        div { class: "mp-form-group",
                            label { { marketplace_text(language, "field.risk") } }
                            select {
                                value: "{pub_risk}",
                                onchange: move |e| pub_risk.set(e.value()),
                                option { value: "low", { t(language, "marketplace.risk.low") } }
                                option { value: "medium", { t(language, "marketplace.risk.medium") } }
                                option { value: "high", { t(language, "marketplace.risk.high") } }
                                option { value: "extreme", { t(language, "marketplace.risk.extreme") } }
                            }
                        }
                        div { class: "mp-form-group",
                            label { { t(language, "marketplace.field.price_usd") } }
                            input {
                                r#type: "number",
                                min: "0",
                                max: "5000",
                                step: "1",
                                placeholder: t(language, "marketplace.ph.price"),
                                value: "{pub_price}",
                                oninput: move |e| pub_price.set(e.value()),
                            }
                            small {
                                style: "color: var(--text-muted, #8899a6); font-size: 0.78rem;",
                                { t(language, "marketplace.price_help") }
                            }
                        }
                        div { class: "mp-form-group mp-form-full",
                            label { { marketplace_text(language, "field.config") } }
                            // Reuse the same rich bot-configuration component used
                            // for creating bots / copy-trade. Its "Publish to
                            // Marketplace" button (shown because `on_publish` is set)
                            // hands us the built payload; no bot is created here.
                            BotForm {
                                on_created: move |_msg: String| {},
                                on_publish: publish_strategy,
                            }
                        }
                        div { class: "mp-form-group mp-form-full",
                            p { class: "mp-empty-text", style: "margin: 0;",
                                { marketplace_text(language, "publish_note") }
                            }
                        }
                    }
                }
            }

            div { class: "mp-filters",
                div { class: "mp-search-box",
                    input {
                        r#type: "text",
                        placeholder: marketplace_text(language, "search_placeholder"),
                        value: "{search_query}",
                        oninput: move |e| search_query.set(e.value()),
                        onkeypress: {
                            let mut do_search = do_search.clone();
                            move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    do_search(());
                                }
                            }
                        },
                    }
                    button {
                        class: "mp-btn mp-btn-small",
                        onclick: move |_| do_search(()),
                        { marketplace_text(language, "search") }
                    }
                }
                div { class: "mp-filter-row",
                    select {
                        class: "mp-filter-select",
                        value: "{filter_exchange}",
                        onchange: {
                            let mut fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                filter_exchange.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "", { marketplace_text(language, "all_exchanges") } }
                        option { value: "binance", "Binance" }
                        option { value: "kraken", "Kraken" }
                        option { value: "coinbase", "Coinbase" }
                        option { value: "bybit", "Bybit" }
                    }
                    select {
                        class: "mp-filter-select",
                        value: "{filter_pair}",
                        onchange: {
                            let mut fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                filter_pair.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "", { marketplace_text(language, "all_pairs") } }
                        option { value: "BTC/USDT", "BTC/USDT" }
                        option { value: "ETH/USDT", "ETH/USDT" }
                        option { value: "SOL/USDT", "SOL/USDT" }
                        option { value: "BNB/USDT", "BNB/USDT" }
                        option { value: "XRP/USDT", "XRP/USDT" }
                    }
                    select {
                        class: "mp-filter-select",
                        value: "{filter_type}",
                        onchange: {
                            let mut fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                filter_type.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "", { marketplace_text(language, "all_types") } }
                        option { value: "grid", { t(language, "marketplace.type.grid") } }
                        option { value: "dca", { t(language, "marketplace.type.dca") } }
                        option { value: "scalping", { t(language, "marketplace.type.scalping") } }
                        option { value: "swing", { t(language, "marketplace.type.swing") } }
                        option { value: "momentum", { t(language, "marketplace.type.momentum") } }
                        option { value: "mean_reversion", { t(language, "marketplace.type.mean_reversion") } }
                        option { value: "breakout", { t(language, "marketplace.type.breakout") } }
                    }
                    select {
                        class: "mp-filter-select",
                        value: "{filter_risk}",
                        onchange: {
                            let mut fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                filter_risk.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "", { marketplace_text(language, "all_risk") } }
                        option { value: "low", { t(language, "marketplace.risk_filter.low") } }
                        option { value: "medium", { t(language, "marketplace.risk_filter.medium") } }
                        option { value: "high", { t(language, "marketplace.risk_filter.high") } }
                        option { value: "extreme", { t(language, "marketplace.risk.extreme") } }
                    }
                    select {
                        class: "mp-filter-select",
                        value: "{sort_by}",
                        onchange: {
                            let mut fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                sort_by.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "popular", { t(language, "marketplace.sort.popular") } }
                        option { value: "rating", { t(language, "marketplace.sort.rating") } }
                        option { value: "newest", { t(language, "marketplace.sort.newest") } }
                        option { value: "return", { t(language, "marketplace.sort.return") } }
                    }
                }
            }

            div { class: "mp-stats-bar",
                div { class: "mp-stat",
                    span { class: "mp-stat-value", "{total_count}" }
                    span { class: "mp-stat-label", { marketplace_text(language, "stats.strategies") } }
                }
            }

            if *loading.read() {
                div { class: "mp-loading",
                    div { class: "mp-spinner" }
                    p { { marketplace_text(language, "loading") } }
                }
            } else if strategies.read().is_empty() {
                div { class: "mp-empty",
                    div { class: "mp-empty-icon", "~" }
                    h3 { { marketplace_text(language, "empty.title") } }
                    p { { marketplace_text(language, "empty.body") } }
                }
            } else {
                if let Some(ref detail) = *detail_strategy.read() {
                    div { class: "mp-detail-overlay",
                        onclick: move |_| detail_strategy.set(None),
                        div {
                            class: "mp-detail-modal",
                            onclick: move |e| e.stop_propagation(),
                            div { class: "mp-detail-header",
                                h2 { "{detail.title}" }
                                button { class: "mp-detail-close", onclick: move |_| detail_strategy.set(None), "x" }
                            }
                            div { class: "mp-detail-meta",
                                span { class: "mp-chip", "{detail.exchange}" }
                                span { class: "mp-chip", "{detail.pair}" }
                                span { class: "mp-chip", "{detail.timeframe}" }
                                span { class: "mp-chip mp-chip-type", "{detail.strategy_type}" }
                                span { class: "mp-chip mp-chip-risk mp-risk-{detail.risk_level}", "{detail.risk_level}" }
                            }
                            p { class: "mp-detail-desc", "{detail.description}" }
                            div { class: "mp-detail-stats",
                                div { class: "mp-detail-stat",
                                    span { class: "mp-detail-stat-value", "{format_price_cents(language, detail.price_cents)}" }
                                    span { class: "mp-detail-stat-label", { t(language, "marketplace.stat.price") } }
                                }
                                if let Some(ret) = detail.monthly_return_pct {
                                    div { class: "mp-detail-stat",
                                        span { class: "mp-detail-stat-value mp-positive", "{ret:.1}%" }
                                        span { class: "mp-detail-stat-label", "{performance_source_label(language, &detail.performance_source)}" }
                                    }
                                }
                                div { class: "mp-detail-stat",
                                    span { class: "mp-detail-stat-value", "{detail.avg_rating:.1}" }
                                    span { class: "mp-detail-stat-label", "{detail.total_ratings} {t(language, \"marketplace.stat.ratings\")}" }
                                }
                                div { class: "mp-detail-stat",
                                    span { class: "mp-detail-stat-value", "{detail.total_copies}" }
                                    span { class: "mp-detail-stat-label", { t(language, "marketplace.stat.copies") } }
                                }
                                div { class: "mp-detail-stat",
                                    span { class: "mp-detail-stat-value", "{license_label(language, &detail.license_kind)}" }
                                    span { class: "mp-detail-stat-label", { t(language, "marketplace.stat.license") } }
                                }
                            }
                            div { class: "mp-detail-config",
                                h4 { { t(language, "marketplace.config_heading") } }
                                if detail.config_json.trim().is_empty() {
                                    p {
                                        class: "mp-detail-config-locked",
                                        style: "font-size: 0.9rem; color: var(--text-muted, #8899a6);",
                                        { format!("🔒 {}", t(language, "marketplace.config_locked")) }
                                    }
                                } else {
                                    pre { code { "{detail.config_json}" } }
                                }
                            }
                            div { class: "mp-detail-author",
                                { format!("{} ", t(language, "marketplace.published_by")) }
                                strong { "{detail.author_username}" }
                            }
                            p {
                                class: "mp-detail-desc",
                                style: "margin-top: 0.9rem; font-size: 0.92rem; color: var(--text-muted, #8899a6);",
                                { t(language, "marketplace.detail_help_actions") }
                            }
                            p {
                                class: "mp-detail-desc",
                                style: "margin-top: 0.35rem; font-size: 0.92rem; color: var(--text-muted, #8899a6);",
                                { t(language, "marketplace.detail_help_reviews") }
                            }
                            div { class: "mp-detail-actions",
                                if *is_logged_in.read() {
                                    // A paid strategy the viewer hasn't bought yet has its
                                    // config blanked by the server, so Create Bot / Save
                                    // (which clone the config) can't work — show Buy instead.
                                    if detail.price_cents > 0 && detail.config_json.trim().is_empty() {
                                        {
                                            let sid = detail.id.clone();
                                            let buy = purchase_strategy.clone();
                                            let label = format!("{} {}", t(language, "marketplace.buy_for"), format_price_cents(language, detail.price_cents));
                                            rsx! {
                                                button {
                                                    class: "mp-btn mp-btn-accent",
                                                    onclick: move |_| buy(sid.clone()),
                                                    "{label}"
                                                }
                                            }
                                        }
                                    } else {
                                        {
                                            let strategy_for_create = detail.clone();
                                            let create = create_bot_from_strategy.clone();
                                            rsx! {
                                                button {
                                                    class: "mp-btn mp-btn-accent",
                                                    onclick: move |_| create(strategy_for_create.clone()),
                                                    { t(language, "marketplace.create_bot") }
                                                }
                                            }
                                        }
                                        {
                                            let sid = detail.id.clone();
                                            let copy = copy_strategy.clone();
                                            rsx! {
                                                button {
                                                    class: "mp-btn mp-btn-primary",
                                                    onclick: move |_| copy(sid.clone()),
                                                    { t(language, "marketplace.save_snapshot") }
                                                }
                                            }
                                        }
                                    }
                                    {
                                        let sid = detail.id.clone();
                                        rsx! {
                                            button {
                                                class: "mp-btn mp-btn-outline",
                                                onclick: move |_| {
                                                    selected_strategy.set(Some(sid.clone()));
                                                },
                                                { t(language, "marketplace.review_after_saving") }
                                            }
                                        }
                                    }
                                    {
                                        let sid = detail.id.clone();
                                        let mut lr = load_ratings.clone();
                                        rsx! {
                                            button {
                                                class: "mp-btn mp-btn-outline",
                                                onclick: move |_| lr(sid.clone()),
                                                { t(language, "marketplace.view_reviews") }
                                            }
                                        }
                                    }
                                }
                                if *is_admin.read() {
                                    {
                                        let strategy = detail.clone();
                                        let mut open_admin_edit = open_admin_edit.clone();
                                        rsx! {
                                            button {
                                                class: "mp-btn mp-btn-outline",
                                                onclick: move |_| open_admin_edit(strategy.clone()),
                                                { t(language, "marketplace.admin_edit") }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if let Some(ref current) = *admin_edit_strategy.read() {
                    div { class: "mp-rating-overlay",
                        onclick: move |_| admin_edit_strategy.set(None),
                        div {
                            class: "mp-rating-modal",
                            style: "max-width: 760px; width: min(760px, 92vw);",
                            onclick: move |e| e.stop_propagation(),
                            h3 { { t(language, "marketplace.admin_edit_title") } }
                            input { class: "mp-rating-text", value: "{admin_edit_title}", oninput: move |e| admin_edit_title.set(e.value()) }
                            textarea { class: "mp-rating-text", rows: "3", value: "{admin_edit_description}", oninput: move |e| admin_edit_description.set(e.value()) }
                            textarea { class: "mp-rating-text", rows: "5", value: "{admin_edit_config}", oninput: move |e| admin_edit_config.set(e.value()) }
                            select { class: "mp-rating-text", value: "{admin_edit_moderation}", onchange: move |e| admin_edit_moderation.set(e.value()),
                                option { value: "active", { t(language, "marketplace.mod.active") } }
                                option { value: "pending_review", { t(language, "marketplace.mod.pending_review") } }
                                option { value: "removed", { t(language, "marketplace.mod.removed") } }
                            }
                            label { style: "display:flex; gap:0.45rem; align-items:center; color: var(--text-muted);",
                                input { r#type: "checkbox", checked: *admin_edit_public.read(), onchange: move |_| {
                                    let next_value = !*admin_edit_public.read();
                                    admin_edit_public.set(next_value);
                                } }
                                { t(language, "marketplace.publicly_visible") }
                            }
                            select { class: "mp-rating-text", value: "{admin_edit_performance_source}", onchange: move |e| admin_edit_performance_source.set(e.value()),
                                option { value: "verified_live", { t(language, "marketplace.perf_opt.verified_live") } }
                                option { value: "verified_paper", { t(language, "marketplace.perf_opt.verified_paper") } }
                                option { value: "backtest", { t(language, "marketplace.perf_opt.backtest") } }
                                option { value: "self_reported", { t(language, "marketplace.perf_opt.self_reported") } }
                            }
                            select { class: "mp-rating-text", value: "{admin_edit_data_origin}", onchange: move |e| admin_edit_data_origin.set(e.value()),
                                option { value: "internal_execution_engine", { t(language, "marketplace.origin.internal_engine") } }
                                option { value: "broker_api", { t(language, "marketplace.origin.broker_api") } }
                                option { value: "user_upload", { t(language, "marketplace.origin.user_upload") } }
                            }
                            div { style: "display:grid; grid-template-columns: repeat(2, minmax(0,1fr)); gap: 0.75rem;",
                                input { class: "mp-rating-text", r#type: "number", step: "0.1", placeholder: t(language, "marketplace.ph.monthly_return"), value: "{admin_edit_return}", oninput: move |e| admin_edit_return.set(e.value()) }
                                input { class: "mp-rating-text", r#type: "number", step: "0.1", placeholder: t(language, "marketplace.ph.max_drawdown"), value: "{admin_edit_drawdown}", oninput: move |e| admin_edit_drawdown.set(e.value()) }
                                input { class: "mp-rating-text", r#type: "number", step: "0.1", placeholder: t(language, "marketplace.ph.win_rate"), value: "{admin_edit_winrate}", oninput: move |e| admin_edit_winrate.set(e.value()) }
                                input { class: "mp-rating-text", r#type: "number", placeholder: t(language, "marketplace.ph.total_trades"), value: "{admin_edit_trades}", oninput: move |e| admin_edit_trades.set(e.value()) }
                            }
                            select { class: "mp-rating-text", value: "{admin_edit_license}", onchange: move |e| admin_edit_license.set(e.value()),
                                option { value: "personal_use", { t(language, "marketplace.license_opt.personal_use") } }
                                option { value: "no_redistribution", { t(language, "marketplace.license_opt.no_redistribution") } }
                                option { value: "modifiable", { t(language, "marketplace.license_opt.modifiable") } }
                                option { value: "commercial_use_allowed", { t(language, "marketplace.license_opt.commercial_allowed") } }
                            }
                            label { style: "display:flex; gap:0.45rem; align-items:center; color: var(--text-muted);",
                                input { r#type: "checkbox", checked: *admin_edit_allow_modifications.read(), onchange: move |_| {
                                    let next_value = !*admin_edit_allow_modifications.read();
                                    admin_edit_allow_modifications.set(next_value);
                                } }
                                { t(language, "marketplace.allow_modifications") }
                            }
                            label { style: "display:flex; gap:0.45rem; align-items:center; color: var(--text-muted);",
                                input { r#type: "checkbox", checked: *admin_edit_allow_redistribution.read(), onchange: move |_| {
                                    let next_value = !*admin_edit_allow_redistribution.read();
                                    admin_edit_allow_redistribution.set(next_value);
                                } }
                                { t(language, "marketplace.allow_redistribution") }
                            }
                            label { style: "display:flex; gap:0.45rem; align-items:center; color: var(--text-muted);",
                                input { r#type: "checkbox", checked: *admin_edit_allow_commercial.read(), onchange: move |_| {
                                    let next_value = !*admin_edit_allow_commercial.read();
                                    admin_edit_allow_commercial.set(next_value);
                                } }
                                { t(language, "marketplace.allow_commercial") }
                            }
                            p { class: "mp-empty-text", "{t(language, \"marketplace.editing_strategy\")} {current.title}" }
                            div { class: "mp-rating-actions",
                                button { class: "mp-btn mp-btn-primary", onclick: save_admin_strategy, { t(language, "marketplace.save_changes") } }
                                button { class: "mp-btn mp-btn-outline", style: "border-color: rgba(248,113,113,0.45); color: #fecaca;", onclick: delete_admin_strategy, { t(language, "marketplace.delete_strategy") } }
                                button { class: "mp-btn mp-btn-outline", onclick: move |_| admin_edit_strategy.set(None), { t(language, "marketplace.close") } }
                            }
                        }
                    }
                }

                if let Some(ref _sid) = *selected_strategy.read() {
                    div { class: "mp-rating-overlay",
                        onclick: move |_| selected_strategy.set(None),
                        div {
                            class: "mp-rating-modal",
                            onclick: move |e| e.stop_propagation(),
                            h3 { { t(language, "marketplace.rate_strategy") } }
                            div { class: "mp-rating-stars",
                                for star in 1..=5 {
                                    button {
                                        class: if *rating_value.read() >= star { "mp-star mp-star-active" } else { "mp-star" },
                                        onclick: move |_| rating_value.set(star),
                                        "★"
                                    }
                                }
                            }
                            select {
                                class: "mp-rating-text",
                                value: "{rating_usage_type}",
                                onchange: move |e| rating_usage_type.set(e.value()),
                                option { value: "paper", { t(language, "marketplace.usage.paper") } }
                                option { value: "live", { t(language, "marketplace.usage.live") } }
                            }
                            input {
                                class: "mp-rating-text",
                                r#type: "number",
                                min: "0",
                                placeholder: t(language, "marketplace.ph.days_used"),
                                value: "{rating_duration_days}",
                                oninput: move |e| rating_duration_days.set(e.value()),
                            }
                            textarea {
                                class: "mp-rating-text",
                                placeholder: t(language, "marketplace.ph.review"),
                                rows: "3",
                                value: "{rating_review}",
                                oninput: move |e| rating_review.set(e.value()),
                            }
                            div { class: "mp-rating-actions",
                                button { class: "mp-btn mp-btn-primary", onclick: submit_rating, { t(language, "marketplace.submit_rating") } }
                                button { class: "mp-btn mp-btn-outline", onclick: move |_| selected_strategy.set(None), { t(language, "marketplace.cancel_btn") } }
                            }
                            p { class: "mp-empty-text", style: "margin: 0.65rem 0 0;", { t(language, "marketplace.review_note") } }
                        }
                    }
                }

                if show_ratings.read().is_some() {
                    div { class: "mp-rating-overlay",
                        onclick: move |_| show_ratings.set(None),
                        div {
                            class: "mp-ratings-list-modal",
                            onclick: move |e| e.stop_propagation(),
                            h3 { { t(language, "marketplace.reviews_heading") } }
                            if ratings_list.read().is_empty() {
                                p { class: "mp-empty-text", { t(language, "marketplace.no_reviews") } }
                            }
                            for r in ratings_list.read().iter() {
                                div { class: "mp-review-card",
                                    div { class: "mp-review-stars",
                                        for _i in 0..r.rating { span { class: "mp-star-small mp-star-active", "★" } }
                                        for _i in r.rating..5 { span { class: "mp-star-small", "★" } }
                                    }
                                    p { class: "mp-review-text", style: "margin-bottom: 0.35rem;",
                                        if r.verified { { t(language, "marketplace.verified_use") } } else { { t(language, "marketplace.unverified") } }
                                        " • "
                                        if r.usage_type == "live" { { t(language, "marketplace.usage.live") } } else { { t(language, "marketplace.usage.paper") } }
                                        if let Some(days) = r.duration_days { { format!(" • {} {}", days, t(language, "marketplace.days")) } }
                                    }
                                    if let Some(ref review) = r.review {
                                        p { class: "mp-review-text", "{review}" }
                                    }
                                }
                            }
                            button { class: "mp-btn mp-btn-outline", r#type: "button", onclick: move |_| show_ratings.set(None), { t(language, "marketplace.done") } }
                        }
                    }
                }

                div { class: "mp-grid",
                    for strategy in strategies.read().iter() {
                        {
                            let sid = strategy.id.clone();
                            let sid2 = strategy.id.clone();
                            let sid3 = strategy.id.clone();
                            let sid4 = strategy.id.clone();
                            let copy = copy_strategy.clone();
                            let buy = purchase_strategy.clone();
                            let buy_label = format!("{} {}", t(language, "marketplace.buy"), format_price_cents(language, strategy.price_cents));
                            let is_owned = !strategy.config_json.trim().is_empty();
                            let is_paid = strategy.price_cents > 0;
                                            let mut ld = load_detail.clone();
                            rsx! {
                                div { class: "mp-card",
                                    div { class: "mp-card-header",
                                        onclick: {
                                            let mut ld = ld.clone();
                                            let sid = sid.clone();
                                            move |_| ld(sid.clone())
                                        },
                                        h3 { class: "mp-card-title", "{strategy.title}" }
                                        div { class: "mp-card-author", "{t(language, \"marketplace.by\")} {strategy.author_username}" }
                                    }
                                    div { class: "mp-card-chips",
                                        span { class: "mp-chip", "{strategy.exchange}" }
                                        span { class: "mp-chip", "{strategy.pair}" }
                                        span { class: "mp-chip", "{strategy.timeframe}" }
                                        span { class: "mp-chip mp-chip-type", "{strategy.strategy_type}" }
                                        span { class: "mp-chip mp-chip-risk mp-risk-{strategy.risk_level}", "{strategy.risk_level}" }
                                        span {
                                            class: if is_paid { "mp-chip mp-chip-price" } else { "mp-chip" },
                                            "{format_price_cents(language, strategy.price_cents)}"
                                        }
                                    }
                                    p { class: "mp-card-desc",
                                        {strategy.description.chars().take(120).collect::<String>()}
                                        if strategy.description.len() > 120 { "..." }
                                    }
                                    if let Some(ret) = strategy.monthly_return_pct {
                                        div { class: "mp-card-metrics",
                                            div { class: "mp-metric",
                                                span { class: "mp-metric-value mp-positive", "{ret:.1}%" }
                                                span { class: "mp-metric-label", "{performance_source_label(language, &strategy.performance_source)}" }
                                            }
                                        }
                                    }
                                    div { class: "mp-card-footer",
                                        div { class: "mp-card-stats",
                                            span { class: "mp-card-rating", "★ {strategy.avg_rating:.1}" }
                                            span { class: "mp-card-copies", "{strategy.total_copies} {t(language, \"marketplace.copies\")}" }
                                        }
                                        div { class: "mp-card-actions",
                                            if *is_logged_in.read() {
                                                if is_paid && !is_owned {
                                                    button {
                                                        class: "mp-btn mp-btn-small mp-btn-accent",
                                                        onclick: move |_| buy(sid4.clone()),
                                                        "{buy_label}"
                                                    }
                                                } else {
                                                    {
                                                        let strategy_for_create = strategy.clone();
                                                        let create = create_bot_from_strategy.clone();
                                                        rsx! {
                                                            button {
                                                                class: "mp-btn mp-btn-small mp-btn-accent",
                                                                onclick: move |_| create(strategy_for_create.clone()),
                                                                { t(language, "marketplace.create_bot") }
                                                            }
                                                        }
                                                    }
                                                    button {
                                                        class: "mp-btn mp-btn-small mp-btn-primary",
                                                        onclick: move |_| copy(sid2.clone()),
                                                        { t(language, "marketplace.save") }
                                                    }
                                                }
                                                button {
                                                    class: "mp-btn mp-btn-small mp-btn-outline",
                                                    onclick: move |_| selected_strategy.set(Some(sid3.clone())),
                                                    { t(language, "marketplace.rate") }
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
                    let total_pages = (*total_count.read() + 19) / 20;
                    let cp = *current_page.read();
                    if total_pages > 1 {
                        let fetch = fetch_strategies.clone();
                        rsx! {
                            div { class: "mp-pagination",
                                button {
                                    class: "mp-btn mp-btn-small",
                                    disabled: cp <= 1,
                                    onclick: {
                                        let mut fetch = fetch.clone();
                                        move |_| {
                                            current_page.set(cp - 1);
                                            fetch();
                                        }
                                    },
                                    { t(language, "marketplace.previous") }
                                }
                                span { class: "mp-page-info", "{t(language, \"marketplace.page\")} {cp} {t(language, \"marketplace.of\")} {total_pages}" }
                                button {
                                    class: "mp-btn mp-btn-small",
                                    disabled: cp >= total_pages,
                                    onclick: {
                                        let mut fetch = fetch.clone();
                                        move |_| {
                                            current_page.set(cp + 1);
                                            fetch();
                                        }
                                    },
                                    { t(language, "marketplace.next") }
                                }
                            }
                        }
                    } else {
                        rsx! {}
                    }
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
struct StrategyItem {
    id: String,
    author_username: String,
    title: String,
    description: String,
    pair: String,
    exchange: String,
    timeframe: String,
    strategy_type: String,
    risk_level: String,
    config_json: String,
    tags: Vec<String>,
    price_cents: i64,
    avg_rating: f64,
    total_ratings: i64,
    total_copies: i64,
    performance_source: String,
    performance_data_origin: String,
    monthly_return_pct: Option<f64>,
    max_drawdown_pct: Option<f64>,
    win_rate_pct: Option<f64>,
    total_trades: Option<i64>,
    license_kind: String,
    allow_modifications: bool,
    allow_redistribution: bool,
    allow_commercial_use: bool,
    moderation_status: String,
}

#[derive(Clone, Debug)]
struct RatingItem {
    rating: i32,
    review: Option<String>,
    usage_type: String,
    duration_days: Option<i32>,
    verified: bool,
    created_at: String,
}

fn performance_source_label(lang: Language, value: &str) -> &'static str {
    match value {
        "verified_live" => t(lang, "marketplace.perf_src.verified_live"),
        "verified_paper" => t(lang, "marketplace.perf_src.verified_paper"),
        "backtest" => t(lang, "marketplace.perf_src.backtest"),
        _ => t(lang, "marketplace.perf_src.seller_reported"),
    }
}

/// Human price label for a listing. `<= 0` cents → "Free".
fn format_price_cents(lang: Language, cents: i64) -> String {
    if cents <= 0 {
        return t(lang, "marketplace.free").to_string();
    }
    let dollars = cents / 100;
    let rem = cents % 100;
    if rem == 0 {
        format!("${dollars}")
    } else {
        format!("${dollars}.{rem:02}")
    }
}

fn license_label(lang: Language, value: &str) -> &'static str {
    match value {
        "no_redistribution" => t(lang, "marketplace.license.no_redistribution"),
        "modifiable" => t(lang, "marketplace.license.modifiable"),
        "commercial_use_allowed" => t(lang, "marketplace.license.commercial_allowed"),
        _ => t(lang, "marketplace.license.personal_only"),
    }
}

const MARKETPLACE_CSS: &str = r#"
.mp-container {
    max-width: 1280px;
    margin: 0 auto;
    padding: 2rem 1.5rem 4rem;
    color: var(--text-light, #e2e8f0);
}
.mp-header {
    margin-bottom: 2rem;
}
.mp-header-top {
    margin-bottom: 1.25rem;
}
.mp-title {
    font-size: 2rem;
    font-weight: 800;
    background: linear-gradient(135deg, #00b2fc, #00b2fc);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
    background-clip: text;
    margin: 0 0 0.5rem;
}
.mp-subtitle {
    color: var(--text-muted, #8899a6);
    font-size: 1.05rem;
    margin: 0;
}
.mp-header-actions {
    display: flex;
    gap: 0.75rem;
    flex-wrap: wrap;
}
.mp-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0.6rem 1.25rem;
    border-radius: 12px;
    font-weight: 600;
    font-size: 0.92rem;
    cursor: pointer;
    border: none;
    transition: all 0.2s;
    text-decoration: none;
}
.mp-btn-primary {
    background: linear-gradient(135deg, #00b2fc, #00a67e);
    color: #071015;
}
.mp-btn-primary:hover { box-shadow: 0 0 20px rgba(0, 178, 252, 0.21); transform: translateY(-1px); }
.mp-btn-outline {
    background: transparent;
    border: 1px solid rgba(0, 178, 252, 0.21);
    color: #00b2fc;
}
.mp-btn-outline:hover { background: rgba(0, 178, 252, 0.056); border-color: #00b2fc; }
.mp-btn-accent {
    background: rgba(0, 178, 252, 0.105);
    border: 1px solid #00b2fc;
    color: #00b2fc;
}
.mp-btn-small {
    padding: 0.35rem 0.75rem;
    font-size: 0.82rem;
    border-radius: 8px;
    background: rgba(255,255,255,0.06);
    border: 1px solid rgba(255,255,255,0.1);
    color: var(--text-light, #e2e8f0);
    cursor: pointer;
    transition: all 0.2s;
}
.mp-btn-small:hover { background: rgba(255,255,255,0.1); }
.mp-btn-small.mp-btn-primary {
    background: linear-gradient(135deg, #00b2fc, #00a67e);
    color: #071015;
    border: none;
}
.mp-btn-small.mp-btn-outline {
    background: transparent;
    border: 1px solid rgba(0, 178, 252, 0.21);
    color: #00b2fc;
}
.mp-alert {
    padding: 0.85rem 1.1rem;
    border-radius: 12px;
    margin-bottom: 1rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    animation: mp-slide-in 0.3s ease;
}
@keyframes mp-slide-in { from { transform: translateY(-8px); opacity: 0; } to { transform: translateY(0); opacity: 1; } }
.mp-alert-success {
    background: rgba(0, 178, 252, 0.084);
    border: 1px solid rgba(0, 178, 252, 0.21);
    color: #00b2fc;
}
.mp-alert-error {
    background: rgba(255,107,124,0.12);
    border: 1px solid rgba(255,107,124,0.3);
    color: #ff6b7c;
}
.mp-alert-close {
    background: none;
    border: none;
    color: inherit;
    cursor: pointer;
    font-size: 1.1rem;
    padding: 0 0.25rem;
    opacity: 0.7;
}
.mp-alert-close:hover { opacity: 1; }
.mp-publish-form {
    background: linear-gradient(165deg, rgba(15,23,34,0.95), rgba(8,18,24,0.95));
    border: 1px solid rgba(0, 178, 252, 0.105);
    border-radius: 18px;
    padding: 1.5rem;
    margin-bottom: 1.5rem;
}
.mp-form-title {
    font-size: 1.25rem;
    font-weight: 700;
    margin: 0 0 1.25rem;
    color: #00b2fc;
}
.mp-form-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 1rem;
}
.mp-form-full { grid-column: 1 / -1; }
.mp-form-group label {
    display: block;
    font-size: 0.82rem;
    font-weight: 600;
    color: var(--text-muted, #8899a6);
    margin-bottom: 0.35rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
}
.mp-form-group input,
.mp-form-group select,
.mp-form-group textarea {
    width: 100%;
    padding: 0.6rem 0.85rem;
    border-radius: 10px;
    border: 1px solid rgba(255,255,255,0.1);
    background: rgba(0,0,0,0.3);
    color: var(--text-light, #e2e8f0);
    font-size: 0.92rem;
    transition: border-color 0.2s, box-shadow 0.2s;
    box-sizing: border-box;
}
.mp-form-group input:focus,
.mp-form-group select:focus,
.mp-form-group textarea:focus {
    outline: none;
    border-color: #00b2fc;
    box-shadow: 0 0 0 3px rgba(0, 178, 252, 0.084);
}
.mp-form-actions {
    margin-top: 1.25rem;
    display: flex;
    gap: 0.75rem;
}
.mp-filters {
    margin-bottom: 1.5rem;
}
.mp-search-box {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.85rem;
}
.mp-search-box input {
    flex: 1;
    padding: 0.6rem 1rem;
    border-radius: 12px;
    border: 1px solid rgba(255,255,255,0.1);
    background: rgba(0,0,0,0.3);
    color: var(--text-light, #e2e8f0);
    font-size: 0.92rem;
}
.mp-search-box input:focus {
    outline: none;
    border-color: #00b2fc;
    box-shadow: 0 0 0 3px rgba(0, 178, 252, 0.084);
}
.mp-filter-row {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
}
.mp-filter-select {
    padding: 0.45rem 0.75rem;
    border-radius: 10px;
    border: 1px solid rgba(255,255,255,0.1);
    background: rgba(0,0,0,0.3);
    color: var(--text-light, #e2e8f0);
    font-size: 0.85rem;
    cursor: pointer;
}
.mp-filter-select:focus { outline: none; border-color: #00b2fc; }
.mp-stats-bar {
    display: flex;
    gap: 1.5rem;
    margin-bottom: 1.25rem;
    padding: 0.75rem 1rem;
    background: rgba(0,0,0,0.2);
    border-radius: 12px;
    border: 1px solid rgba(255,255,255,0.06);
}
.mp-stat { display: flex; align-items: center; gap: 0.5rem; }
.mp-stat-value { font-size: 1.15rem; font-weight: 700; color: #00b2fc; font-family: 'IBM Plex Mono', monospace; }
.mp-stat-label { font-size: 0.82rem; color: var(--text-muted, #8899a6); }
.mp-loading {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1rem;
    padding: 4rem 0;
    color: var(--text-muted, #8899a6);
}
.mp-spinner {
    width: 36px; height: 36px;
    border: 3px solid rgba(0, 178, 252, 0.14);
    border-top-color: #00b2fc;
    border-radius: 50%;
    animation: mp-spin 0.8s linear infinite;
}
@keyframes mp-spin { to { transform: rotate(360deg); } }
.mp-empty {
    text-align: center;
    padding: 4rem 2rem;
    color: var(--text-muted, #8899a6);
}
.mp-empty-icon { font-size: 3rem; margin-bottom: 0.5rem; opacity: 0.3; }
.mp-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: 1.25rem;
}
.mp-card {
    background: linear-gradient(165deg, rgba(15,23,34,0.9), rgba(8,18,24,0.9));
    border: 1px solid rgba(255,255,255,0.08);
    border-radius: 16px;
    padding: 1.15rem;
    transition: all 0.25s;
    display: flex;
    flex-direction: column;
}
.mp-card:hover {
    border-color: rgba(0, 178, 252, 0.175);
    box-shadow: 0 8px 32px rgba(0,0,0,0.3), 0 0 0 1px rgba(0, 178, 252, 0.07);
    transform: translateY(-2px);
}
.mp-card-header { cursor: pointer; margin-bottom: 0.65rem; }
.mp-card-title {
    font-size: 1.05rem;
    font-weight: 700;
    margin: 0 0 0.25rem;
    color: var(--text-light, #e2e8f0);
}
.mp-card-author {
    font-size: 0.8rem;
    color: var(--text-muted, #8899a6);
}
.mp-card-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin-bottom: 0.65rem;
}
.mp-chip {
    padding: 0.2rem 0.55rem;
    border-radius: 6px;
    font-size: 0.72rem;
    font-weight: 600;
    background: rgba(255,255,255,0.06);
    color: var(--text-muted, #8899a6);
    text-transform: uppercase;
    letter-spacing: 0.03em;
}
.mp-chip-type { background: rgba(0, 178, 252, 0.084); color: #00b2fc; }
.mp-chip-price { background: rgba(99,102,241,0.16); color: #a5b4fc; font-weight: 600; }
.mp-chip-risk { }
.mp-risk-low { background: rgba(0, 178, 252, 0.084); color: #00b2fc; }
.mp-risk-medium { background: rgba(255,200,0,0.12); color: #ffc800; }
.mp-risk-high { background: rgba(255,107,124,0.12); color: #ff6b7c; }
.mp-risk-extreme { background: rgba(255,50,50,0.15); color: #ff4444; }
.mp-card-desc {
    font-size: 0.85rem;
    color: var(--text-muted, #8899a6);
    line-height: 1.5;
    margin: 0 0 0.75rem;
    flex: 1;
}
.mp-card-metrics {
    display: flex;
    gap: 1rem;
    margin-bottom: 0.75rem;
    padding: 0.5rem 0;
    border-top: 1px solid rgba(255,255,255,0.06);
}
.mp-metric { display: flex; flex-direction: column; gap: 0.15rem; }
.mp-metric-value { font-size: 0.92rem; font-weight: 700; font-family: 'IBM Plex Mono', monospace; }
.mp-metric-label { font-size: 0.7rem; color: var(--text-muted, #8899a6); text-transform: uppercase; }
.mp-positive { color: #3fcf9b; }
.mp-negative { color: #ff6b7c; }
.mp-card-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-top: 0.65rem;
    border-top: 1px solid rgba(255,255,255,0.06);
}
.mp-card-stats {
    display: flex;
    gap: 0.85rem;
    font-size: 0.82rem;
    color: var(--text-muted, #8899a6);
}
.mp-card-rating { color: #ffc800; font-weight: 600; }
.mp-card-actions { display: flex; gap: 0.4rem; }
.mp-pagination {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 1rem;
    margin-top: 2rem;
    padding: 1rem 0;
}
.mp-page-info { font-size: 0.9rem; color: var(--text-muted, #8899a6); }
.mp-detail-overlay,
.mp-rating-overlay {
    position: fixed;
    inset: 0;
    background: rgba(0,0,0,0.7);
    z-index: 1100;
    display: flex;
    justify-content: center;
    align-items: center;
    padding: 2rem;
    backdrop-filter: blur(4px);
}
.mp-detail-modal,
.mp-rating-modal,
.mp-ratings-list-modal {
    background: linear-gradient(165deg, #0f1722, #0a1118);
    border: 1px solid rgba(0, 178, 252, 0.14);
    border-radius: 20px;
    padding: 1.75rem;
    max-width: 680px;
    width: 100%;
    max-height: 85vh;
    overflow-y: auto;
    animation: mp-slide-in 0.3s ease;
}
.mp-detail-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    margin-bottom: 1rem;
}
.mp-detail-header h2 { margin: 0; font-size: 1.4rem; }
.mp-detail-close {
    background: none;
    border: none;
    color: var(--text-muted, #8899a6);
    font-size: 1.5rem;
    cursor: pointer;
    padding: 0 0.25rem;
}
.mp-detail-close:hover { color: var(--text-light, #e2e8f0); }
.mp-detail-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-bottom: 1rem;
}
.mp-detail-desc {
    color: var(--text-muted, #8899a6);
    line-height: 1.6;
    margin-bottom: 1.25rem;
}
.mp-detail-stats {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: 0.85rem;
    margin-bottom: 1.25rem;
}
.mp-detail-stat {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding: 0.65rem;
    background: rgba(0,0,0,0.25);
    border-radius: 10px;
    border: 1px solid rgba(255,255,255,0.06);
}
.mp-detail-stat-value {
    font-size: 1.15rem;
    font-weight: 700;
    font-family: 'IBM Plex Mono', monospace;
}
.mp-detail-stat-label {
    font-size: 0.75rem;
    color: var(--text-muted, #8899a6);
    text-transform: uppercase;
}
.mp-detail-config {
    margin-bottom: 1.25rem;
}
.mp-detail-config h4 {
    font-size: 0.85rem;
    text-transform: uppercase;
    color: var(--text-muted, #8899a6);
    margin: 0 0 0.5rem;
}
.mp-detail-config pre {
    background: rgba(0,0,0,0.35);
    border: 1px solid rgba(255,255,255,0.06);
    border-radius: 10px;
    padding: 1rem;
    overflow-x: auto;
    font-size: 0.82rem;
    font-family: 'IBM Plex Mono', monospace;
    color: #00b2fc;
    max-height: 200px;
}
.mp-detail-author {
    font-size: 0.88rem;
    color: var(--text-muted, #8899a6);
    margin-bottom: 1rem;
}
.mp-detail-actions { display: flex; gap: 0.65rem; flex-wrap: wrap; }
.mp-rating-modal h3,
.mp-ratings-list-modal h3 {
    margin: 0 0 1rem;
    font-size: 1.15rem;
}
.mp-rating-stars {
    display: flex;
    gap: 0.35rem;
    margin-bottom: 1rem;
}
.mp-star {
    background: none;
    border: none;
    font-size: 1.75rem;
    cursor: pointer;
    color: rgba(255,255,255,0.15);
    transition: color 0.15s;
    padding: 0.1rem;
}
.mp-star-active { color: #ffc800; }
.mp-star:hover { color: #ffc800; }
.mp-star-small { font-size: 0.9rem; color: rgba(255,255,255,0.15); }
.mp-star-small.mp-star-active { color: #ffc800; }
.mp-rating-text {
    width: 100%;
    padding: 0.65rem;
    border-radius: 10px;
    border: 1px solid rgba(255,255,255,0.1);
    background: rgba(0,0,0,0.3);
    color: var(--text-light, #e2e8f0);
    font-size: 0.9rem;
    margin-bottom: 1rem;
    box-sizing: border-box;
}
.mp-rating-text:focus { outline: none; border-color: #00b2fc; }
.mp-rating-actions { display: flex; gap: 0.65rem; }
.mp-review-card {
    padding: 0.85rem;
    border-bottom: 1px solid rgba(255,255,255,0.06);
}
.mp-review-card:last-child { border-bottom: none; }
.mp-review-stars { margin-bottom: 0.35rem; }
.mp-review-text { color: var(--text-muted, #8899a6); font-size: 0.88rem; margin: 0; }
.mp-empty-text { color: var(--text-muted, #8899a6); text-align: center; padding: 2rem 0; }
@media (max-width: 768px) {
    .mp-grid { grid-template-columns: 1fr; }
    .mp-filter-row { flex-direction: column; }
    .mp-detail-modal { padding: 1.25rem; }
    .mp-form-grid { grid-template-columns: 1fr; }
}
"#;
