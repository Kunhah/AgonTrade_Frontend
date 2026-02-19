#![allow(dead_code)]
// EpochalQuant Backend Server with API proxy, WebSocket forwarding, and Dioxus frontend serving
use axum::{
    body::Body,
    extract::{ConnectInfo, Json, Path, Query},
    http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode},
    middleware,
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Extension, Router,
};
use axum::http::header::HeaderName;
use axum::middleware::Next;
use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::time::sleep;
use tower_http::{
    compression::CompressionLayer,
    cors::{AllowOrigin, CorsLayer},
    set_header::SetResponseHeaderLayer,
    services::{ServeDir, ServeFile},
};
use tower_governor::{
    governor::GovernorConfigBuilder,
    key_extractor::SmartIpKeyExtractor,
    GovernorLayer,
};
use serde_json::Value;
use uuid::Uuid;
use serde::Serialize;
use serde::Deserialize;
use url::form_urlencoded;
use ethers::middleware::SignerMiddleware;
use ethers::providers::{Http, Middleware, Provider};
use ethers::signers::{LocalWallet, Signer};
use ethers::types::{Address, Bytes, TransactionRequest};
use ethers::utils::id as keccak_id;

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
mod reseller;
mod oauth;
mod crypto_payment;
mod grpc;
mod business_metrics;

