use axum::{response::Html as AxumHtml, routing::get, Router};
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

async fn landing_handler() -> AxumHtml<String> {
    let html = r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>EpochalQuant Trading Bot Dashboard</title>
    <link rel="stylesheet" type="text/css" href="css/bootstrap.css">
    <link rel="stylesheet" href="css/style.css">
     <!-- SEO Title & Description -->
    <meta name="description" content="Monitor and manage your AI-powered trading bot with real-time insights, performance tracking, and portfolio analytics." />
    <meta name="keywords" content="trading bot, crypto trading, AI trading, automated trading, dashboard, portfolio management" />

    <!-- Open Graph -->
    <meta property="og:title" content="Trading Bot Dashboard" />
    <meta property="og:description" content="Track and optimize your automated trading with real-time analytics." />
    <meta property="og:type" content="website" />
    <meta property="og:url" content="https://yourdomain.com/" />
    <meta property="og:image" content="https://yourdomain.com/images/preview.jpg" />

    <!-- Twitter -->
    <meta name="twitter:card" content="summary_large_image" />
    <meta name="twitter:title" content="Trading Bot Dashboard" />
    <meta name="twitter:description" content="Monitor your AI trading bot performance in real-time." />
    <meta name="twitter:image" content="https://yourdomain.com/images/preview.jpg" />

    <!-- Favicon -->
    <link rel="icon" href="favicon.ico" type="image/x-icon" />

    <!-- Google Tag Manager -->
    <script>
        (function(w,d,s,l,i){w[l]=w[l]||[];w[l].push({'gtm.start':
        new Date().getTime(),event:'gtm.js'});var f=d.getElementsByTagName(s)[0],
        j=d.createElement(s),dl=l!='dataLayer'?'&l='+l:'';j.async=true;j.src=
        'https://www.googletagmanager.com/gtm.js?id='+i+dl;f.parentNode.insertBefore(j,f);
        })(window,document,'script','dataLayer','GTM-XXXXXXX');
    </script>
    <!-- End Google Tag Manager -->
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
            <h1>EpochalQuant Trading Bot Platform</h1>
            <h2>Trading bots for a new era</h2>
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
            <h2>About EpochalQuant</h2>
            <p>EpochalQuant is a sophisticated cryptocurrency trading platform that combines advanced algorithmic trading strategies with comprehensive risk management. Our platform supports multiple exchanges, real-time market data analysis, and automated trading execution.</p>
        </div>
    </div>
</body>
</html>"##;
    AxumHtml(html.to_string())
}

#[tokio::main]
async fn main() {
    println!("🚀 Starting EpochalQuant Frontend Server on 0.0.0.0:5000");
    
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