#![allow(dead_code)]
// AgonTrade Backend Server with API proxy, WebSocket forwarding, and Dioxus frontend serving
use axum::http::header::HeaderName;
use axum::middleware::Next;
use axum::{
    body::Body,
    extract::{ConnectInfo, Json, Path, Query},
    http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode},
    middleware,
    response::{IntoResponse, Response},
    routing::{any, delete, get, patch, post, put},
    Extension, Router,
};
use ethers::middleware::SignerMiddleware;
use ethers::providers::{Http, Middleware, Provider};
use ethers::signers::{LocalWallet, Signer};
use ethers::types::{Address, Bytes, TransactionRequest};
use ethers::utils::id as keccak_id;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_governor::{
    governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor, GovernorLayer,
};
use tower_http::{
    compression::{predicate::SizeAbove, CompressionLayer, CompressionLevel},
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};
use url::form_urlencoded;
use uuid::Uuid;

mod admin_trap;
mod affiliate;
mod affiliate_commissions;
mod announcements;
mod api_client;
mod arbitrage_proxy;
mod audit;
mod auth;
mod blog;
mod bot_user_sync;
#[allow(dead_code)]
// self-contained module; items are used once the Coinbase OAuth route is mounted
mod coinbase_oauth;
mod copyright;
mod cpu_budget;
// Exchange "deep-link connect" guides — one file per exchange so each can be lifted
// into another project on its own (alongside exchange_connect.rs for the shared types).
mod analytics;
mod asaas_payment;
mod billing_provider;
#[allow(dead_code)]
mod binance_connect;
#[allow(dead_code)]
mod bitget_connect;
mod blofin_connect;
mod blofin_promo;
mod business_leads;
mod business_metrics;
#[allow(dead_code)]
mod bybit_connect;
#[allow(dead_code)]
mod coinbase_connect;
mod contexts;
mod coupons;
mod crypto_payment;
mod disposable_email;
mod dlocal_payment;
mod email_service;
mod event_bus;
#[allow(dead_code)]
mod exchange_connect;
mod exchange_connect_routes;
mod fastspring_payment;
mod featured_leaders_service;
mod free_tools;
mod grpc;
#[allow(dead_code)]
mod kraken_connect;
#[allow(dead_code)]
mod kucoin_connect;
mod lang_redirect;
mod local_gateway;
mod marketing_links;
mod marketplace;
mod mcp;
mod mercadopago_payment;
#[allow(dead_code)]
mod mexc_connect;
mod notification_service;
mod nowpayments_payment;
mod oauth;
#[allow(dead_code)]
mod okx_connect;
mod paddle_payment;
mod passwords;
mod public_terminal;
mod renewal_notices;
mod signup_discovery;
mod spa_status;
mod payouts;
mod paypal_payouts;
mod reseller;
mod shared;
mod statistics;
mod stripe_payment;
mod turnstile;
mod wallet_service;
mod websocket_proxy;

use affiliate::{
    AffiliateLinkRequest, AffiliateRegisterRequest, AffiliateService, AffiliateWhitelistEntry,
    AffiliateWhitelistUpsertRequest,
};
use analytics::AnalyticsService;
use announcements::AnnouncementService;
use api_client::{
    ApiClient, CreateDCAStrategy, CreateLimitOrder, DCAStrategyResponse, LimitOrderResponse,
    UpdateDCAStrategy, UpdateLimitOrder,
};
use auth::{AdminUserSyncPatch, AuthError, AuthService};
use blog::BlogService;
use bot_user_sync::BotUserSyncService;
use business_leads::BusinessLeadsService;
use business_metrics::BusinessMetricsService;
use contexts::billing::presentation as billing_routes;
use contexts::identity::domain::map_auth_error_public;
use contexts::identity::presentation as identity_routes;
use contexts::reseller::presentation as reseller_routes;
use coupons::CouponService;
use crypto_payment::CryptoPaymentService;
use email_service::EmailService;
use featured_leaders_service::{FeaturedLeadersError, FeaturedLeadersService};
use marketplace::MarketplaceService;
use notification_service::NotificationService;
use payouts::{PayoutMethod, PayoutStatus, PayoutsService, PrincipalType, WithdrawRequestPayload};
use paypal_payouts::PayPalPayoutsService;
use reseller::ResellerService;
use stripe_payment::StripeService;
use wallet_service::{WalletError, WalletService};
use websocket_proxy::{public_copy_source_websocket_handler, websocket_handler};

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

#[derive(Debug, Deserialize, Serialize)]
struct AgentChatRequest {
    message: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct AgentChatResponse {
    reply: String,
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
struct AdminAuditQuery {
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct AdminHotLeadsQuery {
    bucket: Option<String>,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct AdminDbQueryStatsQuery {
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct AdminDbDiagnosticsQuery {
    _include_tables: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct AdminMirrorUserSnapshot {
    username: String,
    email: Option<String>,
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
        IndicatorDescriptor {
            name: "SMA",
            category: "Trend",
            description: "Simple Moving Average",
        },
        IndicatorDescriptor {
            name: "EMA",
            category: "Trend",
            description: "Exponential Moving Average",
        },
        IndicatorDescriptor {
            name: "WMA",
            category: "Trend",
            description: "Weighted Moving Average",
        },
        IndicatorDescriptor {
            name: "HMA",
            category: "Trend",
            description: "Hull Moving Average",
        },
        IndicatorDescriptor {
            name: "VWMA",
            category: "Trend",
            description: "Volume Weighted Moving Average",
        },
        IndicatorDescriptor {
            name: "MACD",
            category: "Trend",
            description: "Moving Average Convergence Divergence",
        },
        IndicatorDescriptor {
            name: "ADX/DMI",
            category: "Trend",
            description: "Average Directional Index / Directional Movement",
        },
        IndicatorDescriptor {
            name: "Parabolic SAR",
            category: "Trend",
            description: "Stop and Reverse",
        },
        IndicatorDescriptor {
            name: "Ichimoku Cloud",
            category: "Trend",
            description: "Multi-line cloud indicator",
        },
        IndicatorDescriptor {
            name: "Supertrend",
            category: "Trend",
            description: "ATR-based trailing bands",
        },
        IndicatorDescriptor {
            name: "RSI",
            category: "Momentum",
            description: "Relative Strength Index",
        },
        IndicatorDescriptor {
            name: "Stochastic RSI",
            category: "Momentum",
            description: "Stochastically scaled RSI",
        },
        IndicatorDescriptor {
            name: "MFI",
            category: "Momentum",
            description: "Money Flow Index",
        },
        IndicatorDescriptor {
            name: "CCI",
            category: "Momentum",
            description: "Commodity Channel Index",
        },
        IndicatorDescriptor {
            name: "MOM",
            category: "Momentum",
            description: "Momentum change",
        },
        IndicatorDescriptor {
            name: "ROC",
            category: "Momentum",
            description: "Rate of Change",
        },
        IndicatorDescriptor {
            name: "Bollinger Bands",
            category: "Volatility",
            description: "SMA ± StdDev bands",
        },
        IndicatorDescriptor {
            name: "ATR",
            category: "Volatility",
            description: "Average True Range",
        },
        IndicatorDescriptor {
            name: "Keltner Channels",
            category: "Volatility",
            description: "EMA ± ATR bands",
        },
        IndicatorDescriptor {
            name: "Donchian Channels",
            category: "Volatility",
            description: "High/Low channel",
        },
        IndicatorDescriptor {
            name: "OBV",
            category: "Volume",
            description: "On-Balance Volume",
        },
        IndicatorDescriptor {
            name: "VWAP",
            category: "Volume",
            description: "Volume Weighted Average Price",
        },
        IndicatorDescriptor {
            name: "Volume Oscillator",
            category: "Volume",
            description: "Short vs long volume",
        },
        IndicatorDescriptor {
            name: "Chaikin Money Flow",
            category: "Volume",
            description: "Accumulation/distribution flow",
        },
        IndicatorDescriptor {
            name: "Support/Resistance",
            category: "Market Structure",
            description: "Auto-detected levels",
        },
        IndicatorDescriptor {
            name: "Pivot Points",
            category: "Market Structure",
            description: "Classic floor pivots",
        },
        IndicatorDescriptor {
            name: "Fibonacci Retracements",
            category: "Market Structure",
            description: "Fib retracement levels",
        },
        IndicatorDescriptor {
            name: "Candle Patterns",
            category: "Market Structure",
            description: "Engulfing, hammer-like patterns",
        },
    ]
}

fn build_cors_layer() -> CorsLayer {
    let is_production = is_production_environment();
    let default_origins = "http://localhost:3000,http://127.0.0.1:3000,http://localhost:8080,http://127.0.0.1:8080,http://localhost:8081,http://127.0.0.1:8081,http://localhost:5000,http://127.0.0.1:5000,http://72.62.107.127:8080,http://72.62.107.127:5000";
    let allowed_origins_env =
        std::env::var("ALLOWED_ORIGINS").unwrap_or_else(|_| default_origins.to_string());

    let mut origin_strs: Vec<&str> = allowed_origins_env
        .split(',')
        .map(|o| o.trim())
        .filter(|o| !o.is_empty())
        .collect();

    if origin_strs.iter().any(|o| *o == "*") {
        // Frontend always sends `credentials: include`; wildcard origins are rejected by browsers.
        // Expand wildcard to explicit dev defaults instead of returning `*`.
        origin_strs = default_origins
            .split(',')
            .map(|o| o.trim())
            .filter(|o| !o.is_empty())
            .collect();
    }
    if is_production {
        origin_strs.retain(|origin| *origin != "*");
    }

    let origins: Vec<HeaderValue> = origin_strs
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let fallback_origins: Vec<HeaderValue> = default_origins
        .split(',')
        .map(|o| o.trim())
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let effective_origins = if origins.is_empty() {
        fallback_origins
    } else {
        origins
    };

    CorsLayer::new()
        .allow_origin(effective_origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static("x-csrf-token"),
            HeaderName::from_static("x-machine-fingerprint"),
        ])
        .allow_credentials(true)
}

fn build_grpc_cors_layer() -> CorsLayer {
    let is_production = is_production_environment();
    let default_origins = "http://localhost:3000,http://127.0.0.1:3000,http://localhost:8080,http://127.0.0.1:8080,http://localhost:8081,http://127.0.0.1:8081,http://localhost:5000,http://127.0.0.1:5000,http://72.62.107.127:8080,http://72.62.107.127:5000";
    let allowed_origins_env =
        std::env::var("ALLOWED_ORIGINS").unwrap_or_else(|_| default_origins.to_string());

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

    if origin_strs.iter().any(|o| *o == "*") {
        // Avoid wildcard with credentialed requests.
        origin_strs = default_origins
            .split(',')
            .map(|o| o.trim())
            .filter(|o| !o.is_empty())
            .collect();
    }
    if is_production {
        origin_strs.retain(|origin| *origin != "*");
    }

    let origins: Vec<HeaderValue> = origin_strs
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let fallback_grpc_origins: Vec<HeaderValue> = default_origins
        .split(',')
        .map(|o| o.trim())
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let effective_grpc_origins = if origins.is_empty() {
        fallback_grpc_origins
    } else {
        origins
    };

    CorsLayer::new()
        .allow_origin(effective_grpc_origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(headers)
        .allow_credentials(true)
}

/// Runtime sized from the container's CPU quota rather than the host core
/// count — see `cpu_budget`. `#[tokio::main]` cannot express that, so the
/// runtime is built by hand and `run` holds what used to be `main`'s body.
fn main() {
    // Tracing first, so the runtime builder's sizing decision is logged.
    tracing_subscriber::fmt::init();
    match cpu_budget::build() {
        Ok(runtime) => runtime.block_on(run()),
        Err(err) => {
            eprintln!("failed to build the Tokio runtime: {err}");
            std::process::exit(1);
        }
    }
}

async fn run() {
    println!("🚀 Starting AgonTrade Backend Server on 0.0.0.0:5000");
    println!(
        "🔧 env: agontrade_BACKEND_URL={:?}, agontrade_BACKEND_GRPC_URL={:?}",
        std::env::var("agontrade_BACKEND_URL").ok(),
        std::env::var("agontrade_BACKEND_GRPC_URL").ok(),
    );

    // Backend API base URL.
    // The bot HTTP API binds 0.0.0.0:5000 (PORT). 8080 was a stale default
    // that pointed at nothing; without an explicit env var the previous
    // fallback would silently fail with connection refused.
    let backend_url = std::env::var("agontrade_BACKEND_URL")
        .unwrap_or_else(|_| "http://localhost:5000".to_string());
    let agent_url = Arc::new(
        std::env::var("agontrade_AGENT_URL")
            .or_else(|_| std::env::var("AGENT_URL"))
            .unwrap_or_else(|_| "http://agent:3000".to_string()),
    );

    let api_client = Arc::new(ApiClient::new(backend_url));
    let bot_user_sync = match BotUserSyncService::new_from_env().await {
        Ok(service) => Some(Arc::new(service)),
        Err(err) => {
            eprintln!("BotUserSyncService unavailable: {}", err);
            None
        }
    };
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
    // Unified payment-gateway registry. The default card gateway is selected by
    // PAYMENT_PROVIDER (stripe|paddle); local rails (Asaas/MercadoPago) and
    // crypto are added to the `extra` list below as they're configured. Reuses
    // the Stripe service above so its Stripe-only endpoints share the instance.
    // NOTE: the registry is assembled further down (after crypto), folding these
    // local rails + crypto into its `extra` list. They route by region/method.
    // Local rails (optional — absent secrets → that region uses the global card
    // gateway). Both implement PaymentGateway and go straight into the registry.
    let asaas_service = asaas_payment::try_build();
    let mercadopago_service = mercadopago_payment::try_build();
    // dLocal is a LatAm-wide merchant-of-record (handles local tax + invoicing);
    // when configured it claims every LatAm region, so it's registered ahead of
    // the single-country Asaas/MercadoPago rails below.
    let dlocal_service = dlocal_payment::try_build();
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
    let announcement_service = Arc::new(
        AnnouncementService::new_from_env()
            .await
            .expect("Failed to init announcement service"),
    );
    let email_service = Arc::new(
        EmailService::new_from_env()
            .await
            .expect("Failed to init email service"),
    );
    let business_leads_service = Arc::new(
        BusinessLeadsService::new_from_env(email_service.clone())
            .await
            .expect("Failed to init business leads service"),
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
    let analytics_service = Arc::new(
        AnalyticsService::new_from_env()
            .await
            .expect("Failed to init analytics service"),
    );
    let crypto_service = Arc::new(
        CryptoPaymentService::new_from_env()
            .await
            .expect("Failed to init crypto payment service"),
    );
    crypto_service
        .set_business_metrics(business_metrics_service.clone())
        .await;
    let auth_service = Arc::new(
        AuthService::new_from_env(email_service.clone())
            .await
            .expect("Failed to init auth service"),
    );
    copyright::initialize_schema(auth_service.pool())
        .await
        .expect("Failed to init copyright notices schema");
    // Wire the auth/bot granters used by the expiry + dunning sweeps. The
    // confirmation worker (which grants tiers through the shared billing engine)
    // is spawned later, once the full services bundle exists.
    crypto_service
        .set_tier_granters(auth_service.clone(), bot_user_sync.clone())
        .await;
    // One-time backfill (set CRYPTO_EXPIRY_BACKFILL=1 for a single deploy):
    // stamp source+expiry on crypto subscriptions created before expiry
    // existed, derived from their last confirmed crypto payment.
    if std::env::var("CRYPTO_EXPIRY_BACKFILL")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        match auth_service.backfill_crypto_expiry().await {
            Ok(n) => tracing::info!(
                "crypto expiry backfill: stamped {n} pre-deploy crypto subscription(s)"
            ),
            Err(err) => tracing::error!("crypto expiry backfill failed: {err}"),
        }
    }

    // Unified payment-gateway registry: local rails + crypto (the `extra` list)
    // plus the default card gateway (Stripe/Paddle by PAYMENT_PROVIDER).
    let mut gateway_extra: Vec<Arc<dyn billing_provider::PaymentGateway>> = Vec::new();
    // NOWPayments is the primary FIAT-card rail: pushed first so it wins for every
    // currency its on-ramp covers (NOWPAYMENTS_FIAT_CURRENCIES). Customers pay in
    // fiat by card; we settle in crypto. Currencies it doesn't cover fall through
    // to a local rail or the Stripe default below.
    if let Some(nowpayments) = nowpayments_payment::try_build() {
        gateway_extra.push(nowpayments);
    }
    // dLocal next: as the LatAm MoR it should win every LatAm region over the
    // raw Asaas/MercadoPago rails when configured (the registry picks the first
    // gateway whose `handles` matches).
    if let Some(dlocal) = dlocal_service.clone() {
        gateway_extra.push(dlocal);
    }
    if let Some(asaas) = asaas_service.clone() {
        gateway_extra.push(asaas);
    }
    if let Some(mercadopago) = mercadopago_service.clone() {
        gateway_extra.push(mercadopago);
    }
    // Crypto is always served by our own on-chain gateway (method = Crypto).
    // NOWPayments — when it's the primary card provider — handles only fiat card,
    // so the two never contend.
    gateway_extra.push(Arc::new(stripe_payment::CryptoGatewayService::new(
        crypto_service.clone(),
        crypto_base_url.clone(),
    )));
    let gateway_registry = Arc::new(billing_provider::build_gateway_registry(
        stripe_service.clone(),
        gateway_extra,
    ));

    let affiliate_service = Arc::new(
        AffiliateService::new_from_env()
            .await
            .expect("Failed to init Cassandra affiliate service"),
    );
    println!("📦 AffiliateService initialized with Postgres database");
    let reseller_service = Arc::new(
        ResellerService::new_from_env()
            .await
            .expect("Failed to init Cassandra reseller service"),
    );
    println!("📦 ResellerService initialized with Postgres database");
    let payouts_service = Arc::new(
        PayoutsService::new_from_env()
            .await
            .expect("Failed to init payouts service"),
    );
    println!("📦 PayoutsService initialized with Postgres database");
    // Fiat payout rail. Dormant (None) unless PAYPAL_CLIENT_ID/PAYPAL_SECRET are
    // set — the `paypal` payout method is only offered when this is configured.
    let paypal_payouts_service = Arc::new(PayPalPayoutsService::from_env());
    if paypal_payouts_service.is_some() {
        println!("📦 PayPalPayoutsService initialized (fiat payout rail enabled)");
    } else {
        println!("ℹ️  PayPalPayoutsService dormant (PAYPAL_CLIENT_ID/PAYPAL_SECRET unset)");
    }
    let marketplace_service = Arc::new(
        MarketplaceService::new_from_env()
            .await
            .expect("Failed to init marketplace service"),
    );
    println!("📦 MarketplaceService initialized with Postgres database");
    let marketing_link_service = Arc::new(
        marketing_links::MarketingLinkService::new_from_env()
            .await
            .expect("Failed to init marketing link service"),
    );
    println!("📦 MarketingLinkService initialized with Postgres database");
    let notification_service = Arc::new(
        NotificationService::new_from_env()
            .await
            .expect("Failed to init notification service"),
    );

    // Now that every downstream service exists, wire the full billing-services
    // bundle into the crypto service so confirmed payments grant tiers through
    // the SAME shared `apply_billing_event` engine as the webhook gateways, then
    // start the crypto background workers.
    crypto_service
        .set_billing_services(Arc::new(billing_provider::BillingServicesOwned {
            auth: auth_service.clone(),
            bot_sync: bot_user_sync.clone(),
            business_metrics: business_metrics_service.clone(),
            email: email_service.clone(),
            notification: notification_service.clone(),
            affiliate: affiliate_service.clone(),
            reseller: reseller_service.clone(),
            marketplace: marketplace_service.clone(),
        }))
        .await;
    // Every instance of this server runs the same workers against the same
    // Postgres/Valkey, so a second deployment (the rebranded site) would send
    // every email, alert and digest twice and race the billing sweeps. Exactly
    // one instance per database should leave this on.
    let background_workers_enabled = std::env::var("BACKGROUND_WORKERS_ENABLED")
        .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
        .unwrap_or(true);
    // Not a billing or notification worker: the landing page hero reads it on
    // every brand, so it runs whatever BACKGROUND_WORKERS_ENABLED says.
    tokio::spawn(public_terminal::run_poller());
    if !background_workers_enabled {
        println!("⏸️  BACKGROUND_WORKERS_ENABLED=false: billing and notification workers are not started");
    }
    if background_workers_enabled {
        tokio::spawn(crypto_service.clone().run_confirmation_worker());
        // One-time crypto payments don't auto-renew; this sweep downgrades lapsed
        // crypto tiers to free so a single payment can't grant access forever.
        tokio::spawn(crypto_service.clone().run_tier_expiry_worker());
        // Dunning: downgrade Stripe subscriptions whose grace window lapsed after a
        // failed renewal (set by the invoice.payment_failed webhook).
        tokio::spawn(crypto_service.clone().run_dunning_worker());
        // Emails card subscribers before every automatic renewal.
        tokio::spawn(renewal_notices::run_worker(
            auth_service.pool().clone(),
            email_service.clone(),
        ));
    }

    let wallet_service = Arc::new(WalletService::new_from_env().await);
    let featured_leaders_service = Arc::new(FeaturedLeadersService::new_from_env().await);
    if background_workers_enabled {
        tokio::spawn(
            notification_service
                .clone()
                .run_trial_nudge_worker(email_service.clone()),
        );
        let bot_event_stream_enabled = std::env::var("BOT_EVENT_STREAM_ENABLED")
            .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
            .unwrap_or(true);
        let bot_event_polling_fallback = std::env::var("BOT_EVENT_DB_POLLING_FALLBACK")
            .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        if bot_event_stream_enabled {
            match event_bus::EventBus::from_env() {
                Ok(event_bus) => {
                    tokio::spawn(
                        notification_service
                            .clone()
                            .run_bot_event_stream_worker(event_bus, email_service.clone()),
                    );
                }
                Err(err) => {
                    tracing::warn!("bot event stream disabled: {}", err);
                }
            }
        }
        if bot_event_polling_fallback || !bot_event_stream_enabled {
            tokio::spawn(
                notification_service
                    .clone()
                    .run_bot_event_worker(email_service.clone()),
            );
        }
        // User-defined price alerts: poll the spot book and fire on crossings.
        tokio::spawn(
            notification_service
                .clone()
                .run_price_alert_worker(email_service.clone()),
        );
        // Scheduled daily/weekly performance report digests.
        tokio::spawn(
            notification_service
                .clone()
                .run_report_worker(email_service.clone()),
        );
        // Free, opt-in market-intelligence briefs and notable-condition alerts for
        // Telegram and Discord subscribers.
        tokio::spawn(
            notification_service
                .clone()
                .run_market_intelligence_worker(email_service.clone()),
        );
        // Realized-equity drawdown / risk warnings.
        tokio::spawn(
            notification_service
                .clone()
                .run_drawdown_worker(email_service.clone()),
        );
    }

    // ServeDir points to the Dioxus build output folder.
    // Local builds write to AgonTrade_Frontend/web-dist; Docker can override via WEB_DIST_DIR.
    let web_dist_dir = std::env::var("WEB_DIST_DIR")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../web-dist").to_string());
    let web_dist_index = format!("{}/index.html", web_dist_dir);
    let web_dist_js = format!("{}/agontrade_frontend.js", web_dist_dir);
    let web_dist_wasm = format!("{}/agontrade_frontend_bg.wasm", web_dist_dir);
    let web_dist_snippets = format!("{}/snippets", web_dist_dir);
    // dx `--wasm-split` emits the content-hashed main glue/wasm + per-route chunks under
    // `web-dist/assets/`. Empty/absent in the wasm-pack monolith build (nothing references it).
    let web_dist_assets = format!("{}/assets", web_dist_dir);
    let images_dir = std::env::var("IMAGES_DIR")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../images").to_string());
    let static_dir = std::env::var("STATIC_DIR")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../static").to_string());

    println!(
        "[frontend/startup] web_dist_dir={} images_dir={} static_dir={}",
        web_dist_dir, images_dir, static_dir
    );
    for (label, path) in [
        ("index", web_dist_index.as_str()),
        ("js", web_dist_js.as_str()),
        ("wasm", web_dist_wasm.as_str()),
    ] {
        match std::fs::metadata(path) {
            Ok(meta) => {
                println!(
                    "[frontend/startup] asset={} exists=true bytes={}",
                    label,
                    meta.len()
                );
            }
            Err(err) => {
                eprintln!(
                    "[frontend/startup] asset={} exists=false path={} err={}",
                    label, path, err
                );
            }
        }
    }
    match std::fs::read_dir(&web_dist_snippets) {
        Ok(entries) => {
            let snippet_dirs = entries.filter_map(Result::ok).count();
            println!(
                "[frontend/startup] snippets_dir={} entries={}",
                web_dist_snippets, snippet_dirs
            );
        }
        Err(err) => {
            eprintln!(
                "[frontend/startup] snippets_dir_missing path={} err={}",
                web_dist_snippets, err
            );
        }
    }

    // `precompressed_br()` + `precompressed_gzip()` make tower-http serve `<path>.br` /
    // `<path>.gz` siblings whenever the client's `accept-encoding` allows. The Dockerfile
    // emits those siblings at build time with Brotli-11 / gzip-9, so the per-request cost
    // is just a stat() — Brotli quality 11 on a 1.9 MB wasm at request time is unviable.
    let frontend_dir = ServeDir::new(&web_dist_dir)
        .precompressed_br()
        .precompressed_gzip()
        .fallback(
            ServeFile::new(&web_dist_index)
                .precompressed_br()
                .precompressed_gzip(),
        );
    // The prerendered SSG HTML previously went out with NO Cache-Control at all, so browsers
    // fell back to *heuristic* caching (roughly 10% of the document's age, with no
    // revalidation). On a build that has been live a week that silently pins the HTML for
    // ~17 hours — which means a user can hold an HTML whose `?v=` points at the previous
    // deploy's bundle while the server serves the new one. That is precisely the stale
    // JS/WASM pairing that produces `__wasm_bindgen_func_elem_NNN is not a function`.
    //
    // `no-cache` still STORES the response; it just forces revalidation, so the normal case
    // is a cheap 304 and the bytes are only re-sent when the HTML actually changed. It also
    // makes the document safe to put behind an aggressive CDN rule, since the edge will
    // revalidate rather than serve a frozen copy.
    let html_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    );
    let frontend_dir = tower::ServiceBuilder::new()
        .layer(html_cache)
        .service(frontend_dir);
    // Real 404s (and redirects.json / language-alias 301s) for the SPA
    // fallback instead of a 200 shell for every unknown path. See spa_status.rs.
    let frontend_dir = tower::ServiceBuilder::new()
        .layer(axum::middleware::from_fn_with_state(
            spa_status::SpaStatus::new(&web_dist_dir),
            spa_status::spa_status,
        ))
        .service(frontend_dir);
    // Assets currently use stable filenames; disable storage caching to avoid stale JS/WASM
    // mismatches after deploys (common cause of "header only" hydration failures).
    // Frontend bundle URLs are cache-busted via ?v=BOOTSTRAP_VERSION (see static/bootstrap.js),
    // so the file bodies are safe to cache aggressively. A fresh deploy bumps the version,
    // producing a new URL and forcing a re-fetch.
    let frontend_bundle_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    // Snippet paths embed a wasm-bindgen content hash in the directory name
    // (`snippets/dioxus-web-afdd4c4e5aff9d11/...`), so a given URL's bytes never change and a
    // rebuild produces new URLs. `no-store` here was re-downloading ~5 KB br on EVERY page
    // load, and — because the glue imports these statically — doing it on the critical path
    // between "glue downloaded" and "glue can evaluate". They are safe to cache forever.
    let snippets_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    let frontend_assets = Router::new()
        .route_service(
            "/agontrade_frontend.js",
            ServeFile::new(&web_dist_js)
                .precompressed_br()
                .precompressed_gzip(),
        )
        .route_service(
            "/agontrade_frontend_bg.wasm",
            ServeFile::new(&web_dist_wasm)
                .precompressed_br()
                .precompressed_gzip(),
        )
        .layer(frontend_bundle_cache)
        .merge(
            Router::new()
                .nest_service(
                    "/snippets",
                    ServeDir::new(&web_dist_snippets)
                        .precompressed_br()
                        .precompressed_gzip(),
                )
                .layer(snippets_cache),
        );
    // dx split-build assets (`/assets/...`): the main glue/wasm and every route chunk are
    // content-hashed, so their bodies never change under a given URL — cache them `immutable`
    // forever. Without this they'd fall through to the generic `frontend_dir` fallback, which
    // sets no `Cache-Control`, so the browser/CDN would re-validate every chunk on repeat
    // visits and undercut the whole point of splitting. Precompressed `.br`/`.gz` siblings are
    // emitted by the Dockerfile's brotli/gzip pass (its `find` already recurses into `assets/`).
    // In the wasm-pack build the dir doesn't exist, so this nest simply never matches.
    let split_assets_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    let split_assets = Router::new()
        .nest_service(
            "/assets",
            ServeDir::new(&web_dist_assets)
                .precompressed_br()
                .precompressed_gzip(),
        )
        .layer(split_assets_cache);
    // The SSG emits `/static/bootstrap*.js?v=<FRONTEND_ASSET_VERSION>` URLs, so the body
    // is safe to cache aggressively — a deploy bumps the version, the URL changes, and
    // the browser refetches. `no-store` here previously forced a 19 KB+ re-download of
    // bootstrap.js on every page navigation, which sat on the critical path before WASM.
    let static_asset_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    let static_assets = Router::new()
        .nest_service(
            "/static",
            ServeDir::new(&static_dir)
                .precompressed_br()
                .precompressed_gzip(),
        )
        .layer(static_asset_cache);

    // `/css/*` serves the stylesheets that were extracted out of the WASM bundle and out
    // of the SSG-generated inline `<style>` blocks. URLs are cache-busted by the SSG
    // (`/css/bootstrap.css?v=<FRONTEND_ASSET_VERSION>`), so the file bodies are
    // immutable-cacheable. Brotli-pre-compressed siblings are emitted by the Dockerfile.
    let css_assets_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    let css_dir = format!("{}/css", web_dist_dir);
    let css_assets = Router::new()
        .nest_service(
            "/css",
            ServeDir::new(&css_dir)
                .precompressed_br()
                .precompressed_gzip(),
        )
        .layer(css_assets_cache);
    // `/images/*` was the one static nest with neither precompression nor a cache policy, even
    // though the Dockerfile's brotli pass already emits `.svg.br` siblings there and the
    // directory also holds ~21 MB of JPEGs that were being re-fetched with no cache guidance.
    // Images are content-stable per deploy, but unlike the hashed bundle URLs their names are
    // not versioned, so `max-age=1d` + revalidation rather than `immutable`.
    let image_assets_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=86400"),
    );
    let image_assets = Router::new()
        .nest_service(
            "/images",
            ServeDir::new(&images_dir)
                .precompressed_br()
                .precompressed_gzip(),
        )
        .layer(image_assets_cache);

    let cors = build_cors_layer();

    // NOTE on tower_governor 0.8 API: `per_second(N)` is misleadingly named — it sets the
    // *period* between cell replenishments to N seconds, i.e. 1 cell every N s, not N cells/s.
    // Use `per_millisecond(P)` to express sub-second replenishment intervals
    // (effective rate = 1000/P requests/sec).

    // Auth endpoints (login/logout/password-reset). Effective ~2 req/s with burst=15 — enough
    // headroom for retries on flaky networks and shared-NAT IPs without easing brute-force
    // protection (LOGIN_ATTEMPT_LIMIT also gates by account at the auth layer).
    let auth_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_millisecond(500)
            .burst_size(15)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create auth rate limit config"),
    );

    // /refresh is called by the SPA on mount, route changes, and 401 recovery — it must not
    // share the brute-force-sized auth bucket with /login. Effective ~5 req/s with burst=60
    // sized for normal browsing, including dashboards that fan out multiple authenticated
    // fetches per route change.
    let refresh_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_millisecond(200)
            .burst_size(60)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create refresh rate limit config"),
    );

    // Extra guardrail for account creation to reduce signup abuse. ~1 req/s, burst=2.
    let register_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(2)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create register rate limit config"),
    );