use api_client::{ApiClient, CreateLimitOrder, UpdateLimitOrder, CreateDCAStrategy, UpdateDCAStrategy, DCAStrategyResponse, LimitOrderResponse};
use auth::{
    AuthService,
    ConfirmationResponse,
    CurrentUserResponse,
    LoginRequest as AuthLoginRequest,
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
use reseller::{
    ResellerService, ResellerRegisterRequest, ResellerLinkRequest, ResellerLinkResponse,
    ResellerAccount, ResellerCredits, ResellerLink, ResellerSale,
    ResellerPurchaseRequest, ResellerPurchaseQuote, ResellerPricingConfig,
    ResellerPricingConfigUpdateRequest, ResellerPerformanceEntry,
};
use crypto_payment::CryptoPaymentService;
use business_metrics::{BusinessMetricsService, MetricsDelta};
use chrono::Datelike;

const ADMIN_API_PREFIX: &str = "/api/vault-9f3c7b";
const CSRF_HEADER: &str = "X-CSRF-Token";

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

#[derive(Debug, Deserialize)]
struct OrgQuery {
    org_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReportQuery {
    bot_id: String,
    org_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RiskQuery {
    scope_type: String,
    scope_id: String,
    org_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AdminUsersQuery {
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct AdminHotLeadsQuery {
    bucket: Option<String>,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct ResellerSalesQuery {
    limit: Option<usize>,
}

fn build_query(params: &[(&str, String)]) -> String {
    let mut serializer = form_urlencoded::Serializer::new(String::new());
    for (key, value) in params {
        serializer.append_pair(key, value);
    }
    serializer.finish()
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
    let is_production = is_production_environment();
    let allowed_origins_env = std::env::var("ALLOWED_ORIGINS")
        .unwrap_or_else(|_| {
            "http://localhost:3000,http://127.0.0.1:3000,http://localhost:8080,http://127.0.0.1:8080,http://localhost:5000,http://127.0.0.1:5000,http://72.62.107.127:8080,http://72.62.107.127:5000".to_string()
        });

    let mut origin_strs: Vec<&str> = allowed_origins_env
        .split(',')
        .map(|o| o.trim())
        .filter(|o| !o.is_empty())
        .collect();

    if origin_strs.iter().any(|o| *o == "*") && !is_production {
        return CorsLayer::new()
            .allow_origin(AllowOrigin::any())
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                HeaderName::from_static("x-csrf-token"),
            ]);
    }
    if is_production {
        origin_strs.retain(|origin| *origin != "*");
    }

    let origins: Vec<HeaderValue> = origin_strs
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    if origins.is_empty() {
        if is_production {
            CorsLayer::new()
                .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
                .allow_headers([
                    header::AUTHORIZATION,
                    header::CONTENT_TYPE,
                    HeaderName::from_static("x-csrf-token"),
                ])
        } else {
            CorsLayer::permissive()
        }
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                HeaderName::from_static("x-csrf-token"),
            ])
            .allow_credentials(true)
    }
}

fn build_grpc_cors_layer() -> CorsLayer {
    let is_production = is_production_environment();
    let allowed_origins_env = std::env::var("ALLOWED_ORIGINS")
        .unwrap_or_else(|_| {
            "http://localhost:3000,http://127.0.0.1:3000,http://localhost:8080,http://127.0.0.1:8080,http://localhost:5000,http://127.0.0.1:5000,http://72.62.107.127:8080,http://72.62.107.127:5000".to_string()
        });

    let mut origin_strs: Vec<&str> = allowed_origins_env
        .split(',')
        .map(|o| o.trim())
        .filter(|o| !o.is_empty())
        .collect();

    let headers = [
        header::CONTENT_TYPE,
        HeaderName::from_static("x-grpc-web"),
        HeaderName::from_static("x-user-agent"),
        HeaderName::from_static("grpc-timeout"),
        HeaderName::from_static("grpc-encoding"),
        HeaderName::from_static("grpc-accept-encoding"),
        HeaderName::from_static("x-csrf-token"),
        HeaderName::from_static("cookie"),
    ];

    if origin_strs.iter().any(|o| *o == "*") && !is_production {
        return CorsLayer::new()
            .allow_origin(AllowOrigin::any())
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers(headers);
    }
    if is_production {
        origin_strs.retain(|origin| *origin != "*");
    }

    let origins: Vec<HeaderValue> = origin_strs
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    if origins.is_empty() {
        if is_production {
            CorsLayer::new()
                .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
                .allow_headers(headers)
        } else {
            CorsLayer::permissive()
        }
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers(headers)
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
    let crypto_base_url = std::env::var("APP_BASE_URL")
        .or_else(|_| std::env::var("REPLIT_DEV_DOMAIN"))
        .map(|domain| {
            if domain.starts_with("http") {
                domain
            } else {
                format!("https://{}", domain)
            }
        })
        .unwrap_or_else(|_| "http://localhost:5000".to_string());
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
    let business_metrics_service = Arc::new(
        BusinessMetricsService::new_from_env()
            .await
            .expect("Failed to init business metrics service"),
    );
    let crypto_service = Arc::new(
        CryptoPaymentService::new_from_env()
            .await
            .expect("Failed to init crypto payment service"),
    );
    crypto_service
        .set_business_metrics(business_metrics_service.clone())
        .await;
    tokio::spawn(crypto_service.clone().run_confirmation_worker());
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
    let reseller_service = Arc::new(
        ResellerService::new_from_env()
            .await
            .expect("Failed to init Cassandra reseller service"),
    );
    println!("📦 ResellerService initialized with Cassandra database");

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
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create auth rate limit config"),
    );

    // Extra guardrail for account creation to reduce signup abuse.
    let register_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(2)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create register rate limit config"),
    );

    // Rate limiting for affiliate endpoints (1 request per second, burst of 3 to prevent abuse)
    let affiliate_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(3)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create affiliate rate limit config"),
    );
    // Broad user API rate limiting for authenticated and payment operations.
    let user_api_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(10)
            .burst_size(60)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create user API rate limit config"),
    );
    // Rate limiting for reseller endpoints
    let reseller_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(3)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create reseller rate limit config"),
    );

    // Rate limiting for admin endpoints (reduce brute force and abuse)
    let admin_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(2)
            .burst_size(10)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create admin rate limit config"),
    );

    // Rate limiting for public email/newsletter endpoints
    let public_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(5)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create public rate limit config"),
    );

    // Sensitive auth routes with rate limiting
    let auth_routes = Router::new()
        .route("/login", post(login_handler))
        .route("/refresh", post(refresh_handler))
        .route("/logout", post(logout_handler))
        .route(
            "/register",
            post(register_handler).layer(GovernorLayer::new(register_rate_limit)),
        )
        .route("/confirm/{token}", get(confirm_handler))
        .route("/google", get(google_auth_handler))
        .route("/google/callback", get(google_callback_handler))
        .route("/x", get(x_auth_handler))
        .route("/x/callback", get(x_callback_handler))
        .layer(GovernorLayer::new(auth_rate_limit));

    // Affiliate routes with rate limiting
    let affiliate_routes = Router::new()
        .route("/register", post(affiliate_register_handler))
        .route("/register-onchain", post(affiliate_register_onchain_handler))
        .layer(GovernorLayer::new(affiliate_rate_limit));

    // Reseller routes with rate limiting
    let reseller_routes = Router::new()
        .route("/register", post(reseller_register_handler))
        .route("/me", get(reseller_me_handler))
        .route("/purchase/quote", post(reseller_purchase_quote_handler))
        .route("/purchase/checkout", post(reseller_purchase_checkout_handler))
        .route("/link", post(reseller_link_handler))
        .route("/sales", get(reseller_sales_handler))
        .route("/decode", get(reseller_decode_handler))
        .layer(GovernorLayer::new(reseller_rate_limit));

    let newsletter_routes = Router::new()
        .route("/subscribe", post(email_service::subscribe_newsletter))
        .route("/unsubscribe", post(email_service::unsubscribe_newsletter))
        .layer(GovernorLayer::new(public_rate_limit.clone()));

    let freebies_routes = Router::new()
        .route("/send", post(email_service::send_freebies_email))
        .layer(GovernorLayer::new(public_rate_limit));

    let admin_routes = Router::new()
        .route("/status", get(admin_status))
        .route("/blog/posts", get(blog::list_admin_posts))
        .route("/blog/posts", post(blog::create_admin_post))
        .route("/blog/posts/{slug}", put(blog::update_admin_post))
        .route("/blog/posts/{slug}", delete(blog::delete_admin_post))
        .route("/newsletter/subscribers", get(email_service::list_newsletter_subscribers))
        .route("/email/campaigns", post(email_service::send_campaign))
        .route("/email/campaigns", get(email_service::list_campaigns))
        .route("/coupons", get(stripe_payment::list_coupons))
        .route("/coupons", post(stripe_payment::create_coupon))
        .route("/coupons/{code}", put(stripe_payment::update_coupon))
        .route("/coupons/{code}", delete(stripe_payment::delete_coupon))
        .route("/business-metrics", get(business_metrics::list_business_metrics))
        .route("/business-metrics", post(business_metrics::upsert_business_metric))
        .route("/business-metrics/{month}", get(business_metrics::get_business_metric))
        .route("/business-metrics/{month}", delete(business_metrics::delete_business_metric))
        .route("/users", get(admin_list_users_handler))
        .route("/users/{id}", get(admin_get_user_handler))
        .route("/users/{id}", put(admin_update_user_handler))
        .route("/users/{id}/bots", get(admin_list_user_bots_handler))
        .route("/users/{id}/bots", post(admin_create_user_bot_handler))
        .route("/users/{user_id}/bots/{bot_id}", delete(admin_delete_user_bot_handler))
        .route(
            "/security/self/reset-login-device",
            post(admin_reset_own_login_device_handler),
        )
        .route("/security/admin-login-approvals", get(admin_list_login_approvals_handler))
        .route(
            "/security/admin-login-approvals/{request_id}/approve",
            post(admin_approve_login_approval_handler),
        )
        .route("/leads/hot", get(admin_hot_leads_handler))
        .route("/resellers/approve", post(reseller_admin_approve_handler))
        .route("/resellers/credits", post(reseller_admin_credits_handler))
        .route("/resellers/performance", get(reseller_admin_performance_handler))
        .route("/resellers/sales", get(reseller_admin_sales_handler))
        .route("/resellers/pricing-config", get(reseller_admin_pricing_get_handler))
        .route("/resellers/pricing-config", put(reseller_admin_pricing_put_handler))
        .route("/affiliate/link", post(affiliate_link_handler))
        .layer(GovernorLayer::new(admin_rate_limit))
        .layer(middleware::from_fn(admin_auth_middleware));

    // Create router
    let app = Router::new()
        // Rate-limited auth routes
        .nest("/api/auth", auth_routes)
        .route("/api/users/me", get(current_user_handler))
        .route("/api/trial/activate", post(trial_activate_handler))
        .route("/api/bots", get(proxy_get_bots))
        .route("/api/bots", post(proxy_create_bot))
        .route("/api/bots/{id}", get(proxy_get_bot))
        .route("/api/bots/{id}", put(proxy_update_bot))
        .route("/api/bots/{id}", delete(proxy_delete_bot))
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
        // Backtests
        .route("/api/backtests", post(proxy_backtest_create))
        .route("/api/backtests/{id}", get(proxy_backtest_get))
        .route("/api/backtests/bot/{bot_id}", get(proxy_backtest_list_bot))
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
        // Credentials
        .route("/api/credentials", get(proxy_list_credentials))
        .route("/api/credentials", post(proxy_create_credential))
        .route("/api/credentials/{id}/rotate", post(proxy_rotate_credential))
        .route("/api/credentials/{id}", delete(proxy_revoke_credential))
        // Risk
        .route("/api/risk/limits", get(proxy_get_risk_limits))
        .route("/api/risk/limits", post(proxy_upsert_risk_limits))
        // Reports
        .route("/api/reports/trades", get(proxy_report_trades))
        .route("/api/reports/trades.csv", get(proxy_report_trades_csv))
        // Audit
        .route("/api/audit/events", get(proxy_audit_events))
        .route("/api/orders/{order_id}/lifecycle", get(proxy_order_lifecycle))
        // Orgs
        .route("/api/orgs", post(proxy_create_org))
        .route("/api/orgs", get(proxy_list_orgs))
        .route("/api/orgs/{org_id}/members", get(proxy_list_org_members))
        .route("/api/orgs/{org_id}/members", post(proxy_add_org_member))
        .route("/api/orgs/{org_id}/members/{member_id}", put(proxy_update_org_member))
        .route("/api/orgs/{org_id}/members/{member_id}", delete(proxy_remove_org_member))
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
        // Productized APIs (catalog + sales controls + dual auth runtime routes)
        .route("/api/products/catalog", get(proxy_products_catalog))
        .route("/api/products/keys", post(proxy_products_create_key))
        .route("/api/products/credits", get(proxy_products_get_credits))
        .route("/api/products/credits/purchase", post(proxy_products_purchase_credits))
        .route("/api/products/dex/evm/quote", post(proxy_products_dex_evm_quote))
        .route("/api/products/dex/solana/quote", post(proxy_products_dex_solana_quote))
        .route("/api/products/portfolio/summary", get(proxy_products_portfolio_summary))
        .route("/api/products/portfolio/sync", post(proxy_products_portfolio_sync))
        .route("/api/products/research/monte-carlo", post(proxy_products_research_monte_carlo))
        .route("/api/products/research/monte-carlo/{id}", get(proxy_products_research_monte_carlo_get))
        .route("/api/products/research/monte-carlo/bot/{bot_id}", get(proxy_products_research_monte_carlo_list_bot))
        .route("/api/products/research/backtests", post(proxy_products_research_backtests))
        .route("/api/products/research/backtests/{id}", get(proxy_products_research_backtests_get))
        .route("/api/products/research/backtests/bot/{bot_id}", get(proxy_products_research_backtests_list_bot))
        .route("/api/payment/create", post(stripe_payment::create_payment))
        .route("/api/payment/create-checkout", post(stripe_payment::create_checkout_session))
        .route("/api/payment/create-crypto", post(stripe_payment::create_crypto_invoice))
        .route("/api/payment/crypto/submit", post(crypto_payment::submit_crypto_tx))
        .route("/api/payment/crypto/status/:invoice_id", get(crypto_payment::crypto_status))
        .route("/api/payment/webhook", post(stripe_payment::handle_webhook))
        .route("/payment/success", get(stripe_payment::payment_success))
        .route("/payment/cancel", get(stripe_payment::payment_cancel))
        .route("/api/blog/posts", get(blog::list_public_posts))
        .nest("/api/email", Router::new()
            .route("/abandoned-cart", post(email_service::send_abandoned_cart))
            .layer(GovernorLayer::new(
                GovernorConfigBuilder::default()
                    .per_second(1)
                    .burst_size(5)
                    .key_extractor(SmartIpKeyExtractor)
                    .use_headers()
                    .finish()
                    .expect("Failed to create email rate limit config"),
            )))
        .route("/api/log", post(frontend_log_handler))
        .nest(ADMIN_API_PREFIX, admin_routes)
        .nest("/api/newsletter", newsletter_routes)
        .nest("/api/freebies", freebies_routes)
        .nest("/api/affiliate", affiliate_routes)
        .nest("/api/reseller", reseller_routes)
        .route("/api/config/referral", get(referral_config_handler))
        // WebSocket proxy
        .route("/ws/{bot_id}", get(websocket_handler))
        .layer(GovernorLayer::new(user_api_rate_limit))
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
        .layer(Extension(crypto_service))
        .layer(Extension(crypto_base_url))
        .layer(Extension(blog_service))
        .layer(Extension(coupon_service))
        .layer(Extension(email_service))
        .layer(Extension(affiliate_service))
        .layer(Extension(reseller_service))
        .layer(Extension(business_metrics_service))
        .layer(cors)
        .layer(middleware::from_fn(csrf_middleware))
        .layer(CompressionLayer::new());

    let grpc_addr = std::env::var("FRONTEND_GRPC_ADDR").unwrap_or_else(|_| "0.0.0.0:5002".to_string());
    let grpc_base_url = std::env::var("GRPC_PROXY_BASE_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:5000".to_string());
    let grpc_cors = build_grpc_cors_layer();

    tokio::spawn(async move {
        let addr = grpc_addr
            .parse()
            .expect("Invalid FRONTEND_GRPC_ADDR");
        let service = grpc::grpc_service(grpc_base_url);
        let service = tonic_web::enable(service);

        if let Err(err) = tonic::transport::Server::builder()
            .accept_http1(true)
            .layer(grpc_cors)
            .add_service(service)
            .serve(addr)
            .await
        {
            eprintln!("gRPC server error: {err}");
        }
    });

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
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(login_req): Json<AuthLoginRequest>,
) -> Result<Response, (StatusCode, String)> {
    println!(
        "[auth][login] attempt identifier={}",
        login_req.username.trim()
    );
    let client_ip = Some(resolve_client_ip(&headers, addr).to_string());

    match auth_service.authenticate(login_req, client_ip).await {
        Ok(resp) => {
            println!("[auth][login] success");
            let mut headers = HeaderMap::new();
            let access_max_age = resp.expires_in;
            let refresh_max_age = 60 * 60 * 24 * 30;
            let csrf_token = Uuid::new_v4().to_string();
            headers.insert(
                header::SET_COOKIE,
                auth_cookie("access_token", &resp.access_token, access_max_age),
            );
            headers.append(
                header::SET_COOKIE,
                auth_cookie("refresh_token", &resp.refresh_token, refresh_max_age),
            );
            headers.append(
                header::SET_COOKIE,
                csrf_cookie(&csrf_token, access_max_age),
            );
            if let Ok((public_token, public_max_age)) =
                auth::generate_public_token(resp.user_id, &resp.username, resp.tier)
            {
                headers.append(
                    header::SET_COOKIE,
                    public_cookie("access_token_public", &public_token, public_max_age),
                );
            }
            Ok((headers, Json(resp)).into_response())
        }
        Err(err) => {
            auth_failure_delay().await;
            println!("[auth][login] failure: {}", err);
            Err(map_auth_error_public(err))
        }
    }
}

