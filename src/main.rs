// Kairos Frontend Server with API proxy and WebSocket forwarding
use axum::{
    routing::{get, post},
    Router,
    response::{Html, IntoResponse},
    extract::{Json, Path},
    http::{StatusCode, HeaderMap},
    Extension,
};
use tower_http::{services::ServeDir, cors::CorsLayer};
use tokio::net::TcpListener;
use std::sync::Arc;
use serde_json::Value;
use uuid::Uuid;

mod api_client;
mod websocket_proxy;
mod statistics;
mod email_service;
// mod stripe_payment;  // DISABLED - uncomment when Stripe integration is enabled

use api_client::{ApiClient, LoginRequest};
use websocket_proxy::websocket_handler;
// use stripe_payment::StripeService;  // DISABLED

#[tokio::main]
async fn main() {
    // Enable logging
    tracing_subscriber::fmt::init();
    
    println!("🚀 Starting Kairos Frontend Server on 0.0.0.0:5000");

    // Get backend URL from environment or default
    let backend_url = std::env::var("KAIROS_BACKEND_URL")
        .unwrap_or_else(|_| "http://localhost:8080".to_string());
    
    let api_client = Arc::new(ApiClient::new(backend_url));

    // Create the application with all routes
    let app = Router::new()
        // Static pages
        .route("/", get(serve_app))
        .route("/dashboard", get(serve_dashboard))
        .route("/blog", get(serve_blog))
        .route("/analytics", get(serve_analytics))
        
        // API proxy routes to backend
        .route("/api/auth/login", post(proxy_login))
        .route("/api/bots", get(proxy_get_bots))
        .route("/api/bots", post(proxy_create_bot))
        .route("/api/bots/{id}", get(proxy_get_bot))
        .route("/api/bots/{id}/start", post(proxy_start_bot))
        .route("/api/bots/{id}/stop", post(proxy_stop_bot))
        .route("/api/bots/{id}/performance", get(proxy_bot_performance))
        .route("/api/trading/history/{bot_id}", get(proxy_trading_history))
        
        // Stripe payment routes (placeholder - enable in src/stripe_payment.rs)
        .route("/api/payment/create-checkout", post(stripe_placeholder))
        .route("/api/payment/webhook", post(stripe_placeholder))
        .route("/payment/success", get(stripe_placeholder))
        .route("/payment/cancel", get(stripe_placeholder))
        
        // WebSocket proxy
        .route("/ws/{bot_id}", get(websocket_handler))
        
        // Static file serving
        .nest_service("/images", ServeDir::new("images"))
        .nest_service("/static", ServeDir::new("static"))
        
        // Add API client to all routes
        .layer(Extension(api_client))
        .layer(CorsLayer::permissive());

    let listener = TcpListener::bind("0.0.0.0:5000").await.unwrap();
    
    println!("✅ Kairos Frontend ready at http://0.0.0.0:5000");

    axum::serve(listener, app).await.unwrap();
}

async fn serve_static_file(path: &str) -> axum::response::Response {
    match std::fs::read_to_string(path) {
        Ok(content) => axum::response::Html(content).into_response(),
        Err(_) => {
            axum::response::Response::builder()
                .status(404)
                .body("Page not found".into())
                .unwrap()
        }
    }
}

async fn serve_app() -> axum::response::Response {
    serve_static_file("static/index.html").await
}

async fn serve_dashboard() -> axum::response::Response {
    serve_static_file("static/dashboard.html").await
}

async fn serve_blog() -> axum::response::Response {
    Html("<h1>Blog Coming Soon</h1><p>The blog section is under development. <a href='/'>← Back to Home</a></p>").into_response()
}

async fn serve_analytics() -> axum::response::Response {
    Html("<h1>Analytics Coming Soon</h1><p>The analytics dashboard is under development. <a href='/'>← Back to Home</a></p>").into_response()
}

// API proxy handlers
async fn proxy_login(
    Extension(api_client): Extension<Arc<ApiClient>>,
    Json(login_req): Json<LoginRequest>,
) -> Result<Json<Value>, StatusCode> {
    match api_client.login(&login_req.username, &login_req.password).await {
        Ok(response) => Ok(Json(serde_json::to_value(response).unwrap())),
        Err(_) => Err(StatusCode::UNAUTHORIZED),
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

// Helper function to extract Bearer token from headers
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

// Stripe placeholder handler (to be replaced when Stripe is enabled)
async fn stripe_placeholder() -> Result<Json<Value>, StatusCode> {
    Ok(Json(serde_json::json!({
        "error": "Stripe integration is currently disabled. To enable: uncomment async-stripe in Cargo.toml, uncomment stripe_payment module in main.rs, and rebuild with 'cargo build --release'",
        "note": "First build with Stripe will take 10-15 minutes due to large dependency tree"
    })))
}