    // Affiliate endpoints — ~1 req/s, burst=3.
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
    // Effective ~10 req/s with burst=60 — covers normal SPA fan-out (dashboard mounts ~10
    // fetches in parallel; routine navigation drives sustained low-double-digit RPS).
    let user_api_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_millisecond(100)
            .burst_size(60)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create user API rate limit config"),
    );
    // Reseller endpoints — ~1 req/s, burst=3.
    let reseller_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(3)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create reseller rate limit config"),
    );

    // Admin endpoints. admin_auth_middleware (applied alongside this layer) already rejects
    // non-admin callers, so the bucket only ever sees authenticated admins. The vault page
    // mounts ~10 independent fetches on entry; the burst has to absorb that page-load fan-out
    // plus bulk admin operations (bulk user updates, multi-tab use, marketplace moderation)
    // without 429ing legitimate work. Effective ~50 req/s with burst=200.
    let admin_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_millisecond(20)
            .burst_size(200)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create admin rate limit config"),
    );

    // Public email/newsletter endpoints — ~1 req/s, burst=5.
    let public_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(5)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create public rate limit config"),
    );

    // Landing-beacon bucket. Generous relative to the other public buckets
    // (one page load can legitimately fire it on a fast SPA re-mount), but
    // bounded so a single IP cannot manufacture campaign arrivals.
    let landing_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(2)
            .burst_size(10)
            .key_extractor(SmartIpKeyExtractor)
            .use_headers()
            .finish()
            .expect("Failed to create landing beacon rate limit config"),
    );

    // Sensitive auth routes with rate limiting. /refresh is split out into its own bucket
    // (refresh_rate_limit) so background SPA refresh calls can't drain the /login bucket.
    let auth_routes_shared = Router::new()
        .route("/login", post(identity_routes::login_handler))
        .route("/logout", post(identity_routes::logout_handler))
        .route(
            "/password-reset/request",
            post(identity_routes::request_password_reset_handler),
        )
        .route(
            "/password-reset/confirm",
            post(identity_routes::reset_password_handler),
        )
        .route(
            "/register",
            post(identity_routes::register_handler).layer(GovernorLayer::new(register_rate_limit)),
        )
        .route("/confirm/{token}", get(identity_routes::confirm_handler))
        .route(
            "/signup-intent",
            get(identity_routes::signup_intent_handler)
                .delete(identity_routes::signup_intent_discard_handler),
        )
        .route("/wallet/challenge", post(identity_routes::wallet_challenge_handler))
        .route("/wallet/verify", post(identity_routes::wallet_verify_handler))
        .merge(identity_routes::oauth_routes())
        .layer(GovernorLayer::new(auth_rate_limit));

    let refresh_routes = Router::new()
        .route("/refresh", post(identity_routes::refresh_handler))
        .layer(GovernorLayer::new(refresh_rate_limit));

    let auth_routes = auth_routes_shared.merge(refresh_routes);

    // Affiliate routes with rate limiting
    let affiliate_routes = Router::new()
        .route("/register", post(affiliate_register_handler))
        .route(
            "/register-onchain",
            post(affiliate_register_onchain_handler),
        )
        .route("/leaderboard", get(affiliate_leaderboard_handler))
        .route("/me/tree", get(affiliate_me_tree_handler))
        .route("/me/analytics", get(affiliate_me_analytics_handler))
        .route("/payouts/balance", get(affiliate_payouts_balance_handler))
        .route("/payouts/history", get(affiliate_payouts_history_handler))
        .route(
            "/payouts/withdraw",
            post(affiliate_payouts_withdraw_handler),
        )
        .layer(GovernorLayer::new(affiliate_rate_limit));

    // Reseller payout routes (auth-gated, merged with reseller public routes)
    let reseller_payouts_routes = Router::new()
        .route("/me/analytics", get(reseller_me_analytics_handler))
        .route("/payouts/balance", get(reseller_payouts_balance_handler))
        .route("/payouts/history", get(reseller_payouts_history_handler))
        .route("/payouts/withdraw", post(reseller_payouts_withdraw_handler));

    // Reseller routes with rate limiting
    let reseller_public_routes = reseller_routes::public_routes()
        .merge(reseller_payouts_routes)
        .layer(GovernorLayer::new(reseller_rate_limit));

    let newsletter_routes = Router::new()
        .route("/subscribe", post(email_service::subscribe_newsletter))
        .route("/unsubscribe", post(email_service::unsubscribe_newsletter))
        .layer(GovernorLayer::new(public_rate_limit.clone()));

    // Public legal channels: the signed unsubscribe link in marketing email
    // and copyright notices.
    let compliance_routes = Router::new()
        .route(
            "/api/email/unsubscribe",
            get(email_service::unsubscribe_page).post(email_service::unsubscribe_confirm),
        )
        .route("/api/copyright/notices", post(copyright::submit_notice))
        .layer(GovernorLayer::new(public_rate_limit.clone()));

    let freebies_routes = Router::new()
        .route("/send", post(email_service::send_freebies_email))
        .layer(GovernorLayer::new(public_rate_limit.clone()));

    let business_routes = Router::new()
        .route("/request", post(business_leads::submit_business_request))
        .layer(GovernorLayer::new(public_rate_limit));

    let admin_trap = Arc::new(admin_trap::AdminTrap::new());

    let admin_routes = Router::new()
        .route("/status", get(admin_status))
        .route("/copyright/notices", get(copyright::admin_list))
        .route(
            "/copyright/notices/{id}/decision",
            post(copyright::admin_decide),
        )
        .route("/blog/posts", get(blog::list_admin_posts))
        .route("/blog/posts", post(blog::create_admin_post))
        .route("/blog/posts/{slug}", put(blog::update_admin_post))
        .route("/blog/posts/{slug}", delete(blog::delete_admin_post))
        .route(
            "/announcements",
            get(announcements::list_admin_announcements),
        )
        .route(
            "/announcements",
            post(announcements::create_admin_announcement),
        )
        .route(
            "/announcements/{slug}",
            delete(announcements::delete_admin_announcement),
        )
        .route(
            "/newsletter/subscribers",
            get(email_service::list_newsletter_subscribers),
        )
        .route("/email/campaigns", post(email_service::send_campaign))
        .route("/email/campaigns", get(email_service::list_campaigns))
        .route(
            "/email/campaigns/{id}/variants",
            get(email_service::campaign_variant_report),
        )
        .merge(billing_routes::admin_routes())
        .route(
            "/business-metrics",
            get(business_metrics::list_business_metrics),
        )
        .route(
            "/business-metrics",
            post(business_metrics::upsert_business_metric),
        )
        .route(
            "/business-metrics/{month}",
            get(business_metrics::get_business_metric),
        )
        .route(
            "/business-metrics/{month}",
            delete(business_metrics::delete_business_metric),
        )
        .route("/analytics", get(analytics::analytics_overview))
        .route(
            "/analytics/affiliates",
            get(admin_affiliate_analytics_handler),
        )
        .route(
            "/business-leads",
            get(business_leads::list_business_leads_admin),
        )
        .route("/users", get(admin_list_users_handler))
        .route("/users/{id}", get(admin_get_user_handler))
        .route("/users/{id}", put(admin_update_user_handler))
        .route("/users/{id}", delete(admin_delete_user_handler))
        .route("/users/{id}/bots", get(admin_list_user_bots_handler))
        .route("/users/{id}/bots", post(admin_create_user_bot_handler))
        .route(
            "/users/{user_id}/bots/{bot_id}",
            get(admin_get_user_bot_handler),
        )
        .route(
            "/users/{user_id}/bots/{bot_id}",
            put(admin_update_user_bot_handler),
        )
        .route(
            "/users/{id}/audit-events",
            get(admin_list_user_audit_handler),
        )
        .route("/compliance/audit", get(admin_compliance_audit_handler))
        .route(
            "/compliance/audit/export",
            get(admin_compliance_audit_export_handler),
        )
        .route(
            "/compliance/audit/verify",
            get(admin_compliance_audit_verify_handler),
        )
        .route(
            "/users/{user_id}/bots/{bot_id}",
            delete(admin_delete_user_bot_handler),
        )
        .route(
            "/security/self/reset-login-device",
            post(admin_reset_own_login_device_handler),
        )
        .route(
            "/security/admin-login-approvals",
            get(admin_list_login_approvals_handler),
        )
        .route(
            "/security/admin-login-approvals/{request_id}/approve",
            post(admin_approve_login_approval_handler),
        )
        .route(
            "/db/postgres/query-stats",
            get(admin_pg_query_stats_handler),
        )
        .route(
            "/db/cassandra/diagnostics",
            get(admin_cassandra_diagnostics_handler),
        )
        .route(
            "/db/valkey/diagnostics",
            get(admin_valkey_diagnostics_handler),
        )
        .route("/leads/hot", get(admin_hot_leads_handler))
        .route(
            "/marketing-links",
            get(marketing_links::admin_list_links).post(marketing_links::admin_create_link),
        )
        .route(
            "/marketing-links/{id}",
            delete(marketing_links::admin_delete_link),
        )
        .route(
            "/marketing-links/{code}/visitors",
            get(marketing_links::admin_link_visitors),
        )
        .route(
            "/marketing-links/{code}/timeseries",
            get(marketing_links::admin_link_timeseries),
        )
        .route("/affiliate/link", post(affiliate_link_handler))
        .route(
            "/marketplace/strategies",
            get(admin_marketplace_list_handler),
        )
        .route(
            "/marketplace/strategies/{id}",
            put(admin_marketplace_update_handler).delete(admin_marketplace_delete_handler),
        )
        .route(
            "/marketplace/purchases/{id}/complete",
            post(admin_complete_purchase_handler),
        )
        .route(
            "/notifications/broadcast",
            post(notification_service::admin_broadcast_handler),
        )
        .route(
            "/notifications/incidents",
            post(notification_service::admin_incident_create_handler)
                .get(notification_service::incidents_handler),
        )
        .route(
            "/affiliates/whitelist",
            get(admin_list_affiliate_whitelist_handler),
        )
        .route(
            "/affiliates/whitelist",
            post(admin_upsert_affiliate_whitelist_handler),
        )
        .route(
            "/affiliates/whitelist/delete",
            post(admin_delete_affiliate_whitelist_handler),
        )
        .route(
            "/affiliates/owed-by-coin",
            get(admin_affiliate_owed_by_coin_handler),
        )
        .route("/payouts", get(admin_list_payouts_handler))
        .route("/payouts/{id}/approve", post(admin_approve_payout_handler))
        .route(
            "/payouts/{id}/processing",
            post(admin_processing_payout_handler),
        )
        .route(
            "/payouts/{id}/mark-paid",
            post(admin_mark_paid_payout_handler),
        )
        .route("/payouts/{id}/reject", post(admin_reject_payout_handler))
        .route(
            "/payouts/{id}/send-paypal",
            post(admin_send_paypal_payout_handler),
        )
        .route(
            "/payouts/{id}/sync-paypal",
            post(admin_sync_paypal_payout_handler),
        )
        .merge(reseller_routes::admin_routes())
        .layer(GovernorLayer::new(admin_rate_limit))
        .layer(middleware::from_fn(admin_auth_middleware));

    // Create router
    let app = Router::new()
        // Liveness probe — used by Dokploy/Traefik healthchecks,
        // UptimeRobot, and k6 load tests. Intentionally cheap: no DB,
        // no Valkey hit, just "the process is up and serving HTTP".
        .route("/health", get(|| async { "ok" }))
        // Public trackable marketing-link redirect: records a click (with the
        // browser-sent params) and 302s to the campaign target. Not language-
        // prefixed (the `l` segment is outside lang_redirect's app routes).
        .route("/l/{code}", get(marketing_links::redirect_and_track))
        // Landing beacon for the redirect above: the SPA posts here once the
        // campaign target has actually rendered, which is what separates a real
        // page view from a redirect served to a bot. Public and CSRF-exempt
        // (the `/api/public/` prefix) because the visitor is anonymous, and
        // rate-limited so it cannot be used to pad a campaign's numbers.
        .route(
            "/api/public/marketing-links/landing",
            post(marketing_links::track_landing)
                .layer(GovernorLayer::new(landing_rate_limit)),
        )
        // Rate-limited auth routes
        .nest("/api/auth", auth_routes)
        .route(
            "/api/users/me",
            get(identity_routes::current_user_handler)
                .put(identity_routes::current_user_update_handler)
                .delete(current_user_delete_handler),
        )
        .route(
            "/api/users/me/mfa/totp/setup",
            post(identity_routes::current_user_totp_setup_handler),
        )
        .route(
            "/api/users/me/mfa/totp/verify",
            post(identity_routes::current_user_totp_verify_handler),
        )
        .route(
            "/api/users/me/mfa/totp",
            delete(identity_routes::current_user_totp_disable_handler),
        )
        .route(
            "/api/users/me/identities",
            get(identity_routes::identities_list_handler)
                .delete(identity_routes::identity_unlink_handler),
        )
        .route(
            "/api/users/me/identities/wallet",
            post(identity_routes::identity_wallet_link_handler),
        )
        .route(
            "/api/users/me/re-auth/wallet/challenge",
            post(identity_routes::wallet_action_challenge_handler),
        )
        .route(
            "/api/users/me/re-auth/wallet/verify",
            post(identity_routes::wallet_action_verify_handler),
        )
        .route("/api/users/me/export", get(current_user_export_handler))
        .route("/api/users/me/consent", post(current_user_consent_handler))
        // Durable live-trading risk acknowledgement. Proxies to the bot service,
        // which is the server-side source of truth the live-trading guard reads.
        // Without this route the same-origin POST 405s and the WASM client falls
        // back to a `:5000` URL the page CSP blocks.
        .route(
            "/api/users/me/risk-acknowledge",
            post(proxy_risk_acknowledge),
        )
        .route(
            "/api/trial/activate",
            post(identity_routes::trial_activate_handler),
        )
        .route(
            "/api/promos/blofin/redeem",
            post(blofin_promo::redeem_handler),
        )
        .route(
            "/api/promos/blofin/status",
            get(blofin_promo::status_handler),
        )
        .route(
            "/api/notifications/preferences",
            get(notification_service::preferences_handler)
                .put(notification_service::preferences_update_handler),
        )
        .route(
            "/api/notifications/history",
            get(notification_service::history_handler),
        )
        .route(
            "/api/notifications/inbox",
            get(notification_service::inbox_handler),
        )
        .route(
            "/api/notifications/inbox/read",
            post(notification_service::inbox_read_handler),
        )
        .route(
            "/api/notifications/test",
            post(notification_service::test_handler),
        )
        .route(
            "/api/notifications/incidents",
            get(notification_service::incidents_handler),
        )
        .route(
            "/api/notifications/price-alerts",
            get(notification_service::price_alerts_list_handler)
                .post(notification_service::price_alerts_create_handler),
        )
        .route(
            "/api/notifications/price-alerts/{id}",
            delete(notification_service::price_alerts_delete_handler),
        )
        .route("/api/bots", get(proxy_get_bots))
        .route("/api/bots", post(proxy_create_bot))
        .route("/api/bots/{id}", get(proxy_get_bot))
        .route("/api/bots/{id}", put(proxy_update_bot))
        .route("/api/bots/{id}", delete(proxy_delete_bot))
        .route("/api/bots/{id}/start", post(proxy_start_bot))
        .route("/api/bots/{id}/stop", post(proxy_stop_bot))
        .route("/api/bots/{id}/performance", get(proxy_bot_performance))
        .route(
            "/api/bots/{id}/technical-indicators",
            get(proxy_bot_technical_indicators),
        )
        .route("/api/bots/{id}/decisions", get(proxy_bot_decisions))
        .route("/api/bots/indicators", get(list_indicators))
        // Bot data surfaces the dashboard reads directly (strategy live state,
        // metrics, ML, the market/sentiment catalogue). One allowlisted
        // passthrough instead of a hand-written proxy per endpoint; without
        // these routes the calls fell through to index.html.
        // Account-wide reads (analytics page, dashboard cockpit, bot terminal)
        // and the shared strategy x pair grid.
        .route("/api/account/performance", get(proxy_bot_data))
        .route("/api/account/activity", get(proxy_bot_data))
        .route("/api/account/analytics", get(proxy_bot_data))
        .route("/api/account/bot-terminal", get(proxy_bot_data))
        .route("/api/strategy-matrix", get(proxy_bot_data))
        .route("/api/bots/ml/features", get(proxy_bot_data))
        .route("/api/bots/{id}/metrics", get(proxy_bot_data))
        .route("/api/bots/{id}/analytics", get(proxy_bot_data))
        .route("/api/bots/{id}/orders", get(proxy_bot_data))
        .route("/api/bots/{id}/grid", get(proxy_bot_data))
        .route("/api/bots/{id}/donchian", get(proxy_bot_data))
        .route("/api/bots/{id}/market-making", get(proxy_bot_data))
        .route("/api/bots/{id}/ml/status", get(proxy_bot_data))
        .route("/api/bots/{id}/ml/train", post(proxy_bot_data))
        .route("/api/bots/{id}/ml/predict", post(proxy_bot_data))
        .route("/api/bots/{id}/ml/backtest", post(proxy_bot_data))
        .route("/api/market/{*rest}", get(proxy_bot_data).post(proxy_bot_data))
        // Market intelligence is calculated by the bot service from the
        // deployment-recorded OI/liquidation dataset. Keep browser access
        // same-origin and forward the user's session token.
        .route(
            "/api/market-intelligence/overview",
            get(proxy_market_intelligence_overview),
        )
        // Explainable market setups are computed by the bot service beside the
        // indicator screener. Keep this same-origin proxy so browser clients
        // never need to know the internal service address.
        .route("/api/setup-scanner/scan", post(proxy_setup_scanner_scan))
        // Arbitrage service (AgonTrade_Arbitrage container). Same-origin
        // reverse proxy: the dashboard's Arbitrage panel calls
        // /api/arbitrage/... and we forward to the container with the caller's
        // access token. See `arbitrage_proxy`.
        .route("/api/arbitrage/{*rest}", any(arbitrage_proxy::proxy))
        // Anonymous, delayed slice of the arbitrage terminal for the landing
        // page hero. Served from memory; see `public_terminal`.
        .route("/api/public/terminal-preview", get(public_terminal::handler))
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
        .route(
            "/api/monte-carlo/bot/{bot_id}",
            get(proxy_monte_carlo_list_bot),
        )
        // Backtests
        .route("/api/backtests", post(proxy_backtest_create))
        .route("/api/backtests/{id}", get(proxy_backtest_get))
        .route("/api/backtests/bot/{bot_id}", get(proxy_backtest_list_bot))
        // Walk-forward robustness analysis (rolling K-segment OOS test)
        .route("/api/walk-forward", post(proxy_walk_forward_create))
        .route(
            "/api/walk-forward/bot/{bot_id}",
            get(proxy_walk_forward_list_bot),
        )
        // Unified research report: full validation battery + APPROVED /
        // REJECTED / NEEDS_MORE_DATA decision, composed on the bot service.
        .route("/api/research-report", post(proxy_research_report_create))
        // Strategy entities: the research-lifecycle spine on the bot service
        // (research → validated → paper → live → deprecated, server-enforced).
        // Pure passthroughs — lifecycle rejections carry actionable JSON
        // bodies that must reach the client verbatim.
        .route(
            "/api/strategies",
            post(proxy_strategy_create).get(proxy_strategies_list),
        )
        .route(
            "/api/strategies/{id}",
            get(proxy_strategy_get).patch(proxy_strategy_update),
        )
        .route(
            "/api/strategies/{id}/transition",
            post(proxy_strategy_transition),
        )
        .route("/api/strategies/{id}/events", get(proxy_strategy_events))
        .route("/api/strategies/{id}/runs", get(proxy_strategy_runs))
        .route("/api/research-log", get(proxy_research_log))
        // Research data layer: series catalog, IC feature screen, user datasets.
        // Payloads stay serde_json::Value end-to-end (no typed FeatureSpec
        // mirror here — same flatten-passthrough philosophy as bot configs).
        .route("/api/research/catalog", get(proxy_research_catalog))
        .route(
            "/api/research/feature-screen",
            post(proxy_research_feature_screen),
        )
        .route(
            "/api/datasets",
            post(proxy_dataset_upload)
                .get(proxy_datasets_list)
                .layer(axum::extract::DefaultBodyLimit::max(110_000_000)),
        )
        .route("/api/datasets/{id}", delete(proxy_dataset_delete))
        // Broker data
        .route("/api/brokers", get(proxy_brokers))
        .route(
            "/api/exchanges/{slug}/connect-guide",
            get(exchange_connect_routes::connect_guide_handler),
        )
        .route("/api/brokers/symbols", get(proxy_broker_symbols))
        .route("/api/brokers/market-data", get(proxy_broker_market_data))
        .route("/api/brokers/leverage", post(proxy_broker_set_leverage))
        .route("/api/brokers/positions", get(proxy_broker_positions))
        // Portfolio
        .route("/api/portfolio", get(proxy_portfolio_summary))
        .route("/api/portfolio/sync", post(proxy_portfolio_sync))
        .route(
            "/api/portfolio/sources",
            get(proxy_portfolio_list_sources).post(proxy_portfolio_add_source),
        )
        .route(
            "/api/portfolio/sources/{source_id}",
            delete(proxy_portfolio_delete_source),
        )
        .route(
            "/api/portfolio/sources/{source_id}/sync",
            post(proxy_portfolio_sync_one_source),
        )
        .route("/api/portfolio/holdings", get(proxy_portfolio_holdings))
        .route(
            "/api/portfolio/onchain/investments",
            get(proxy_portfolio_list_onchain).post(proxy_portfolio_add_onchain),
        )
        .route(
            "/api/portfolio/opportunities",
            get(proxy_portfolio_opportunities),
        )
        .route(
            "/api/portfolio/opportunities/simulate",
            post(proxy_portfolio_simulate),
        )
        .route(
            "/api/portfolio/holdings/{holding_id}",
            patch(proxy_portfolio_patch_holding).delete(proxy_portfolio_delete_holding),
        )
        // Rebalance plans
        .route(
            "/api/rebalance",
            get(proxy_rebalance_list).post(proxy_rebalance_create),
        )
        .route(
            "/api/rebalance/{plan_id}",
            put(proxy_rebalance_update).delete(proxy_rebalance_delete),
        )
        .route(
            "/api/rebalance/{plan_id}/execute",
            post(proxy_rebalance_execute),
        )
        // Credentials
        .route("/api/credentials", get(proxy_list_credentials))
        .route("/api/credentials", post(proxy_create_credential))
        .route(
            "/api/brokers/hyperliquid/agent/prepare",
            post(proxy_hyperliquid_agent_prepare),
        )
        .route(
            "/api/brokers/hyperliquid/agent/confirm",
            post(proxy_hyperliquid_agent_confirm),
        )
        .route(
            "/api/brokers/pacifica/agent/prepare",
            post(proxy_pacifica_agent_prepare),
        )
        .route(
            "/api/brokers/pacifica/agent/confirm",
            post(proxy_pacifica_agent_confirm),
        )
        .route(
            "/api/credentials/{id}/rotate",
            post(proxy_rotate_credential),
        )
        .route(
            "/api/credentials/{id}/reveal",
            get(proxy_reveal_credential),
        )
        .route("/api/credentials/{id}", delete(proxy_revoke_credential))
        // Risk
        .route("/api/risk/limits", get(proxy_get_risk_limits))
        .route("/api/risk/limits", post(proxy_upsert_risk_limits))
        // Reports
        .route("/api/reports/trades", get(proxy_report_trades))
        .route("/api/reports/trades.csv", get(proxy_report_trades_csv))
        // Audit
        .route("/api/audit/events", get(proxy_audit_events))
        .route(
            "/api/orders/{order_id}/lifecycle",
            get(proxy_order_lifecycle),
        )
        // Orgs
        .route("/api/orgs", post(proxy_create_org))
        .route("/api/orgs", get(proxy_list_orgs))
        .route("/api/orgs/{org_id}/members", get(proxy_list_org_members))
        .route("/api/orgs/{org_id}/members", post(proxy_add_org_member))
        .route(
            "/api/orgs/{org_id}/members/{member_id}",
            put(proxy_update_org_member),
        )
        .route(
            "/api/orgs/{org_id}/members/{member_id}",
            delete(proxy_remove_org_member),
        )
        // Enterprise / org: governance policy + four-eyes go-live approvals
        .route(
            "/api/orgs/{org_id}/policy",
            get(proxy_get_org_policy).put(proxy_put_org_policy),
        )
        .route(
            "/api/orgs/{org_id}/strategy-approvals",
            get(proxy_list_strategy_approvals).post(proxy_create_strategy_approval),
        )
        // Org research workspace (team view with per-member attribution)
        .route(
            "/api/orgs/{org_id}/research-log",
            get(proxy_org_research_log),
        )
        .route(
            "/api/orgs/{org_id}/strategies",
            get(proxy_org_strategies),
        )
        .route(
            "/api/orgs/{org_id}/members/{owner_id}/strategies/{strategy_id}/runs",
            get(proxy_org_member_strategy_runs),
        )
        .route("/api/orgs/{org_id}/datasets", get(proxy_org_datasets))
        // Enterprise / org: audit export + tamper-evidence + per-org SLA
        .route(
            "/api/orgs/{org_id}/audit/export",
            get(proxy_org_audit_export),
        )
        .route(
            "/api/orgs/{org_id}/audit/verify-chain",
            get(proxy_org_audit_verify_chain),
        )
        .route("/api/orgs/{org_id}/sla", get(proxy_org_sla))
        // SCIM 2.0 provisioning passthrough (IdPs authenticate with an org
        // API key; the bot enforces admin role + Enterprise tier).
        .route(
            "/api/orgs/{org_id}/scim/v2/Users",
            get(proxy_scim_list).post(proxy_scim_create),
        )
        .route(
            "/api/orgs/{org_id}/scim/v2/Users/{member_id}",
            get(proxy_scim_get)
                .patch(proxy_scim_patch)
                .put(proxy_scim_patch)
                .delete(proxy_scim_delete),
        )
        // Fund investor accounting
        .route(
            "/api/funds/{fund_id}/investors",
            get(proxy_fund_investors),
        )
        .route(
            "/api/funds/{fund_id}/accounts/{managed_account_id}/statement",
            get(proxy_fund_statement),
        )
        // Fee settlement: accrue → invoice → settle.
        .route(
            "/api/funds/payment-methods",
            get(proxy_fund_payment_methods),
        )
        .route(
            "/api/funds/{fund_id}/accounts/{managed_account_id}/ledger",
            get(proxy_fund_ledger),
        )
        .route(
            "/api/funds/{fund_id}/accounts/{managed_account_id}/invoices",
            post(proxy_fund_issue_invoice),
        )
        .route("/api/funds/{fund_id}/invoices", get(proxy_fund_invoices))
        .route(
            "/api/funds/{fund_id}/invoices/{invoice_id}",
            get(proxy_fund_invoice_detail),
        )
        .route(
            "/api/funds/{fund_id}/invoices/{invoice_id}/payments",
            post(proxy_fund_record_payment),
        )
        .route(
            "/api/funds/{fund_id}/invoices/{invoice_id}/void",
            post(proxy_fund_void_invoice),
        )
        // Client-deliverable research report artifact (HTML passthrough)
        .route(
            "/api/research-report/export",
            get(proxy_research_report_export),
        )
        // Enterprise / org: branding (white-label)
        .route(
            "/api/orgs/{org_id}/branding",
            get(proxy_get_org_branding).put(proxy_update_org_branding),
        )
        // Enterprise / org: SAML IdP config (authenticated CRUD) + in-app metadata view.
        // The public SAML browser flow (login/acs/sls/metadata for the IdP) is
        // routed straight to the bot by Traefik, not here.
        .route(
            "/api/orgs/{org_id}/sso/saml",
            get(proxy_get_org_saml)
                .put(proxy_upsert_org_saml)
                .patch(proxy_patch_org_saml)
                .delete(proxy_delete_org_saml),
        )
        .route(
            "/api/orgs/{org_id}/sso/saml/metadata.xml",
            get(proxy_get_org_saml_metadata),
        )
        // Enterprise / org: trading desks
        .route(
            "/api/orgs/{org_id}/desks",
            post(proxy_create_desk).get(proxy_list_desks),
        )
        .route(
            "/api/orgs/{org_id}/desks/{desk_id}",
            get(proxy_get_desk)
                .patch(proxy_update_desk)
                .delete(proxy_delete_desk),
        )
        .route(
            "/api/orgs/{org_id}/desks/{desk_id}/bots",
            get(proxy_list_desk_bots).post(proxy_assign_bot_to_desk),
        )
        .route(
            "/api/orgs/{org_id}/desks/{desk_id}/bots/{bot_id}",
            delete(proxy_unassign_bot_from_desk),
        )
        // Enterprise / org: webhook subscriptions
        .route(
            "/api/orgs/{org_id}/webhooks",
            post(proxy_create_webhook).get(proxy_list_webhooks),
        )
        .route(
            "/api/orgs/{org_id}/webhooks/{webhook_id}",
            get(proxy_get_webhook)
                .patch(proxy_update_webhook)
                .delete(proxy_delete_webhook),
        )
        .route(
            "/api/orgs/{org_id}/webhooks/{webhook_id}/rotate-secret",
            post(proxy_rotate_webhook_secret),
        )
        .route(
            "/api/orgs/{org_id}/webhooks/{webhook_id}/test",
            post(proxy_test_webhook),
        )
        .route(
            "/api/orgs/{org_id}/webhooks/{webhook_id}/deliveries",
            get(proxy_list_webhook_deliveries),
        )
        .route(
            "/api/orgs/{org_id}/webhooks/deliveries/{delivery_id}/retry",
            post(proxy_retry_webhook_delivery),
        )
        // Enterprise / org: API keys (SDK auth)
        .route(
            "/api/orgs/{org_id}/api-keys",
            post(proxy_create_api_key).get(proxy_list_api_keys),
        )
        .route(
            "/api/orgs/{org_id}/api-keys/{key_id}",
            delete(proxy_revoke_api_key),
        )
        // Enterprise / org: per-org limits (read-only here; writes are internal-admin)
        .route(
            "/api/orgs/{org_id}/limits/exchanges",
            get(proxy_get_org_exchange_cap),
        )
        .route(
            "/api/orgs/{org_id}/limits/retention",
            get(proxy_get_org_audit_retention),
        )
        .route(
            "/api/orgs/{org_id}/limits/users",
            get(proxy_get_org_user_cap),
        )
        // Live engine SLA
        .route("/api/sla", get(proxy_get_sla))
        // Copy trading
        .route("/api/copy-trading", post(proxy_copy_trading_create))
        .route("/api/copy-trading", get(proxy_copy_trading_list))
        .route("/api/copy-trading/sources", get(proxy_copy_trading_sources))
        .route(
            "/api/copy-trading/sources/{source_bot_id}/follow",
            post(proxy_copy_trading_follow_source),
        )
        .route(
            "/api/copy-trading/featured/{leader_id}/follow",
            post(proxy_copy_trading_follow_featured_leader),
        )
        .route("/api/copy-trading/{id}", get(proxy_copy_trading_get))
        .route("/api/copy-trading/{id}", put(proxy_copy_trading_update))
        .route("/api/copy-trading/{id}", delete(proxy_copy_trading_delete))
        // Sniper
        .route("/api/sniper", post(proxy_sniper_create))
        .route("/api/sniper", get(proxy_sniper_list))
        .route("/api/sniper/{id}", get(proxy_sniper_get))
        .route("/api/sniper/{id}", put(proxy_sniper_update))
        .route("/api/sniper/{id}", delete(proxy_sniper_delete))
        // Curated strategy library (public, read-only) — proxied so the
        // same-origin fetch from the strategy picker / Trading Presets page gets
        // the catalog instead of falling through to the SPA (which returned HTML
        // and showed "couldn't load the built-in strategies").
        .route("/api/strategy-library", get(proxy_strategy_library))
        // Swaps (public)
        .route("/api/public/tokens", get(proxy_public_tokens))
        .route("/api/public/prices", get(proxy_public_prices))
        .route(
            "/api/public/copy-trading/sources",
            get(proxy_public_copy_trading_sources),
        )
        .route("/api/public/gas", get(proxy_public_gas))
        .route("/api/public/quote", post(proxy_public_quote))
        .route("/api/public/estimate", post(proxy_public_estimate))
        .route("/api/solana/quote", post(proxy_solana_quote))
        .route("/api/solana/swap", post(proxy_solana_swap))
        .route("/api/solana/status/{signature}", get(proxy_solana_status))
        .route("/api/evm/chains", get(proxy_evm_chains))
        .route("/api/evm/quote", post(proxy_evm_quote))
        .route("/api/evm/pool-check", get(proxy_evm_pool_check))
        .route("/api/graveyard/report", get(proxy_graveyard))
        .route("/api/graveyard/token/{id}", get(proxy_graveyard))
        .route("/api/graveyard/wallet/{id}", get(proxy_graveyard))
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
        // Agent onboarding: an AI agent told "read <site>/SKILL.md" learns
        // how to get a key and call the product APIs below.
        .route("/SKILL.md", get(serve_agent_skill))
        .route("/skill.md", get(serve_agent_skill))
        // Remote MCP server over the same product APIs (see mcp.rs).
        .route("/mcp", post(mcp::post_handler).get(mcp::get_handler))
        // Productized APIs (catalog + sales controls + dual auth runtime routes)
        .route("/api/products/catalog", get(proxy_products_catalog))
        .route(
            "/api/products/keys",
            post(proxy_products_create_key).get(proxy_products_list_keys),
        )
        .route(
            "/api/products/keys/{key_id}",
            delete(proxy_products_revoke_key),
        )
        .route("/api/products/credits", get(proxy_products_get_credits))
        .route(
            "/api/products/credits/purchase",
            post(proxy_products_purchase_credits),
        )
        .route(
            "/api/products/dex/evm/quote",
            post(proxy_products_dex_evm_quote),
        )
        .route(
            "/api/products/dex/solana/quote",
            post(proxy_products_dex_solana_quote),
        )
        .route(
            "/api/products/portfolio/summary",
            get(proxy_products_portfolio_summary),
        )
        .route(
            "/api/products/portfolio/sync",
            post(proxy_products_portfolio_sync),
        )
        .route(
            "/api/products/research/monte-carlo",
            post(proxy_products_research_monte_carlo),
        )
        .route(
            "/api/products/research/monte-carlo/{id}",
            get(proxy_products_research_monte_carlo_get),
        )
        .route(
            "/api/products/research/monte-carlo/bot/{bot_id}",
            get(proxy_products_research_monte_carlo_list_bot),
        )
        .route(
            "/api/products/research/backtests",
            post(proxy_products_research_backtests),
        )
        .route(
            "/api/products/research/backtests/{id}",
            get(proxy_products_research_backtests_get),
        )
        .route(
            "/api/products/research/backtests/bot/{bot_id}",
            get(proxy_products_research_backtests_list_bot),
        )
        .merge(billing_routes::public_routes())
        .route("/api/blog/posts", get(blog::list_public_posts))
        .route(
            "/api/announcements",
            get(announcements::list_public_announcements),
        )
        .route(
            "/api/announcements/banner",
            get(announcements::active_banner),
        )
        .route(
            "/api/announcements/latest",
            get(announcements::latest_announcement),
        )
        .nest(
            "/api/email",
            Router::new()
                .route("/abandoned-cart", post(email_service::send_abandoned_cart))
                .layer(GovernorLayer::new(
                    GovernorConfigBuilder::default()
                        .per_second(1)
                        .burst_size(5)
                        .key_extractor(SmartIpKeyExtractor)
                        .use_headers()
                        .finish()
                        .expect("Failed to create email rate limit config"),
                )),
        )
        .route("/api/log", post(frontend_log_handler))
        .route("/api/agent/chat", post(agent_chat_handler))
        .route("/admin", get(admin_trap::page).post(admin_trap::submit))
        .route(
            "/{lang}/admin",
            get(admin_trap::page_localized).post(admin_trap::submit_localized),
        )
        .nest(ADMIN_API_PREFIX, admin_routes)
        .merge(compliance_routes)
        .nest("/api/newsletter", newsletter_routes)
        .nest("/api/freebies", freebies_routes)
        .nest("/api/free-tools", free_tools::routes())
        .nest("/api/business", business_routes)
        .nest("/api/affiliate", affiliate_routes)
        .nest("/api/reseller", reseller_public_routes)
        .route("/api/marketplace/strategies", get(marketplace_list_handler))
        .route(
            "/api/marketplace/strategies",
            post(marketplace_create_handler),
        )
        .route(
            "/api/marketplace/strategies/{id}",
            get(marketplace_get_handler),
        )
        .route(
            "/api/marketplace/strategies/{id}",
            put(marketplace_update_handler),
        )
        .route(
            "/api/marketplace/strategies/{id}",
            delete(marketplace_delete_handler),
        )
        .route(
            "/api/marketplace/strategies/{id}/copy",
            post(marketplace_copy_handler),
        )
        .route(
            "/api/marketplace/strategies/{id}/purchase",
            post(marketplace_purchase_handler),
        )
        .route(
            "/api/creator/payouts/balance",
            get(creator_payouts_balance_handler),
        )
        .route(
            "/api/creator/payouts/history",
            get(creator_payouts_history_handler),
        )
        .route(
            "/api/creator/payouts/withdraw",
            post(creator_payouts_withdraw_handler),
        )
        .route(
            "/api/marketplace/strategies/{id}/rate",
            post(marketplace_rate_handler),
        )
        .route(
            "/api/marketplace/strategies/{id}/ratings",
            get(marketplace_ratings_handler),
        )
        .route(
            "/api/marketplace/my-copies",
            get(marketplace_my_copies_handler),
        )
        .route("/api/config/referral", get(referral_config_handler))
        .route("/api/wallet/link", post(wallet_link_handler))
        .route("/api/wallet/authorize", post(wallet_authorize_handler))
        .route("/api/wallet/me", get(wallet_get_handler))
        .route("/api/marketplace/featured-leaders", get(featured_leaders_handler))
        // WebSocket proxy
        .route("/ws/{bot_id}", get(websocket_handler))
        .route(
            "/ws/public-copy/{bot_id}",
            get(public_copy_source_websocket_handler),
        )
        .layer(GovernorLayer::new(user_api_rate_limit))
        // Static assets
        .merge(frontend_assets)
        .merge(split_assets)
        .merge(static_assets)
        .merge(css_assets)
        .merge(image_assets)
        // Serve the Dioxus frontend (index.html and assets) as the router fallback
        .fallback_service(frontend_dir)
        // Middleware and extensions
        .layer(Extension(auth_service))
        .layer(Extension(api_client))
        .layer(Extension(agent_url))
        .layer(Extension(bot_user_sync))
        .layer(Extension(stripe_service))
        .layer(Extension(gateway_registry))
        .layer(Extension(crypto_service))
        .layer(Extension(crypto_base_url))
        .layer(Extension(blog_service))
        .layer(Extension(announcement_service))
        .layer(Extension(coupon_service))
        .layer(Extension(email_service))
        .layer(Extension(affiliate_service))
        .layer(Extension(reseller_service))
        .layer(Extension(payouts_service))
        .layer(Extension(paypal_payouts_service))
        .layer(Extension(marketplace_service))
        .layer(Extension(marketing_link_service))
        .layer(Extension(notification_service))
        .layer(Extension(wallet_service))
        .layer(Extension(featured_leaders_service))
        .layer(Extension(business_metrics_service))
        .layer(Extension(analytics_service))
        .layer(Extension(business_leads_service))
        .layer(Extension(admin_trap))
        // Security response headers (defense-in-depth). Applied to all HTML/API
        // responses produced by the inner routes. CSP is a safety net behind the
        // existing escaping (escapeHtml on admin renders) + server-side ammonia
        // sanitization of blog content. Notes on the directives:
        //   - script-src needs 'wasm-unsafe-eval' for the Rust WASM SPA. We keep
        //     'self' (no 'unsafe-inline'); the GTM and language-redirect snippets
        //     are served from same-origin /static/*.js so they satisfy 'self'.
        //     www.googletagmanager.com is allow-listed for the gtm.js loader.
        //   - style-src needs 'unsafe-inline' because the SPA emits inline style="".
        //   - frame-ancestors 'none' (+ X-Frame-Options) blocks clickjacking.
        //   - connect-src covers the same-origin gRPC-Web proxy and /ws, the live
        //     candle chart's exchange feeds (Binance REST + the Binance/Kraken/
        //     Coinbase/Bitstamp WebSockets it falls back through), and GTM/GA4
        //     beacons.
        //   - frame-src allows the GTM <noscript> fallback iframe.
        //   - upgrade-insecure-requests only over HTTPS; see content_security_policy.
        .layer(middleware::from_fn(content_security_policy))
        // HSTS is ignored by browsers over plain HTTP and for localhost, so it is
        // safe to send unconditionally; it only takes effect on the HTTPS origin.
        .layer(SetResponseHeaderLayer::overriding(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(cors)
        .layer(middleware::from_fn(csrf_middleware))
        // Dynamic responses only — every static asset under /assets, /static and
        // the SSG output is served from a pre-built .br/.gz beside it, so none of
        // them reach this layer.
        //
        // Two deviations from the defaults, both about CPU on a 0.30-core budget:
        //
        // `Fastest` instead of the default level. gzip's default is tuned for a
        // file you compress once and serve a million times; this compresses the
        // same JSON afresh on every request. Level 1 runs several times faster for
        // roughly a tenth worse ratio, and a tenth of an already-small JSON body is
        // not a number any client notices — where ratio genuinely matters, the
        // asset is precompressed ahead of time instead.
        //
        // A 1 KiB floor instead of the default 32 bytes. Below about a KiB the
        // compressed form rarely saves even one network packet, so the deflate
        // pass on the server and the inflate on the client buy nothing; small
        // JSON acknowledgements are the bulk of this server's replies.
        .layer(
            CompressionLayer::new()
                .quality(CompressionLevel::Fastest)
                .compress_when(SizeAbove::new(1024)),
        )
        // gRPC-Web interception MUST sit outside CompressionLayer so we
        // don't compress binary protobuf, and outside csrf_middleware
        // (which already exempts these paths anyway). It hijacks any
        // request whose path starts with `/agontrade.bot.` and
        // forwards it to the bot's gRPC port. See proxy_grpc_web.
        .layer(middleware::from_fn(grpc_web_intercept_middleware))
        // Language redirect runs as the outermost layer so an un-prefixed
        // SPA path (e.g. `/`, `/dashboard`) gets a 302 to `/{lang}/...` before
        // the static fallback ever sends an HTTP document. Eliminates the
        // pre-WASM client-side `window.location.replace` round trip.
        .layer(middleware::from_fn(lang_redirect::middleware));

    let grpc_addr =
        std::env::var("FRONTEND_GRPC_ADDR").unwrap_or_else(|_| "0.0.0.0:5002".to_string());
    let grpc_base_url = std::env::var("GRPC_PROXY_BASE_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:5000".to_string());
    let grpc_cors = build_grpc_cors_layer();

    tokio::spawn(async move {
        let addr = grpc_addr.parse().expect("Invalid FRONTEND_GRPC_ADDR");
        let service = grpc::grpc_service(grpc_base_url);

        if let Err(err) = tonic::transport::Server::builder()
            .accept_http1(true)
            .layer(tonic_web::GrpcWebLayer::new())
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
    println!("✅ AgonTrade running at http://0.0.0.0:5000");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}

// ------------------------------
// API Proxy Handlers
// ------------------------------

// Middleware that intercepts gRPC-Web POSTs (path prefix
// `/agontrade.bot.`) and reverse-proxies them to the bot's gRPC port
// (agontrade_BACKEND_GRPC_URL). Implemented as middleware because
// axum/matchit doesn't allow mixing literal text and a `{capture}`
// within a single path segment — `/agontrade.bot.{service}` never
// matches, so the request used to fall through to the static-file
// fallback and surface as 405 Allow: GET,HEAD.
async fn grpc_web_intercept_middleware(req: Request<Body>, next: Next) -> Response {
    let path = req.uri().path();
    let method = req.method().clone();
    if !path.starts_with("/agontrade.bot.") {
        tracing::trace!(
            path = %path,
            "grpc_intercept: path does not match prefix, passing through"
        );
        return next.run(req).await;
    }
    tracing::info!(
        path = %path,
        method = %method,
        "grpc_intercept: matched gRPC-Web prefix, taking over"
    );
    if method != Method::POST && method != Method::OPTIONS {
        tracing::warn!(
            path = %path,
            method = %method,
            "grpc_intercept: unexpected method for gRPC-Web; rejecting"
        );
        return (StatusCode::METHOD_NOT_ALLOWED, "gRPC-Web requires POST").into_response();
    }

    // CORS preflight is handled by the outer cors layer; if we get an
    // OPTIONS here it means the layer order is wrong. Echo a permissive
    // 204 just in case.
    if method == Method::OPTIONS {
        tracing::info!("grpc_intercept: OPTIONS preflight; returning 204");
        return StatusCode::NO_CONTENT.into_response();
    }

    let uri = req.uri().clone();
    let headers = req.headers().clone();

    // Buffer the whole body. gRPC-Web unary RPCs are tiny (a single
    // protobuf message), so this is cheap. Streaming RPCs would need
    // bidirectional forwarding — list_bots/list_brokers are unary, so
    // this covers the dashboard sidebar.
    let body_bytes = match axum::body::to_bytes(req.into_body(), 16 * 1024 * 1024).await {
        Ok(b) => b,
        Err(e) => {
            tracing::error!(error = %e, "grpc_intercept: failed to read request body");
            return (StatusCode::BAD_REQUEST, format!("body read error: {}", e)).into_response();
        }
    };

    proxy_grpc_web(method, uri, headers, body_bytes).await
}

async fn proxy_grpc_web(
    method: Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let base = std::env::var("agontrade_BACKEND_GRPC_URL").unwrap_or_else(|_| {
        tracing::warn!(
            "agontrade_BACKEND_GRPC_URL not set; defaulting to http://localhost:5001"
        );
        "http://localhost:5001".to_string()
    });
    let path_and_query = uri
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or(uri.path());
    let url = format!("{}{}", base.trim_end_matches('/'), path_and_query);

    tracing::info!(
        upstream_url = %url,
        method = %method,
        body_len = body.len(),
        "proxy_grpc_web: forwarding request"
    );

    let reqwest_method = match reqwest::Method::from_bytes(method.as_str().as_bytes()) {
        Ok(m) => m,
        Err(e) => {
            tracing::error!(error = %e, "proxy_grpc_web: invalid method");
            return StatusCode::BAD_REQUEST.into_response();
        }
    };

    // Hop-by-hop headers (per RFC 7230 §6.1) plus `host` and
    // `content-length`, which reqwest will set itself based on the body.
    const HOP_BY_HOP: &[&str] = &[
        "host",
        "content-length",
        "connection",
        "keep-alive",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailers",
        "transfer-encoding",
        "upgrade",
    ];

    let client = reqwest::Client::new();
    let mut req = client.request(reqwest_method, &url).body(body.to_vec());
    let mut forwarded_headers = Vec::new();
    for (name, value) in headers.iter() {
        let lower = name.as_str().to_ascii_lowercase();
        if HOP_BY_HOP.contains(&lower.as_str()) {
            continue;
        }
        req = req.header(name.as_str(), value);
        forwarded_headers.push(lower);
    }
    tracing::debug!(
        forwarded_headers = ?forwarded_headers,
        "proxy_grpc_web: header set assembled"
    );

    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            tracing::error!(
                error = %e,
                upstream_url = %url,
                is_connect = e.is_connect(),
                is_timeout = e.is_timeout(),
                "proxy_grpc_web: upstream connect/send failed"
            );
            return (StatusCode::BAD_GATEWAY, format!("upstream error: {}", e)).into_response();
        }
    };

    let status = resp.status();
    let upstream_headers = resp.headers().clone();
    tracing::info!(
        upstream_url = %url,
        upstream_status = %status,
        upstream_content_type = ?upstream_headers.get("content-type"),
        upstream_grpc_status = ?upstream_headers.get("grpc-status"),
        upstream_grpc_message = ?upstream_headers.get("grpc-message"),
        "proxy_grpc_web: upstream responded"
    );
    let bytes = match resp.bytes().await {
        Ok(b) => b,
        Err(e) => {
            tracing::error!(error = %e, "proxy_grpc_web: body read failed");
            return (StatusCode::BAD_GATEWAY, format!("read error: {}", e)).into_response();
        }
    };
    tracing::debug!(
        body_len = bytes.len(),
        "proxy_grpc_web: upstream body buffered"
    );

    let mut builder = Response::builder().status(status.as_u16());
    for (name, value) in upstream_headers.iter() {
        let lower = name.as_str().to_ascii_lowercase();
        if HOP_BY_HOP.contains(&lower.as_str()) {
            continue;
        }
        builder = builder.header(name.as_str(), value);
    }
    builder.body(Body::from(bytes)).unwrap_or_else(|e| {
        tracing::error!(error = %e, "proxy_grpc_web: response build failed");
        StatusCode::INTERNAL_SERVER_ERROR.into_response()
    })
}

async fn frontend_log_handler(Json(payload): Json<FrontendLog>) -> Result<StatusCode, StatusCode> {
    let message = redact_frontend_log_secrets(payload.message.trim());
    let clipped = if message.len() > 500 {
        format!("{}…", &message[..500])
    } else {
        message
    };
    println!(
        "[frontend/log][{}][{}] {}",
        payload.level.trim(),
        payload.source.trim(),
        clipped
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn agent_chat_handler(
    Extension(agent_url): Extension<Arc<String>>,
    Json(payload): Json<AgentChatRequest>,
) -> impl IntoResponse {
    let message = payload.message.trim().to_string();
    if message.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Message is required." })),
        )
            .into_response();
    }

    let client = reqwest::Client::new();
    let url = format!("{}/chat", agent_url.trim_end_matches('/'));
    match client
        .post(url)
        .json(&AgentChatRequest { message })
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => match resp.json::<AgentChatResponse>().await {
            Ok(body) => (StatusCode::OK, Json(serde_json::json!(body))).into_response(),
            Err(err) => (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": format!("Invalid agent response: {err}") })),
            )
                .into_response(),
        },
        Ok(resp) => {
            let status = resp.status();
            let detail = resp.text().await.unwrap_or_default();
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({
                    "error": format!("Agent returned HTTP {status}: {detail}")
                })),
            )
                .into_response()
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": format!("Agent unavailable: {err}") })),
        )
            .into_response(),
    }
}