async fn refresh_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let refresh_token = cookie_value(&headers, "refresh_token")
        .ok_or((StatusCode::UNAUTHORIZED, "Missing refresh token".into()))?;
    match auth_service.refresh_session(&refresh_token).await {
        Ok(resp) => {
            let mut headers = HeaderMap::new();
            let access_max_age = resp.expires_in;
            let refresh_max_age = 60 * 60 * 24 * 30;
            let csrf_token = Uuid::new_v4().to_string();
            headers.insert(
                header::SET_COOKIE,
                auth_cookie("access_token", &resp.access_token, access_max_age),
            );
            headers.append(
                header::SET_COOKIE,
                auth_cookie("refresh_token", &resp.refresh_token, refresh_max_age),
            );
            headers.append(
                header::SET_COOKIE,
                csrf_cookie(&csrf_token, access_max_age),
            );
            if let Ok((public_token, public_max_age)) =
                auth::generate_public_token(resp.user_id, &resp.username, resp.tier)
            {
                headers.append(
                    header::SET_COOKIE,
                    public_cookie("access_token_public", &public_token, public_max_age),
                );
            }
            Ok((headers, Json(resp)).into_response())
        }
        Err(err) => Err(map_auth_error_public(err)),
    }
}

async fn logout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let refresh_token = cookie_value(&headers, "refresh_token");
    if let Err(err) = auth_service.logout_session(refresh_token.as_deref()).await {
        eprintln!("[auth][logout] failed to revoke refresh session: {err}");
    }

    let mut response = Response::builder()
        .status(StatusCode::NO_CONTENT)
        .body(Body::empty())
        .unwrap();
    let headers = response.headers_mut();
    headers.append(header::SET_COOKIE, clear_cookie("access_token", true));
    headers.append(header::SET_COOKIE, clear_cookie("refresh_token", true));
    headers.append(header::SET_COOKIE, clear_cookie("access_token_public", false));
    headers.append(header::SET_COOKIE, clear_cookie("csrf_token", false));
    response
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
        Err(auth::AuthError::AlreadyExists(_)) => {
            auth_failure_delay().await;
            println!(
                "[auth][register] existing account username={} email={}",
                username.trim(),
                email.trim()
            );
            RegisterResponse {
                success: true,
                message: "If the account can be created, you will receive a confirmation email.".into(),
                user_id: None,
            }
        }
        Err(err) => {
            println!(
                "[auth][register] failure username={} error={}",
                username.trim(),
                err
            );
            auth_failure_delay().await;
            return Err(map_auth_error_public(err));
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
    Extension(auth_service): Extension<Arc<AuthService>>,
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
    if auth_service
        .user_has_active_subscription_by_email(email)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Unable to verify subscription status".to_string()))?
    {
        return Err((StatusCode::CONFLICT, "User already has an active subscription".to_string()));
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

#[derive(Deserialize)]
struct AffiliateOnchainRegisterRequest {
    wallet_address: String,
}

#[derive(Serialize)]
struct AffiliateOnchainRegisterResponse {
    submitted: bool,
    tx_hash: Option<String>,
    skipped_reason: Option<String>,
}

#[derive(Debug, Clone)]
struct ReferralOwnerConfig {
    contract_address: Address,
    rpc_http: String,
    chain_id: Option<u64>,
    owner_private_key: String,
}

async fn affiliate_register_onchain_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<AffiliateOnchainRegisterRequest>,
) -> Result<Json<AffiliateOnchainRegisterResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;

    let referral_address = parse_eth_address(payload.wallet_address.trim(), "wallet_address")?;

    let attribution = affiliate_service.find_affiliate_for_email(&identity.email).await;
    let Some(attribution) = attribution else {
        return Ok(Json(AffiliateOnchainRegisterResponse {
            submitted: false,
            tx_hash: None,
            skipped_reason: Some("no_registered_affiliate".to_string()),
        }));
    };

    let referrer_address =
        parse_eth_address(attribution.affiliate_address.trim(), "affiliate_address")?;
    let cfg = load_referral_owner_config().map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let tx_hash = submit_register_referral_owner_tx(&cfg, referral_address, referrer_address)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;

    Ok(Json(AffiliateOnchainRegisterResponse {
        submitted: true,
        tx_hash: Some(tx_hash),
        skipped_reason: None,
    }))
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

#[derive(Serialize)]
struct ResellerMeResponse {
    account: Option<ResellerAccount>,
    credits: Option<ResellerCredits>,
    link: Option<ResellerLink>,
    stats: Option<ResellerPublicStats>,
}

#[derive(Serialize)]
struct ResellerPurchaseCheckoutResponse {
    session_id: String,
    url: String,
}

#[derive(Serialize)]
struct ResellerPublicStats {
    total_sales_count: i64,
    initial_sales_count: i64,
    renewal_sales_count: i64,
    total_conversions: i64,
    total_sold_cents: i64,
    total_payout_cents: i64,
    total_licenses_purchased: i32,
    total_license_purchase_cents: i64,
}

#[derive(Deserialize)]
struct ResellerLeaderboardQuery {
    sort_by: Option<String>,
    sort_order: Option<String>,
    limit: Option<usize>,
}

async fn reseller_register_handler(
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Json(payload): Json<ResellerRegisterRequest>,
) -> Result<Json<ResellerAccount>, (StatusCode, String)> {
    let reseller_id = payload.reseller_id.trim();
    if reseller_id.is_empty() || reseller_id.len() > 64 {
        return Err((StatusCode::BAD_REQUEST, "Invalid reseller id".to_string()));
    }
    let username = payload.username.trim();
    if username.is_empty() || username.len() > 64 {
        return Err((StatusCode::BAD_REQUEST, "Invalid username".to_string()));
    }
    let email = payload.email.trim();
    if email.is_empty() || email.len() > 256 || !is_valid_email(email) {
        return Err((StatusCode::BAD_REQUEST, "Invalid email format".to_string()));
    }
    let record = reseller_service
        .register_reseller(payload)
        .await
        .map_err(|e| {
            let status = if e.to_lowercase().contains("exists") {
                StatusCode::CONFLICT
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (status, e)
        })?;
    Ok(Json(record))
}

async fn reseller_me_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
) -> Result<Json<ResellerMeResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let account = reseller_service.get_reseller_by_email(&identity.email).await;
    let (credits, link) = if let Some(ref account) = account {
        let credits = reseller_service.get_credits(&account.reseller_id).await;
        let link = reseller_service.get_link(&account.reseller_id).await;
        (credits, link)
    } else {
        (None, None)
    };
    let stats = if let Some(ref account) = account {
        reseller_service.get_stats(&account.reseller_id).await.map(|stats| ResellerPublicStats {
            total_sales_count: stats.total_sales_count,
            initial_sales_count: stats.initial_sales_count,
            renewal_sales_count: stats.renewal_sales_count,
            total_conversions: stats.total_conversions,
            total_sold_cents: stats.total_sold_cents,
            total_payout_cents: stats.total_payout_cents,
            total_licenses_purchased: stats.total_licenses_purchased,
            total_license_purchase_cents: stats.total_license_purchase_cents,
        })
    } else {
        None
    };
    Ok(Json(ResellerMeResponse {
        account,
        credits,
        link,
        stats,
    }))
}

