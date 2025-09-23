use axum::{response::Html as AxumHtml, routing::get, Router};
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

// Simple HTML page without Dioxus
fn render_page() -> String {
    r#"<!DOCTYPE html>
    <html lang="en">
    <head>
        <meta charset="UTF-8"/>
        <meta name="viewport" content="width=device-width, initial-scale=1.0"/>
        <title>Kairos Trading Bot Dashboard</title>
        <link rel="stylesheet" type="text/css" href="css/bootstrap.css" />
        <link href="https://fonts.googleapis.com/css2?family=Roboto:wght@400;500;700;900&display=swap" rel="stylesheet"/>
        <link href="css/font-awesome.min.css" rel="stylesheet" />
        <link href="css/style.css" rel="stylesheet" />
        <link href="css/responsive.css" rel="stylesheet" />
    </head>
    <body>
        <div class="hero_area">
            <section class="slider_section">
                <div id="customCarousel1" class="carousel slide" data-ride="carousel">
                    <div class="carousel-inner">
                        <div class="carousel-item active">
                            <div class="container">
                                <div class="row">
                                    <div class="col-md-6">
                                        <div class="detail-box">
                                            <h1>Kairos Trading Bot Platform</h1>
                                            <h2>Fortune's Right Moment</h2>
                                            <p>Advanced cryptocurrency trading bot with real-time market analysis, technical indicators, and automated trading strategies.</p>
                                            <div class="btn-box">
                                                <a href="#" class="btn-1">Learn More</a>
                                                <a href="#" class="btn-2">Get Started</a>
                                            </div>
                                        </div>
                                    </div>
                                    <div class="col-md-6">
                                        <div class="row">
                                            <div class="col-lg-10 mx-auto">
                                                <div class="img-box">
                                                    <img src="/images/crypto.png" alt="Cryptocurrency Trading"/>
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>
            </section>
        </div>

        <section class="service_section layout_padding">
            <div class="container">
                <div class="heading_container heading_center">
                    <h2>Trading Features</h2>
                </div>
                <div class="row">
                    <div class="col-md-6 col-lg-4">
                        <div class="box">
                            <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                            </div>
                            <div class="detail-box">
                                <h4>Multi-Asset Trading</h4>
                                <p>Trade multiple cryptocurrency pairs simultaneously with advanced portfolio management.</p>
                            </div>
                        </div>
                    </div>
                    <div class="col-md-6 col-lg-4">
                        <div class="box">
                            <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                            </div>
                            <div class="detail-box">
                                <h4>Technical Analysis</h4>
                                <p>Advanced technical indicators including EMA, Bollinger Bands, MACD, RSI, and Ichimoku Cloud.</p>
                            </div>
                        </div>
                    </div>
                    <div class="col-md-6 col-lg-4">
                        <div class="box">
                            <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                            </div>
                            <div class="detail-box">
                                <h4>Risk Management</h4>
                                <p>Comprehensive stop-loss and take-profit strategies with Monte Carlo simulation.</p>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </section>

        <section class="about_section layout_padding-bottom">
            <div class="container">
                <div class="row">
                    <div class="col-md-6">
                        <div class="detail-box">
                            <div class="heading_container">
                                <h2>About Kairos</h2>
                            </div>
                            <p>Kairos is a sophisticated cryptocurrency trading platform that combines advanced algorithmic trading strategies with comprehensive risk management. Our platform supports multiple exchanges, real-time market data analysis, and automated trading execution.</p>
                        </div>
                    </div>
                    <div class="col-md-6">
                        <div class="img-box">
                            <img src="/images/crypto.png" alt="Kairos Trading Platform"/>
                        </div>
                    </div>
                </div>
            </div>
        </section>
    </body>
    </html>"#.to_string()
}

async fn landing_handler() -> AxumHtml<String> {
    AxumHtml(render_page())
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