fn redact_frontend_log_secrets(input: &str) -> String {
    let mut out = input.to_string();
    for key in [
        "password",
        "otp",
        "identifier",
        "email",
        "username",
        "access_token",
        "refresh_token",
        "token",
    ] {
        out = redact_query_key_value(&out, key);
    }
    out
}

fn redact_query_key_value(input: &str, key: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let key_pat = format!("{key}=");
    let key_bytes = key_pat.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if i + key_bytes.len() <= bytes.len()
            && bytes[i..i + key_bytes.len()].eq_ignore_ascii_case(key_bytes)
        {
            out.push_str(&input[i..i + key_bytes.len()]);
            out.push_str("[REDACTED]");
            i += key_bytes.len();
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c == '&' || c == ' ' || c == '|' || c == '#' {
                    break;
                }
                i += 1;
            }
            continue;
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

async fn affiliate_register_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Json(payload): Json<AffiliateRegisterRequest>,
) -> Result<Json<affiliate::AffiliateAttribution>, (StatusCode, String)> {
    // Validate affiliate address (non-empty, reasonable length)
    let affiliate_address = payload.affiliate_address.trim();
    if affiliate_address.is_empty() || affiliate_address.len() > 128 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid affiliate address".to_string(),
        ));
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
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Unable to verify subscription status".to_string(),
            )
        })?
    {
        return Err((
            StatusCode::CONFLICT,
            "User already has an active subscription".to_string(),
        ));
    }

    let record = affiliate_service
        .record_attribution(payload)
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
    chain: Option<String>,
}