async fn reseller_purchase_quote_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
    Json(payload): Json<ResellerPurchaseRequest>,
) -> Result<Json<ResellerPurchaseQuote>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let _account = reseller_service
        .get_reseller_by_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;
    let quote = reseller_service
        .quote_purchase(payload.quantity)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(Json(quote))
}

async fn reseller_purchase_checkout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    headers: HeaderMap,
    Json(payload): Json<ResellerPurchaseRequest>,
) -> Result<Json<ResellerPurchaseCheckoutResponse>, (StatusCode, String)> {
    let stripe_service = stripe_service
        .ok_or((StatusCode::SERVICE_UNAVAILABLE, "Stripe not configured".to_string()))?;
    let token = extract_auth_token(&headers).map_err(|code| (code, "".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let account = reseller_service
        .get_reseller_by_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;
    let purchase = reseller_service
        .quote_purchase(payload.quantity)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let (session_id, url) = stripe_payment::create_reseller_bulk_checkout_session(
        stripe_service.as_ref(),
        &account.reseller_id,
        &purchase,
    )
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Failed to create checkout session".to_string()))?;
    reseller_service
        .create_pending_purchase_session(&session_id, &account.reseller_id, &purchase)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(ResellerPurchaseCheckoutResponse { session_id, url }))
}

async fn reseller_link_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
    Json(payload): Json<ResellerLinkRequest>,
) -> Result<Json<ResellerLinkResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let account = reseller_service
        .get_reseller_by_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;

    let base_url = std::env::var("APP_BASE_URL")
        .or_else(|_| std::env::var("REPLIT_DEV_DOMAIN"))
        .map(|domain| {
            if domain.starts_with("http") {
                domain
            } else {
                format!("https://{}", domain)
            }
        })
        .unwrap_or_else(|_| "http://localhost:5000".to_string());

    let response = reseller_service
        .create_link(&account.reseller_id, payload, &base_url)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(Json(response))
}

