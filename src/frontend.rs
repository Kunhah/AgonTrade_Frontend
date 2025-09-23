use axum::{response::Html as AxumHtml, routing::get, Router};
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

async fn landing_handler() -> AxumHtml<String> {
    let html = r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Kairos Trading Bot Dashboard</title>
    <link rel="stylesheet" type="text/css" href="css/bootstrap.css">
    <link rel="stylesheet" href="css/style.css">
    <style>
        body { font-family: Arial, sans-serif; margin: 0; padding: 20px; }
        .header { text-align: center; margin-bottom: 30px; }
        .container { max-width: 1200px; margin: 0 auto; }
        .feature-box { padding: 20px; margin: 10px; border: 1px solid #ddd; border-radius: 5px; }
        .crypto-img { max-width: 300px; height: auto; }
    </style>
</head>
<body>
    <div class="container">
        <div class="header">
            <h1>Kairos Trading Bot Platform</h1>
            <h2>Fortune's Right Moment</h2>
            <p>Advanced cryptocurrency trading bot with real-time market analysis</p>
            <img src="/images/crypto.png" alt="Crypto Trading" class="crypto-img">
        </div>
        
        <div class="row">
            <div class="feature-box">
                <h3>Multi-Asset Trading</h3>
                <p>Trade multiple cryptocurrency pairs simultaneously with advanced portfolio management.</p>
            </div>
            
            <div class="feature-box">
                <h3>Technical Analysis</h3>
                <p>Advanced technical indicators including EMA, Bollinger Bands, MACD, RSI, and Ichimoku Cloud.</p>
            </div>
            
            <div class="feature-box">
                <h3>Risk Management</h3>
                <p>Comprehensive stop-loss and take-profit strategies with Monte Carlo simulation.</p>
            </div>
        </div>
        
        <div class="header">
            <h2>About Kairos</h2>
            <p>Kairos is a sophisticated cryptocurrency trading platform that combines advanced algorithmic trading strategies with comprehensive risk management. Our platform supports multiple exchanges, real-time market data analysis, and automated trading execution.</p>
        </div>
    </div>
</body>
</html>"##;
    AxumHtml(html.to_string())
}

#[tokio::main]
async fn main() {
    println!("🚀 Starting Kairos Frontend Server on 0.0.0.0:5000");
    
    let app = Router::new()
        .route("/", get(landing_handler))
        .nest_service("/css", ServeDir::new("css"))
        .nest_service("/images", ServeDir::new("images"))
        .nest_service("/fonts", ServeDir::new("fonts"));

    let listener = TcpListener::bind("0.0.0.0:5000").await.unwrap();
    
    println!("✅ Frontend server ready at http://0.0.0.0:5000");

    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();
}