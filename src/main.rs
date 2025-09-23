// For now, we'll keep it simple with static serving
// Future: Add back Dioxus components for dynamic pages
use axum::{
    routing::get,
    Router,
};
use tower_http::{services::ServeDir, cors::CorsLayer};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    // Enable logging
    tracing_subscriber::init();
    
    println!("🚀 Starting Kairos Frontend Server on 0.0.0.0:5000");

    // Serve the Dioxus app
    let app = Router::new()
        .route("/", get(serve_app))
        .route("/dashboard", get(serve_app))
        .route("/dashboard/*path", get(serve_app))
        .route("/blog", get(serve_app))
        .route("/blog/*path", get(serve_app))
        .route("/analytics", get(serve_app))
        .nest_service("/css", ServeDir::new("css"))
        .nest_service("/images", ServeDir::new("images"))
        .nest_service("/fonts", ServeDir::new("fonts"))
        .nest_service("/assets", ServeDir::new("assets"))
        .layer(CorsLayer::permissive());

    let listener = TcpListener::bind("0.0.0.0:5000").await.unwrap();
    
    println!("✅ Kairos Frontend ready at http://0.0.0.0:5000");

    axum::serve(listener, app).await.unwrap();
}

async fn serve_app() -> axum::response::Html<String> {
    // For SSG rendering, we'll use a simpler approach
    let html = render_static_page();
    
    
    axum::response::Html(html)
}

fn render_static_page() -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Kairos Trading Bot Platform - Fortune's Right Moment</title>
    <meta name="description" content="Advanced cryptocurrency trading bot platform with real-time market analysis, technical indicators, and automated trading strategies.">
    <meta name="keywords" content="cryptocurrency, trading bot, automated trading, technical analysis, crypto trading">
    
    <!-- Open Graph / Facebook -->
    <meta property="og:type" content="website">
    <meta property="og:url" content="https://kairos.trading/">
    <meta property="og:title" content="Kairos Trading Bot Platform">
    <meta property="og:description" content="Fortune's Right Moment - Advanced cryptocurrency trading platform">
    <meta property="og:image" content="/images/KairosLogoV2.svg">

    <!-- Twitter -->
    <meta property="twitter:card" content="summary_large_image">
    <meta property="twitter:url" content="https://kairos.trading/">
    <meta property="twitter:title" content="Kairos Trading Bot Platform">
    <meta property="twitter:description" content="Fortune's Right Moment - Advanced cryptocurrency trading platform">
    <meta property="twitter:image" content="/images/KairosLogoV2.svg">

    <link rel="stylesheet" href="/css/bootstrap.css">
    <link rel="stylesheet" href="/css/style.css">
    <link rel="stylesheet" href="/css/responsive.css">
    <link rel="stylesheet" href="/css/font-awesome.min.css">
    <link href="https://fonts.googleapis.com/css2?family=Roboto:wght@300;400;500;700;900&display=swap" rel="stylesheet">
    
    <style>
        :root {{
            --primary-dark: #080c14;
            --accent-green: #00b685;
            --secondary-dark: #141e30;
            --text-light: #ffffff;
            --text-muted: #a0a0a0;
            --border-color: #2a2a2a;
        }}
        
        * {{
            margin: 0;
            padding: 0;
            box-sizing: border-box;
        }}
        
        body {{
            font-family: 'Roboto', sans-serif;
            background-color: var(--primary-dark);
            color: var(--text-light);
            line-height: 1.6;
        }}
        
        .container {{
            max-width: 1200px;
            margin: 0 auto;
            padding: 0 20px;
        }}
        
        .btn-primary {{
            background-color: var(--accent-green);
            border: none;
            padding: 12px 24px;
            border-radius: 6px;
            color: white;
            font-weight: 500;
            text-decoration: none;
            display: inline-block;
            transition: all 0.3s ease;
        }}
        
        .btn-primary:hover {{
            background-color: #008a6b;
            transform: translateY(-2px);
        }}
        
        .card {{
            background-color: var(--secondary-dark);
            border-radius: 12px;
            padding: 24px;
            margin: 16px 0;
            border: 1px solid var(--border-color);
        }}
        
        .header {{
            background-color: var(--primary-dark);
            padding: 1rem 0;
            border-bottom: 1px solid var(--border-color);
        }}
        
        .nav {{
            display: flex;
            justify-content: space-between;
            align-items: center;
        }}
        
        .nav-links {{
            display: flex;
            list-style: none;
            gap: 2rem;
        }}
        
        .nav-links a {{
            color: var(--text-light);
            text-decoration: none;
            font-weight: 500;
            transition: color 0.3s ease;
        }}
        
        .nav-links a:hover {{
            color: var(--accent-green);
        }}
        
        .hero {{
            text-align: center;
            padding: 80px 0;
        }}
        
        .hero h1 {{
            font-size: 3.5rem;
            font-weight: 900;
            margin-bottom: 1rem;
            background: linear-gradient(135deg, var(--text-light), var(--accent-green));
            background-clip: text;
            -webkit-background-clip: text;
            -webkit-text-fill-color: transparent;
        }}
        
        .hero h2 {{
            font-size: 1.5rem;
            color: var(--accent-green);
            margin-bottom: 1rem;
            font-weight: 500;
        }}
        
        .hero p {{
            font-size: 1.2rem;
            color: var(--text-muted);
            margin-bottom: 2rem;
            max-width: 600px;
            margin-left: auto;
            margin-right: auto;
        }}
        
        .features {{
            display: grid;
            grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
            gap: 2rem;
            padding: 60px 0;
        }}
        
        .feature-card {{
            text-align: center;
        }}
        
        .feature-card h3 {{
            color: var(--accent-green);
            margin-bottom: 1rem;
            font-size: 1.5rem;
        }}
        
        .crypto-logo {{
            width: 80px;
            height: 80px;
            margin: 0 auto 1rem;
            display: block;
        }}
        
        .stats-grid {{
            display: grid;
            grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
            gap: 1rem;
            margin: 2rem 0;
        }}
        
        .stat-card {{
            background-color: var(--secondary-dark);
            padding: 1.5rem;
            border-radius: 8px;
            text-align: center;
            border: 1px solid var(--border-color);
        }}
        
        .stat-number {{
            font-size: 2rem;
            font-weight: 700;
            color: var(--accent-green);
            display: block;
        }}
        
        .stat-label {{
            color: var(--text-muted);
            font-size: 0.9rem;
        }}
        
        @media (max-width: 768px) {{
            .hero h1 {{
                font-size: 2.5rem;
            }}
            
            .nav-links {{
                gap: 1rem;
            }}
            
            .features {{
                grid-template-columns: 1fr;
            }}
        }}
    </style>
