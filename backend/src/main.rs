// EpochalQuant Backend Server with API proxy, WebSocket forwarding, and Dioxus frontend serving
use axum::{
    extract::{Json, Path},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::IntoResponse,
    routing::{delete, get, post, put},
    Extension, Router,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::{
    compression::CompressionLayer,
    cors::{AllowOrigin, CorsLayer},
    set_header::SetResponseHeaderLayer,
    services::{ServeDir, ServeFile},
};
use tower_governor::{governor::GovernorConfigBuilder, GovernorLayer};
use serde_json::Value;
use uuid::Uuid;
use serde::Serialize;
use serde::Deserialize;

mod api_client;
mod auth;
mod coupons;
mod blog;
mod websocket_proxy;
mod statistics;
mod email_service;
mod stripe_payment;
mod affiliate;
mod affiliate_commissions;
mod oauth;

use api_client::{ApiClient, CreateLimitOrder, UpdateLimitOrder, CreateDCAStrategy, UpdateDCAStrategy, DCAStrategyResponse, LimitOrderResponse};
use auth::{
    AuthService,
    ConfirmationResponse,
    CurrentUserResponse,
    LoginRequest as AuthLoginRequest,
    LoginResponse as AuthLoginResponse,
    RegisterRequest,
    RegisterResponse,
    TrialActivateRequest,
    TrialActivateResponse,
};
use oauth::{google_auth_handler, google_callback_handler, x_auth_handler, x_callback_handler};
use blog::BlogService;
use coupons::CouponService;
use email_service::EmailService;
use websocket_proxy::websocket_handler;
use stripe_payment::StripeService;
use affiliate::{AffiliateLinkRequest, AffiliateRegisterRequest, AffiliateService};

#[derive(Debug, Serialize, Clone)]
struct IndicatorDescriptor {
    name: &'static str,
    category: &'static str,
    description: &'static str,
}

#[derive(Debug, Deserialize)]
struct FrontendLog {
    source: String,
    level: String,
    message: String,
}

fn available_indicators() -> Vec<IndicatorDescriptor> {
    vec![
        IndicatorDescriptor { name: "SMA", category: "Trend", description: "Simple Moving Average" },
        IndicatorDescriptor { name: "EMA", category: "Trend", description: "Exponential Moving Average" },
        IndicatorDescriptor { name: "WMA", category: "Trend", description: "Weighted Moving Average" },
        IndicatorDescriptor { name: "HMA", category: "Trend", description: "Hull Moving Average" },
        IndicatorDescriptor { name: "VWMA", category: "Trend", description: "Volume Weighted Moving Average" },
        IndicatorDescriptor { name: "MACD", category: "Trend", description: "Moving Average Convergence Divergence" },
        IndicatorDescriptor { name: "ADX/DMI", category: "Trend", description: "Average Directional Index / Directional Movement" },
        IndicatorDescriptor { name: "Parabolic SAR", category: "Trend", description: "Stop and Reverse" },
        IndicatorDescriptor { name: "Ichimoku Cloud", category: "Trend", description: "Multi-line cloud indicator" },
        IndicatorDescriptor { name: "Supertrend", category: "Trend", description: "ATR-based trailing bands" },
        IndicatorDescriptor { name: "RSI", category: "Momentum", description: "Relative Strength Index" },
        IndicatorDescriptor { name: "Stochastic RSI", category: "Momentum", description: "Stochastically scaled RSI" },
        IndicatorDescriptor { name: "MFI", category: "Momentum", description: "Money Flow Index" },
        IndicatorDescriptor { name: "CCI", category: "Momentum", description: "Commodity Channel Index" },
        IndicatorDescriptor { name: "MOM", category: "Momentum", description: "Momentum change" },
        IndicatorDescriptor { name: "ROC", category: "Momentum", description: "Rate of Change" },
        IndicatorDescriptor { name: "Bollinger Bands", category: "Volatility", description: "SMA ± StdDev bands" },
        IndicatorDescriptor { name: "ATR", category: "Volatility", description: "Average True Range" },
        IndicatorDescriptor { name: "Keltner Channels", category: "Volatility", description: "EMA ± ATR bands" },
        IndicatorDescriptor { name: "Donchian Channels", category: "Volatility", description: "High/Low channel" },
        IndicatorDescriptor { name: "OBV", category: "Volume", description: "On-Balance Volume" },
        IndicatorDescriptor { name: "VWAP", category: "Volume", description: "Volume Weighted Average Price" },
        IndicatorDescriptor { name: "Volume Oscillator", category: "Volume", description: "Short vs long volume" },
        IndicatorDescriptor { name: "Chaikin Money Flow", category: "Volume", description: "Accumulation/distribution flow" },
        IndicatorDescriptor { name: "Support/Resistance", category: "Market Structure", description: "Auto-detected levels" },
        IndicatorDescriptor { name: "Pivot Points", category: "Market Structure", description: "Classic floor pivots" },
        IndicatorDescriptor { name: "Fibonacci Retracements", category: "Market Structure", description: "Fib retracement levels" },
        IndicatorDescriptor { name: "Candle Patterns", category: "Market Structure", description: "Engulfing, hammer-like patterns" },
    ]
}

fn build_cors_layer() -> CorsLayer {
    let allowed_origins_env = std::env::var("ALLOWED_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".to_string());

    let origin_strs: Vec<&str> = allowed_origins_env
        .split(',')
        .map(|o| o.trim())
        .filter(|o| !o.is_empty())
        .collect();

    if origin_strs.iter().any(|o| *o == "*") {
        return CorsLayer::new()
            .allow_origin(AllowOrigin::any())
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);
    }

    let origins: Vec<HeaderValue> = origin_strs
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    if origins.is_empty() {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
            .allow_credentials(true)
    }
}

