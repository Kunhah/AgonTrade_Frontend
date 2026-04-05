#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::app::Route;
use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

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
    monthly_return_pct: Option<f64>,
    max_drawdown_pct: Option<f64>,
    win_rate_pct: Option<f64>,
    total_trades: Option<i64>,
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
    created_at: String,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct CurrentUser {
    username: String,
    email: String,
}

#[component]
pub fn MarketplacePage(lang: Language) -> Element {
    let _language = lang;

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
    let mut pub_pair = use_signal(|| "BTC/USDT".to_string());
    let mut pub_exchange = use_signal(|| "binance".to_string());
    let mut pub_timeframe = use_signal(|| "1h".to_string());
    let mut pub_type = use_signal(|| "grid".to_string());
    let mut pub_risk = use_signal(|| "medium".to_string());
    let mut pub_config = use_signal(|| "{}".to_string());
    let mut pub_return = use_signal(String::new);
    let mut pub_drawdown = use_signal(String::new);
    let mut pub_winrate = use_signal(String::new);
    let mut pub_trades = use_signal(String::new);
    let mut publishing = use_signal(|| false);

    let mut rating_value = use_signal(|| 5i32);
    let mut rating_review = use_signal(String::new);
    let mut show_ratings: Signal<Option<String>> = use_signal(|| None);
    let mut ratings_list: Signal<Vec<RatingItem>> = use_signal(Vec::new);

    let mut is_logged_in = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![is_logged_in];
            move || {
                spawn_local(async move {
                    if let Ok(resp) = grpc_text("GET", "/api/auth/me", None).await {
                        if !resp.is_empty() {
                            is_logged_in.set(true);
                        }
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
                                    monthly_return_pct: s.monthly_return_pct,
                                    max_drawdown_pct: s.max_drawdown_pct,
                                    win_rate_pct: s.win_rate_pct,
                                    total_trades: s.total_trades,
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
        let fetch = fetch_strategies.clone();
        use_effect(move || {
            fetch();
        });
    }

    let do_search = {
        let fetch = fetch_strategies.clone();
        move |_| {
            current_page.set(1);
            fetch();
        }
    };

    let publish_strategy = {
        to_owned![pub_title, pub_description, pub_pair, pub_exchange, pub_timeframe, pub_type, pub_risk, pub_config, pub_return, pub_drawdown, pub_winrate, pub_trades, publishing, show_publish, success_msg, error_msg];
        let fetch = fetch_strategies.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let title = pub_title.read().clone();
                let desc = pub_description.read().clone();
                if title.trim().is_empty() {
                    error_msg.set(Some("Title is required".to_string()));
                    return;
                }
                publishing.set(true);
                error_msg.set(None);
                let pair = pub_pair.read().clone();
                let exchange = pub_exchange.read().clone();
                let timeframe = pub_timeframe.read().clone();
                let stype = pub_type.read().clone();
                let risk = pub_risk.read().clone();
                let config = pub_config.read().clone();
                let ret_str = pub_return.read().clone();
                let dd_str = pub_drawdown.read().clone();
                let wr_str = pub_winrate.read().clone();
                let tr_str = pub_trades.read().clone();
                let fetch = fetch.clone();

                spawn_local(async move {
                    let mut body = serde_json::json!({
                        "title": title.trim(),
                        "description": desc.trim(),
                        "pair": pair,
                        "exchange": exchange,
                        "timeframe": timeframe,
                        "strategy_type": stype,
                        "risk_level": risk,
                        "config_json": config,
                        "is_public": true,
                        "price_cents": 0,
                    });
                    if let Ok(v) = ret_str.parse::<f64>() { body["monthly_return_pct"] = serde_json::json!(v); }
                    if let Ok(v) = dd_str.parse::<f64>() { body["max_drawdown_pct"] = serde_json::json!(v); }
                    if let Ok(v) = wr_str.parse::<f64>() { body["win_rate_pct"] = serde_json::json!(v); }
                    if let Ok(v) = tr_str.parse::<i64>() { body["total_trades"] = serde_json::json!(v); }

                    match grpc_text("POST", "/api/marketplace/strategies", Some(body.to_string())).await {
                        Ok(_) => {
                            success_msg.set(Some("Strategy published successfully!".to_string()));
                            show_publish.set(false);
                            pub_title.set(String::new());
                            pub_description.set(String::new());
                            pub_config.set("{}".to_string());
                            pub_return.set(String::new());
                            pub_drawdown.set(String::new());
                            pub_winrate.set(String::new());
                            pub_trades.set(String::new());
                            fetch();
                        }
                        Err(e) => error_msg.set(Some(e)),
                    }
                    publishing.set(false);
                });
            }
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
                        Ok(_) => success_msg.set(Some("Strategy copied to your configurations!".to_string())),
                        Err(e) => error_msg.set(Some(e)),
                    }
                });
            }
        }
    };

    let submit_rating = {
        to_owned![rating_value, rating_review, success_msg, error_msg, selected_strategy];
        let fetch = fetch_strategies.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(sid) = selected_strategy.read().clone() {
                    let rv = *rating_value.read();
                    let rr = rating_review.read().clone();
                    let fetch = fetch.clone();
                    spawn_local(async move {
                        let body = serde_json::json!({
                            "rating": rv,
                            "review": if rr.is_empty() { None } else { Some(rr) },
                        });
                        let url = format!("/api/marketplace/strategies/{}/rate", sid);
                        match grpc_text("POST", &url, Some(body.to_string())).await {
                            Ok(_) => {
                                success_msg.set(Some("Rating submitted!".to_string()));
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

    rsx! {
        style { {MARKETPLACE_CSS} }
        div { class: "mp-container",
            div { class: "mp-header",
                div { class: "mp-header-top",
                    h1 { class: "mp-title", "Strategy Marketplace" }
                    p { class: "mp-subtitle", "Discover, share, and copy proven trading configurations from the community" }
                }
                div { class: "mp-header-actions",
                    if *is_logged_in.read() {
                        button {
                            class: "mp-btn mp-btn-primary",
                            onclick: move |_| show_publish.set(!*show_publish.read()),
                            if *show_publish.read() { "Cancel" } else { "Publish Strategy" }
                        }
                        button {
                            class: if *show_my_strategies.read() { "mp-btn mp-btn-accent" } else { "mp-btn mp-btn-outline" },
                            onclick: {
                                let fetch = fetch_strategies.clone();
                                move |_| {
                                    let current = *show_my_strategies.read();
                                    show_my_strategies.set(!current);
                                    current_page.set(1);
                                    fetch();
                                }
                            },
                            if *show_my_strategies.read() { "All Strategies" } else { "My Strategies" }
                        }
                    } else {
                        dioxus_router::Link {
                            to: Route::LoginRoute { lang: _language },
                            class: "mp-btn mp-btn-outline",
                            "Sign in to publish"
                        }
                    }
                }
            }

            if let Some(ref msg) = *success_msg.read() {
                div { class: "mp-alert mp-alert-success",
                    span { "{msg}" }
                    button { class: "mp-alert-close", onclick: move |_| success_msg.set(None), "x" }
                }
            }
            if let Some(ref msg) = *error_msg.read() {
                div { class: "mp-alert mp-alert-error",
                    span { "{msg}" }
                    button { class: "mp-alert-close", onclick: move |_| error_msg.set(None), "x" }
                }
            }

            if *show_publish.read() {
                div { class: "mp-publish-form",
                    h2 { class: "mp-form-title", "Publish Your Strategy" }
                    div { class: "mp-form-grid",
                        div { class: "mp-form-group mp-form-full",
                            label { "Title" }
                            input {
                                r#type: "text",
                                placeholder: "e.g. Conservative BTC Grid Bot",
                                value: "{pub_title}",
                                oninput: move |e| pub_title.set(e.value()),
                            }
                        }
                        div { class: "mp-form-group mp-form-full",
                            label { "Description" }
                            textarea {
                                placeholder: "Describe your strategy, how it works, and when it performs best...",
                                rows: "4",
                                value: "{pub_description}",
                                oninput: move |e| pub_description.set(e.value()),
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Trading Pair" }
                            select {
                                value: "{pub_pair}",
                                onchange: move |e| pub_pair.set(e.value()),
                                option { value: "BTC/USDT", "BTC/USDT" }
                                option { value: "ETH/USDT", "ETH/USDT" }
                                option { value: "SOL/USDT", "SOL/USDT" }
                                option { value: "BNB/USDT", "BNB/USDT" }
                                option { value: "XRP/USDT", "XRP/USDT" }
                                option { value: "ADA/USDT", "ADA/USDT" }
                                option { value: "DOGE/USDT", "DOGE/USDT" }
                                option { value: "AVAX/USDT", "AVAX/USDT" }
                                option { value: "DOT/USDT", "DOT/USDT" }
                                option { value: "MATIC/USDT", "MATIC/USDT" }
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Exchange" }
                            select {
                                value: "{pub_exchange}",
                                onchange: move |e| pub_exchange.set(e.value()),
                                option { value: "binance", "Binance" }
                                option { value: "kraken", "Kraken" }
                                option { value: "coinbase", "Coinbase" }
                                option { value: "bybit", "Bybit" }
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Timeframe" }
                            select {
                                value: "{pub_timeframe}",
                                onchange: move |e| pub_timeframe.set(e.value()),
                                option { value: "1m", "1 minute" }
                                option { value: "5m", "5 minutes" }
                                option { value: "15m", "15 minutes" }
                                option { value: "1h", "1 hour" }
                                option { value: "4h", "4 hours" }
                                option { value: "1d", "1 day" }
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Strategy Type" }
                            select {
                                value: "{pub_type}",
                                onchange: move |e| pub_type.set(e.value()),
                                option { value: "grid", "Grid" }
                                option { value: "dca", "DCA" }
                                option { value: "scalping", "Scalping" }
                                option { value: "swing", "Swing" }
                                option { value: "momentum", "Momentum" }
                                option { value: "mean_reversion", "Mean Reversion" }
                                option { value: "breakout", "Breakout" }
                                option { value: "arbitrage", "Arbitrage" }
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Risk Level" }
                            select {
                                value: "{pub_risk}",
                                onchange: move |e| pub_risk.set(e.value()),
                                option { value: "low", "Low" }
                                option { value: "medium", "Medium" }
                                option { value: "high", "High" }
                                option { value: "extreme", "Extreme" }
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Monthly Return %" }
                            input {
                                r#type: "number",
                                step: "0.1",
                                placeholder: "e.g. 8.5",
                                value: "{pub_return}",
                                oninput: move |e| pub_return.set(e.value()),
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Max Drawdown %" }
                            input {
                                r#type: "number",
                                step: "0.1",
                                placeholder: "e.g. 12.3",
                                value: "{pub_drawdown}",
                                oninput: move |e| pub_drawdown.set(e.value()),
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Win Rate %" }
                            input {
                                r#type: "number",
                                step: "0.1",
                                placeholder: "e.g. 67.2",
                                value: "{pub_winrate}",
                                oninput: move |e| pub_winrate.set(e.value()),
                            }
                        }
                        div { class: "mp-form-group",
                            label { "Total Trades" }
                            input {
                                r#type: "number",
                                placeholder: "e.g. 450",
                                value: "{pub_trades}",
                                oninput: move |e| pub_trades.set(e.value()),
                            }
                        }
                        div { class: "mp-form-group mp-form-full",
                            label { "Configuration JSON" }
                            textarea {
                                rows: "6",
                                placeholder: r#"{{"buy_factor": 1.02, "sell_factor": 0.98, "grid_levels": 10, ...}}"#,
                                value: "{pub_config}",
                                oninput: move |e| pub_config.set(e.value()),
                                style: "font-family: 'IBM Plex Mono', monospace; font-size: 0.85rem;",
                            }
                        }
                    }
                    div { class: "mp-form-actions",
                        button {
                            class: "mp-btn mp-btn-primary",
                            disabled: *publishing.read(),
                            onclick: publish_strategy,
                            if *publishing.read() { "Publishing..." } else { "Publish Strategy" }
                        }
                    }
                }
            }

            div { class: "mp-filters",
                div { class: "mp-search-box",
                    input {
                        r#type: "text",
                        placeholder: "Search strategies, authors...",
                        value: "{search_query}",
                        oninput: move |e| search_query.set(e.value()),
                        onkeypress: {
                            let do_search = do_search.clone();
                            move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    do_search(());
                                }
                            }
                        },
                    }
                    button { class: "mp-btn mp-btn-small", onclick: do_search.clone(), "Search" }
                }
                div { class: "mp-filter-row",
                    select {
                        class: "mp-filter-select",
                        value: "{filter_exchange}",
                        onchange: {
                            let fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                filter_exchange.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "", "All Exchanges" }
                        option { value: "binance", "Binance" }
                        option { value: "kraken", "Kraken" }
                        option { value: "coinbase", "Coinbase" }
                        option { value: "bybit", "Bybit" }
                    }
                    select {
                        class: "mp-filter-select",
                        value: "{filter_pair}",
                        onchange: {
                            let fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                filter_pair.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "", "All Pairs" }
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
                            let fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                filter_type.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "", "All Types" }
                        option { value: "grid", "Grid" }
                        option { value: "dca", "DCA" }
                        option { value: "scalping", "Scalping" }
                        option { value: "swing", "Swing" }
                        option { value: "momentum", "Momentum" }
                        option { value: "mean_reversion", "Mean Reversion" }
                        option { value: "breakout", "Breakout" }
                    }
                    select {
                        class: "mp-filter-select",
                        value: "{filter_risk}",
                        onchange: {
                            let fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                filter_risk.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "", "All Risk Levels" }
                        option { value: "low", "Low Risk" }
                        option { value: "medium", "Medium Risk" }
                        option { value: "high", "High Risk" }
                        option { value: "extreme", "Extreme" }
                    }
                    select {
                        class: "mp-filter-select",
                        value: "{sort_by}",
                        onchange: {
                            let fetch = fetch_strategies.clone();
                            move |e: Event<FormData>| {
                                sort_by.set(e.value());
                                current_page.set(1);
                                fetch();
                            }
                        },
                        option { value: "popular", "Most Copied" }
                        option { value: "rating", "Highest Rated" }
                        option { value: "newest", "Newest" }
                        option { value: "return", "Best Return" }
                    }
                }
            }

            div { class: "mp-stats-bar",
                div { class: "mp-stat",
                    span { class: "mp-stat-value", "{total_count}" }
                    span { class: "mp-stat-label", "Strategies" }
                }
            }

            if *loading.read() {
                div { class: "mp-loading",
                    div { class: "mp-spinner" }
                    p { "Loading strategies..." }
                }
            } else if strategies.read().is_empty() {
                div { class: "mp-empty",
                    div { class: "mp-empty-icon", "~" }
                    h3 { "No strategies found" }
                    p { "Be the first to publish a trading strategy!" }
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
                                if let Some(ret) = detail.monthly_return_pct {
                                    div { class: "mp-detail-stat",
                                        span { class: "mp-detail-stat-value mp-positive", "{ret:.1}%" }
                                        span { class: "mp-detail-stat-label", "Monthly Return" }
                                    }
                                }
                                if let Some(dd) = detail.max_drawdown_pct {
                                    div { class: "mp-detail-stat",
                                        span { class: "mp-detail-stat-value mp-negative", "{dd:.1}%" }
                                        span { class: "mp-detail-stat-label", "Max Drawdown" }
                                    }
                                }
                                if let Some(wr) = detail.win_rate_pct {
                                    div { class: "mp-detail-stat",
                                        span { class: "mp-detail-stat-value", "{wr:.1}%" }
                                        span { class: "mp-detail-stat-label", "Win Rate" }
                                    }
                                }
                                if let Some(trades) = detail.total_trades {
                                    div { class: "mp-detail-stat",
                                        span { class: "mp-detail-stat-value", "{trades}" }
                                        span { class: "mp-detail-stat-label", "Total Trades" }
                                    }
                                }
                                div { class: "mp-detail-stat",
                                    span { class: "mp-detail-stat-value", "{detail.avg_rating:.1}" }
                                    span { class: "mp-detail-stat-label", "{detail.total_ratings} ratings" }
                                }
                                div { class: "mp-detail-stat",
                                    span { class: "mp-detail-stat-value", "{detail.total_copies}" }
                                    span { class: "mp-detail-stat-label", "Copies" }
                                }
                            }
                            div { class: "mp-detail-config",
                                h4 { "Configuration" }
                                pre { code { "{detail.config_json}" } }
                            }
                            div { class: "mp-detail-author",
                                "Published by ",
                                strong { "{detail.author_username}" }
                            }
                            div { class: "mp-detail-actions",
                                if *is_logged_in.read() {
                                    {
                                        let sid = detail.id.clone();
                                        let copy = copy_strategy.clone();
                                        rsx! {
                                            button {
                                                class: "mp-btn mp-btn-primary",
                                                onclick: move |_| copy(sid.clone()),
                                                "Copy Strategy"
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
                                                "Rate"
                                            }
                                        }
                                    }
                                    {
                                        let sid = detail.id.clone();
                                        let lr = load_ratings.clone();
                                        rsx! {
                                            button {
                                                class: "mp-btn mp-btn-outline",
                                                onclick: move |_| lr(sid.clone()),
                                                "View Reviews"
                                            }
                                        }
                                    }
                                }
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
                            h3 { "Rate this Strategy" }
                            div { class: "mp-rating-stars",
                                for star in 1..=5 {
                                    button {
                                        class: if *rating_value.read() >= star { "mp-star mp-star-active" } else { "mp-star" },
                                        onclick: move |_| rating_value.set(star),
                                        "★"
                                    }
                                }
                            }
                            textarea {
                                class: "mp-rating-text",
                                placeholder: "Write a review (optional)...",
                                rows: "3",
                                value: "{rating_review}",
                                oninput: move |e| rating_review.set(e.value()),
                            }
                            div { class: "mp-rating-actions",
                                button { class: "mp-btn mp-btn-primary", onclick: submit_rating, "Submit Rating" }
                                button { class: "mp-btn mp-btn-outline", onclick: move |_| selected_strategy.set(None), "Cancel" }
                            }
                        }
                    }
                }

                if show_ratings.read().is_some() {
                    div { class: "mp-rating-overlay",
                        onclick: move |_| show_ratings.set(None),
                        div {
                            class: "mp-ratings-list-modal",
                            onclick: move |e| e.stop_propagation(),
                            h3 { "Reviews" }
                            if ratings_list.read().is_empty() {
                                p { class: "mp-empty-text", "No reviews yet." }
                            }
                            for r in ratings_list.read().iter() {
                                div { class: "mp-review-card",
                                    div { class: "mp-review-stars",
                                        for _i in 0..r.rating { span { class: "mp-star-small mp-star-active", "★" } }
                                        for _i in r.rating..5 { span { class: "mp-star-small", "★" } }
                                    }
                                    if let Some(ref review) = r.review {
                                        p { class: "mp-review-text", "{review}" }
                                    }
                                }
                            }
                            button { class: "mp-btn mp-btn-outline", onclick: move |_| show_ratings.set(None), "Close" }
                        }
                    }
                }

                div { class: "mp-grid",
                    for strategy in strategies.read().iter() {
                        {
                            let sid = strategy.id.clone();
                            let sid2 = strategy.id.clone();
                            let sid3 = strategy.id.clone();
                            let copy = copy_strategy.clone();
                            let ld = load_detail.clone();
                            rsx! {
                                div { class: "mp-card",
                                    div { class: "mp-card-header",
                                        onclick: {
                                            let ld = ld.clone();
                                            let sid = sid.clone();
                                            move |_| ld(sid.clone())
                                        },
                                        h3 { class: "mp-card-title", "{strategy.title}" }
                                        div { class: "mp-card-author", "by {strategy.author_username}" }
                                    }
                                    div { class: "mp-card-chips",
                                        span { class: "mp-chip", "{strategy.exchange}" }
                                        span { class: "mp-chip", "{strategy.pair}" }
                                        span { class: "mp-chip", "{strategy.timeframe}" }
                                        span { class: "mp-chip mp-chip-type", "{strategy.strategy_type}" }
                                        span { class: "mp-chip mp-chip-risk mp-risk-{strategy.risk_level}", "{strategy.risk_level}" }
                                    }
                                    p { class: "mp-card-desc",
                                        {strategy.description.chars().take(120).collect::<String>()}
                                        if strategy.description.len() > 120 { "..." }
                                    }
                                    div { class: "mp-card-metrics",
                                        if let Some(ret) = strategy.monthly_return_pct {
                                            div { class: "mp-metric",
                                                span { class: "mp-metric-value mp-positive", "{ret:.1}%" }
                                                span { class: "mp-metric-label", "Return" }
                                            }
                                        }
                                        if let Some(dd) = strategy.max_drawdown_pct {
                                            div { class: "mp-metric",
                                                span { class: "mp-metric-value mp-negative", "{dd:.1}%" }
                                                span { class: "mp-metric-label", "Drawdown" }
                                            }
                                        }
                                        if let Some(wr) = strategy.win_rate_pct {
                                            div { class: "mp-metric",
                                                span { class: "mp-metric-value", "{wr:.1}%" }
                                                span { class: "mp-metric-label", "Win Rate" }
                                            }
                                        }
                                    }
                                    div { class: "mp-card-footer",
                                        div { class: "mp-card-stats",
                                            span { class: "mp-card-rating", "★ {strategy.avg_rating:.1}" }
                                            span { class: "mp-card-copies", "{strategy.total_copies} copies" }
                                        }
                                        div { class: "mp-card-actions",
                                            if *is_logged_in.read() {
                                                button {
                                                    class: "mp-btn mp-btn-small mp-btn-primary",
                                                    onclick: move |_| copy(sid2.clone()),
                                                    "Copy"
                                                }
                                                button {
                                                    class: "mp-btn mp-btn-small mp-btn-outline",
                                                    onclick: move |_| selected_strategy.set(Some(sid3.clone())),
                                                    "Rate"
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
                                        let fetch = fetch.clone();
                                        move |_| {
                                            current_page.set(cp - 1);
                                            fetch();
                                        }
                                    },
                                    "Previous"
                                }
                                span { class: "mp-page-info", "Page {cp} of {total_pages}" }
                                button {
                                    class: "mp-btn mp-btn-small",
                                    disabled: cp >= total_pages,
                                    onclick: {
                                        let fetch = fetch.clone();
                                        move |_| {
                                            current_page.set(cp + 1);
                                            fetch();
                                        }
                                    },
                                    "Next"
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
    monthly_return_pct: Option<f64>,
    max_drawdown_pct: Option<f64>,
    win_rate_pct: Option<f64>,
    total_trades: Option<i64>,
}

#[derive(Clone, Debug)]
struct RatingItem {
    rating: i32,
    review: Option<String>,
    created_at: String,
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
    background: linear-gradient(135deg, #00c896, #00f5b4);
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
    background: linear-gradient(135deg, #00c896, #00a67e);
    color: #071015;
}
.mp-btn-primary:hover { box-shadow: 0 0 20px rgba(0,200,150,0.3); transform: translateY(-1px); }
.mp-btn-outline {
    background: transparent;
    border: 1px solid rgba(0,200,150,0.3);
    color: #00c896;
}
.mp-btn-outline:hover { background: rgba(0,200,150,0.08); border-color: #00c896; }
.mp-btn-accent {
    background: rgba(0,200,150,0.15);
    border: 1px solid #00c896;
    color: #00f5b4;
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
    background: linear-gradient(135deg, #00c896, #00a67e);
    color: #071015;
    border: none;
}
.mp-btn-small.mp-btn-outline {
    background: transparent;
    border: 1px solid rgba(0,200,150,0.3);
    color: #00c896;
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
    background: rgba(0,200,150,0.12);
    border: 1px solid rgba(0,200,150,0.3);
    color: #00f5b4;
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
    border: 1px solid rgba(0,200,150,0.15);
    border-radius: 18px;
    padding: 1.5rem;
    margin-bottom: 1.5rem;
}
.mp-form-title {
    font-size: 1.25rem;
    font-weight: 700;
    margin: 0 0 1.25rem;
    color: #00f5b4;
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
    border-color: #00c896;
    box-shadow: 0 0 0 3px rgba(0,200,150,0.12);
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
    border-color: #00c896;
    box-shadow: 0 0 0 3px rgba(0,200,150,0.12);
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
.mp-filter-select:focus { outline: none; border-color: #00c896; }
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
.mp-stat-value { font-size: 1.15rem; font-weight: 700; color: #00f5b4; font-family: 'IBM Plex Mono', monospace; }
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
    border: 3px solid rgba(0,200,150,0.2);
    border-top-color: #00c896;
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
    border-color: rgba(0,200,150,0.25);
    box-shadow: 0 8px 32px rgba(0,0,0,0.3), 0 0 0 1px rgba(0,200,150,0.1);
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
.mp-chip-type { background: rgba(0,200,150,0.12); color: #00c896; }
.mp-chip-risk { }
.mp-risk-low { background: rgba(0,200,150,0.12); color: #00c896; }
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
.mp-positive { color: #00c896; }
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
    border: 1px solid rgba(0,200,150,0.2);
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
    color: #00c896;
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
.mp-rating-text:focus { outline: none; border-color: #00c896; }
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