</head>
<body>
    <!-- Static Landing Page -->
    <header class="header">
        <nav class="nav container">
            <div class="nav-brand">
                <img src="/images/KairosLogoV2(nobg).svg" alt="Kairos Trading Bot" style="height: 40px; width: auto;">
                <span style="margin-left: 12px; font-size: 1.5rem; font-weight: 700; color: var(--accent-green);">Kairos</span>
            </div>
            <ul class="nav-links">
                <li><a href="/">Home</a></li>
                <li><a href="/dashboard">Dashboard</a></li>
                <li><a href="/analytics">Analytics</a></li>
                <li><a href="/blog">Blog</a></li>
                <li><a href="#" class="btn-primary" style="padding: 8px 16px; font-size: 0.9rem;">Get Started</a></li>
            </ul>
        </nav>
    </header>

    <main>
        <div class="container">
            <section class="hero">
                <img src="/images/KairosLogoV2(nobg).svg" alt="Kairos Trading Bot Logo" class="crypto-logo" style="width: 120px; height: 120px; margin-bottom: 2rem;">
                <h1>Kairos Trading Platform</h1>
                <h2>Fortune's Right Moment</h2>
                <p>Advanced cryptocurrency trading bot with real-time market analysis, technical indicators, and automated trading strategies. Trade with confidence using our enterprise-grade platform.</p>
                <div style="display: flex; gap: 1rem; justify-content: center; flex-wrap: wrap;">
                    <a href="/dashboard" class="btn-primary" style="font-size: 1.1rem; padding: 16px 32px;">Start Trading</a>
                    <a href="/analytics" class="btn-primary" style="background-color: transparent; border: 2px solid var(--accent-green); font-size: 1.1rem; padding: 14px 30px;">View Analytics</a>
                </div>
            </section>
            
            <section class="stats-grid">
                <div class="stat-card">
                    <span class="stat-number">50+</span>
                    <span class="stat-label">Trading Pairs Supported</span>
                </div>
                <div class="stat-card">
                    <span class="stat-number">24/7</span>
                    <span class="stat-label">Real-time Monitoring</span>
                </div>
                <div class="stat-card">
                    <span class="stat-number">99.9%</span>
                    <span class="stat-label">Uptime Guarantee</span>
                </div>
                <div class="stat-card">
                    <span class="stat-number">5+</span>
                    <span class="stat-label">Exchange Integrations</span>
                </div>
            </section>
            
            <section class="features">
                <div class="feature-card card">
                    <img src="/images/crypto.png" alt="Multi-Asset Trading" class="crypto-logo">
                    <h3>Multi-Asset Trading</h3>
                    <p style="color: var(--text-muted);">Trade multiple cryptocurrency pairs simultaneously with advanced portfolio management and risk distribution across different assets.</p>
                </div>
                
                <div class="feature-card card">
                    <img src="/images/crypto.png" alt="Technical Analysis" class="crypto-logo">
                    <h3>Advanced Technical Analysis</h3>
                    <p style="color: var(--text-muted);">Leverage powerful technical indicators including EMA, Bollinger Bands, MACD, RSI, VWAP, and Ichimoku Cloud for informed trading decisions.</p>
                </div>
                
                <div class="feature-card card">
                    <img src="/images/crypto.png" alt="Risk Management" class="crypto-logo">
                    <h3>Comprehensive Risk Management</h3>
                    <p style="color: var(--text-muted);">Protect your investments with sophisticated stop-loss strategies, take-profit automation, and Monte Carlo simulation for risk assessment.</p>
                </div>
                
                <div class="feature-card card">
                    <img src="/images/crypto.png" alt="Real-time Analytics" class="crypto-logo">
                    <h3>Real-time Analytics</h3>
                    <p style="color: var(--text-muted);">Monitor your trading performance with live dashboards, detailed analytics, and comprehensive reporting for data-driven decisions.</p>
                </div>
                
                <div class="feature-card card">
                    <img src="/images/crypto.png" alt="Multi-Exchange Support" class="crypto-logo">
                    <h3>Multi-Exchange Support</h3>
                    <p style="color: var(--text-muted);">Connect to major cryptocurrency exchanges including Binance, Coinbase Pro, and Kraken for maximum market access and liquidity.</p>
                </div>
                
                <div class="feature-card card">
                    <img src="/images/crypto.png" alt="Automated Strategies" class="crypto-logo">
                    <h3>Automated Trading Strategies</h3>
                    <p style="color: var(--text-muted);">Deploy sophisticated trading algorithms with customizable parameters, backtesting capabilities, and performance optimization.</p>
                </div>
            </section>
            
            <section style="text-align: center; padding: 60px 0;">
                <div class="card">
                    <h2 style="color: var(--accent-green); margin-bottom: 2rem; font-size: 2.5rem;">About Kairos</h2>
                    <p style="font-size: 1.2rem; line-height: 1.8; color: var(--text-muted); max-width: 800px; margin: 0 auto;">Kairos is a sophisticated cryptocurrency trading platform that combines advanced algorithmic trading strategies with comprehensive risk management. Our platform supports multiple exchanges, real-time market data analysis, and automated trading execution. Built with enterprise-grade security and scalability, Kairos empowers traders to seize the right moment in volatile cryptocurrency markets.</p>
                    <div style="margin-top: 2rem;">
                        <a href="/blog" class="btn-primary">Learn More in Our Blog</a>
                    </div>
                </div>
            </section>
        </div>
    </main>

    <footer style="background-color: var(--secondary-dark); padding: 40px 0; margin-top: 60px; border-top: 1px solid var(--border-color);">
        <div class="container">
            <div style="text-align: center;">
                <p style="color: var(--text-muted); margin-bottom: 1rem;">© 2024 Kairos Trading Platform. Fortune's Right Moment.</p>
                <div style="display: flex; justify-content: center; gap: 2rem; flex-wrap: wrap;">
                    <a href="#" style="color: var(--text-muted); text-decoration: none;">Privacy Policy</a>
                    <a href="#" style="color: var(--text-muted); text-decoration: none;">Terms of Service</a>
                    <a href="#" style="color: var(--text-muted); text-decoration: none;">Documentation</a>
                    <a href="#" style="color: var(--text-muted); text-decoration: none;">Support</a>
                </div>
            </div>
        </div>
    </footer>
</body>
</html>"#
    )
}