#[tokio::main]
async fn main() {
    // Enable logging
    tracing_subscriber::fmt::init();

    println!("🚀 Starting EpochalQuant Backend Server on 0.0.0.0:5000");

    // Backend API base URL
    let backend_url = std::env::var("EPOCHALQUANT_BACKEND_URL")
        .unwrap_or_else(|_| "http://localhost:8080".to_string());

    let api_client = Arc::new(ApiClient::new(backend_url));
    let stripe_service: Option<Arc<StripeService>> = match StripeService::new() {
        Ok(service) => {
            println!("✅ Stripe payment service configured");
            Some(Arc::new(service))
        }
        Err(e) => {
            println!("⚠️  Stripe not configured: {}", e);
            println!("   Payment endpoints will return 503 Service Unavailable");
            None
        }
    };
    let blog_service = Arc::new(
        BlogService::new_from_env()
            .await
            .expect("Failed to init blog service"),
    );
    let email_service = Arc::new(
        EmailService::new_from_env()
            .await
            .expect("Failed to init email service"),
    );
    let coupon_service = Arc::new(
        CouponService::new_from_env()
            .await
            .expect("Failed to init coupon service"),
    );
    let auth_service = Arc::new(
        AuthService::new_from_env(email_service.clone())
            .await
            .expect("Failed to init auth service"),
    );
    let affiliate_service = Arc::new(
        AffiliateService::new_from_env()
            .await
            .expect("Failed to init Cassandra affiliate service"),
    );
    println!("📦 AffiliateService initialized with Cassandra database");

    // ServeDir points to your Dioxus build output folder
    // Serve the wasm/web build output (scripts/build_web.sh writes to web-dist/ at repo root).
    // Use environment variable for Docker deployments, fallback to compile-time path for development
    let web_dist_dir = std::env::var("WEB_DIST_DIR")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../web-dist").to_string());
    let web_dist_index = format!("{}/index.html", web_dist_dir);
    let web_dist_js = format!("{}/epochalquant_frontend.js", web_dist_dir);
    let web_dist_wasm = format!("{}/epochalquant_frontend_bg.wasm", web_dist_dir);
    let web_dist_snippets = format!("{}/snippets", web_dist_dir);
    let images_dir = std::env::var("IMAGES_DIR")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../images").to_string());
    let static_dir = std::env::var("STATIC_DIR")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../static").to_string());

    let frontend_dir = ServeDir::new(&web_dist_dir).fallback(ServeFile::new(&web_dist_index));
    let static_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    let frontend_assets = Router::new()
        .route_service("/epochalquant_frontend.js", ServeFile::new(&web_dist_js))
        .route_service("/epochalquant_frontend_bg.wasm", ServeFile::new(&web_dist_wasm))
        .nest_service("/snippets", ServeDir::new(&web_dist_snippets))
        .layer(static_cache);
    let cors = build_cors_layer();

    // Rate limiting for auth endpoints (1 request per second, burst of 5 to prevent brute force)
    let auth_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(5)
            .finish()
            .expect("Failed to create rate limit config"),
    );

    // Rate limiting for affiliate endpoints (1 request per second, burst of 3 to prevent abuse)
    let affiliate_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(3)
            .finish()
            .expect("Failed to create affiliate rate limit config"),
    );

    // Sensitive auth routes with rate limiting
    let auth_routes = Router::new()
        .route("/login", post(login_handler))
        .route("/register", post(register_handler))
        .route("/google", get(google_auth_handler))
        .route("/google/callback", get(google_callback_handler))
        .route("/x", get(x_auth_handler))
        .route("/x/callback", get(x_callback_handler))
        .layer(GovernorLayer::new(auth_rate_limit));

    // Affiliate routes with rate limiting
    let affiliate_routes = Router::new()
        .route("/register", post(affiliate_register_handler))
        .route("/link", post(affiliate_link_handler))
        .layer(GovernorLayer::new(affiliate_rate_limit));

    // Create router
    let app = Router::new()
        // Rate-limited auth routes
        .nest("/api/auth", auth_routes)
        .route("/api/auth/confirm/{token}", get(confirm_handler))
        .route("/api/users/me", get(current_user_handler))
        .route("/api/trial/activate", post(trial_activate_handler))
        .route("/api/bots", get(proxy_get_bots))
        .route("/api/bots", post(proxy_create_bot))
        .route("/api/bots/{id}", get(proxy_get_bot))
        .route("/api/bots/{id}/start", post(proxy_start_bot))
        .route("/api/bots/{id}/stop", post(proxy_stop_bot))
        .route("/api/bots/{id}/performance", get(proxy_bot_performance))
        .route("/api/bots/indicators", get(list_indicators))
        // Limit orders
        .route("/api/limit-orders", post(proxy_create_limit_order))
        .route("/api/limit-orders", get(proxy_list_limit_orders))
        .route("/api/limit-orders/{id}", get(proxy_get_limit_order))
        .route("/api/limit-orders/{id}", put(proxy_update_limit_order))
        .route("/api/limit-orders/{id}", delete(proxy_delete_limit_order))
        // DCA strategies
        .route("/api/dca", post(proxy_create_dca))
        .route("/api/dca", get(proxy_list_dca))
        .route("/api/dca/{id}", get(proxy_get_dca))
        .route("/api/dca/{id}", put(proxy_update_dca))
        .route("/api/dca/{id}", delete(proxy_delete_dca))
        // Trading
        .route("/api/trading/buy", post(proxy_trading_buy))
        .route("/api/trading/sell", post(proxy_trading_sell))
        .route("/api/trading/history/{bot_id}", get(proxy_trading_history))
        // Monte Carlo
        .route("/api/monte-carlo", post(proxy_monte_carlo_create))
        .route("/api/monte-carlo/{id}", get(proxy_monte_carlo_get))
        .route("/api/monte-carlo/bot/{bot_id}", get(proxy_monte_carlo_list_bot))
        // Broker data
        .route("/api/brokers", get(proxy_brokers))
        .route("/api/brokers/symbols", get(proxy_broker_symbols))
        .route("/api/brokers/market-data", get(proxy_broker_market_data))
        .route("/api/brokers/leverage", post(proxy_broker_set_leverage))
        .route("/api/brokers/positions", get(proxy_broker_positions))
        // Portfolio
        .route("/api/portfolio", get(proxy_portfolio_summary))
        .route("/api/portfolio/sync", post(proxy_portfolio_sync))
        .route("/api/portfolio/sources", post(proxy_portfolio_add_source))
        .route("/api/portfolio/holdings", get(proxy_portfolio_holdings))
        // Copy trading
        .route("/api/copy-trading", post(proxy_copy_trading_create))
        .route("/api/copy-trading", get(proxy_copy_trading_list))
        .route("/api/copy-trading/{id}", get(proxy_copy_trading_get))
        .route("/api/copy-trading/{id}", put(proxy_copy_trading_update))
        .route("/api/copy-trading/{id}", delete(proxy_copy_trading_delete))
        // Sniper
        .route("/api/sniper", post(proxy_sniper_create))
        .route("/api/sniper", get(proxy_sniper_list))
        .route("/api/sniper/{id}", get(proxy_sniper_get))
        .route("/api/sniper/{id}", put(proxy_sniper_update))
        .route("/api/sniper/{id}", delete(proxy_sniper_delete))
        // Swaps (public)
        .route("/api/public/tokens", get(proxy_public_tokens))
        .route("/api/public/prices", get(proxy_public_prices))
        .route("/api/public/gas", get(proxy_public_gas))
        .route("/api/public/quote", post(proxy_public_quote))
        .route("/api/public/estimate", post(proxy_public_estimate))
        .route("/api/solana/quote", post(proxy_solana_quote))
        .route("/api/solana/swap", post(proxy_solana_swap))
        .route("/api/solana/status/{signature}", get(proxy_solana_status))
        .route("/api/evm/chains", get(proxy_evm_chains))
        .route("/api/evm/quote", post(proxy_evm_quote))
        .route("/api/evm/build-tx", post(proxy_evm_build_tx))
        .route("/api/evm/swap", post(proxy_evm_swap))
        .route("/api/evm/status/{chain}/{tx_hash}", get(proxy_evm_status))
        // Swaps (authed analytics/history)
        .route("/api/solana/history", get(proxy_solana_history))
        .route("/api/solana/analytics", get(proxy_solana_analytics))
        .route("/api/evm/history", get(proxy_evm_history))
        .route("/api/evm/analytics", get(proxy_evm_analytics))
        // Fees/tiers
        .route("/api/fees", get(proxy_public_fees))
        .route("/api/tiers", get(proxy_public_tiers))
        .route("/api/tiers/free", get(proxy_public_tiers_free))
        .route("/api/tier/usage", get(proxy_tier_usage))
        .route("/api/payment/create", post(stripe_payment::create_payment))
        .route("/api/payment/create-checkout", post(stripe_payment::create_checkout_session))
        .route("/api/payment/create-crypto", post(stripe_payment::create_crypto_invoice))
        .route("/api/payment/webhook", post(stripe_payment::handle_webhook))
        .route("/payment/success", get(stripe_payment::payment_success))
        .route("/payment/cancel", get(stripe_payment::payment_cancel))
        .route("/api/blog/posts", get(blog::list_public_posts))
        .route("/api/admin/blog/posts", get(blog::list_admin_posts))
        .route("/api/admin/blog/posts", post(blog::create_admin_post))
        .route("/api/admin/blog/posts/{slug}", put(blog::update_admin_post))
        .route("/api/admin/blog/posts/{slug}", delete(blog::delete_admin_post))
        .route("/api/newsletter/subscribe", post(email_service::subscribe_newsletter))
        .route("/api/newsletter/unsubscribe", post(email_service::unsubscribe_newsletter))
        .route("/api/freebies/send", post(email_service::send_freebies_email))
        .route("/api/admin/newsletter/subscribers", get(email_service::list_newsletter_subscribers))
        .route("/api/admin/email/campaigns", post(email_service::send_campaign))
        .route("/api/admin/email/campaigns", get(email_service::list_campaigns))
        .route("/api/email/abandoned-cart", post(email_service::send_abandoned_cart))
        .route("/api/admin/coupons", get(stripe_payment::list_coupons))
        .route("/api/admin/coupons", post(stripe_payment::create_coupon))
        .route("/api/admin/coupons/{code}", put(stripe_payment::update_coupon))
        .route("/api/admin/coupons/{code}", delete(stripe_payment::delete_coupon))
        .route("/api/log", post(frontend_log_handler))
        .nest("/api/affiliate", affiliate_routes)
        .route("/api/config/referral", get(referral_config_handler))
        // WebSocket proxy
        .route("/ws/{bot_id}", get(websocket_handler))
        // Static assets
        .merge(frontend_assets)
        .nest_service("/images", ServeDir::new(&images_dir))
        .nest_service("/static", ServeDir::new(&static_dir))
        // Serve the Dioxus frontend (index.html and assets) as the router fallback
        .fallback_service(frontend_dir)
        // Middleware and extensions
        .layer(Extension(auth_service))
        .layer(Extension(api_client))
        .layer(Extension(stripe_service))
        .layer(Extension(blog_service))
        .layer(Extension(coupon_service))
        .layer(Extension(email_service))
        .layer(Extension(affiliate_service))
        .layer(cors)
        .layer(CompressionLayer::new());

    // Start server with connect info for rate limiting IP extraction
    let listener = TcpListener::bind("0.0.0.0:5000").await.unwrap();
    println!("✅ EpochalQuant running at http://0.0.0.0:5000");

    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .await
        .unwrap();
}

