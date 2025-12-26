use kairos::*;

use anyhow::Result;
use axum::{
    extract::Extension,
    routing::get,
    Router,
};
use dotenv::dotenv;
use sqlx::PgPool;
use std::{env, sync::Arc};
use tokio::sync::broadcast;
use tower_http::cors::CorsLayer;
use tracing::{info, error};
use tracing_subscriber::fmt;

use crate::{
    api::create_router,
    database::create_pool,
    trading::engine::TradingEngine,
    websocket::websocket_handler,
    security::auth::AuthService,
    database::cassandra::CassandraClient,
};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    fmt::init();
    
    // Load environment variables
    dotenv().ok();
    
    info!("🚀 Starting Kairos Trading Bot Platform - Fortune's Right Moment");

    // Get database URL
    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| {
            env::var("PGDATABASE")
                .map(|db| format!("postgresql://{}:{}@{}:{}/{}", 
                    env::var("PGUSER").unwrap_or("postgres".to_string()),
                    env::var("PGPASSWORD").unwrap_or("".to_string()),
                    env::var("PGHOST").unwrap_or("localhost".to_string()),
                    env::var("PGPORT").unwrap_or("5432".to_string()),
                    db))
                .unwrap_or_else(|_| "postgresql://localhost/kairos".to_string())
        });

    // Create database connection pool
    info!("📊 Connecting to PostgreSQL database...");
    let pool = create_pool(&database_url).await
        .map_err(|e| {
            error!("Failed to connect to database: {:?}", e);
            e
        })?;
    info!("✅ Database connection established");

    // Initialize authentication service with database
    let jwt_secret = env::var("JWT_SECRET")
        .unwrap_or_else(|_| {
            info!("⚠️  JWT_SECRET not set, using default (NOT for production!)");
            "default_jwt_secret_please_change_in_production".to_string()
        });
    let cassandra_nodes = env::var("CASSANDRA_NODES")
        .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let cassandra_keyspace = env::var("CASSANDRA_KEYSPACE")
        .unwrap_or_else(|_| "kairos".to_string());
    let cassandra_nodes: Vec<String> = cassandra_nodes
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    info!("🔌 Connecting to Cassandra at {:?}", cassandra_nodes);
    let cassandra = Arc::new(
        CassandraClient::new(cassandra_nodes, &cassandra_keyspace)
            .await
            .map_err(|e| {
                error!("Failed to connect to Cassandra: {:?}", e);
                e
            })?,
    );

    let auth_service = Arc::new(AuthService::new(jwt_secret, cassandra.clone()));
    info!("🔐 Authentication service initialized with database-backed usage tracking");

    // Create broadcast channel for WebSocket communication
    let (broadcast_tx, _) = broadcast::channel(1000);

    // Initialize trading engine
    info!("🤖 Initializing trading engine...");
    let use_predefined = env::var("USE_PREDEFINED_BROKER")
        .unwrap_or_else(|_| "false".to_string())
        .parse()
        .unwrap_or(false);
    let trading_engine = TradingEngine::new(pool.clone(), broadcast_tx.clone(), use_predefined)?;
    trading_engine.start().await?;
    info!("✅ Trading engine started");

    // Create API router with authentication
    let api_router = create_router(pool.clone(), auth_service.clone(), cassandra.clone());

    // Create WebSocket route
    let ws_router = Router::new()
        .route("/ws/:bot_id", get(websocket_handler))
        .layer(Extension(pool.clone()))
        .layer(Extension(broadcast_tx.clone()));

    // Combine routers
    let app = Router::new()
        .merge(api_router)
        .merge(ws_router)
        .layer(CorsLayer::permissive());

    // Get server port
    let port = env::var("PORT")
        .unwrap_or_else(|_| "5000".to_string())
        .parse::<u16>()
        .unwrap_or(5000);

    // Start server
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await?;
    info!("🌐 Kairos API server listening on port {}", port);
    info!("💡 WebSocket endpoint: ws://localhost:{}/ws/<bot_id>", port);
    info!("📡 API endpoints available at: http://localhost:{}/api/*", port);
    
    println!("\n🎯 Kairos Trading Platform Ready!");
    println!("   Fortune's Right Moment");
    println!("   API: http://0.0.0.0:{}", port);
    println!("   Health: http://0.0.0.0:{}/health", port);
    println!("   WebSocket: ws://0.0.0.0:{}/ws/<bot_id>", port);
    println!();

    // Start the server
    axum::serve(listener, app).await?;

    Ok(())
}