async fn reseller_sales_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
) -> Result<Json<Vec<ResellerSale>>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let account = reseller_service
        .get_reseller_by_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;
    let sales = reseller_service.list_sales(&account.reseller_id).await;
    Ok(Json(sales))
}

async fn reseller_admin_performance_handler(
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Query(query): Query<ResellerLeaderboardQuery>,
) -> Result<Json<Vec<ResellerPerformanceEntry>>, (StatusCode, String)> {
    let limit = query.limit.unwrap_or(10).clamp(1, 100);
    let sort_by = query.sort_by.as_deref().unwrap_or("score");
    let sort_order = query.sort_order.as_deref().unwrap_or("desc");
    let performance = reseller_service
        .list_reseller_performance(sort_by, sort_order, limit)
        .await
        ;
    Ok(Json(performance))
}

async fn reseller_admin_sales_handler(
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Query(query): Query<ResellerSalesQuery>,
) -> Result<Json<Vec<ResellerSale>>, (StatusCode, String)> {
    let limit = query.limit.unwrap_or(200).clamp(1, 1000);
    let sales = reseller_service.list_all_sales(limit).await;
    Ok(Json(sales))
}

async fn reseller_admin_pricing_get_handler(
    Extension(reseller_service): Extension<Arc<ResellerService>>,
) -> Result<Json<ResellerPricingConfig>, (StatusCode, String)> {
    let config = reseller_service.get_pricing_config().await;
    Ok(Json(config))
}

async fn reseller_admin_pricing_put_handler(
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Json(payload): Json<ResellerPricingConfigUpdateRequest>,
) -> Result<Json<ResellerPricingConfig>, (StatusCode, String)> {
    let updated = reseller_service
        .update_pricing_config(payload)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(Json(updated))
}

#[derive(Deserialize)]
struct ResellerDecodeQuery {
    token: String,
}

#[derive(Serialize)]
struct ResellerDecodeResponse {
    reseller_id: String,
    link_id: String,
    price_cents: i64,
    tier: String,
    billing_period: String,
    max_uses: i32,
}

async fn reseller_decode_handler(
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Query(query): Query<ResellerDecodeQuery>,
) -> Result<Json<ResellerDecodeResponse>, (StatusCode, String)> {
    let claims = reseller_service
        .validate_link_token(&query.token)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(Json(ResellerDecodeResponse {
        reseller_id: claims.sub,
        link_id: claims.link_id,
        price_cents: claims.price_cents,
        tier: claims.tier,
        billing_period: claims.billing_period,
        max_uses: claims.max_uses,
    }))
}

#[derive(Deserialize)]
struct ResellerAdminApproveRequest {
    reseller_id: String,
    approved: bool,
    notes: Option<String>,
}

async fn reseller_admin_approve_handler(
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Json(payload): Json<ResellerAdminApproveRequest>,
) -> Result<StatusCode, StatusCode> {
    reseller_service
        .set_approved(&payload.reseller_id, payload.approved, payload.notes)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ResellerAdminCreditsRequest {
    reseller_id: String,
    available_licenses: i32,
}

async fn reseller_admin_credits_handler(
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Json(payload): Json<ResellerAdminCreditsRequest>,
) -> Result<StatusCode, StatusCode> {
    reseller_service
        .set_credits(&payload.reseller_id, payload.available_licenses)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn referral_config_handler() -> impl IntoResponse {
    #[derive(Serialize)]
    struct ReferralConfigResponse {
        contract_address: String,
        allowance_spender_address: Option<String>,
        allowance_token_address: Option<String>,
    }

    let (yaml_contract, yaml_spender, yaml_token) = load_referral_config_from_yaml();

    let contract_address = yaml_contract.unwrap_or_else(|| {
        std::env::var("REFERRAL_CONTRACT_ADDRESS")
            .unwrap_or_else(|_| "0x0000000000000000000000000000000000000000".to_string())
    });
    let allowance_spender_address = yaml_spender.or_else(|| std::env::var("ALLOWANCE_SPENDER_ADDRESS")
        .ok()
        .or_else(|| std::env::var("TRADING_CONTRACT_ADDRESS").ok())
        .and_then(|value| {
            let trimmed = value.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("0x0000000000000000000000000000000000000000")
            {
                None
            } else {
                Some(trimmed.to_string())
            }
        }));
    let allowance_token_address = yaml_token.or_else(|| std::env::var("ALLOWANCE_TOKEN_ADDRESS")
        .ok()
        .and_then(|value| {
            let trimmed = value.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("0x0000000000000000000000000000000000000000")
            {
                None
            } else {
                Some(trimmed.to_string())
            }
        }));

    Json(ReferralConfigResponse {
        contract_address,
        allowance_spender_address,
        allowance_token_address,
    })
}

fn load_referral_config_from_yaml() -> (Option<String>, Option<String>, Option<String>) {
    let path = std::env::var("CRYPTO_GATEWAY_CONFIG_PATH")
        .unwrap_or_else(|_| format!("{}/config/crypto_gateway.yml", env!("CARGO_MANIFEST_DIR")));
    let raw = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(_) => return (None, None, None),
    };
    let yaml: serde_yaml::Value = match serde_yaml::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return (None, None, None),
    };

    // Expected structure:
    // referral:
    //   contract_address: "0x..."
    //   allowance_spender_address: "0x..."
    //   allowance_token_address: "0x..."
    let root = match yaml.get("referral") {
        Some(v) => v,
        None => return (None, None, None),
    };

    let contract = yaml_text(root, "contract_address");
    let spender = yaml_text(root, "allowance_spender_address");
    let token = yaml_text(root, "allowance_token_address");
    (contract, spender, token)
}

fn load_referral_owner_config() -> Result<ReferralOwnerConfig, String> {
    let path = std::env::var("CRYPTO_GATEWAY_CONFIG_PATH")
        .unwrap_or_else(|_| format!("{}/config/crypto_gateway.yml", env!("CARGO_MANIFEST_DIR")));
    let raw = std::fs::read_to_string(path).unwrap_or_default();
    let yaml: serde_yaml::Value = serde_yaml::from_str(&raw).unwrap_or(serde_yaml::Value::Null);

    let root = yaml.get("referral");
    let configured_chain = root
        .and_then(|v| yaml_text(v, "chain"))
        .or_else(|| std::env::var("REFERRAL_CHAIN").ok());

    let contract_address = root
        .and_then(|v| yaml_text(v, "contract_address"))
        .or_else(|| std::env::var("REFERRAL_CONTRACT_ADDRESS").ok())
        .ok_or_else(|| "Missing referral contract address".to_string())?;
    let contract_address = contract_address
        .parse::<Address>()
        .map_err(|_| "Invalid referral contract address".to_string())?;

    let rpc_http = root
        .and_then(|v| yaml_text(v, "rpc_http"))
        .or_else(|| std::env::var("REFERRAL_RPC_HTTP").ok())
        .or_else(|| {
            configured_chain
                .as_deref()
                .and_then(|chain| yaml_chain_http_rpc(&yaml, chain))
        })
        .ok_or_else(|| "Missing referral RPC HTTP endpoint".to_string())?;

    let chain_id = root
        .and_then(|v| yaml_u64(v, "chain_id"))
        .or_else(|| {
            std::env::var("REFERRAL_CHAIN_ID")
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok())
        })
        .or_else(|| {
            configured_chain
                .as_deref()
                .and_then(|chain| yaml_chain_id(&yaml, chain))
        });

    let owner_private_key = root
        .and_then(|v| yaml_text(v, "owner_private_key"))
        .or_else(|| std::env::var("REFERRAL_OWNER_PRIVATE_KEY").ok())
        .ok_or_else(|| "Missing referral owner private key".to_string())?;

    Ok(ReferralOwnerConfig {
        contract_address,
        rpc_http,
        chain_id,
        owner_private_key,
    })
}