// ------------------------------
// API Proxy Handlers
// ------------------------------

async fn login_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Json(login_req): Json<AuthLoginRequest>,
) -> Result<Json<AuthLoginResponse>, (StatusCode, String)> {
    println!(
        "[auth][login] attempt identifier={}",
        login_req.username.trim()
    );
    match auth_service.authenticate(login_req).await {
        Ok(resp) => {
            println!("[auth][login] success");
            Ok(Json(resp))
        }
        Err(err) => {
            println!("[auth][login] failure: {}", err);
            Err(map_auth_error(err))
        }
    }
}

async fn register_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<RegisterResponse>, (StatusCode, String)> {
    let affiliate = payload.affiliate_address.clone();
    let username = payload.username.clone();
    let email = payload.email.clone();
    println!(
        "[auth][register] attempt username={} email={}",
        username.trim(),
        email.trim()
    );
    let response = match auth_service.register_user(payload).await {
        Ok(resp) => {
            println!("[auth][register] success username={}", username.trim());
            resp
        }
        Err(err) => {
            println!(
                "[auth][register] failure username={} error={}",
                username.trim(),
                err
            );
            return Err(map_auth_error(err));
        }
    };

    if let Some(address) = affiliate {
        let _ = affiliate_service.record_attribution(AffiliateRegisterRequest {
            affiliate_address: address,
            username,
            email,
            source: Some("onchain_register".to_string()),
        }).await;
    }

    Ok(Json(response))
}