#[derive(Serialize)]
struct AffiliateOnchainRegisterResponse {
    submitted: bool,
    tx_hash: Option<String>,
    skipped_reason: Option<String>,
    chain: Option<String>,
}

#[derive(Debug, Clone)]
struct ReferralOwnerConfig {
    chain: String,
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

    let attribution = affiliate_service
        .find_affiliate_for_email(&identity.email)
        .await;
    let Some(attribution) = attribution else {
        return Ok(Json(AffiliateOnchainRegisterResponse {
            submitted: false,
            tx_hash: None,
            skipped_reason: Some("no_registered_affiliate".to_string()),
            chain: payload.chain.clone(),
        }));
    };

    let referrer_address =
        parse_eth_address(attribution.affiliate_address.trim(), "affiliate_address")?;
    let cfg = load_referral_owner_config(payload.chain.as_deref())
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let tx_hash = submit_register_referral_owner_tx(&cfg, referral_address, referrer_address)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;

    Ok(Json(AffiliateOnchainRegisterResponse {
        submitted: true,
        tx_hash: Some(tx_hash),
        skipped_reason: None,
        chain: Some(cfg.chain),
    }))
}

#[derive(Deserialize)]
struct AffiliateLeaderboardQuery {
    limit: Option<i64>,
    sort_by: Option<String>,
    since_days: Option<i64>,
}

async fn affiliate_leaderboard_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Query(query): Query<AffiliateLeaderboardQuery>,
) -> Json<Vec<affiliate::AffiliateLeaderboardEntry>> {
    let limit = query.limit.unwrap_or(20);
    let sort_by = query
        .sort_by
        .as_deref()
        .map(affiliate::AffiliateLeaderboardSort::parse)
        .unwrap_or(affiliate::AffiliateLeaderboardSort::Referrals);
    Json(
        affiliate_service
            .get_leaderboard(limit, sort_by, query.since_days)
            .await,
    )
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
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid affiliate link".to_string(),
        ));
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

#[derive(Deserialize)]
struct AffiliateWhitelistDeleteRequest {
    email: String,
}

async fn admin_list_affiliate_whitelist_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
) -> Result<Json<Vec<AffiliateWhitelistEntry>>, StatusCode> {
    Ok(Json(affiliate_service.list_whitelist().await))
}

async fn admin_upsert_affiliate_whitelist_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Json(payload): Json<AffiliateWhitelistUpsertRequest>,
) -> Result<Json<AffiliateWhitelistEntry>, (StatusCode, String)> {
    affiliate_service
        .upsert_whitelist(payload)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))
}

async fn admin_delete_affiliate_whitelist_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Json(payload): Json<AffiliateWhitelistDeleteRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    affiliate_service
        .delete_whitelist(&payload.email)
        .await
        .map(|_| StatusCode::NO_CONTENT)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))
}

// --------------------------------
// Payouts handlers (Phase 1)
// --------------------------------

async fn affiliate_me_tree_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    headers: HeaderMap,
) -> Result<Json<affiliate::AffiliateDownlineResponse>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let attribution = affiliate_service
        .find_affiliate_for_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Affiliate not found".to_string()))?;
    Ok(Json(
        affiliate_service
            .get_downline(&attribution.affiliate_address)
            .await,
    ))
}

async fn affiliate_payouts_balance_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
) -> Result<Json<payouts::BalanceSummary>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let attribution = affiliate_service
        .find_affiliate_for_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Affiliate not found".to_string()))?;
    payouts_service
        .compute_balance(PrincipalType::Affiliate, &attribution.affiliate_address)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn affiliate_payouts_history_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
) -> Result<Json<Vec<payouts::PayoutRequestRecord>>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let attribution = affiliate_service
        .find_affiliate_for_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Affiliate not found".to_string()))?;
    Ok(Json(
        payouts_service
            .list_for_principal(PrincipalType::Affiliate, &attribution.affiliate_address)
            .await,
    ))
}

async fn affiliate_payouts_withdraw_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
    Json(payload): Json<WithdrawRequestPayload>,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let attribution = affiliate_service
        .find_affiliate_for_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Affiliate not found".to_string()))?;
    payouts_service
        .request_withdrawal(
            PrincipalType::Affiliate,
            &attribution.affiliate_address,
            payload,
        )
        .await
        .map(Json)
        .map_err(|e| (map_withdraw_error_status(&e), e))
}

async fn reseller_payouts_balance_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
) -> Result<Json<payouts::BalanceSummary>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let account = reseller_service
        .get_reseller_by_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;
    payouts_service
        .compute_balance(PrincipalType::Reseller, &account.reseller_id)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn reseller_payouts_history_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
) -> Result<Json<Vec<payouts::PayoutRequestRecord>>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let account = reseller_service
        .get_reseller_by_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;
    Ok(Json(
        payouts_service
            .list_for_principal(PrincipalType::Reseller, &account.reseller_id)
            .await,
    ))
}

async fn reseller_payouts_withdraw_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
    Json(payload): Json<WithdrawRequestPayload>,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let account = reseller_service
        .get_reseller_by_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;
    payouts_service
        .request_withdrawal(PrincipalType::Reseller, &account.reseller_id, payload)
        .await
        .map(Json)
        .map_err(|e| (map_withdraw_error_status(&e), e))
}

// --------------------------------
// Self-service analytics handlers
// --------------------------------

async fn affiliate_me_analytics_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    headers: HeaderMap,
) -> Result<Json<affiliate::AffiliateAnalytics>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let attribution = affiliate_service
        .find_affiliate_for_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Affiliate not found".to_string()))?;
    Ok(Json(
        affiliate_service
            .get_analytics(&attribution.affiliate_address)
            .await,
    ))
}

/// Admin-only program-wide affiliate analytics (gated by `admin_auth_middleware`
/// on the `/api/vault-9f3c7b` admin router, so no per-handler auth is needed).
async fn admin_affiliate_analytics_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
) -> Result<Json<affiliate::AdminAffiliateAnalytics>, (StatusCode, String)> {
    Ok(Json(affiliate_service.get_admin_analytics().await))
}

/// Treasury view: how much we still owe affiliates, grouped by payout coin, so
/// we know what balance of each coin to keep on hand.
async fn admin_affiliate_owed_by_coin_handler(
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
) -> Json<Vec<affiliate::AffiliateOwedByCoin>> {
    Json(affiliate_service.owed_by_coin().await)
}

async fn reseller_me_analytics_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
) -> Result<Json<reseller::ResellerAnalytics>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    let account = reseller_service
        .get_reseller_by_email(&identity.email)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;
    Ok(Json(
        reseller_service.get_analytics(&account.reseller_id).await,
    ))
}

#[derive(Deserialize)]
struct AdminPayoutsQuery {
    principal_type: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
}

async fn admin_list_payouts_handler(
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    Query(query): Query<AdminPayoutsQuery>,
) -> Json<Vec<payouts::PayoutRequestRecord>> {
    let principal_type = query
        .principal_type
        .as_deref()
        .and_then(PrincipalType::parse);
    let status = query.status.as_deref().and_then(PayoutStatus::parse);
    Json(
        payouts_service
            .list_admin(principal_type, status, query.limit.unwrap_or(100))
            .await,
    )
}

#[derive(Deserialize)]
struct AdminPayoutDecisionRequest {
    notes: Option<String>,
    tx_ref: Option<String>,
}

async fn admin_approve_payout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(payload): Json<AdminPayoutDecisionRequest>,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let admin = authed_user(&auth_service, &headers).await?;
    payouts_service
        .transition_status(
            id,
            &[PayoutStatus::Pending],
            PayoutStatus::Approved,
            &admin.email,
            payload.tx_ref,
            payload.notes,
        )
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))
}

async fn admin_processing_payout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(payload): Json<AdminPayoutDecisionRequest>,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let admin = authed_user(&auth_service, &headers).await?;
    payouts_service
        .transition_status(
            id,
            &[PayoutStatus::Pending, PayoutStatus::Approved],
            PayoutStatus::Processing,
            &admin.email,
            payload.tx_ref,
            payload.notes,
        )
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))
}

async fn admin_mark_paid_payout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(payload): Json<AdminPayoutDecisionRequest>,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let admin = authed_user(&auth_service, &headers).await?;
    payouts_service
        .transition_status(
            id,
            &[
                PayoutStatus::Pending,
                PayoutStatus::Approved,
                PayoutStatus::Processing,
            ],
            PayoutStatus::Paid,
            &admin.email,
            payload.tx_ref,
            payload.notes,
        )
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))
}

async fn admin_reject_payout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(payload): Json<AdminPayoutDecisionRequest>,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let admin = authed_user(&auth_service, &headers).await?;
    payouts_service
        .transition_status(
            id,
            &[
                PayoutStatus::Pending,
                PayoutStatus::Approved,
                PayoutStatus::Processing,
            ],
            PayoutStatus::Rejected,
            &admin.email,
            payload.tx_ref,
            payload.notes,
        )
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))
}

/// Dispatch a PayPal payout for a `paypal`-method request and move it to
/// `processing`, storing the PayPal `payout_batch_id` as `tx_ref`. The batch
/// settles asynchronously; confirm with `sync-paypal` (or `mark-paid`) once
/// PayPal reports SUCCESS. Only valid for pending/approved requests.
async fn admin_send_paypal_payout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    Extension(paypal_service): Extension<Arc<Option<PayPalPayoutsService>>>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let admin = authed_user(&auth_service, &headers).await?;
    let Some(paypal) = paypal_service.as_ref() else {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "PayPal payouts are not configured (PAYPAL_CLIENT_ID/PAYPAL_SECRET unset)".to_string(),
        ));
    };
    let record = payouts_service.get_by_id(id).await.ok_or((
        StatusCode::NOT_FOUND,
        "Payout request not found".to_string(),
    ))?;
    if record.method != PayoutMethod::PayPal {
        return Err((
            StatusCode::BAD_REQUEST,
            "Payout request is not a PayPal payout".to_string(),
        ));
    }
    if !matches!(
        record.status,
        PayoutStatus::Pending | PayoutStatus::Approved
    ) {
        return Err((
            StatusCode::BAD_REQUEST,
            "Only pending/approved requests can be sent".to_string(),
        ));
    }
    let recipient = record
        .destination
        .paypal_email
        .clone()
        .ok_or((StatusCode::BAD_REQUEST, "Missing PayPal email".to_string()))?;
    let note = format!("AgonTrade {} payout", record.principal_type.as_str());
    let dispatch = paypal
        .send_payout(
            &recipient,
            record.amount_cents,
            &record.currency,
            &id.to_string(),
            &note,
        )
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;
    let note = format!(
        "PayPal batch {} ({})",
        dispatch.batch_id, dispatch.batch_status
    );
    payouts_service
        .transition_status(
            id,
            &[PayoutStatus::Pending, PayoutStatus::Approved],
            PayoutStatus::Processing,
            &admin.email,
            Some(dispatch.batch_id),
            Some(note),
        )
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))
}

/// Poll PayPal for the settlement status of a `processing` PayPal payout and, if
/// PayPal reports SUCCESS, promote the request to `paid`. Terminal PayPal
/// failures (DENIED/FAILED/RETURNED) send it back to `approved` so an admin can
/// retry or reject. Otherwise it stays `processing`.
async fn admin_sync_paypal_payout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    Extension(paypal_service): Extension<Arc<Option<PayPalPayoutsService>>>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let admin = authed_user(&auth_service, &headers).await?;
    let Some(paypal) = paypal_service.as_ref() else {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "PayPal payouts are not configured (PAYPAL_CLIENT_ID/PAYPAL_SECRET unset)".to_string(),
        ));
    };
    let record = payouts_service.get_by_id(id).await.ok_or((
        StatusCode::NOT_FOUND,
        "Payout request not found".to_string(),
    ))?;
    if record.method != PayoutMethod::PayPal {
        return Err((
            StatusCode::BAD_REQUEST,
            "Payout request is not a PayPal payout".to_string(),
        ));
    }
    let batch_id = record
        .tx_ref
        .clone()
        .filter(|r| !r.trim().is_empty())
        .ok_or((
            StatusCode::BAD_REQUEST,
            "No PayPal batch id on this request — send it first".to_string(),
        ))?;
    let state = paypal
        .payout_status(&batch_id)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;
    let effective = state
        .item_status
        .clone()
        .unwrap_or_else(|| state.batch_status.clone())
        .to_ascii_uppercase();
    let note = format!(
        "PayPal batch {} → batch={} item={}",
        batch_id,
        state.batch_status,
        state.item_status.clone().unwrap_or_else(|| "—".to_string())
    );
    match effective.as_str() {
        "SUCCESS" => payouts_service
            .transition_status(
                id,
                &[PayoutStatus::Processing, PayoutStatus::Approved],
                PayoutStatus::Paid,
                &admin.email,
                None,
                Some(note),
            )
            .await
            .map(Json)
            .map_err(|e| (StatusCode::BAD_REQUEST, e)),
        "DENIED" | "FAILED" | "RETURNED" | "BLOCKED" | "REFUNDED" | "REVERSED" => payouts_service
            .transition_status(
                id,
                &[PayoutStatus::Processing],
                PayoutStatus::Approved,
                &admin.email,
                None,
                Some(format!("{note} (returned for retry/reject)")),
            )
            .await
            .map(Json)
            .map_err(|e| (StatusCode::BAD_REQUEST, e)),
        // PENDING / PROCESSING / UNCLAIMED / ONHOLD — leave as processing, just
        // surface the latest status in notes.
        _ => payouts_service
            .transition_status(
                id,
                &[PayoutStatus::Processing],
                PayoutStatus::Processing,
                &admin.email,
                None,
                Some(note),
            )
            .await
            .map(Json)
            .map_err(|e| (StatusCode::BAD_REQUEST, e)),
    }
}

