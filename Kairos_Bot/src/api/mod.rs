pub mod auth;
pub mod users;
pub mod trading_bots;
pub mod trading;
pub mod monte_carlo;
pub mod broker_endpoints;

use axum::{
    http::StatusCode,
    response::Json,
    routing::{get, post, put, delete},
    Router,
    extract::{Extension, State},
    middleware,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower_http::cors::CorsLayer;
use crate::security::auth::{AuthService, jwt_auth_middleware, create_rate_limit_middleware};

pub fn create_router(pool: PgPool, auth_service: AuthService) -> Router {
    // Create public routes (no authentication required)
    let public_routes = Router::new()
        .route("/health", get(health_check))
        .route("/api/auth/login", post(auth::login));
    
    // Create protected routes with JWT authentication and tier-based rate limiting
    let protected_routes = Router::new()
        // User management endpoints  
        .route("/api/users", post(users::create_user))
        .route("/api/users/me", get(users::get_current_user))
        .route("/api/users/me", put(users::update_current_user))
        
        // Trading bot endpoints with tier-based limits
        .route("/api/bots", 
            get(trading_bots::list_bots)
                .route_layer(middleware::from_fn_with_state(auth_service.clone(), create_rate_limit_middleware("get_bots"))))
        .route("/api/bots",
            post(trading_bots::create_bot)
                .route_layer(middleware::from_fn_with_state(auth_service.clone(), create_rate_limit_middleware("create_bot"))))
        .route("/api/bots/:id", get(trading_bots::get_bot))
        .route("/api/bots/:id", put(trading_bots::update_bot))
        .route("/api/bots/:id", 
            delete(trading_bots::delete_bot)
                .route_layer(middleware::from_fn_with_state(auth_service.clone(), create_rate_limit_middleware("delete_bot"))))
        .route("/api/bots/:id/start", post(trading_bots::start_bot))
        .route("/api/bots/:id/stop", post(trading_bots::stop_bot))
        .route("/api/bots/:id/performance", get(trading_bots::get_bot_performance))
        
        // Trading endpoints with strict tier-based limits
        .route("/api/trading/buy", 
            post(trading::buy_order)
                .route_layer(middleware::from_fn_with_state(auth_service.clone(), create_rate_limit_middleware("buy_trade"))))
        .route("/api/trading/sell", 
            post(trading::sell_order)
                .route_layer(middleware::from_fn_with_state(auth_service.clone(), create_rate_limit_middleware("sell_trade"))))
        .route("/api/trading/history/:bot_id", get(trading::get_trading_history))
        
        // Monte Carlo simulation endpoints
        .route("/api/monte-carlo", post(monte_carlo::create_simulation))
        .route("/api/monte-carlo/:id", get(monte_carlo::get_simulation))
        .route("/api/monte-carlo/bot/:bot_id", get(monte_carlo::list_bot_simulations))
        
        // Broker endpoints with market data limits
        .route("/api/brokers", get(broker_endpoints::get_supported_brokers))
        .route("/api/brokers/symbols", get(broker_endpoints::get_broker_symbols))
        .route("/api/brokers/market-data", 
            get(broker_endpoints::get_market_data)
                .route_layer(middleware::from_fn_with_state(auth_service.clone(), create_rate_limit_middleware("get_market_data"))))
        .route("/api/brokers/leverage", post(broker_endpoints::set_leverage))
        .route("/api/brokers/positions", get(broker_endpoints::get_positions))
        
        // Apply JWT authentication middleware to all protected routes
        .route_layer(middleware::from_fn_with_state(auth_service.clone(), jwt_auth_middleware));
    
    // Combine public and protected routes
    Router::new()
        .merge(public_routes)
        .merge(protected_routes)
        .with_state(auth_service)
        .layer(Extension(pool))
        .layer(CorsLayer::permissive())
}

async fn health_check() -> Json<Value> {
    Json(json!({
        "status": "healthy",
        "service": "Kairos Trading Bot Platform",
        "motto": "Fortune's Right Moment",
        "timestamp": chrono::Utc::now()
    }))
}