async fn frontend_log_handler(Json(payload): Json<FrontendLog>) -> Result<StatusCode, StatusCode> {
    let message = payload.message.trim();
    let clipped = if message.len() > 500 {
        format!("{}…", &message[..500])
    } else {
        message.to_string()
    };
    println!(
        "[frontend][{}][{}] {}",
        payload.level.trim(),
        payload.source.trim(),
        clipped
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn affiliate_register_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Json(payload): Json<AffiliateRegisterRequest>,
) -> Result<Json<affiliate::AffiliateAttribution>, (StatusCode, String)> {
    // Validate affiliate address (non-empty, reasonable length)
    let affiliate_address = payload.affiliate_address.trim();
    if affiliate_address.is_empty() || affiliate_address.len() > 128 {
        return Err((StatusCode::BAD_REQUEST, "Invalid affiliate address".to_string()));
    }
    
    // Validate username (alphanumeric, reasonable length)
    let username = payload.username.trim();
    if username.is_empty() || username.len() > 64 {
        return Err((StatusCode::BAD_REQUEST, "Invalid username".to_string()));
    }
    
    // Validate email format (basic check)
    let email = payload.email.trim();
    if email.is_empty() || email.len() > 256 || !is_valid_email(email) {
        return Err((StatusCode::BAD_REQUEST, "Invalid email format".to_string()));
    }
    
    let record = affiliate_service.record_attribution(payload)
        .await
        .map_err(|e| {
            let status = if e.contains("already exists") {
                StatusCode::CONFLICT
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (status, e)
        })?;
    Ok(Json(record))
}

async fn affiliate_link_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Json(payload): Json<AffiliateLinkRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let affiliate_address = payload.affiliate_address.trim();
    let parent_address = payload.parent_affiliate_address.trim();

    if affiliate_address.is_empty()
        || parent_address.is_empty()
        || affiliate_address.len() > 128
        || parent_address.len() > 128
        || affiliate_address == parent_address
    {
        return Err((StatusCode::BAD_REQUEST, "Invalid affiliate link".to_string()));
    }

    affiliate_service
        .record_affiliate_parent(affiliate_address, parent_address)
        .await
        .map_err(|e| {
            let status = if e.to_lowercase().contains("circular")
                || e.to_lowercase().contains("invalid")
                || e.to_lowercase().contains("approved")
            {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (status, e)
        })?;

    Ok(StatusCode::NO_CONTENT)
}

async fn referral_config_handler() -> impl IntoResponse {
    #[derive(Serialize)]
    struct ReferralConfigResponse {
        contract_address: String,
    }

    let contract_address = std::env::var("REFERRAL_CONTRACT_ADDRESS")
        .unwrap_or_else(|_| "0x0000000000000000000000000000000000000000".to_string());

    Json(ReferralConfigResponse { contract_address })
}

fn is_valid_email(email: &str) -> bool {
    let email = email.trim();
    if email.len() > 254 {
        return false;
    }
    let mut parts = email.split('@');
    let local = match parts.next() {
        Some(part) if !part.is_empty() && part.len() <= 64 => part,
        _ => return false,
    };
    let domain = match parts.next() {
        Some(part) if !part.is_empty() => part,
        _ => return false,
    };
    if parts.next().is_some() {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    !email.chars().any(|c| c.is_whitespace())
}

async fn confirm_handler(
    Path(token): Path<String>,
    Extension(auth_service): Extension<Arc<AuthService>>,
) -> Result<Json<ConfirmationResponse>, (StatusCode, String)> {
    auth_service
        .confirm_user(&token)
        .await
        .map(Json)
        .map_err(map_auth_error)
}

async fn current_user_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<CurrentUserResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "".into()))?;
    auth_service
        .get_current_user(&token)
        .await
        .map(Json)
        .map_err(map_auth_error)
}