fn yaml_u64(root: &serde_yaml::Value, key: &str) -> Option<u64> {
    root.get(key)
        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse::<u64>().ok()))
}

fn yaml_chain_http_rpc(yaml: &serde_yaml::Value, chain: &str) -> Option<String> {
    yaml.get("chains")?
        .get(chain)?
        .get("rpc")?
        .get("http")?
        .as_sequence()?
        .iter()
        .find_map(|v| {
            let value = v.as_str()?.trim();
            if value.is_empty() {
                None
            } else {
                Some(value.to_string())
            }
        })
}

fn yaml_chain_id(yaml: &serde_yaml::Value, chain: &str) -> Option<u64> {
    yaml.get("chains")
        .and_then(|v| v.get(chain))
        .and_then(|v| yaml_u64(v, "chain_id"))
}

fn parse_eth_address(raw: &str, field_name: &str) -> Result<Address, (StatusCode, String)> {
    raw.parse::<Address>()
        .map_err(|_| (StatusCode::BAD_REQUEST, format!("Invalid {field_name}")))
}

async fn submit_register_referral_owner_tx(
    cfg: &ReferralOwnerConfig,
    referral: Address,
    referrer: Address,
) -> Result<String, String> {
    let provider = Provider::<Http>::try_from(cfg.rpc_http.as_str())
        .map_err(|e| format!("Invalid referral RPC HTTP endpoint: {e}"))?;
    let chain_id = match cfg.chain_id {
        Some(id) => id,
        None => provider
            .get_chainid()
            .await
            .map_err(|e| format!("Failed to fetch chain id: {e}"))?
            .as_u64(),
    };

    let wallet = cfg
        .owner_private_key
        .parse::<LocalWallet>()
        .map_err(|e| format!("Invalid referral owner private key: {e}"))?
        .with_chain_id(chain_id);
    let client = SignerMiddleware::new(provider, wallet);

    let data = encode_register_referral_calldata(referral, referrer);
    let tx = TransactionRequest::new()
        .to(cfg.contract_address)
        .data(Bytes::from(data));

    let pending = client
        .send_transaction(tx, None)
        .await
        .map_err(|e| format!("Failed to submit referral transaction: {e}"))?;
    let receipt = pending
        .await
        .map_err(|e| format!("Failed waiting for referral receipt: {e}"))?
        .ok_or_else(|| "Referral transaction dropped before confirmation".to_string())?;

    Ok(format!("{:#x}", receipt.transaction_hash))
}

fn encode_register_referral_calldata(referral: Address, referrer: Address) -> Vec<u8> {
    let selector = &keccak_id("registerReferral(address,address)")[..4];
    let mut data = Vec::with_capacity(4 + 32 + 32);
    data.extend_from_slice(selector);

    let mut referral_padded = [0u8; 32];
    referral_padded[12..].copy_from_slice(referral.as_bytes());
    data.extend_from_slice(&referral_padded);

    let mut referrer_padded = [0u8; 32];
    referrer_padded[12..].copy_from_slice(referrer.as_bytes());
    data.extend_from_slice(&referrer_padded);

    data
}

fn yaml_text(root: &serde_yaml::Value, key: &str) -> Option<String> {
    let value = root.get(key)?.as_str()?.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("0x0000000000000000000000000000000000000000") {
        return None;
    }
    Some(value.to_string())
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
    match auth_service.confirm_user(&token).await {
        Ok(resp) => Ok(Json(resp)),
        Err(err) => {
            auth_failure_delay().await;
            println!("[auth][confirm] failure: {}", err);
            Ok(Json(ConfirmationResponse {
                success: true,
                message: "If the token is valid, your account has been confirmed.".into(),
            }))
        }
    }
}

async fn current_user_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<CurrentUserResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "".into()))?;
    match auth_service.get_current_user(&token).await {
        Ok(resp) => Ok(Json(resp)),
        Err(err) => {
            auth_failure_delay().await;
            Err(map_auth_error_public(err))
        }
    }
}

async fn trial_activate_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(business_metrics): Extension<Arc<BusinessMetricsService>>,
    Json(payload): Json<TrialActivateRequest>,
) -> Result<Json<TrialActivateResponse>, (StatusCode, String)> {
    let email = payload.email.clone();
    match auth_service.activate_free_trial(payload).await {
        Ok(resp) => {
            let now = chrono::Utc::now();
            let month = format!("{:04}-{:02}", now.year(), now.month());
            let mut delta = MetricsDelta::default();
            delta.trials_started = 1;
            let event_id = format!("trial_started:{}", email.trim().to_lowercase());
            let _ = business_metrics.apply_delta(&event_id, &month, delta).await;
            Ok(Json(resp))
        }
        Err(err) => {
            auth_failure_delay().await;
            Err(map_auth_error_public(err))
        }
    }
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
        auth::AuthError::TwoFactorRequired => (
            StatusCode::UNAUTHORIZED,
            "Two-factor authentication required. Check your email for the verification code.".into(),
        ),
        auth::AuthError::TwoFactorInvalid => (
            StatusCode::UNAUTHORIZED,
            "Invalid two-factor authentication code.".into(),
        ),
        auth::AuthError::AdminApprovalRequired => (
            StatusCode::FORBIDDEN,
            "Admin login blocked: both IP and machine fingerprint changed. Another admin must approve this login.".into(),
        ),
    }
}

fn map_auth_error_public(err: auth::AuthError) -> (StatusCode, String) {
    match err {
        auth::AuthError::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
        auth::AuthError::TwoFactorRequired => (
            StatusCode::UNAUTHORIZED,
            "Two-factor authentication required. Check your email for the verification code.".into(),
        ),
        auth::AuthError::TwoFactorInvalid => (
            StatusCode::UNAUTHORIZED,
            "Invalid two-factor authentication code.".into(),
        ),
        auth::AuthError::AdminApprovalRequired => (
            StatusCode::FORBIDDEN,
            "Admin login blocked: both IP and machine fingerprint changed. Another admin must approve this login.".into(),
        ),
        auth::AuthError::Email(_) | auth::AuthError::Configuration(_) | auth::AuthError::Database(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "Authentication failed".into())
        }
        _ => (StatusCode::UNAUTHORIZED, "Authentication failed".into()),
    }
}

async fn auth_failure_delay() {
    sleep(Duration::from_millis(350)).await;
}

