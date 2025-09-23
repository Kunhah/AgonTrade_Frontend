// For now, we'll keep it simple with static serving
// Future: Add back Dioxus components for dynamic pages
use axum::{
    routing::get,
    Router,
    response::{Html, IntoResponse},
};
use tower_http::{services::ServeDir, cors::CorsLayer};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    // Enable logging
    tracing_subscriber::fmt::init();
    
    println!("🚀 Starting Kairos Frontend Server on 0.0.0.0:5000");

    // Serve the static files and frontend app
    let app = Router::new()
        .route("/", get(serve_app))
        .route("/dashboard", get(serve_dashboard))
        .route("/blog", get(serve_blog))
        .route("/analytics", get(serve_analytics))
        .nest_service("/images", ServeDir::new("images"))
        .nest_service("/static", ServeDir::new("static"))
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
    // For now, redirect to placeholder or serve simple page
    Html("<h1>Dashboard Coming Soon</h1><p>The dashboard is under development. <a href='/'>← Back to Home</a></p>").into_response()
}

async fn serve_blog() -> axum::response::Response {
    Html("<h1>Blog Coming Soon</h1><p>The blog section is under development. <a href='/'>← Back to Home</a></p>").into_response()
}

async fn serve_analytics() -> axum::response::Response {
    Html("<h1>Analytics Coming Soon</h1><p>The analytics dashboard is under development. <a href='/'>← Back to Home</a></p>").into_response()
}