async fn trial_activate_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Json(payload): Json<TrialActivateRequest>,
) -> Result<Json<TrialActivateResponse>, (StatusCode, String)> {
    auth_service
        .activate_free_trial(payload)
        .await
        .map(Json)
        .map_err(map_auth_error)
}

fn map_auth_error(err: auth::AuthError) -> (StatusCode, String) {
    match err {
        auth::AuthError::InvalidCredentials => (StatusCode::UNAUTHORIZED, "Invalid credentials".into()),
        auth::AuthError::Unconfirmed => (StatusCode::FORBIDDEN, "Please confirm your email before logging in.".into()),
        auth::AuthError::AlreadyExists(msg) => (StatusCode::CONFLICT, msg),
        auth::AuthError::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
        auth::AuthError::Email(msg) => (StatusCode::INTERNAL_SERVER_ERROR, format!("Email error: {msg}")),
        auth::AuthError::Configuration(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
        auth::AuthError::NotFound => (StatusCode::NOT_FOUND, "Not found".into()),
        auth::AuthError::Database(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
    }
}

async fn proxy_get_bots(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    match api_client.get_bots(&token).await {
        Ok(bots) => Ok(Json(serde_json::to_value(bots).unwrap())),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn proxy_create_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(bot_data): Json<api_client::CreateTradingBot>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    match api_client.create_bot(&token, bot_data).await {
        Ok(bot) => Ok(Json(serde_json::to_value(bot).unwrap())),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn proxy_get_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    match api_client.get_bot(&token, id).await {
        Ok(bot) => Ok(Json(serde_json::to_value(bot).unwrap())),
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

async fn proxy_start_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    match api_client.start_bot(&token, id).await {
        Ok(response) => Ok(Json(response)),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn proxy_stop_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    match api_client.stop_bot(&token, id).await {
        Ok(response) => Ok(Json(response)),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn proxy_bot_performance(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    match api_client.get_bot_performance(&token, id).await {
        Ok(performance) => Ok(Json(performance)),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn proxy_trading_history(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    match api_client.get_trading_history(&token, bot_id).await {
        Ok(history) => Ok(Json(history)),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// Indicators
async fn list_indicators() -> Result<Json<Value>, StatusCode> {
    Ok(Json(serde_json::to_value(available_indicators()).unwrap()))
}

// Limit orders
async fn proxy_create_limit_order(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<CreateLimitOrder>,
) -> Result<Json<LimitOrderResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.create_limit_order(&token, payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_limit_orders(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.list_limit_orders(&token).await.map(|data| Json(serde_json::to_value(data).unwrap())).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_limit_order(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(order_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_limit_order(&token, order_id).await.map(|data| Json(serde_json::to_value(data).unwrap())).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_limit_order(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UpdateLimitOrder>,
) -> Result<Json<LimitOrderResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.update_limit_order(&token, order_id, payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_delete_limit_order(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(order_id): Path<Uuid>,
) -> Result<Json<LimitOrderResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.delete_limit_order(&token, order_id).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// DCA strategies
async fn proxy_create_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<CreateDCAStrategy>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.create_dca_strategy(&token, payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.list_dca_strategies(&token).await.map(|data| Json(serde_json::to_value(data).unwrap())).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(strategy_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_dca_strategy(&token, strategy_id).await.map(|data| Json(serde_json::to_value(data).unwrap())).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(strategy_id): Path<Uuid>,
    Json(payload): Json<UpdateDCAStrategy>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.update_dca_strategy(&token, strategy_id, payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_delete_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(strategy_id): Path<Uuid>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.delete_dca_strategy(&token, strategy_id).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Trading
async fn proxy_trading_buy(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/trading/buy", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_trading_sell(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/trading/sell", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Monte Carlo
async fn proxy_monte_carlo_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/monte-carlo", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_monte_carlo_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, &format!("/api/monte-carlo/{}", id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_monte_carlo_list_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, &format!("/api/monte-carlo/bot/{}", bot_id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Brokers
async fn proxy_brokers(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/brokers").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_broker_symbols(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/brokers/symbols").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_broker_market_data(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/brokers/market-data").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_broker_set_leverage(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/brokers/leverage", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_broker_positions(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/brokers/positions").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Portfolio
async fn proxy_portfolio_summary(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/portfolio").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_sync(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/portfolio/sync", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_add_source(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/portfolio/sources", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_holdings(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/portfolio/holdings").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Copy trading
async fn proxy_copy_trading_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/copy-trading", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_list(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/copy-trading").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, &format!("/api/copy-trading/{}", id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_update(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.put_json(&token, &format!("/api/copy-trading/{}", id), &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_delete(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.delete_json(&token, &format!("/api/copy-trading/{}", id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Sniper
async fn proxy_sniper_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/sniper", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_sniper_list(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/sniper").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_sniper_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, &format!("/api/sniper/{}", id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_sniper_update(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.put_json(&token, &format!("/api/sniper/{}", id), &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_sniper_delete(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.delete_json(&token, &format!("/api/sniper/{}", id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Public trading info
async fn proxy_public_tokens(Extension(api_client): Extension<Arc<ApiClient>>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json("/api/public/tokens").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_prices(Extension(api_client): Extension<Arc<ApiClient>>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json("/api/public/prices").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_gas(Extension(api_client): Extension<Arc<ApiClient>>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json("/api/public/gas").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_quote(Extension(api_client): Extension<Arc<ApiClient>>, Json(payload): Json<Value>) -> Result<Json<Value>, StatusCode> {
    let resp = api_client.post_public_json("/api/public/quote", &payload).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    resp.json::<Value>().await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_estimate(Extension(api_client): Extension<Arc<ApiClient>>, Json(payload): Json<Value>) -> Result<Json<Value>, StatusCode> {
    let resp = api_client.post_public_json("/api/public/estimate", &payload).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    resp.json::<Value>().await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Solana public
async fn proxy_solana_quote(Extension(api_client): Extension<Arc<ApiClient>>, Json(payload): Json<Value>) -> Result<Json<Value>, StatusCode> {
    api_client.post_json("", "/api/solana/quote", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_solana_swap(Extension(api_client): Extension<Arc<ApiClient>>, Json(payload): Json<Value>) -> Result<Json<Value>, StatusCode> {
    api_client.post_json("", "/api/solana/swap", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_solana_status(Extension(api_client): Extension<Arc<ApiClient>>, Path(signature): Path<String>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json(&format!("/api/solana/status/{}", signature)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// EVM public
async fn proxy_evm_chains(Extension(api_client): Extension<Arc<ApiClient>>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json("/api/evm/chains").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_quote(Extension(api_client): Extension<Arc<ApiClient>>, Json(payload): Json<Value>) -> Result<Json<Value>, StatusCode> {
    api_client.post_json("", "/api/evm/quote", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_build_tx(Extension(api_client): Extension<Arc<ApiClient>>, Json(payload): Json<Value>) -> Result<Json<Value>, StatusCode> {
    api_client.post_json("", "/api/evm/build-tx", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_swap(Extension(api_client): Extension<Arc<ApiClient>>, Json(payload): Json<Value>) -> Result<Json<Value>, StatusCode> {
    api_client.post_json("", "/api/evm/swap", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_status(Extension(api_client): Extension<Arc<ApiClient>>, Path((chain, tx_hash)): Path<(String, String)>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json(&format!("/api/evm/status/{}/{}", chain, tx_hash)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Authed swap analytics/history
async fn proxy_solana_history(Extension(api_client): Extension<Arc<ApiClient>>, headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/solana/history").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_solana_analytics(Extension(api_client): Extension<Arc<ApiClient>>, headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/solana/analytics").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_history(Extension(api_client): Extension<Arc<ApiClient>>, headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/evm/history").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_analytics(Extension(api_client): Extension<Arc<ApiClient>>, headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/evm/analytics").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Fees/tiers
async fn proxy_public_fees(Extension(api_client): Extension<Arc<ApiClient>>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json("/api/fees").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_tiers(Extension(api_client): Extension<Arc<ApiClient>>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json("/api/tiers").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_tiers_free(Extension(api_client): Extension<Arc<ApiClient>>) -> Result<Json<Value>, StatusCode> {
    api_client.get_public_json("/api/tiers/free").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_tier_usage(Extension(api_client): Extension<Arc<ApiClient>>, headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/tier/usage").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// ------------------------------
// Helpers
// ------------------------------

fn extract_auth_token(headers: &HeaderMap) -> Result<String, StatusCode> {
    let auth_header = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    if let Some(token) = auth_header.strip_prefix("Bearer ") {
        Ok(token.to_string())
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}