async fn admin_auth_middleware(
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    let auth_service = request
        .extensions()
        .get::<Arc<AuthService>>()
        .cloned()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let token = extract_auth_token(request.headers())?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    if !identity.is_admin {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(next.run(request).await)
}

async fn admin_status() -> Result<StatusCode, StatusCode> {
    Ok(StatusCode::NO_CONTENT)
}

async fn admin_list_users_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<AdminUsersQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let path = if let Some(limit) = query.limit {
        format!("/api/admin/users?limit={}", limit.clamp(1, 500))
    } else {
        "/api/admin/users".to_string()
    };
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_get_user_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/admin/users/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_update_user_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let sanitized = sanitize_admin_user_update_payload(payload)?;
    api_client
        .put_json(&token, &format!("/api/admin/users/{}", id), &sanitized)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn sanitize_admin_user_update_payload(payload: Value) -> Result<Value, StatusCode> {
    let object = payload.as_object().ok_or(StatusCode::BAD_REQUEST)?;
    let mut sanitized = serde_json::Map::new();
    for key in ["tier", "is_active", "email_verified", "two_factor_enabled"] {
        if let Some(value) = object.get(key) {
            sanitized.insert(key.to_string(), value.clone());
        }
    }
    if sanitized.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Value::Object(sanitized))
}