async fn authed_user(
    auth_service: &AuthService,
    headers: &HeaderMap,
) -> Result<auth::UserIdentity, (StatusCode, String)> {
    let token = extract_auth_token(headers).map_err(|c| (c, "Unauthorized".to_string()))?;
    auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))
}

fn map_withdraw_error_status(message: &str) -> StatusCode {
    let lower = message.to_lowercase();
    if lower.contains("exceeds")
        || lower.contains("minimum")
        || lower.contains("required")
        || lower.contains("invalid")
        || lower.contains("must look")
        || lower.contains("too long")
    {
        StatusCode::BAD_REQUEST
    } else if lower.contains("pending withdrawal already") {
        StatusCode::CONFLICT
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    }
}

#[derive(Deserialize)]
struct ReferralConfigQuery {
    chain: Option<String>,
}

async fn referral_config_handler(Query(query): Query<ReferralConfigQuery>) -> impl IntoResponse {
    #[derive(Serialize)]
    struct ReferralConfigResponse {
        selected_chain: String,
        available_chains: Vec<String>,
        contract_address: String,
        allowance_spender_address: Option<String>,
        // List of ERC20 tokens (lowercased 0x-prefixed) the user must approve to the
        // chain's Swap contract before the bot can pull funds for trades.
        allowance_tokens: Vec<String>,
    }

    let chain = match select_referral_chain(query.chain.as_deref()) {
        Ok(chain) => chain,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": error })),
            )
                .into_response();
        }
    };
    let available_chains = referral_allowed_chains();
    let contract_address = referral_contract_address_for_chain(&chain)
        .unwrap_or_else(|| "0x0000000000000000000000000000000000000000".to_string());
    let allowance_spender_address = referral_allowance_spender_for_chain(&chain).or_else(|| {
        std::env::var("TRADING_CONTRACT_ADDRESS")
            .ok()
            .and_then(|value| normalize_optional_env_value(&value))
    });
    let allowance_tokens = referral_allowance_tokens_for_chain(&chain);

    Json(ReferralConfigResponse {
        selected_chain: chain,
        available_chains,
        contract_address,
        allowance_spender_address,
        allowance_tokens,
    })
    .into_response()
}

#[derive(Deserialize)]
struct WalletLinkRequest {
    wallet_address: String,
    chain: String,
}

async fn wallet_link_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(wallet_service): Extension<Arc<WalletService>>,
    headers: HeaderMap,
    Json(req): Json<WalletLinkRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".to_string()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let chain =
        select_referral_chain(Some(&req.chain)).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let linked = wallet_service
        .link_wallet(identity.user_id, &chain, &req.wallet_address)
        .await
        .map_err(map_wallet_error)?;
    Ok(Json(serde_json::json!({
        "linked": true,
        "chain": linked.chain,
        "wallet_address": linked.wallet_address,
        "linked_at": linked.linked_at,
    })))
}

#[derive(Deserialize)]
struct WalletAuthorizeRequest {
    chain: String,
    executor_address: String,
    token_address: String,
    wallet_address: String,
    /// Per-trade cap in token base units, as an opaque decimal string ("0" = no
    /// cap). Text to preserve full uint256 precision.
    #[serde(default)]
    max_amount_per_trade: Option<String>,
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default)]
    tx_hash: Option<String>,
}

fn default_true() -> bool {
    true
}

/// Mirror a non-custodial ArbitrageExecutor opt-in (the `approve` +
/// `setAuthorization` the user signed from their own wallet) into our DB. The
/// chain is the source of truth; this is bookkeeping so the bot can discover the
/// authorized wallets without re-scanning the chain.
async fn wallet_authorize_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(wallet_service): Extension<Arc<WalletService>>,
    headers: HeaderMap,
    Json(req): Json<WalletAuthorizeRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".to_string()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let max_amount = req.max_amount_per_trade.as_deref().unwrap_or("0");
    wallet_service
        .authorize_executor(
            identity.user_id,
            &req.chain,
            &req.executor_address,
            &req.token_address,
            &req.wallet_address,
            max_amount,
            req.enabled,
            req.tx_hash.as_deref(),
        )
        .await
        .map_err(map_wallet_error)?;
    Ok(Json(serde_json::json!({ "authorized": true })))
}

#[derive(Deserialize)]
struct WalletGetQuery {
    chain: Option<String>,
}

async fn wallet_get_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(wallet_service): Extension<Arc<WalletService>>,
    headers: HeaderMap,
    Query(query): Query<WalletGetQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".to_string()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let chain =
        select_referral_chain(query.chain.as_deref()).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let wallet = wallet_service
        .get_wallet(identity.user_id, &chain)
        .await
        .map_err(map_wallet_error)?;
    Ok(Json(match wallet {
        Some(w) => serde_json::json!({
            "linked": true,
            "chain": w.chain,
            "wallet_address": w.wallet_address,
            "linked_at": w.linked_at,
        }),
        None => serde_json::json!({ "linked": false, "chain": chain }),
    }))
}

#[derive(serde::Deserialize, Default)]
struct FeaturedLeadersQuery {
    nocache: Option<String>,
}

async fn featured_leaders_handler(
    Extension(service): Extension<Arc<FeaturedLeadersService>>,
    Query(query): Query<FeaturedLeadersQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    // ?nocache=1 (or any truthy value) bypasses Valkey on the way in
    // AND skips writing back. Useful for operators verifying whether
    // the bot worker is actually writing rows. Public endpoint, no
    // auth — the data is unauthenticated showcase metrics either way.
    let bypass = matches!(
        query.nocache.as_deref(),
        Some("1") | Some("true") | Some("yes")
    );
    let response = if bypass {
        service.list_nocache().await
    } else {
        service.list().await
    };
    let response = response.map_err(map_featured_leaders_error)?;
    Ok(Json(serde_json::to_value(response).unwrap_or_default()))
}

fn map_featured_leaders_error(err: FeaturedLeadersError) -> (StatusCode, String) {
    match err {
        FeaturedLeadersError::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "featured leaders service unavailable".to_string(),
        ),
        FeaturedLeadersError::Database(msg) => (StatusCode::BAD_GATEWAY, msg),
        FeaturedLeadersError::Serialization(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
    }
}

fn map_wallet_error(err: WalletError) -> (StatusCode, String) {
    match err {
        WalletError::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "wallet storage unavailable".to_string(),
        ),
        WalletError::Invalid(msg) => (StatusCode::BAD_REQUEST, msg),
        WalletError::Database(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
    }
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

fn load_referral_owner_config(
    requested_chain: Option<&str>,
) -> Result<ReferralOwnerConfig, String> {
    let selected_chain = select_referral_chain(requested_chain)?;
    let path = std::env::var("CRYPTO_GATEWAY_CONFIG_PATH")
        .unwrap_or_else(|_| format!("{}/config/crypto_gateway.yml", env!("CARGO_MANIFEST_DIR")));
    let raw = std::fs::read_to_string(path).unwrap_or_default();
    let yaml: serde_yaml::Value = serde_yaml::from_str(&raw).unwrap_or(serde_yaml::Value::Null);

    let contract_address = env_referral_chain_value("REFERRAL_CONTRACT_ADDRESS", &selected_chain)
        .or_else(|| yaml_chain_text(&yaml, &selected_chain, "contract_address"))
        .ok_or_else(|| "Missing referral contract address".to_string())?;
    let contract_address = contract_address
        .parse::<Address>()
        .map_err(|_| "Invalid referral contract address".to_string())?;

    let rpc_http = env_referral_chain_value("REFERRAL_RPC_HTTP", &selected_chain)
        .or_else(|| yaml_chain_http_rpc(&yaml, &selected_chain))
        .ok_or_else(|| "Missing referral RPC HTTP endpoint".to_string())?;

    let chain_id = env_referral_chain_value("REFERRAL_CHAIN_ID", &selected_chain)
        .and_then(|v| v.trim().parse::<u64>().ok())
        .or_else(|| yaml_chain_id(&yaml, &selected_chain));

    let owner_private_key = env_referral_chain_value("REFERRAL_OWNER_PRIVATE_KEY", &selected_chain)
        .or_else(|| yaml_chain_text(&yaml, &selected_chain, "owner_private_key"))
        .ok_or_else(|| "Missing referral owner private key".to_string())?;

    Ok(ReferralOwnerConfig {
        chain: selected_chain,
        contract_address,
        rpc_http,
        chain_id,
        owner_private_key,
    })
}

pub(crate) fn select_referral_chain(requested_chain: Option<&str>) -> Result<String, String> {
    let requested = requested_chain
        .map(normalize_chain_name)
        .filter(|v| !v.is_empty());
    let allowed = referral_allowed_chains();
    if allowed.is_empty() {
        return Err("REFERRAL_ALLOWED_CHAINS must include at least one chain".to_string());
    }
    let selected = requested.unwrap_or_else(|| allowed[0].clone());
    if allowed.iter().any(|chain| chain == &selected) {
        return Ok(selected);
    }
    Err(format!(
        "Unsupported referral chain '{selected}'. Allowed: {}",
        allowed.join(",")
    ))
}

fn referral_allowed_chains() -> Vec<String> {
    let mut chains = std::env::var("REFERRAL_ALLOWED_CHAINS")
        .ok()
        .map(|value| {
            value
                .split(',')
                .map(normalize_chain_name)
                .filter(|value| !value.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    chains.sort();
    chains.dedup();
    chains
}

fn normalize_chain_name(value: &str) -> String {
    value.trim().to_lowercase()
}

fn referral_chain_env_suffix(chain: &str) -> String {
    chain
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn env_referral_chain_value(prefix: &str, chain: &str) -> Option<String> {
    let key = format!("{prefix}__{}", referral_chain_env_suffix(chain));
    std::env::var(key)
        .ok()
        .and_then(|value| normalize_optional_env_value(&value))
}

fn normalize_optional_env_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("0x0000000000000000000000000000000000000000")
    {
        return None;
    }
    Some(trimmed.to_string())
}

fn referral_contract_address_for_chain(chain: &str) -> Option<String> {
    let path = std::env::var("CRYPTO_GATEWAY_CONFIG_PATH")
        .unwrap_or_else(|_| format!("{}/config/crypto_gateway.yml", env!("CARGO_MANIFEST_DIR")));
    let raw = std::fs::read_to_string(path).unwrap_or_default();
    let yaml: serde_yaml::Value = serde_yaml::from_str(&raw).unwrap_or(serde_yaml::Value::Null);
    env_referral_chain_value("REFERRAL_CONTRACT_ADDRESS", chain)
        .or_else(|| yaml_chain_text(&yaml, chain, "contract_address"))
}

fn referral_allowance_spender_for_chain(chain: &str) -> Option<String> {
    let path = std::env::var("CRYPTO_GATEWAY_CONFIG_PATH")
        .unwrap_or_else(|_| format!("{}/config/crypto_gateway.yml", env!("CARGO_MANIFEST_DIR")));
    let raw = std::fs::read_to_string(path).unwrap_or_default();
    let yaml: serde_yaml::Value = serde_yaml::from_str(&raw).unwrap_or(serde_yaml::Value::Null);
    env_referral_chain_value("ALLOWANCE_SPENDER_ADDRESS", chain)
        .or_else(|| yaml_chain_text(&yaml, chain, "allowance_spender_address"))
        .and_then(|value| normalize_optional_env_value(&value))
}

fn referral_allowance_tokens_for_chain(chain: &str) -> Vec<String> {
    let path = std::env::var("CRYPTO_GATEWAY_CONFIG_PATH")
        .unwrap_or_else(|_| format!("{}/config/crypto_gateway.yml", env!("CARGO_MANIFEST_DIR")));
    let raw = std::fs::read_to_string(path).unwrap_or_default();
    let yaml: serde_yaml::Value = serde_yaml::from_str(&raw).unwrap_or(serde_yaml::Value::Null);

    // ALLOWANCE_TOKENS__<CHAIN> may be either a JSON array of addresses or a comma-separated list.
    let raw_tokens = env_referral_chain_value("ALLOWANCE_TOKENS", chain)
        .or_else(|| yaml_chain_text(&yaml, chain, "allowance_tokens"));

    let mut tokens: Vec<String> = match raw_tokens {
        Some(value) => parse_token_list(&value),
        None => Vec::new(),
    };

    // YAML form may also expose a list directly under chains.<chain>.allowance_tokens.
    if tokens.is_empty() {
        if let Some(seq) = yaml
            .get("chains")
            .and_then(|chains| chains.get(chain))
            .and_then(|node| node.get("allowance_tokens"))
            .and_then(|node| node.as_sequence())
        {
            for item in seq {
                if let Some(addr) = item.as_str() {
                    if let Some(normalized) = normalize_optional_env_value(addr) {
                        tokens.push(normalized.to_ascii_lowercase());
                    }
                }
            }
        }
    }

    tokens.sort();
    tokens.dedup();
    tokens
}

fn parse_token_list(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    if trimmed.starts_with('[') {
        if let Ok(serde_json::Value::Array(items)) =
            serde_json::from_str::<serde_json::Value>(trimmed)
        {
            return items
                .into_iter()
                .filter_map(|item| match item {
                    // Bare address strings: ["0x...", "0x..."]
                    serde_json::Value::String(s) => Some(s),
                    // Object form: [{"symbol":"...","address":"0x...","decimals":6}]
                    serde_json::Value::Object(map) => map
                        .get("address")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                    _ => None,
                })
                .filter_map(|s| normalize_optional_env_value(&s))
                .map(|s| s.to_ascii_lowercase())
                .collect();
        }
    }
    trimmed
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| normalize_optional_env_value(s))
        .map(|s| s.to_ascii_lowercase())
        .collect()
}

fn yaml_u64(root: &serde_yaml::Value, key: &str) -> Option<u64> {
    root.get(key).and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_str()?.trim().parse::<u64>().ok())
    })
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

fn yaml_chain_text(yaml: &serde_yaml::Value, chain: &str, key: &str) -> Option<String> {
    let chain_root = yaml.get("chains")?.get(chain)?;
    yaml_text(chain_root, key)
        .or_else(|| chain_root.get("referral").and_then(|v| yaml_text(v, key)))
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
    if value.is_empty() || value.eq_ignore_ascii_case("0x0000000000000000000000000000000000000000")
    {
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

async fn admin_auth_middleware(request: Request<Body>, next: Next) -> Result<Response, StatusCode> {
    let auth_service = request
        .extensions()
        .get::<Arc<AuthService>>()
        .cloned()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let token = extract_auth_token(request.headers()).map_err(|_| StatusCode::NOT_FOUND)?;

    let client_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| resolve_client_ip(request.headers(), *addr));

    // Addresses that submitted the `/admin` honeypot form are refused outright,
    // valid token or not — see admin_trap.rs.
    if let (Some(trap), Some(ip)) = (
        request.extensions().get::<Arc<admin_trap::AdminTrap>>(),
        client_ip,
    ) {
        if trap.is_flagged(ip).await {
            tracing::warn!("admin api: refused a flagged address");
            return Err(StatusCode::NOT_FOUND);
        }
    }

    // Device binding: resolve the real client IP (honouring trusted proxy
    // headers) and the client-supplied machine fingerprint, so a stolen admin
    // JWT replayed from a different machine on a different network is rejected.
    let request_ip = client_ip.map(|ip| ip.to_string());
    let machine_fingerprint = request
        .headers()
        .get("x-machine-fingerprint")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);

    let identity = auth_service
        .get_admin_identity_device_bound(
            &token,
            request_ip.as_deref(),
            machine_fingerprint.as_deref(),
        )
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    if !identity.is_admin {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(next.run(request).await)
}

async fn admin_status() -> Result<StatusCode, StatusCode> {
    Ok(StatusCode::NO_CONTENT)
}

async fn marketplace_list_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Query(query): Query<marketplace::ListStrategiesQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let wants_mine = query.mine.unwrap_or(false);
    let user_id = if let Ok(token) = extract_auth_token(&headers) {
        auth_service
            .get_user_identity(&token)
            .await
            .ok()
            .map(|u| u.user_id)
    } else {
        None
    };
    if wants_mine && user_id.is_none() {
        return Err((
            StatusCode::UNAUTHORIZED,
            "Authentication required to view your strategies".to_string(),
        ));
    }
    let result = marketplace
        .list_strategies(query, user_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::to_value(result).unwrap_or_default()))
}

async fn marketplace_get_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let viewer_user_id = if let Ok(token) = extract_auth_token(&headers) {
        auth_service
            .get_user_identity(&token)
            .await
            .ok()
            .map(|u| u.user_id)
    } else {
        None
    };
    let strategy = marketplace
        .get_strategy_for_viewer(id, viewer_user_id)
        .await
        .map_err(|e| (StatusCode::NOT_FOUND, e))?;
    Ok(Json(serde_json::to_value(strategy).unwrap_or_default()))
}

async fn marketplace_create_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(req): Json<marketplace::CreateStrategyRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let strategy = marketplace
        .create_strategy(identity.user_id, &identity.username, req)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::to_value(strategy).unwrap_or_default()))
}

async fn marketplace_update_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<marketplace::UpdateStrategyRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let strategy = marketplace
        .update_strategy(id, identity.user_id, req)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::to_value(strategy).unwrap_or_default()))
}

async fn marketplace_delete_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    marketplace
        .delete_strategy(id, identity.user_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn marketplace_copy_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let copy = marketplace
        .copy_strategy(id, identity.user_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::to_value(copy).unwrap_or_default()))
}

async fn marketplace_rate_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<marketplace::RateStrategyRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let rating = marketplace
        .rate_strategy(id, identity.user_id, req)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::to_value(rating).unwrap_or_default()))
}

async fn marketplace_ratings_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let ratings = marketplace
        .get_strategy_ratings(id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::to_value(ratings).unwrap_or_default()))
}

async fn marketplace_my_copies_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    let copies = marketplace
        .get_my_copies(identity.user_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::to_value(copies).unwrap_or_default()))
}

async fn marketplace_purchase_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(registry): Extension<Arc<billing_provider::GatewayRegistry>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|c| (c, "Unauthorized".into()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))?;
    // Marketplace one-off purchase is a card-MoR capability → default card gateway.
    let provider = registry.default_card().ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "Card payments are not configured".to_string(),
    ))?;
    // Title for the checkout line item (also validates the strategy exists).
    let strategy = marketplace
        .get_strategy(id)
        .await
        .map_err(|e| (StatusCode::NOT_FOUND, e))?;
    // Records a pending purchase + computes the platform/creator split, then
    // opens a hosted checkout on the active provider (Stripe or Paddle). The
    // provider webhook calls complete_purchase to grant the copy + credit the
    // creator once payment confirms.
    let purchase = marketplace
        .begin_purchase(id, identity.user_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let purchase_id = purchase.id.to_string();
    let (provider_ref, checkout_url) = provider
        .create_marketplace_checkout(&purchase_id, &strategy.title, purchase.price_cents)
        .await
        .map_err(|e| {
            (
                billing_provider::map_billing_error(e),
                "Failed to start checkout".to_string(),
            )
        })?;
    Ok(Json(serde_json::json!({
        "purchase": purchase,
        "provider": provider.name(),
        "provider_ref": provider_ref,
        "checkout_url": checkout_url,
    })))
}

async fn creator_payouts_balance_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
) -> Result<Json<payouts::BalanceSummary>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    payouts_service
        .compute_balance(PrincipalType::Creator, &identity.user_id.to_string())
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn creator_payouts_history_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
) -> Result<Json<Vec<payouts::PayoutRequestRecord>>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    Ok(Json(
        payouts_service
            .list_for_principal(PrincipalType::Creator, &identity.user_id.to_string())
            .await,
    ))
}

async fn creator_payouts_withdraw_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(payouts_service): Extension<Arc<PayoutsService>>,
    headers: HeaderMap,
    Json(payload): Json<WithdrawRequestPayload>,
) -> Result<Json<payouts::PayoutRequestRecord>, (StatusCode, String)> {
    let identity = authed_user(&auth_service, &headers).await?;
    payouts_service
        .request_withdrawal(
            PrincipalType::Creator,
            &identity.user_id.to_string(),
            payload,
        )
        .await
        .map(Json)
        .map_err(|e| (map_withdraw_error_status(&e), e))
}

async fn admin_complete_purchase_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Path(id): Path<Uuid>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let provider = body
        .get("provider")
        .and_then(|v| v.as_str())
        .unwrap_or("manual")
        .to_string();
    let provider_ref = body
        .get("provider_ref")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let purchase = marketplace
        .complete_purchase(id, &provider, &provider_ref)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(Json(serde_json::to_value(purchase).unwrap_or_default()))
}

async fn admin_marketplace_list_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
) -> Result<Json<Value>, StatusCode> {
    let strategies = marketplace
        .admin_list_strategies(200)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::to_value(strategies).unwrap_or_default()))
}

async fn admin_marketplace_update_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Path(id): Path<Uuid>,
    Json(req): Json<marketplace::UpdateStrategyRequest>,
) -> Result<Json<Value>, StatusCode> {
    let strategy = marketplace
        .admin_update_strategy(id, req)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(Json(serde_json::to_value(strategy).unwrap_or_default()))
}

async fn admin_marketplace_delete_handler(
    Extension(marketplace): Extension<Arc<MarketplaceService>>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    marketplace
        .admin_delete_strategy(id)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn current_user_export_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "Unauthorized".to_string()))?;
    let auth_account = auth_service
        .get_current_user(&token)
        .await
        .map_err(map_auth_error_public)?;
    let trading_account = api_client
        .get_json(&token, "/api/users/me")
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to load trading profile".to_string(),
            )
        })?;
    let bots = api_client
        .get_json(&token, "/api/bots")
        .await
        .unwrap_or_else(|_| serde_json::json!([]));

    // Identity (for the actor on the audit row + to scope DB-owned records).
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;
    let compliance_records = auth_service.export_user_records(identity.user_id).await;

    // A subject-access export is itself a GDPR-auditable data-access event.
    audit::record(
        auth_service.pool(),
        audit::AuditEvent::new(
            audit::Actor::from_identity(&identity, &headers),
            audit::category::GDPR,
            "dsar_export",
        )
        .target_user(identity.user_id)
        .description("user exported their personal data (subject access request)"),
    )
    .await;

    Ok(Json(serde_json::json!({
        "exported_at": chrono::Utc::now(),
        "auth_account": auth_account,
        "trading_account": trading_account,
        "bots": bots,
        "subscription_events": compliance_records.get("subscription_events"),
        "crypto_payments": compliance_records.get("crypto_payments"),
        "audit_events": compliance_records.get("audit_events"),
    })))
}