async fn admin_list_user_bots_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/bots?user_id={}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_create_user_bot_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(mut payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("target_user_id".to_string(), Value::String(id.to_string()));
    } else {
        return Err(StatusCode::BAD_REQUEST);
    }
    api_client
        .post_json(&token, "/api/bots", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_delete_user_bot_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((_user_id, bot_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/bots/{}", bot_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_hot_leads_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<AdminHotLeadsQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let bucket = query.bucket.unwrap_or_else(|| "hot".to_string());
    let limit = query.limit.unwrap_or(100).clamp(1, 200);
    let path = format!(
        "/api/leads/top?bucket={}&limit={}&include_email_only=false",
        bucket, limit
    );
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_list_login_approvals_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
) -> Result<Json<Value>, StatusCode> {
    match auth_service.list_pending_admin_login_approvals().await {
        Ok(requests) => Ok(Json(serde_json::json!({ "requests": requests }))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn admin_approve_login_approval_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(request_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    match auth_service
        .approve_admin_login_request(request_id, identity.user_id)
        .await
    {
        Ok(()) => Ok(Json(serde_json::json!({
            "success": true,
            "request_id": request_id
        }))),
        Err(auth::AuthError::NotFound) => Err(StatusCode::NOT_FOUND),
        Err(auth::AuthError::Validation(_)) => Err(StatusCode::BAD_REQUEST),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn admin_reset_own_login_device_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    auth_service
        .clear_login_device_records(identity.user_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({
        "success": true,
        "message": "Login device records cleared."
    })))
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

async fn proxy_update_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_json(&token, &format!("/api/bots/{}", id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_delete_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/bots/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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
async fn list_indicators(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/bots/indicators")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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

// Backtests
async fn proxy_backtest_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/backtests", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_backtest_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, &format!("/api/backtests/{}", id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_backtest_list_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, &format!("/api/backtests/bot/{}", bot_id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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

// Credentials
async fn proxy_list_credentials(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<OrgQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let path = if let Some(org_id) = query.org_id {
        let qs = build_query(&[("org_id", org_id)]);
        format!("/api/credentials?{}", qs)
    } else {
        "/api/credentials".to_string()
    };
    api_client.get_json(&token, &path).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_create_credential(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/credentials", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_rotate_credential(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, &format!("/api/credentials/{}/rotate", id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_revoke_credential(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<OrgQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let path = if let Some(org_id) = query.org_id {
        let qs = build_query(&[("org_id", org_id)]);
        format!("/api/credentials/{}?{}", id, qs)
    } else {
        format!("/api/credentials/{}", id)
    };
    api_client.delete_json(&token, &path).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Risk
async fn proxy_upsert_risk_limits(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/risk/limits", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_risk_limits(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<RiskQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let mut params = vec![
        ("scope_type", query.scope_type),
        ("scope_id", query.scope_id),
    ];
    if let Some(org_id) = query.org_id {
        params.push(("org_id", org_id));
    }
    let qs = build_query(&params);
    let path = format!("/api/risk/limits?{}", qs);
    api_client.get_json(&token, &path).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Reports
async fn proxy_report_trades(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<ReportQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let mut params = vec![("bot_id", query.bot_id)];
    if let Some(org_id) = query.org_id {
        params.push(("org_id", org_id));
    }
    let qs = build_query(&params);
    let path = format!("/api/reports/trades?{}", qs);
    api_client.get_json(&token, &path).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_report_trades_csv(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<ReportQuery>,
) -> Result<Response, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let mut params = vec![("bot_id", query.bot_id)];
    if let Some(org_id) = query.org_id {
        params.push(("org_id", org_id));
    }
    let qs = build_query(&params);
    let path = format!("/api/reports/trades.csv?{}", qs);
    let (status, bytes, content_type) = api_client
        .get_raw_proxy(&token, &path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut builder = Response::builder().status(status);
    if !content_type.is_empty() {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }
    builder.body(Body::from(bytes)).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Audit
async fn proxy_audit_events(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<OrgQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let path = if let Some(org_id) = query.org_id {
        let qs = build_query(&[("org_id", org_id)]);
        format!("/api/audit/events?{}", qs)
    } else {
        "/api/audit/events".to_string()
    };
    api_client.get_json(&token, &path).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_order_lifecycle(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(order_id): Path<String>,
    Query(query): Query<OrgQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let path = if let Some(org_id) = query.org_id {
        let qs = build_query(&[("org_id", org_id)]);
        format!("/api/orders/{}/lifecycle?{}", order_id, qs)
    } else {
        format!("/api/orders/{}/lifecycle", order_id)
    };
    api_client.get_json(&token, &path).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Orgs
async fn proxy_create_org(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, "/api/orgs", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_orgs(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, "/api/orgs").await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_org_members(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.get_json(&token, &format!("/api/orgs/{}/members", org_id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_add_org_member(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.post_json(&token, &format!("/api/orgs/{}/members", org_id), &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_org_member(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, member_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.put_json(&token, &format!("/api/orgs/{}/members/{}", org_id, member_id), &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_remove_org_member(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, member_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client.delete_json(&token, &format!("/api/orgs/{}/members/{}", org_id, member_id)).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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
    api_client.post_public_json_value("/api/public/quote", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_estimate(Extension(api_client): Extension<Arc<ApiClient>>, Json(payload): Json<Value>) -> Result<Json<Value>, StatusCode> {
    api_client.post_public_json_value("/api/public/estimate", &payload).await.map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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

// Productized APIs
async fn proxy_products_catalog(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/products/catalog")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_products_create_key(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/products/keys", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_products_get_credits(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/products/credits")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_products_purchase_credits(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/products/credits/purchase", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_products_dex_evm_quote(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_post_dual_auth(api_client, headers, "/api/products/dex/evm/quote", payload).await
}

async fn proxy_products_dex_solana_quote(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_post_dual_auth(api_client, headers, "/api/products/dex/solana/quote", payload).await
}

async fn proxy_products_portfolio_summary(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_get_dual_auth(api_client, headers, "/api/products/portfolio/summary").await
}

async fn proxy_products_portfolio_sync(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_post_dual_auth(api_client, headers, "/api/products/portfolio/sync", payload).await
}

async fn proxy_products_research_monte_carlo(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_post_dual_auth(api_client, headers, "/api/products/research/monte-carlo", payload).await
}

async fn proxy_products_research_monte_carlo_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_get_dual_auth(
        api_client,
        headers,
        &format!("/api/products/research/monte-carlo/{}", id),
    )
    .await
}

async fn proxy_products_research_monte_carlo_list_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_get_dual_auth(
        api_client,
        headers,
        &format!("/api/products/research/monte-carlo/bot/{}", bot_id),
    )
    .await
}

async fn proxy_products_research_backtests(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_post_dual_auth(api_client, headers, "/api/products/research/backtests", payload).await
}

async fn proxy_products_research_backtests_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_get_dual_auth(
        api_client,
        headers,
        &format!("/api/products/research/backtests/{}", id),
    )
    .await
}

async fn proxy_products_research_backtests_list_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    proxy_product_get_dual_auth(
        api_client,
        headers,
        &format!("/api/products/research/backtests/bot/{}", bot_id),
    )
    .await
}

async fn proxy_product_get_dual_auth(
    api_client: Arc<ApiClient>,
    headers: HeaderMap,
    path: &str,
) -> Result<Json<Value>, StatusCode> {
    if let Some(api_key) = extract_api_key(&headers) {
        return api_client
            .get_json_with_api_key(&api_key, path)
            .await
            .map(Json)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR);
    }
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_product_post_dual_auth(
    api_client: Arc<ApiClient>,
    headers: HeaderMap,
    path: &str,
    payload: Value,
) -> Result<Json<Value>, StatusCode> {
    if let Some(api_key) = extract_api_key(&headers) {
        return api_client
            .post_json_with_api_key(&api_key, path, &payload)
            .await
            .map(Json)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR);
    }
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, path, &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// ------------------------------
// Helpers
// ------------------------------

fn extract_auth_token(headers: &HeaderMap) -> Result<String, StatusCode> {
    if let Some(auth_header) = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())
    {
        if let Some(token) = auth_header.strip_prefix("Bearer ") {
            return Ok(token.to_string());
        }
    }

    if let Some(token) = cookie_value(headers, "access_token") {
        return Ok(token);
    }

    Err(StatusCode::UNAUTHORIZED)
}

fn extract_api_key(headers: &HeaderMap) -> Option<String> {
    if let Some(value) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        let key = value.trim();
        if !key.is_empty() {
            return Some(key.to_string());
        }
    }

    if let Some(auth_header) = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())
    {
        if let Some(key) = auth_header.strip_prefix("ApiKey ") {
            let key = key.trim();
            if !key.is_empty() {
                return Some(key.to_string());
            }
        }
    }

    None
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(axum::http::header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(';')
        .map(|part| part.trim())
        .find_map(|part| part.strip_prefix(&format!("{name}=")))
        .map(|value| value.to_string())
}

async fn csrf_middleware(
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    let method = request.method().clone();
    if method == Method::GET || method == Method::HEAD || method == Method::OPTIONS {
        return Ok(next.run(request).await);
    }

    let path = request.uri().path();
    if path.starts_with("/api/auth/")
        || path.starts_with("/api/public/")
        || path.starts_with("/api/newsletter/")
        || path.starts_with("/api/freebies/")
        || path.starts_with("/api/affiliate/")
        || path == "/api/log"
    {
        return Ok(next.run(request).await);
    }

    let headers = request.headers();
    let has_access_cookie = cookie_value(headers, "access_token").is_some();
    if !has_access_cookie {
        return Ok(next.run(request).await);
    }

    let cookie_token = cookie_value(headers, "csrf_token").unwrap_or_default();
    let header_token = headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if cookie_token.is_empty() || header_token.is_empty() || cookie_token != header_token {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(next.run(request).await)
}

fn auth_cookie(name: &str, value: &str, max_age_seconds: i64) -> HeaderValue {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    let cookie = format!(
        "{name}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_seconds}{secure}"
    );
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn public_cookie(name: &str, value: &str, max_age_seconds: i64) -> HeaderValue {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    let cookie = format!(
        "{name}={value}; SameSite=Lax; Path=/; Max-Age={max_age_seconds}{secure}"
    );
    HeaderValue::from_str(&cookie).unwrap()
}

fn csrf_cookie(value: &str, max_age_seconds: i64) -> HeaderValue {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    let cookie = format!(
        "csrf_token={value}; SameSite=Lax; Path=/; Max-Age={max_age_seconds}{secure}"
    );
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn clear_cookie(name: &str, http_only: bool) -> HeaderValue {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    let http_only_flag = if http_only { "; HttpOnly" } else { "" };
    let cookie = format!(
        "{name}=; SameSite=Lax; Path=/; Max-Age=0{http_only_flag}{secure}"
    );
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn cookie_secure() -> bool {
    if let Ok(value) = std::env::var("COOKIE_SECURE") {
        return matches!(value.to_lowercase().as_str(), "1" | "true" | "yes");
    }
    if is_production_environment() {
        return true;
    }

    let app_base_url = std::env::var("APP_BASE_URL").unwrap_or_default();
    let oauth_redirect_base = std::env::var("OAUTH_REDIRECT_BASE").unwrap_or_default();
    app_base_url.starts_with("https://") || oauth_redirect_base.starts_with("https://")
}

fn is_production_environment() -> bool {
    let value = std::env::var("APP_ENV")
        .or_else(|_| std::env::var("RUST_ENV"))
        .unwrap_or_default();
    matches!(value.trim().to_lowercase().as_str(), "prod" | "production")
}

fn trusted_proxy_ips() -> HashSet<IpAddr> {
    std::env::var("TRUSTED_PROXY_IPS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|value| value.trim().parse::<IpAddr>().ok())
        .collect()
}

fn should_trust_proxy_headers(peer_ip: IpAddr) -> bool {
    if let Ok(value) = std::env::var("TRUST_PROXY_HEADERS") {
        if !matches!(value.trim().to_lowercase().as_str(), "1" | "true" | "yes") {
            return false;
        }
    }
    let trusted = trusted_proxy_ips();
    !trusted.is_empty() && trusted.contains(&peer_ip)
}

fn parse_forwarded_ip(headers: &HeaderMap) -> Option<IpAddr> {
    if let Some(value) = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
    {
        if let Some(ip) = value
            .split(',')
            .map(str::trim)
            .find_map(|candidate| candidate.parse::<IpAddr>().ok())
        {
            return Some(ip);
        }
    }
    headers
        .get("x-real-ip")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<IpAddr>().ok())
}

fn resolve_client_ip(headers: &HeaderMap, addr: SocketAddr) -> IpAddr {
    let peer_ip = addr.ip();
    if should_trust_proxy_headers(peer_ip) {
        if let Some(forwarded) = parse_forwarded_ip(headers) {
            return forwarded;
        }
    }
    peer_ip
}