async fn current_user_delete_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    proof: Option<Json<SensitiveActionProofRequest>>,
) -> Result<Response, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "Unauthorized".to_string()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;

    // Wallet-linked accounts have no account password to re-enter. Require an
    // equally fresh proof of wallet control, while preserving the existing
    // email/password-only account flow.
    if auth_service
        .has_wallet_identity(identity.user_id)
        .await
        .map_err(map_auth_error_public)?
    {
        let proof = proof
            .ok_or((StatusCode::UNAUTHORIZED, "A fresh wallet confirmation is required.".to_string()))?
            .wallet_proof;
        auth_service
            .consume_wallet_action_proof(identity.user_id, "account_deletion", proof)
            .await
            .map_err(map_auth_error_public)?;
    }

    // Erasure is irreversible and in the must-log-or-refuse set: record the
    // request BEFORE acting so a failed audit write aborts the deletion. The
    // audit row carries no PII beyond the user_id it must reference.
    let deletion_event = audit::AuditEvent::new(
        audit::Actor::from_identity(&identity, &headers),
        audit::category::GDPR,
        "account_deletion_requested",
    )
    .severity(audit::severity::CRITICAL)
    .target_user(identity.user_id)
    .description("self-serve account deletion (GDPR erasure, AML records preserved)");
    if audit::record_or_refuse(auth_service.pool(), &deletion_event)
        .await
        .is_err()
    {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            "Unable to process deletion right now".to_string(),
        ));
    }

    // Erase operational/personal data: the trading account (Bot) and the auth
    // PII. The append-only AML audit trail (audit_log / event_audit_log) is NOT
    // touched — that is the legally-required record we deliberately preserve.
    api_client
        .delete_json(&token, "/api/users/me")
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to delete trading account".to_string(),
            )
        })?;
    auth_service
        .anonymize_current_user(identity.user_id)
        .await
        .map_err(map_auth_error_public)?;
    Ok(
        identity_routes::logout_handler(Extension(auth_service), headers)
            .await
            .into_response(),
    )
}

#[derive(Debug, Deserialize)]
struct SensitiveActionProofRequest {
    wallet_proof: Uuid,
}

#[derive(Debug, Deserialize)]
struct ConsentUpdateRequest {
    /// Optional marketing-communications consent. `true` = grant, `false` =
    /// withdraw. Required terms/privacy/risk consent is not affected here.
    marketing: bool,
}

/// `POST /api/users/me/consent` — record the user's marketing-consent choice and
/// emit a GDPR consent audit event.
async fn current_user_consent_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<ConsentUpdateRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, "Unauthorized".to_string()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;
    auth_service
        .set_marketing_consent(identity.user_id, payload.marketing)
        .await
        .map_err(map_auth_error_public)?;
    let event_type = if payload.marketing {
        "consent_granted"
    } else {
        "consent_withdrawn"
    };
    audit::record(
        auth_service.pool(),
        audit::AuditEvent::new(
            audit::Actor::from_identity(&identity, &headers),
            audit::category::GDPR,
            event_type,
        )
        .target_user(identity.user_id)
        .metadata(serde_json::json!({ "scope": "marketing", "granted": payload.marketing })),
    )
    .await;
    Ok(Json(
        serde_json::json!({ "marketing_consent": payload.marketing }),
    ))
}

async fn admin_list_users_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(bot_user_sync): Extension<Option<Arc<BotUserSyncService>>>,
    headers: HeaderMap,
    Query(query): Query<AdminUsersQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    if let Some(sync) = bot_user_sync.as_ref() {
        if let Ok(users) = auth_service.list_users_for_mirror().await {
            for user in users {
                if let Err(err) = sync
                    .upsert_user_mirror(
                        &user.username,
                        &user.email,
                        user.tier,
                        &user.roles,
                        user.is_active,
                        user.email_verified,
                        user.two_factor_enabled,
                        user.last_login_at,
                        user.last_login_ip.as_deref(),
                        user.last_machine_fingerprint.as_deref(),
                        user.terms_accepted,
                        user.privacy_accepted,
                        user.risk_acknowledged,
                        user.terms_version.as_deref(),
                        user.privacy_version.as_deref(),
                        user.consent_language.as_deref(),
                        user.consented_at,
                        user.consent_ip.as_deref(),
                        user.consent_user_agent.as_deref(),
                    )
                    .await
                {
                    eprintln!("admin user mirror sync failed for {}: {}", user.email, err);
                }
            }
        }
    }
    let path = if let Some(limit) = query.limit {
        format!("/api/admin/users?limit={}", limit.clamp(1, 500))
    } else {
        "/api/admin/users".to_string()
    };
    api_client
        .get_admin_json(&token, &path)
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
        .get_admin_json(&token, &format!("/api/admin/users/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_update_user_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let current = fetch_admin_mirror_user(api_client.as_ref(), &token, id).await?;
    let sanitized = sanitize_admin_user_update_payload(payload)?;

    // Admin user mutation can grant tier/roles — a privileged action in the
    // must-log-or-refuse set. Record the *intent* (who, target, requested
    // changes) BEFORE applying so a failed audit write refuses the change
    // outright (fail closed) rather than mutating state we couldn't log.
    let actor = match auth_service.get_user_identity(&token).await {
        Ok(identity) => audit::Actor::from_identity(&identity, &headers),
        Err(_) => audit::Actor::anonymous(&headers, None),
    };
    let event = audit::AuditEvent::new(actor, audit::category::ADMIN, "admin_user_updated")
        .severity(audit::severity::CRITICAL)
        .target_user(id)
        .target("user", id.to_string(), Some(current.username.clone()))
        .metadata(serde_json::json!({ "changes": sanitized }))
        .description("admin updated user record (tier/roles/status)");
    if audit::record_or_refuse(auth_service.pool(), &event)
        .await
        .is_err()
    {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    // Write to AuthService FIRST. /api/users/me (dashboard tier display) reads
    // from there, and a stale AuthService is what makes a saved tier appear
    // not to apply. If this fails (validation / not found / db error), we
    // return before touching the api_client mirror so the two stores never
    // diverge.
    sync_admin_auth_user(auth_service.as_ref(), &current, &sanitized)
        .await
        .map_err(map_admin_sync_error)?;
    let response = api_client
        .put_admin_json(&token, &format!("/api/admin/users/{}", id), &sanitized)
        .await
        .map_err(|err| {
            // AuthService already accepted the change. The mirror in
            // admin_list_users_handler resynchronizes from AuthService → mirror
            // on every list fetch, so this drift is self-healing on next read.
            eprintln!("[admin][update] api_client mirror update failed for {id}: {err:?}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    Ok(Json(response))
}

async fn admin_delete_user_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let current = fetch_admin_mirror_user(api_client.as_ref(), &token, id).await?;

    // Account deletion is irreversible and in the must-log-or-refuse set. Record
    // the intent before deleting; a failed audit write aborts the deletion.
    let actor = match auth_service.get_user_identity(&token).await {
        Ok(identity) => audit::Actor::from_identity(&identity, &headers),
        Err(_) => audit::Actor::anonymous(&headers, None),
    };
    let event = audit::AuditEvent::new(actor, audit::category::ADMIN, "admin_user_deleted")
        .severity(audit::severity::CRITICAL)
        .target_user(id)
        .target("user", id.to_string(), Some(current.username.clone()))
        .metadata(serde_json::json!({ "email": current.email }))
        .description("admin deleted user account");
    if audit::record_or_refuse(auth_service.pool(), &event)
        .await
        .is_err()
    {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    let response = api_client
        .delete_admin_json(&token, &format!("/api/admin/users/{}", id))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    match auth_service
        .admin_delete_user(current.email.as_deref(), Some(current.username.as_str()))
        .await
    {
        Ok(()) | Err(AuthError::NotFound) => {}
        Err(err) => return Err(map_admin_sync_error(err)),
    }
    Ok(Json(response))
}

fn sanitize_admin_user_update_payload(payload: Value) -> Result<Value, StatusCode> {
    let object = payload.as_object().ok_or(StatusCode::BAD_REQUEST)?;
    let mut sanitized = serde_json::Map::new();
    for key in [
        "username",
        "email",
        "tier",
        "roles",
        "billing_model",
        "payment_mode",
        "default_payment_method",
        "allowed_payment_methods",
        "performance_fee_bps",
        "enterprise_config",
        "tier_expires_at",
        "is_active",
        "email_verified",
        "two_factor_enabled",
        "terms_accepted",
        "privacy_accepted",
        "risk_acknowledged",
    ] {
        if let Some(value) = object.get(key) {
            sanitized.insert(key.to_string(), value.clone());
        }
    }
    if sanitized.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Value::Object(sanitized))
}

async fn fetch_admin_mirror_user(
    api_client: &ApiClient,
    token: &str,
    user_id: Uuid,
) -> Result<AdminMirrorUserSnapshot, StatusCode> {
    let value = api_client
        .get_admin_json(token, &format!("/api/admin/users/{}", user_id))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    serde_json::from_value(value).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn sync_admin_auth_user(
    auth_service: &AuthService,
    current: &AdminMirrorUserSnapshot,
    sanitized: &Value,
) -> Result<(), AuthError> {
    let patch = AdminUserSyncPatch {
        username: sanitized
            .get("username")
            .and_then(|value| value.as_str())
            .map(|value| value.to_string()),
        email: sanitized
            .get("email")
            .and_then(|value| value.as_str())
            .map(|value| value.to_string()),
        tier: sanitized
            .get("tier")
            .and_then(|value| value.as_str())
            .map(parse_user_tier_label),
        roles: sanitized.get("roles").and_then(|value| {
            value.as_array().map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|value| value.to_string()))
                    .collect::<Vec<_>>()
            })
        }),
        is_active: sanitized.get("is_active").and_then(|value| value.as_bool()),
        email_verified: sanitized
            .get("email_verified")
            .and_then(|value| value.as_bool()),
        two_factor_enabled: sanitized
            .get("two_factor_enabled")
            .and_then(|value| value.as_bool()),
        terms_accepted: sanitized
            .get("terms_accepted")
            .and_then(|value| value.as_bool()),
        privacy_accepted: sanitized
            .get("privacy_accepted")
            .and_then(|value| value.as_bool()),
        risk_acknowledged: sanitized
            .get("risk_acknowledged")
            .and_then(|value| value.as_bool()),
        terms_version: None,
        privacy_version: None,
        consent_language: None,
        consent_ip: None,
        consent_user_agent: None,
    };
    match auth_service
        .admin_sync_user(
            current.email.as_deref(),
            Some(current.username.as_str()),
            patch,
        )
        .await
    {
        Ok(()) | Err(AuthError::NotFound) => Ok(()),
        Err(err) => Err(err),
    }
}

fn parse_user_tier_label(value: &str) -> i32 {
    // Must match the frontend's tier_label_from_value in vault.rs:
    // 0=free, 1=basic, 2=pro, 3=advanced, 4=vip, 5=fund, 6=enterprise.
    // Previously this was missing "fund" entirely and mapped "enterprise" to
    // 5, so saving "enterprise" silently wrote "fund" and saving "fund"
    // silently wrote "free".
    match value.trim().to_lowercase().as_str() {
        "basic" => 1,
        "pro" => 2,
        "advanced" => 3,
        "vip" => 4,
        "fund" => 5,
        "enterprise" => 6,
        _ => 0,
    }
}

fn map_admin_sync_error(err: AuthError) -> StatusCode {
    match err {
        AuthError::AlreadyExists(_) => StatusCode::CONFLICT,
        AuthError::Validation(_) => StatusCode::BAD_REQUEST,
        AuthError::NotFound => StatusCode::NOT_FOUND,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

async fn admin_list_user_bots_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_admin_json(&token, &format!("/api/bots?user_id={}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_list_user_audit_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<AdminAuditQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let path = if let Some(limit) = query.limit {
        format!(
            "/api/admin/users/{}/audit-events?limit={}",
            id,
            limit.clamp(1, 500)
        )
    } else {
        format!("/api/admin/users/{}/audit-events", id)
    };
    api_client
        .get_admin_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// Query params for the cross-service compliance audit endpoints. All optional;
/// timestamps are RFC-3339 and silently ignored if unparseable.
#[derive(Debug, Default, Deserialize)]
struct ComplianceAuditQuery {
    category: Option<String>,
    event_type: Option<String>,
    source_service: Option<String>,
    actor_user_id: Option<Uuid>,
    target_user_id: Option<Uuid>,
    since: Option<String>,
    until: Option<String>,
    limit: Option<i64>,
}

impl ComplianceAuditQuery {
    fn into_audit_query(self) -> audit::AuditQuery {
        let parse_ts = |s: Option<String>| {
            s.and_then(|v| {
                chrono::DateTime::parse_from_rfc3339(v.trim())
                    .ok()
                    .map(|d| d.with_timezone(&chrono::Utc))
            })
        };
        audit::AuditQuery {
            category: self.category,
            event_type: self.event_type,
            source_service: self.source_service,
            actor_user_id: self.actor_user_id,
            target_user_id: self.target_user_id,
            since: parse_ts(self.since),
            until: parse_ts(self.until),
            limit: self.limit.unwrap_or(0),
        }
    }
}

/// Record that an admin read the compliance audit log — accessing the audit
/// trail is itself an auditable (GDPR data-access) event. Best-effort.
async fn audit_compliance_access(
    auth_service: &Arc<AuthService>,
    headers: &HeaderMap,
    token: &str,
    event_type: &'static str,
    rows: usize,
) {
    let actor = match auth_service.get_user_identity(token).await {
        Ok(identity) => audit::Actor::from_identity(&identity, headers),
        Err(_) => audit::Actor::anonymous(headers, None),
    };
    audit::record(
        auth_service.pool(),
        audit::AuditEvent::new(actor, audit::category::GDPR, event_type)
            .metadata(serde_json::json!({ "rows_returned": rows })),
    )
    .await;
}

/// `GET /api/vault-9f3c7b/compliance/audit` — filtered JSON read of the unified
/// cross-service compliance audit view (admin-gated by the surrounding layer).
async fn admin_compliance_audit_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Query(query): Query<ComplianceAuditQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let rows = audit::query(auth_service.pool(), &query.into_audit_query())
        .await
        .map_err(|err| {
            tracing::error!("compliance audit query failed: {err}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    audit_compliance_access(
        &auth_service,
        &headers,
        &token,
        "compliance_audit_queried",
        rows.len(),
    )
    .await;
    Ok(Json(
        serde_json::json!({ "count": rows.len(), "events": rows }),
    ))
}

/// `GET /api/vault-9f3c7b/compliance/audit/export` — same filters, returned as a
/// CSV download for handing to auditors/regulators.
async fn admin_compliance_audit_export_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Query(query): Query<ComplianceAuditQuery>,
) -> Result<Response, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let rows = audit::query(auth_service.pool(), &query.into_audit_query())
        .await
        .map_err(|err| {
            tracing::error!("compliance audit export failed: {err}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    audit_compliance_access(
        &auth_service,
        &headers,
        &token,
        "compliance_audit_exported",
        rows.len(),
    )
    .await;
    let csv = audit::rows_to_csv(&rows);
    let mut out_headers = HeaderMap::new();
    out_headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    out_headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"compliance_audit_export.csv\""),
    );
    Ok((out_headers, csv).into_response())
}

/// `GET /api/vault-9f3c7b/compliance/audit/verify` — recompute the audit-log
/// hash chain and report whether it's intact (tamper detection). Only meaningful
/// when `AUDIT_HASH_CHAIN` is enabled; otherwise reports `checked: 0, ok: true`.
async fn admin_compliance_audit_verify_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let _token = extract_auth_token(&headers)?;
    let report = audit::verify_chain(auth_service.pool())
        .await
        .map_err(|err| {
            tracing::error!("audit chain verification failed: {err}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    Ok(Json(serde_json::to_value(report).unwrap_or_default()))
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
        .post_admin_json(&token, "/api/bots", &payload)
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
        .delete_admin_json(&token, &format!("/api/bots/{}", bot_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_get_user_bot_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((_user_id, bot_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_admin_json(&token, &format!("/api/bots/{}", bot_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn admin_update_user_bot_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((_user_id, bot_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_admin_json(&token, &format!("/api/bots/{}", bot_id), &payload)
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

async fn admin_pg_query_stats_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Query(query): Query<AdminDbQueryStatsQuery>,
) -> Result<Json<Value>, StatusCode> {
    let limit = query.limit.unwrap_or(20).clamp(1, 100) as i64;
    match auth_service.list_pg_query_stats(limit).await {
        Ok(report) => Ok(Json(serde_json::json!(report))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn admin_cassandra_diagnostics_handler(
    Extension(email_service): Extension<Arc<EmailService>>,
    Query(_query): Query<AdminDbDiagnosticsQuery>,
) -> Result<Json<Value>, StatusCode> {
    match email_service.cassandra_diagnostics().await {
        Ok(report) => Ok(Json(serde_json::json!(report))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn admin_valkey_diagnostics_handler() -> Result<Json<Value>, StatusCode> {
    let report = crate::shared::valkey::fetch_diagnostics().await;
    Ok(Json(serde_json::json!(report)))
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
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    // Pass through the raw JSON from the bot service so we don't drop fields
    // (broker, user_id, etc.) that the local TradingBotSummary struct doesn't
    // declare. Avoids the "field XYZ missing" 500 the typed get_bots was
    // throwing before.
    match api_client.get_json(&token, "/api/bots").await {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_get_bots", &e),
    }
}

async fn proxy_setup_scanner_scan(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(&token, "/api/setup-scanner/scan", &payload)
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_setup_scanner_scan", &e),
    }
}

/// Which method + path pairs [`proxy_bot_data`] may forward. The routes
/// already pin most shapes; this re-checks the `/api/market/{*rest}` wildcard
/// so a crafted path can never reach anything but a market read (or one of
/// the two POST tools) on the bot service.
fn bot_data_path_allowed(method: &Method, path: &str) -> bool {
    if path.contains("..") || path.contains("//") {
        return false;
    }
    let Some(rest) = path.strip_prefix("/api/") else {
        return false;
    };
    let segments: Vec<&str> = rest.split('/').collect();
    if segments.iter().any(|s| {
        s.is_empty() || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    }) {
        return false;
    }
    let get = method == Method::GET;
    let post = method == Method::POST;
    match segments.as_slice() {
        ["account", "performance" | "activity" | "analytics" | "bot-terminal"] => get,
        ["strategy-matrix"] => get,
        ["bots", "ml", "features"] => get,
        ["bots", id, tail @ ..] if Uuid::parse_str(id).is_ok() => match tail {
            ["metrics"] | ["analytics"] | ["orders"] | ["grid"] | ["donchian"]
            | ["market-making"] | ["ml", "status"] => get,
            ["ml", "train"] | ["ml", "predict"] | ["ml", "backtest"] => post,
            _ => false,
        },
        ["market", "news", "tone"] => post,
        ["market", "tools", "position-size"] => post,
        ["market", ..] if segments.len() >= 2 && segments.len() <= 4 => get,
        _ => false,
    }
}

/// Same-origin passthrough for the bot's data endpoints: forwards the
/// caller's session token (when present — the market catalogue also serves
/// anonymous visitors) and relays the upstream status, body and content type.
async fn proxy_bot_data(
    Extension(api_client): Extension<Arc<ApiClient>>,
    method: Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let path = uri.path();
    if !bot_data_path_allowed(&method, path) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let target = match uri.query() {
        Some(query) => format!("{path}?{query}"),
        None => path.to_string(),
    };
    let token = extract_auth_token(&headers).ok();
    match api_client
        .forward_raw(method.as_str(), token.as_deref(), &target, body.to_vec())
        .await
    {
        Ok((status, bytes, content_type)) => {
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY);
            let content_type = if content_type.is_empty() {
                "application/json".to_string()
            } else {
                content_type
            };
            (status, [(header::CONTENT_TYPE, content_type)], bytes).into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_bot_data", &e),
    }
}

async fn proxy_market_intelligence_overview(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    uri: axum::http::Uri,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let path = match uri.query() {
        Some(query) => format!("/api/market-intelligence/overview?{query}"),
        None => "/api/market-intelligence/overview".to_string(),
    };
    match api_client.get_json(&token, &path).await {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_market_intelligence_overview", &e),
    }
}

/// `POST /api/users/me/risk-acknowledge` — forward the authenticated user's
/// live-trading risk acknowledgement to the bot service (the durable source of
/// truth the live-trading gate checks). The bot endpoint takes no body.
async fn proxy_risk_acknowledge(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(
            &token,
            "/api/users/me/risk-acknowledge",
            &serde_json::json!({}),
        )
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_risk_acknowledge", &e),
    }
}

async fn proxy_create_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(bot_data): Json<api_client::CreateTradingBot>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    tracing::info!(
        broker = %bot_data.broker,
        symbol = %bot_data.symbol,
        name = %bot_data.name,
        chain = ?bot_data.chain,
        has_api_key = bot_data.api_key.is_some(),
        has_credential_id = bot_data.credential_id.is_some(),
        "proxy_create_bot: forwarding to bot service"
    );
    match api_client.create_bot(&token, bot_data).await {
        Ok(bot) => {
            tracing::info!("proxy_create_bot: bot service returned OK");
            Json(bot).into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_create_bot", &e),
    }
}

async fn proxy_get_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    // Pass through the raw bot JSON (incl. indicator_config and all strategy
    // params) instead of the thin TradingBot struct, which dropped config.
    // The marketplace "Publish to Marketplace" flow snapshots this full config.
    match api_client
        .get_json(&token, &format!("/api/bots/{}", id))
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_get_bot", &e),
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
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    match api_client.start_bot(&token, id).await {
        Ok(response) => {
            // Fire a bot-lifecycle "started" notification (best-effort — never
            // block the control response on delivery). Identity + name/symbol are
            // resolved the same way proxy_stop_bot does.
            if let Ok(identity) = auth_service.get_user_identity(&token).await {
                let bot_snapshot = api_client
                    .get_json(&token, &format!("/api/bots/{id}"))
                    .await
                    .ok();
                let bot_name = bot_snapshot
                    .as_ref()
                    .and_then(|value| value.get("name"))
                    .and_then(|value| value.as_str());
                let symbol = bot_snapshot
                    .as_ref()
                    .and_then(|value| value.get("symbol"))
                    .and_then(|value| value.as_str());
                let _ = notification_service
                    .notify_bot_started(
                        identity.user_id,
                        id,
                        bot_name,
                        symbol,
                        email_service.as_ref(),
                    )
                    .await;
            }
            Ok(Json(response))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn proxy_stop_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(notification_service): Extension<Arc<NotificationService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let bot_snapshot = api_client
        .get_json(&token, &format!("/api/bots/{id}"))
        .await
        .ok();
    match api_client.stop_bot(&token, id).await {
        Ok(response) => {
            let bot_name = bot_snapshot
                .as_ref()
                .and_then(|value| value.get("name"))
                .and_then(|value| value.as_str());
            let symbol = bot_snapshot
                .as_ref()
                .and_then(|value| value.get("symbol"))
                .and_then(|value| value.as_str());
            let _ = notification_service
                .notify_bot_stopped(
                    identity.user_id,
                    id,
                    bot_name,
                    symbol,
                    email_service.as_ref(),
                )
                .await;
            Ok(Json(response))
        }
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
    api_client
        .create_limit_order(&token, payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_limit_orders(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .list_limit_orders(&token)
        .await
        .map(|data| Json(serde_json::to_value(data).unwrap()))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_limit_order(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(order_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_limit_order(&token, order_id)
        .await
        .map(|data| Json(serde_json::to_value(data).unwrap()))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_limit_order(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UpdateLimitOrder>,
) -> Result<Json<LimitOrderResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .update_limit_order(&token, order_id, payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_delete_limit_order(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(order_id): Path<Uuid>,
) -> Result<Json<LimitOrderResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_limit_order(&token, order_id)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// DCA strategies
async fn proxy_create_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<CreateDCAStrategy>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .create_dca_strategy(&token, payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .list_dca_strategies(&token)
        .await
        .map(|data| Json(serde_json::to_value(data).unwrap()))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(strategy_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_dca_strategy(&token, strategy_id)
        .await
        .map(|data| Json(serde_json::to_value(data).unwrap()))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(strategy_id): Path<Uuid>,
    Json(payload): Json<UpdateDCAStrategy>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .update_dca_strategy(&token, strategy_id, payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_delete_dca(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(strategy_id): Path<Uuid>,
) -> Result<Json<DCAStrategyResponse>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_dca_strategy(&token, strategy_id)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Trading
async fn proxy_trading_buy(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/trading/buy", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_trading_sell(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/trading/sell", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Monte Carlo
async fn proxy_monte_carlo_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    tracing::info!(
        bot_id = ?payload.get("bot_id"),
        iterations = ?payload.get("iterations"),
        "proxy_monte_carlo_create: forwarding to bot service"
    );
    match api_client
        .post_json(&token, "/api/monte-carlo", &payload)
        .await
    {
        Ok(v) => {
            tracing::info!("proxy_monte_carlo_create: bot service returned OK");
            Json(v).into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_monte_carlo_create", &e),
    }
}

async fn proxy_monte_carlo_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/monte-carlo/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_monte_carlo_list_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/monte-carlo/bot/{}", bot_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Backtests
async fn proxy_backtest_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    tracing::info!(
        bot_id = ?payload.get("bot_id"),
        backtest_name = ?payload.get("backtest_name"),
        start = ?payload.get("start_date"),
        end = ?payload.get("end_date"),
        "proxy_backtest_create: forwarding to bot service"
    );
    match api_client
        .post_json(&token, "/api/backtests", &payload)
        .await
    {
        Ok(v) => {
            tracing::info!("proxy_backtest_create: bot service returned OK");
            Json(v).into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_backtest_create", &e),
    }
}

async fn proxy_backtest_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/backtests/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Walk-forward robustness analysis (anchored, rolling K-segment OOS test).
// Each call fans out into K backtests on the bot service, so it shares the
// backtests rate-limit bucket there.
async fn proxy_walk_forward_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    tracing::info!(
        bot_id = ?payload.get("bot_id"),
        n_segments = ?payload.get("n_segments"),
        "proxy_walk_forward_create: forwarding to bot service"
    );
    match api_client
        .post_json(&token, "/api/walk-forward", &payload)
        .await
    {
        Ok(v) => {
            tracing::info!("proxy_walk_forward_create: bot service returned OK");
            Json(v).into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_walk_forward_create", &e),
    }
}

async fn proxy_walk_forward_list_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(bot_id): Path<Uuid>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .get_json(&token, &format!("/api/walk-forward/bot/{bot_id}"))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_walk_forward_list_bot", &e),
    }
}

async fn proxy_research_report_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    tracing::info!(
        bot_id = ?payload.get("bot_id"),
        strategy_id = ?payload.get("strategy_id"),
        "proxy_research_report_create: forwarding to bot service"
    );
    match api_client
        .post_json(&token, "/api/research-report", &payload)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_research_report_create", &e),
    }
}

// --- Strategy entity proxies (research lifecycle spine) --------------------
//
// All passthroughs: the bot service is the source of truth for lifecycle
// enforcement, and its rejection bodies (409 lifecycle_violation /
// missing_validation_evidence) are actionable documents the client must see.

async fn proxy_strategy_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(&token, "/api/strategies", &payload)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_strategy_create", &e),
    }
}

async fn proxy_strategies_list(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.get_json(&token, "/api/strategies").await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_strategies_list", &e),
    }
}

async fn proxy_strategy_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .get_json(&token, &format!("/api/strategies/{id}"))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_strategy_get", &e),
    }
}

async fn proxy_strategy_update(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .patch_json(&token, &format!("/api/strategies/{id}"), &payload)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_strategy_update", &e),
    }
}

async fn proxy_strategy_transition(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(
            &token,
            &format!("/api/strategies/{id}/transition"),
            &payload,
        )
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_strategy_transition", &e),
    }
}

async fn proxy_strategy_events(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .get_json(&token, &format!("/api/strategies/{id}/events"))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_strategy_events", &e),
    }
}

async fn proxy_research_log(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let mut path = "/api/research-log".to_string();
    let qs: Vec<String> = params
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "q" | "kind" | "verdict"))
        .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
        .collect();
    if !qs.is_empty() {
        path = format!("{path}?{}", qs.join("&"));
    }
    match api_client.get_json(&token, &path).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_research_log", &e),
    }
}

async fn proxy_strategy_runs(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .get_json(&token, &format!("/api/strategies/{id}/runs"))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_strategy_runs", &e),
    }
}

// --- Research data layer proxies ------------------------------------------

async fn proxy_research_catalog(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let symbol = params.get("symbol").cloned().unwrap_or_default();
    if symbol.is_empty()
        || !symbol
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return (StatusCode::BAD_REQUEST, "invalid symbol").into_response();
    }
    match api_client
        .get_json(&token, &format!("/api/research/catalog?symbol={symbol}"))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_research_catalog", &e),
    }
}

async fn proxy_research_feature_screen(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    tracing::info!(
        symbol = ?payload.get("symbol"),
        timeframe = ?payload.get("timeframe"),
        "proxy_research_feature_screen: forwarding to bot service"
    );
    match api_client
        .post_json(&token, "/api/research/feature-screen", &payload)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_research_feature_screen", &e),
    }
}

/// CSV dataset upload: raw body straight through, metadata headers preserved.
/// The bot service enforces per-tier row/byte caps; the gateway's body limit
/// is only the transport ceiling.
async fn proxy_dataset_upload(
    Extension(api_client): Extension<Arc<ApiClient>>,
    req: axum::extract::Request,
) -> Response {
    // Take the raw request so we can authenticate from the HEADERS before
    // reading the body. With a `body: String` extractor, Axum buffers and
    // UTF-8-validates the whole (up to 110 MB) payload BEFORE the handler runs
    // — so an unauthenticated client could force the gateway to buffer 110 MB
    // per request just to be told 401. A few concurrent such requests are a
    // cheap memory-pressure DoS. Check the token first; only then read the body.
    let (parts, body) = req.into_parts();
    let headers = &parts.headers;
    let token = match extract_auth_token(headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let mut extra: Vec<(String, String)> = Vec::new();
    for name in ["x-dataset-name", "x-dataset-slug", "x-dataset-mapping"] {
        if let Some(v) = headers.get(name).and_then(|v| v.to_str().ok()) {
            extra.push((name.to_string(), v.to_string()));
        }
    }
    let bytes = match axum::body::to_bytes(body, 110_000_000).await {
        Ok(b) => b,
        Err(_) => {
            return (StatusCode::PAYLOAD_TOO_LARGE, "Dataset upload too large.").into_response();
        }
    };
    let body = match String::from_utf8(bytes.to_vec()) {
        Ok(s) => s,
        Err(_) => return (StatusCode::BAD_REQUEST, "Dataset must be UTF-8 text.").into_response(),
    };
    match api_client
        .post_csv(&token, "/api/datasets", body, &extra)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_dataset_upload", &e),
    }
}

async fn proxy_datasets_list(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.get_json(&token, "/api/datasets").await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_datasets_list", &e),
    }
}

async fn proxy_dataset_delete(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .delete_json(&token, &format!("/api/datasets/{id}"))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_dataset_delete", &e),
    }
}

async fn proxy_backtest_list_bot(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/backtests/bot/{}", bot_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Brokers
async fn proxy_brokers(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/brokers")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_bot_technical_indicators(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/bots/{id}/technical-indicators"))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_broker_symbols(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/brokers/symbols")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// Proxy the per-bot decision journal (activity feed). Same shape as the
/// technical-indicators proxy: forward to the bot service with the caller's
/// token. Powers the "Activity Log" panel on the bot detail view.
async fn proxy_bot_decisions(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    // Forward the caller's `limit` (validated integer, clamped) to the backend.
    // Dropping the query string here made the backend always return its default
    // page size regardless of what the chat bots requested.
    let path = match query.get("limit").and_then(|v| v.parse::<u32>().ok()) {
        Some(limit) => format!("/api/bots/{id}/decisions?limit={}", limit.clamp(1, 1000)),
        None => format!("/api/bots/{id}/decisions"),
    };
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_broker_market_data(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let symbol = query
        .get("symbol")
        .cloned()
        .ok_or(StatusCode::BAD_REQUEST)?;
    let broker_type = query
        .get("broker_type")
        .cloned()
        .ok_or(StatusCode::BAD_REQUEST)?;
    let is_testnet = query
        .get("is_testnet")
        .map(|value| value == "true" || value == "1")
        .unwrap_or(false);

    api_client
        .get_market_data(&token, &symbol, &broker_type, is_testnet)
        .await
        .map(|value| Json(serde_json::to_value(value).unwrap()))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_broker_set_leverage(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/brokers/leverage", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_broker_positions(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/brokers/positions")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Portfolio
async fn proxy_portfolio_summary(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/portfolio")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_sync(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/portfolio/sync", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_add_source(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/portfolio/sources", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_holdings(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/portfolio/holdings")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_list_sources(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/portfolio/sources")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_delete_source(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(source_id): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/portfolio/sources/{}", source_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_sync_one_source(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(source_id): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(
            &token,
            &format!("/api/portfolio/sources/{}/sync", source_id),
            &payload,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_list_onchain(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/portfolio/onchain/investments")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_add_onchain(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/portfolio/onchain/investments", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_opportunities(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/portfolio/opportunities")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_simulate(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/portfolio/opportunities/simulate", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::BAD_REQUEST)
}

async fn proxy_portfolio_patch_holding(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(holding_id): Path<uuid::Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .patch_json(&token, &format!("/api/portfolio/holdings/{holding_id}"), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_portfolio_delete_holding(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(holding_id): Path<uuid::Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/portfolio/holdings/{holding_id}"))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Rebalance plans
async fn proxy_rebalance_list(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/rebalance")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_rebalance_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/rebalance", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::BAD_REQUEST)
}

async fn proxy_rebalance_update(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(plan_id): Path<uuid::Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_json(&token, &format!("/api/rebalance/{plan_id}"), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::BAD_REQUEST)
}

async fn proxy_rebalance_delete(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(plan_id): Path<uuid::Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/rebalance/{plan_id}"))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_rebalance_execute(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(plan_id): Path<uuid::Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, &format!("/api/rebalance/{plan_id}/execute"), &serde_json::json!({}))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_create_credential(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let broker = payload.get("broker").and_then(|v| v.as_str()).unwrap_or("");
    let label = payload.get("label").and_then(|v| v.as_str()).unwrap_or("");
    let has_org = payload.get("org_id").and_then(|v| v.as_str()).is_some();
    tracing::info!(
        broker = %broker,
        label = %label,
        has_org = has_org,
        "proxy_create_credential: forwarding to backend"
    );
    match api_client
        .post_json(&token, "/api/credentials", &payload)
        .await
    {
        Ok(value) => {
            tracing::info!(broker = %broker, "proxy_create_credential: backend OK");
            audit_credential_action(
                &auth_service,
                &headers,
                &token,
                "credential_created",
                value.get("id").and_then(|v| v.as_str()).unwrap_or(""),
                serde_json::json!({ "broker": broker, "label": label, "has_org": has_org }),
                true,
            )
            .await;
            Ok(Json(value))
        }
        Err(e) => {
            tracing::error!(
                broker = %broker,
                label = %label,
                error = %e,
                "proxy_create_credential: backend call failed -> 500"
            );
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

/// Hyperliquid wallet onboarding. Errors pass through with their status so the
/// UI can show the bot's message (e.g. "deposit USDC to Hyperliquid first").
async fn proxy_hyperliquid_agent_prepare(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.post_json(&token, "/api/brokers/hyperliquid/agent/prepare", &payload).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_hyperliquid_agent_prepare", &e),
    }
}

async fn proxy_hyperliquid_agent_confirm(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.post_json(&token, "/api/brokers/hyperliquid/agent/confirm", &payload).await {
        Ok(value) => {
            audit_credential_action(
                &auth_service,
                &headers,
                &token,
                "credential_created",
                value.get("credential_id").and_then(|v| v.as_str()).unwrap_or(""),
                serde_json::json!({ "broker": "hyperliquid", "via": "wallet_agent" }),
                true,
            )
            .await;
            Json(value).into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_hyperliquid_agent_confirm", &e),
    }
}

/// Solana Perps wallet onboarding: same two steps as Hyperliquid, with the
/// bot's error passed through so the UI can show it.
async fn proxy_pacifica_agent_prepare(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.post_json(&token, "/api/brokers/pacifica/agent/prepare", &payload).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_pacifica_agent_prepare", &e),
    }
}

async fn proxy_pacifica_agent_confirm(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.post_json(&token, "/api/brokers/pacifica/agent/confirm", &payload).await {
        Ok(value) => {
            audit_credential_action(
                &auth_service,
                &headers,
                &token,
                "credential_created",
                value.get("credential_id").and_then(|v| v.as_str()).unwrap_or(""),
                serde_json::json!({ "broker": "pacifica", "via": "wallet_agent" }),
                true,
            )
            .await;
            Json(value).into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_pacifica_agent_confirm", &e),
    }
}

async fn proxy_rotate_credential(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let value = api_client
        .post_json(&token, &format!("/api/credentials/{}/rotate", id), &payload)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    audit_credential_action(
        &auth_service,
        &headers,
        &token,
        "credential_rotated",
        &id.to_string(),
        serde_json::json!({}),
        true,
    )
    .await;
    Ok(Json(value))
}

async fn proxy_reveal_credential(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<OrgQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let org_id_meta = query.org_id.clone();
    let path = if let Some(org_id) = query.org_id {
        let qs = build_query(&[("org_id", org_id)]);
        format!("/api/credentials/{}/reveal?{}", id, qs)
    } else {
        format!("/api/credentials/{}/reveal", id)
    };
    let value = api_client
        .get_json(&token, &path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Revealing a credential returns a plaintext exchange secret — the single
    // most sensitive read in the system. This is in the must-log-or-refuse set:
    // if we cannot durably record WHO revealed WHICH credential, we do not hand
    // the secret back (fail closed). The secret value itself is never logged.
    let actor = match auth_service.get_user_identity(&token).await {
        Ok(identity) => audit::Actor::from_identity(&identity, &headers),
        Err(_) => audit::Actor::anonymous(&headers, None),
    };
    let event = audit::AuditEvent::new(actor, audit::category::CREDENTIAL, "credential_revealed")
        .severity(audit::severity::CRITICAL)
        .target("credential", id.to_string(), None)
        .metadata(serde_json::json!({ "org_id": org_id_meta }))
        .description("exchange credential secret revealed");
    if audit::record_or_refuse(auth_service.pool(), &event)
        .await
        .is_err()
    {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    Ok(Json(value))
}

async fn proxy_revoke_credential(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<OrgQuery>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let org_id_meta = query.org_id.clone();
    let path = if let Some(org_id) = query.org_id {
        let qs = build_query(&[("org_id", org_id)]);
        format!("/api/credentials/{}?{}", id, qs)
    } else {
        format!("/api/credentials/{}", id)
    };
    let value = api_client
        .delete_json(&token, &path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    audit_credential_action(
        &auth_service,
        &headers,
        &token,
        "credential_revoked",
        &id.to_string(),
        serde_json::json!({ "org_id": org_id_meta }),
        true,
    )
    .await;
    Ok(Json(value))
}

/// Best-effort audit helper for non-reveal credential lifecycle actions
/// (create/rotate/revoke). Resolves the actor from the bearer token and writes
/// a single `credential` audit row; never blocks the action on a log failure.
async fn audit_credential_action(
    auth_service: &Arc<AuthService>,
    headers: &HeaderMap,
    token: &str,
    event_type: &'static str,
    credential_id: &str,
    metadata: Value,
    success: bool,
) {
    let actor = match auth_service.get_user_identity(token).await {
        Ok(identity) => audit::Actor::from_identity(&identity, headers),
        Err(_) => audit::Actor::anonymous(headers, None),
    };
    let event = audit::AuditEvent::new(actor, audit::category::CREDENTIAL, event_type)
        .severity(audit::severity::WARNING)
        .success(success)
        .target("credential", credential_id, None)
        .metadata(metadata);
    audit::record(auth_service.pool(), event).await;
}

// Risk
async fn proxy_upsert_risk_limits(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/risk/limits", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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
    builder
        .body(Body::from(bytes))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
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
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Orgs
async fn proxy_create_org(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/orgs", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_orgs(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/orgs")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_org_members(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/members", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_org_policy(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/policy", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_put_org_policy(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_json(&token, &format!("/api/orgs/{}/policy", org_id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_strategy_approvals(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let mut path = format!("/api/orgs/{}/strategy-approvals", org_id);
    if let Some(strategy_id) = params.get("strategy_id") {
        path = format!("{path}?strategy_id={}", urlencoding::encode(strategy_id));
    }
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_create_strategy_approval(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(
            &token,
            &format!("/api/orgs/{}/strategy-approvals", org_id),
            &payload,
        )
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_create_strategy_approval", &e),
    }
}

async fn proxy_org_research_log(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let mut path = format!("/api/orgs/{}/research-log", org_id);
    let qs: Vec<String> = params
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "q" | "kind" | "verdict"))
        .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
        .collect();
    if !qs.is_empty() {
        path = format!("{path}?{}", qs.join("&"));
    }
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_org_strategies(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/strategies", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_org_member_strategy_runs(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, owner_id, strategy_id)): Path<(Uuid, Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(
            &token,
            &format!(
                "/api/orgs/{}/members/{}/strategies/{}/runs",
                org_id, owner_id, strategy_id
            ),
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_org_datasets(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/datasets", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_org_audit_export(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let qs: Vec<String> = params
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "format" | "limit"))
        .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
        .collect();
    let mut path = format!("/api/orgs/{}/audit/export", org_id);
    if !qs.is_empty() {
        path = format!("{path}?{}", qs.join("&"));
    }
    match api_client.get_text(&token, &path).await {
        Ok((status, content_type, body)) => {
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                [(axum::http::header::CONTENT_TYPE, content_type)],
                body,
            )
                .into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_org_audit_export", &e),
    }
}

async fn proxy_org_audit_verify_chain(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/audit/verify-chain", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_org_sla(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let mut path = format!("/api/orgs/{}/sla", org_id);
    if let Some(days) = params.get("days") {
        path = format!("{path}?days={}", urlencoding::encode(days));
    }
    api_client
        .get_json(&token, &path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_scim_list(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let qs: Vec<String> = params
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "filter" | "startIndex" | "count"))
        .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
        .collect();
    let mut path = format!("/api/orgs/{}/scim/v2/Users", org_id);
    if !qs.is_empty() {
        path = format!("{path}?{}", qs.join("&"));
    }
    match api_client.get_json(&token, &path).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_scim_list", &e),
    }
}

async fn proxy_scim_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(
            &token,
            &format!("/api/orgs/{}/scim/v2/Users", org_id),
            &payload,
        )
        .await
    {
        Ok(v) => (StatusCode::CREATED, Json(v)).into_response(),
        Err(e) => passthrough_upstream_error("proxy_scim_create", &e),
    }
}

async fn proxy_scim_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, member_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .get_json(
            &token,
            &format!("/api/orgs/{}/scim/v2/Users/{}", org_id, member_id),
        )
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_scim_get", &e),
    }
}

async fn proxy_scim_patch(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, member_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .patch_json(
            &token,
            &format!("/api/orgs/{}/scim/v2/Users/{}", org_id, member_id),
            &payload,
        )
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_scim_patch", &e),
    }
}

async fn proxy_scim_delete(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, member_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .delete_json(
            &token,
            &format!("/api/orgs/{}/scim/v2/Users/{}", org_id, member_id),
        )
        .await
    {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => passthrough_upstream_error("proxy_scim_delete", &e),
    }
}

async fn proxy_fund_investors(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(fund_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/funds/{}/investors", fund_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// Text passthrough so statement links can download CSV / open HTML directly.
async fn proxy_fund_statement(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((fund_id, managed_account_id)): Path<(Uuid, Uuid)>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let mut path = format!(
        "/api/funds/{}/accounts/{}/statement",
        fund_id, managed_account_id
    );
    if let Some(format) = params.get("format") {
        path = format!("{path}?format={}", urlencoding::encode(format));
    }
    match api_client.get_text(&token, &path).await {
        Ok((status, content_type, body)) => {
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                [(axum::http::header::CONTENT_TYPE, content_type)],
                body,
            )
                .into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_fund_statement", &e),
    }
}

// ── Fund fee settlement proxies ──────────────────────────────────────────
//
// These forward the upstream status rather than flattening to 500: the
// settlement endpoints answer with meaningful 4xx codes (409
// `nothing_to_invoice`, 409 `duplicate_period`, 404 `invoice_not_found`) that
// the UI needs in order to tell "nothing to bill" apart from "the server
// broke".
//
// Note the platform never moves money on these paths — it records that a
// settlement happened between client and manager off-platform.

/// GET the raw fee accrual ledger for one managed account.
async fn proxy_fund_ledger(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((fund_id, managed_account_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .get_json(
            &token,
            &format!("/api/funds/{fund_id}/accounts/{managed_account_id}/ledger"),
        )
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_fund_ledger", &e),
    }
}

/// POST — bill every accrued fee not already invoiced on this account.
async fn proxy_fund_issue_invoice(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((fund_id, managed_account_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(
            &token,
            &format!("/api/funds/{fund_id}/accounts/{managed_account_id}/invoices"),
            &payload,
        )
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_fund_issue_invoice", &e),
    }
}

/// GET every invoice in the fund, optionally filtered to one client.
async fn proxy_fund_invoices(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(fund_id): Path<Uuid>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let mut path = format!("/api/funds/{fund_id}/invoices");
    if let Some(account_id) = params.get("managed_account_id") {
        path = format!(
            "{path}?managed_account_id={}",
            urlencoding::encode(account_id)
        );
    }
    match api_client.get_json(&token, &path).await {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_fund_invoices", &e),
    }
}

/// GET one invoice with its billed periods, payments, and balance.
async fn proxy_fund_invoice_detail(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((fund_id, invoice_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .get_json(
            &token,
            &format!("/api/funds/{fund_id}/invoices/{invoice_id}"),
        )
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_fund_invoice_detail", &e),
    }
}

/// POST — record that the client settled (part of) this invoice off-platform.
async fn proxy_fund_record_payment(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((fund_id, invoice_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(
            &token,
            &format!("/api/funds/{fund_id}/invoices/{invoice_id}/payments"),
            &payload,
        )
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_fund_record_payment", &e),
    }
}

/// POST — void an invoice raised in error.
async fn proxy_fund_void_invoice(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((fund_id, invoice_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .post_json(
            &token,
            &format!("/api/funds/{fund_id}/invoices/{invoice_id}/void"),
            &payload,
        )
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_fund_void_invoice", &e),
    }
}

/// GET the settlement methods a manager may record, so the UI does not have to
/// hardcode the bot's CHECK constraint.
async fn proxy_fund_payment_methods(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .get_json(&token, "/api/funds/payment-methods")
        .await
    {
        Ok(value) => Json(value).into_response(),
        Err(e) => passthrough_upstream_error("proxy_fund_payment_methods", &e),
    }
}

/// HTML passthrough for the client-deliverable research report artifact. The
/// bot renders the document; this proxy forwards status + content type
/// verbatim so the browser can open it in a new tab (and print to PDF).
async fn proxy_research_report_export(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    let qs: Vec<String> = params
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "strategy_id" | "run_id" | "org_id" | "owner_id"))
        .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
        .collect();
    let path = format!("/api/research-report/export?{}", qs.join("&"));
    match api_client.get_text(&token, &path).await {
        Ok((status, content_type, body)) => {
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (
                status,
                [(axum::http::header::CONTENT_TYPE, content_type)],
                body,
            )
                .into_response()
        }
        Err(e) => passthrough_upstream_error("proxy_research_report_export", &e),
    }
}

async fn proxy_add_org_member(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, &format!("/api/orgs/{}/members", org_id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_org_member(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, member_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_json(
            &token,
            &format!("/api/orgs/{}/members/{}", org_id, member_id),
            &payload,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_remove_org_member(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, member_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(
            &token,
            &format!("/api/orgs/{}/members/{}", org_id, member_id),
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// ---------------------------------------------------------------------------
// Enterprise / organization features (branding, SAML config, desks, webhooks,
// API keys, limits). These are all authenticated JSON endpoints, so they ride
// the existing gRPC bridge with the caller's JWT. The *public* SAML browser
// flow (metadata/login/acs/sls) does NOT go through here — it is routed
// directly to the bot's HTTP listener by Traefik (see docker-compose), because
// the bridge cannot carry the unauthenticated, cookie-setting, redirecting
// callback.
// ---------------------------------------------------------------------------

// Branding (white-label theming)
async fn proxy_get_org_branding(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/branding", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_org_branding(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_json(&token, &format!("/api/orgs/{}/branding", org_id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// SAML IdP config (Phase 1 plumbing — authenticated org-admin CRUD)
async fn proxy_get_org_saml(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/sso/saml", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_upsert_org_saml(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_json(&token, &format!("/api/orgs/{}/sso/saml", org_id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_patch_org_saml(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .patch_json(&token, &format!("/api/orgs/{}/sso/saml", org_id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_delete_org_saml(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/orgs/{}/sso/saml", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Authenticated SP metadata convenience (also publicly reachable via Traefik;
// proxied here so the in-app SAML panel can render it for the logged-in admin).
async fn proxy_get_org_saml_metadata(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Response, StatusCode> {
    let token = extract_auth_token(&headers)?;
    let (status, bytes, content_type) = api_client
        .get_raw_proxy(
            &token,
            &format!("/api/orgs/{}/sso/saml/metadata.xml", org_id),
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut builder = Response::builder().status(status);
    if !content_type.is_empty() {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }
    builder
        .body(Body::from(bytes))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Trading desks
async fn proxy_create_desk(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, &format!("/api/orgs/{}/desks", org_id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_desks(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/desks", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_desk(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, desk_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/desks/{}", org_id, desk_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_desk(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, desk_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .patch_json(
            &token,
            &format!("/api/orgs/{}/desks/{}", org_id, desk_id),
            &payload,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_delete_desk(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, desk_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/orgs/{}/desks/{}", org_id, desk_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_desk_bots(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, desk_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(
            &token,
            &format!("/api/orgs/{}/desks/{}/bots", org_id, desk_id),
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_assign_bot_to_desk(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, desk_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(
            &token,
            &format!("/api/orgs/{}/desks/{}/bots", org_id, desk_id),
            &payload,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_unassign_bot_from_desk(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, desk_id, bot_id)): Path<(Uuid, Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(
            &token,
            &format!("/api/orgs/{}/desks/{}/bots/{}", org_id, desk_id, bot_id),
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Webhook subscriptions
async fn proxy_create_webhook(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, &format!("/api/orgs/{}/webhooks", org_id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_webhooks(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/webhooks", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_webhook(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, webhook_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(
            &token,
            &format!("/api/orgs/{}/webhooks/{}", org_id, webhook_id),
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_update_webhook(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, webhook_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .patch_json(
            &token,
            &format!("/api/orgs/{}/webhooks/{}", org_id, webhook_id),
            &payload,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_delete_webhook(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, webhook_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(
            &token,
            &format!("/api/orgs/{}/webhooks/{}", org_id, webhook_id),
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_rotate_webhook_secret(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, webhook_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(
            &token,
            &format!("/api/orgs/{}/webhooks/{}/rotate-secret", org_id, webhook_id),
            &Value::Null,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_test_webhook(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, webhook_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(
            &token,
            &format!("/api/orgs/{}/webhooks/{}/test", org_id, webhook_id),
            &Value::Null,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_webhook_deliveries(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, webhook_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(
            &token,
            &format!("/api/orgs/{}/webhooks/{}/deliveries", org_id, webhook_id),
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_retry_webhook_delivery(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, delivery_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(
            &token,
            &format!(
                "/api/orgs/{}/webhooks/deliveries/{}/retry",
                org_id, delivery_id
            ),
            &Value::Null,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Per-org API keys (SDK auth)
async fn proxy_create_api_key(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, &format!("/api/orgs/{}/api-keys", org_id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_list_api_keys(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/api-keys", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_revoke_api_key(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path((org_id, key_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/orgs/{}/api-keys/{}", org_id, key_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Per-org limits (read-only for org admins; writes are internal-admin only)
async fn proxy_get_org_exchange_cap(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/limits/exchanges", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_org_audit_retention(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/limits/retention", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_get_org_user_cap(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/orgs/{}/limits/users", org_id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Live engine SLA (any authenticated caller)
async fn proxy_get_sla(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/sla")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Copy trading
async fn proxy_copy_trading_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/copy-trading", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_list(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/copy-trading")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_sources(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/copy-trading/sources")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_follow_source(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(source_bot_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(
            &token,
            &format!("/api/copy-trading/sources/{}/follow", source_bot_id),
            &Value::Null,
        )
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// Proxy for the featured-leader copy endpoint. The bot returns 404 for
/// unknown leader_ids and 422 with structured error bodies for "no
/// compatible broker connected" / "credential class mismatch" — the
/// dashboard renders those into a helpful CTA. The shared `post_json`
/// helper folds non-2xx into a single Err string, so we sniff for the
/// known error tokens in that string and re-emit a 422 with the matching
/// hint. Anything else stays a generic 500.
async fn proxy_copy_trading_follow_featured_leader(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(leader_id): Path<String>,
    body: Option<Json<Value>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let token = extract_auth_token(&headers).map_err(|status| {
        (
            status,
            Json(serde_json::json!({"error": "missing_auth_token"})),
        )
    })?;
    let payload = body.map(|Json(v)| v).unwrap_or(Value::Null);
    let path = format!("/api/copy-trading/featured/{}/follow", leader_id);
    match api_client.post_json(&token, &path, &payload).await {
        Ok(value) => Ok(Json(value)),
        Err(err) => {
            tracing::warn!(
                leader_id = %leader_id,
                error = %err,
                "proxy_copy_trading_follow_featured_leader: upstream error"
            );
            // post_json's error string is "upstream HTTP {status} ... : {body}".
            // Try to recover the structured body the bot emitted so the
            // dashboard can render the hint instead of a generic message.
            if let Some(idx) = err.find(": ") {
                if let Ok(parsed) = serde_json::from_str::<Value>(&err[idx + 2..]) {
                    let status = if err.contains("HTTP 404") {
                        StatusCode::NOT_FOUND
                    } else if err.contains("HTTP 422") {
                        StatusCode::UNPROCESSABLE_ENTITY
                    } else {
                        StatusCode::BAD_GATEWAY
                    };
                    return Err((status, Json(parsed)));
                }
            }
            Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "backend_unavailable", "detail": err})),
            ))
        }
    }
}

async fn proxy_copy_trading_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/copy-trading/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_update(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_json(&token, &format!("/api/copy-trading/{}", id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_copy_trading_delete(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/copy-trading/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Sniper
async fn proxy_sniper_create(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .post_json(&token, "/api/sniper", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_sniper_list(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/sniper")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_sniper_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, &format!("/api/sniper/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_sniper_update(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .put_json(&token, &format!("/api/sniper/{}", id), &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_sniper_delete(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .delete_json(&token, &format!("/api/sniper/{}", id))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Public trading info
async fn proxy_strategy_library(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/strategy-library")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn proxy_public_tokens(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/public/tokens")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_prices(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/public/prices")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_copy_trading_sources(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/public/copy-trading/sources")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_gas(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/public/gas")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_quote(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .post_public_json_value("/api/public/quote", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_estimate(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .post_public_json_value("/api/public/estimate", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Solana public
async fn proxy_solana_quote(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .post_json("", "/api/solana/quote", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_solana_swap(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .post_json("", "/api/solana/swap", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_solana_status(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Path(signature): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json(&format!("/api/solana/status/{}", signature))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// EVM public
async fn proxy_evm_chains(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/evm/chains")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
/// Pools, depth and checks for a pair before a swap (read-only; see the
/// bot's `api::pool_check`). The query string passes through unchanged; the
/// bot's reason for a refusal (unknown token, no pools) reaches the page.
async fn proxy_evm_pool_check(
    Extension(api_client): Extension<Arc<ApiClient>>,
    axum::extract::RawQuery(query): axum::extract::RawQuery,
) -> Response {
    let path = format!("/api/evm/pool-check?{}", query.unwrap_or_default());
    match api_client.get_public_json(&path).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            let msg = e.strip_prefix("HTTP 400: ").map(str::to_string);
            let status = if msg.is_some() { StatusCode::BAD_REQUEST } else { StatusCode::BAD_GATEWAY };
            (status, Json(serde_json::json!({ "error": msg.unwrap_or_else(|| "pool check unavailable".to_string()) }))).into_response()
        }
    }
}

/// Graveyard Test (read-only, public; see the bot's `api::graveyard`). The
/// path passes through unchanged; the bot's error message reaches the page.
async fn proxy_graveyard(
    Extension(api_client): Extension<Arc<ApiClient>>,
    uri: axum::http::Uri,
) -> Response {
    match api_client.get_public_json(uri.path()).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            let (status, msg) = match e.split_once(": ") {
                Some((code, rest)) if code == "HTTP 400" => (StatusCode::BAD_REQUEST, rest.to_string()),
                Some((code, _)) if code == "HTTP 404" => (StatusCode::NOT_FOUND, "No Graveyard Test report yet".to_string()),
                Some((code, _)) if code == "HTTP 429" => (StatusCode::TOO_MANY_REQUESTS, "Busy, try again in a minute".to_string()),
                _ => (StatusCode::BAD_GATEWAY, "Graveyard Test unavailable".to_string()),
            };
            (status, Json(serde_json::json!({ "error": msg }))).into_response()
        }
    }
}

async fn proxy_evm_quote(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .post_json("", "/api/evm/quote", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_build_tx(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .post_json("", "/api/evm/build-tx", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_swap(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .post_json("", "/api/evm/swap", &payload)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_status(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Path((chain, tx_hash)): Path<(String, String)>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json(&format!("/api/evm/status/{}/{}", chain, tx_hash))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Authed swap analytics/history
async fn proxy_solana_history(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/solana/history")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_solana_analytics(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/solana/analytics")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_history(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/evm/history")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_evm_analytics(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/evm/analytics")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Fees/tiers
async fn proxy_public_fees(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/fees")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_tiers(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/tiers")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_public_tiers_free(
    Extension(api_client): Extension<Arc<ApiClient>>,
) -> Result<Json<Value>, StatusCode> {
    api_client
        .get_public_json("/api/tiers/free")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
async fn proxy_tier_usage(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let token = extract_auth_token(&headers)?;
    api_client
        .get_json(&token, "/api/tier/usage")
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Productized APIs
/// Embedded at compile time from `backend/agent/`, which the Docker build has
/// already rebranded, so each brand's binary carries its own name.
const AGENT_SKILL_MD: &str = include_str!("../agent/SKILL.md");

async fn serve_agent_skill() -> Response {
    let base_url = std::env::var("APP_BASE_URL")
        .ok()
        .map(|v| v.trim().trim_end_matches('/').to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "http://localhost:5000".to_string());
    (
        [
            (header::CONTENT_TYPE, "text/markdown; charset=utf-8"),
            // Short cache: agents re-read this file, and it changes with the API.
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        AGENT_SKILL_MD
            .replace("{{BASE_URL}}", &base_url)
            .replace("{{MCP_NAME}}", &mcp::server_slug()),
    )
        .into_response()
}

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

async fn proxy_products_list_keys(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.get_json(&token, "/api/products/keys").await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_products_list_keys", &e),
    }
}

async fn proxy_products_revoke_key(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(key_id): Path<Uuid>,
) -> Response {
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client
        .delete_json(&token, &format!("/api/products/keys/{}", key_id))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error("proxy_products_revoke_key", &e),
    }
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
) -> Response {
    proxy_product_post_dual_auth(api_client, headers, "/api/products/dex/evm/quote", payload).await
}

async fn proxy_products_dex_solana_quote(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    proxy_product_post_dual_auth(
        api_client,
        headers,
        "/api/products/dex/solana/quote",
        payload,
    )
    .await
}

async fn proxy_products_portfolio_summary(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
) -> Response {
    proxy_product_get_dual_auth(api_client, headers, "/api/products/portfolio/summary").await
}

async fn proxy_products_portfolio_sync(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    proxy_product_post_dual_auth(api_client, headers, "/api/products/portfolio/sync", payload).await
}

async fn proxy_products_research_monte_carlo(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    proxy_product_post_dual_auth(
        api_client,
        headers,
        "/api/products/research/monte-carlo",
        payload,
    )
    .await
}

async fn proxy_products_research_monte_carlo_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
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
) -> Response {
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
) -> Response {
    proxy_product_post_dual_auth(
        api_client,
        headers,
        "/api/products/research/backtests",
        payload,
    )
    .await
}

async fn proxy_products_research_backtests_get(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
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
) -> Response {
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
) -> Response {
    // Pass the upstream status through (401 bad key, 403 wrong permission,
    // 404 unknown id) rather than flattening it to 500: API-key callers are
    // usually agents that decide what to do next from the status code.
    if let Some(api_key) = extract_api_key(&headers) {
        return match api_client.get_json_with_api_key(&api_key, path).await {
            Ok(v) => Json(v).into_response(),
            Err(e) => passthrough_upstream_error(
                &format!("proxy_product_get_dual_auth[api_key,{}]", path),
                &e,
            ),
        };
    }
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.get_json(&token, path).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error(
            &format!("proxy_product_get_dual_auth[bearer,{}]", path),
            &e,
        ),
    }
}

async fn proxy_product_post_dual_auth(
    api_client: Arc<ApiClient>,
    headers: HeaderMap,
    path: &str,
    payload: Value,
) -> Response {
    tracing::info!(path = %path, "proxy_product_post_dual_auth: forwarding to bot service");
    if let Some(api_key) = extract_api_key(&headers) {
        return match api_client
            .post_json_with_api_key(&api_key, path, &payload)
            .await
        {
            Ok(v) => Json(v).into_response(),
            Err(e) => passthrough_upstream_error(
                &format!("proxy_product_post_dual_auth[api_key,{}]", path),
                &e,
            ),
        };
    }
    let token = match extract_auth_token(&headers) {
        Ok(t) => t,
        Err(s) => return s.into_response(),
    };
    match api_client.post_json(&token, path, &payload).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => passthrough_upstream_error(
            &format!("proxy_product_post_dual_auth[bearer,{}]", path),
            &e,
        ),
    }
}

// ------------------------------
// Helpers
// ------------------------------

/// Convert an api_client error string into a Response that preserves the
/// upstream status code and surfaces the upstream message to the browser.
/// Recognizes both "HTTP {n}: {detail}" (http_json) and
/// "upstream HTTP {n} {method} {path}: {detail}" (grpc_json).
fn passthrough_upstream_error(label: &str, error_string: &str) -> Response {
    tracing::error!(error = %error_string, "{}: upstream returned error", label);

    let (status, detail) = parse_upstream_error(error_string);
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY);
    (status, detail).into_response()
}

fn parse_upstream_error(s: &str) -> (u16, String) {
    if let Some(rest) = s.strip_prefix("HTTP ") {
        if let Some((code_str, detail)) = rest.split_once(':') {
            if let Ok(code) = code_str.trim().parse::<u16>() {
                return (code, detail.trim_start().to_string());
            }
        }
    }
    if let Some(rest) = s.strip_prefix("upstream HTTP ") {
        let mut parts = rest.splitn(2, ':');
        if let Some(prefix) = parts.next() {
            if let Some(code_str) = prefix.split_whitespace().next() {
                if let Ok(code) = code_str.parse::<u16>() {
                    let detail = parts.next().unwrap_or("").trim_start().to_string();
                    return (code, detail);
                }
            }
        }
    }
    (502, s.to_string())
}

pub(crate) fn extract_auth_token(headers: &HeaderMap) -> Result<String, StatusCode> {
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

pub(crate) fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(axum::http::header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(';')
        .map(|part| part.trim())
        .find_map(|part| part.strip_prefix(&format!("{name}=")))
        .map(|value| value.to_string())
}

/// Everything but `upgrade-insecure-requests`, which is decided per request.
macro_rules! csp_directives {
    () => {
        "default-src 'self'; \
         script-src 'self' 'wasm-unsafe-eval' https://www.googletagmanager.com https://challenges.cloudflare.com https://static.cloudflareinsights.com; \
         style-src 'self' 'unsafe-inline'; \
         img-src 'self' data: https:; \
         font-src 'self'; \
         connect-src 'self' https://api.binance.com wss://stream.binance.com \
         https://coins.llama.fi https://yields.llama.fi \
         wss://ws.kraken.com wss://ws-feed.exchange.coinbase.com wss://ws.bitstamp.net \
         https://www.googletagmanager.com https://www.google-analytics.com \
         https://*.google-analytics.com https://*.analytics.google.com \
         https://challenges.cloudflare.com https://cloudflareinsights.com; \
         object-src 'none'; \
         base-uri 'self'; \
         form-action 'self'; \
         frame-src https://www.googletagmanager.com https://challenges.cloudflare.com; \
         frame-ancestors 'none'"
    };
}

/// Sets the Content-Security-Policy, adding `upgrade-insecure-requests` only
/// when the request reached us over HTTPS (Traefik sets X-Forwarded-Proto).
///
/// The directive makes the browser rewrite every subresource URL to https://.
/// On a plain-HTTP origin such as http://<host>:5000 or :8080 there is no TLS
/// listener, so every stylesheet, script and the wasm failed to load and the
/// page rendered as bare unstyled HTML.
async fn content_security_policy(request: Request<Body>, next: Next) -> Response {
    let over_https = request
        .headers()
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|proto| proto.eq_ignore_ascii_case("https"));
    let mut response = next.run(request).await;
    let policy = if over_https {
        concat!(csp_directives!(), "; upgrade-insecure-requests")
    } else {
        csp_directives!()
    };
    response
        .headers_mut()
        .insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(policy));
    response
}

async fn csrf_middleware(request: Request<Body>, next: Next) -> Result<Response, StatusCode> {
    let method = request.method().clone();
    if method == Method::GET || method == Method::HEAD || method == Method::OPTIONS {
        return Ok(next.run(request).await);
    }

    let path = request.uri().path();
    let exempt_auth_path = matches!(
        path,
        "/api/auth/login"
            | "/api/auth/register"
            | "/api/auth/google"
            | "/api/auth/x"
            | "/api/auth/password-reset/request"
            | "/api/auth/password-reset/confirm"
            // /refresh and /logout must be exempt or they deadlock: once the
            // 15-min csrf_token cookie lapses (while the 30-day refresh_token
            // lives on), a session is still "present", so every mutating
            // request — including the very refresh that would re-mint a fresh
            // csrf_token — would 403 on the missing CSRF header. They are safe
            // to exempt: the refresh_token cookie is SameSite=Lax, so a forged
            // cross-site POST can't carry it, and logout only clears cookies.
            | "/api/auth/refresh"
            | "/api/auth/logout"
            // Pre-login: no session, so no CSRF cookie yet. The wallet
            // signature and the HttpOnly sign-up cookie carry the proof.
            | "/api/auth/wallet/challenge"
            | "/api/auth/wallet/verify"
            | "/api/auth/signup-intent"
            // Authorised by the HMAC token in the link, and posted from a page
            // opened out of an email, which never carries the CSRF header.
            | "/api/email/unsubscribe"
    ) || path.starts_with("/api/auth/confirm/")
        || path.starts_with("/api/auth/google/")
        || path.starts_with("/api/auth/x/");
    // gRPC-Web POSTs (the WASM client → bot-service path) are not CSRF
    // targets: they require a CORS preflight (non-simple Content-Type
    // application/grpc-web+proto), which a forged cross-origin form cannot
    // perform. Without this exemption the browser's gRPC-Web client — which
    // does not attach the X-CSRF-Token header — gets a 403 from this gate
    // before the request can reach the backend's BotService.
    let is_grpc_web = path.starts_with("/agontrade.bot.")
        || request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|ct| ct.starts_with("application/grpc-web"));
    if exempt_auth_path
        || is_grpc_web
        || path.starts_with("/api/public/")
        || path.starts_with("/api/affiliate/register")
        || path == "/api/log"
    {
        return Ok(next.run(request).await);
    }

    let headers = request.headers();
    let has_session_cookie = cookie_value(headers, "access_token").is_some()
        || cookie_value(headers, "refresh_token").is_some();
    if !has_session_cookie {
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
        "{name}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age_seconds}{secure}"
    );
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn public_cookie(name: &str, value: &str, max_age_seconds: i64) -> HeaderValue {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    let cookie = format!("{name}={value}; SameSite=Lax; Path=/; Max-Age={max_age_seconds}{secure}");
    HeaderValue::from_str(&cookie).unwrap()
}

fn csrf_cookie(value: &str, max_age_seconds: i64) -> HeaderValue {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    let cookie =
        format!("csrf_token={value}; SameSite=Lax; Path=/; Max-Age={max_age_seconds}{secure}");
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn clear_cookie(name: &str, http_only: bool) -> HeaderValue {
    let secure = if cookie_secure() { "; Secure" } else { "" };
    let http_only_flag = if http_only { "; HttpOnly" } else { "" };
    let cookie = format!("{name}=; SameSite=Lax; Path=/; Max-Age=0{http_only_flag}{secure}");
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

pub(crate) fn cookie_secure() -> bool {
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

#[cfg(test)]
mod bot_data_proxy_tests {
    use super::{bot_data_path_allowed, Method};

    const BOT: &str = "6f1c2a7e-3b4d-4e5f-8a9b-0c1d2e3f4a5b";

    #[test]
    fn market_reads_and_the_two_post_tools_pass() {
        assert!(bot_data_path_allowed(&Method::GET, "/api/market/sentiment"));
        assert!(bot_data_path_allowed(&Method::GET, "/api/market/capabilities"));
        assert!(bot_data_path_allowed(&Method::GET, "/api/market/heatmap/funding-zscore"));
        assert!(bot_data_path_allowed(&Method::POST, "/api/market/news/tone"));
        assert!(bot_data_path_allowed(&Method::POST, "/api/market/tools/position-size"));
        assert!(!bot_data_path_allowed(&Method::POST, "/api/market/sentiment"));
        assert!(!bot_data_path_allowed(&Method::DELETE, "/api/market/sentiment"));
    }

    #[test]
    fn bot_state_routes_need_a_uuid_and_the_right_method() {
        for tail in ["metrics", "grid", "donchian", "market-making", "ml/status", "orders"] {
            assert!(bot_data_path_allowed(&Method::GET, &format!("/api/bots/{BOT}/{tail}")), "{tail}");
        }
        assert!(bot_data_path_allowed(&Method::POST, &format!("/api/bots/{BOT}/ml/train")));
        assert!(!bot_data_path_allowed(&Method::GET, &format!("/api/bots/{BOT}/ml/train")));
        assert!(!bot_data_path_allowed(&Method::POST, &format!("/api/bots/{BOT}/grid")));
        assert!(!bot_data_path_allowed(&Method::GET, "/api/bots/not-a-uuid/grid"));
        assert!(bot_data_path_allowed(&Method::GET, "/api/bots/ml/features"));
        for tail in ["performance", "activity", "analytics", "bot-terminal"] {
            assert!(bot_data_path_allowed(&Method::GET, &format!("/api/account/{tail}")), "{tail}");
            assert!(!bot_data_path_allowed(&Method::POST, &format!("/api/account/{tail}")), "{tail}");
        }
        assert!(bot_data_path_allowed(&Method::GET, "/api/strategy-matrix"));
        assert!(!bot_data_path_allowed(&Method::GET, "/api/account/delete"));
    }

    #[test]
    fn new_routes_coexist_with_the_existing_bot_routes() {
        use axum::routing::{get, post, put};
        async fn h() {}
        // axum panics on construction if two routes conflict.
        let _ = axum::Router::<()>::new()
            .route("/api/bots/{id}", get(h).put(h))
            .route("/api/bots/{id}/start", post(h))
            .route("/api/bots/{id}/performance", get(h))
            .route("/api/bots/indicators", get(h))
            .route("/api/market-intelligence/overview", get(h))
            .route("/api/marketplace/strategies/{id}", put(h))
            .route("/api/bots/ml/features", get(h))
            .route("/api/bots/{id}/metrics", get(h))
            .route("/api/bots/{id}/ml/status", get(h))
            .route("/api/bots/{id}/ml/train", post(h))
            .route("/api/market/{*rest}", get(h).post(h));
    }

    #[test]
    fn traversal_and_odd_paths_are_refused() {
        assert!(!bot_data_path_allowed(&Method::GET, "/api/market/../internal/market/reports/daily"));
        assert!(!bot_data_path_allowed(&Method::GET, "/api/market//sentiment"));
        assert!(!bot_data_path_allowed(&Method::GET, "/api/market/a%2Fb"));
        assert!(!bot_data_path_allowed(&Method::GET, "/api/market/a/b/c/d"));
        assert!(!bot_data_path_allowed(&Method::GET, "/api/internal/market/reports/daily"));
    }
}
