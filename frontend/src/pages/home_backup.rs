use ammonia::Builder;
use dioxus::prelude::*;

use crate::i18n::{language_from_path, Language};

const HOME_BODY_HTML_EN: &str = r###"
    <!-- Navigation -->
    <nav class="navbar navbar-expand-lg fixed-top" id="mainNav">
        <div class="container">
            <a class="navbar-brand" href="/">
                <i class="fas fa-chart-line"></i> EpochalQuant
            </a>
            <button class="navbar-toggler" type="button" data-toggle="collapse" data-target="#navbarNav">
                <i class="fas fa-bars" style="color: var(--accent-green);"></i>
            </button>
            <div class="collapse navbar-collapse" id="navbarNav">
                <ul class="navbar-nav ml-auto align-items-center">
                    <li class="nav-item"><a class="nav-link" href="#features">Features</a></li>
                    <li class="nav-item"><a class="nav-link" href="#pricing">Pricing</a></li>
                    <li class="nav-item"><a class="nav-link" href="#testimonials">Testimonials</a></li>
                    <li class="nav-item"><a class="nav-link" href="/dashboard">Dashboard</a></li>
                    <li class="nav-item ml-3">
                        <a href="/dashboard" class="btn btn-primary-custom">Get Started</a>
                    </li>
                </ul>
            </div>
        </div>
    </nav>

    <!-- Hero Section -->
    <section class="hero-section gradient-bg">
        <div class="container">
            <div class="row align-items-center">
                <div class="col-lg-6 fade-in-up">
                    <p class="hero-subtitle">Trading bots for a new era</p>
                    <h1 class="hero-title">Professional Crypto Trading, Automated</h1>
                    <p class="hero-description">
                        Advanced cryptocurrency trading bot with real-time market analysis, 
                        technical indicators, and automated strategies. Trade with confidence 
                        using our enterprise-grade platform.
                    </p>
                    <div class="d-flex flex-wrap gap-3 mb-4">
                        <a href="/dashboard" class="btn btn-primary-custom mr-3 mb-2">Start Trading Now</a>
                        <a href="#features" class="btn btn-outline-custom mb-2">Learn More</a>
                    </div>
                    
                    <!-- Trust Badges -->
                    <div class="trust-badges">
                        <p style="color: rgba(255,255,255,0.5); font-size: 0.9rem; margin-bottom: 1rem;">TRUSTED BY TRADERS WORLDWIDE</p>
                        <div class="d-flex align-items-center flex-wrap">
                            <div class="trust-badge mr-4">
                                <i class="fas fa-shield-alt" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge mr-4">
                                <i class="fas fa-lock" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge mr-4">
                                <i class="fas fa-chart-line" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge">
                                <i class="fas fa-robot" style="font-size: 2rem;"></i>
                            </div>
                        </div>
                    </div>
                </div>
                
                <div class="col-lg-6">
                    <div class="glass-card p-4" style="margin-top: 2rem;">
                        <div class="text-center mb-3">
                            <i class="fas fa-chart-line" style="font-size: 4rem; color: var(--accent-green);"></i>
                        </div>
                        <h4 class="text-center mb-4">Real-Time Market Analysis</h4>
                        <div class="row text-center">
                            <div class="col-6 mb-3">
                                <div class="stat-number" style="font-size: 2.5rem;">98%</div>
                                <div class="stat-label">Uptime</div>
                            </div>
                            <div class="col-6 mb-3">
                                <div class="stat-number" style="font-size: 2.5rem;">24/7</div>
                                <div class="stat-label">Trading</div>
                            </div>
                            <div class="col-6">
                                <div class="stat-number" style="font-size: 2.5rem;">5+</div>
                                <div class="stat-label">Exchanges</div>
                            </div>
                            <div class="col-6">
                                <div class="stat-number" style="font-size: 2.5rem;">∞</div>
                                <div class="stat-label">Strategies</div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Stats Section -->
    <section class="stats-section">
        <div class="container">
            <div class="row">
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">$10M+</div>
                        <div class="stat-label">Trading Volume</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">5,000+</div>
                        <div class="stat-label">Active Traders</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">73%</div>
                        <div class="stat-label">Avg Win Rate</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">500K+</div>
                        <div class="stat-label">Trades Executed</div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Features Section -->
    <section class="features-section" id="features">
        <div class="container">
            <h2 class="section-title">Why Choose EpochalQuant?</h2>
            <p class="section-subtitle">
                Built for professional traders who demand precision, speed, and reliability
            </p>

            <div class="row">
                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-brain"></i>
                        </div>
                        <h3 class="feature-title">Advanced AI Algorithms</h3>
                        <p class="feature-description">
                            Sophisticated machine learning algorithms analyze market patterns 
                            and execute trades with precision timing for maximum profitability.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-shield-alt"></i>
                        </div>
                        <h3 class="feature-title">Bank-Grade Security</h3>
                        <p class="feature-description">
                            AES-256 encryption, JWT authentication, and Argon2id password hashing 
                            ensure your funds and data are always protected.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-bolt"></i>
                        </div>
                        <h3 class="feature-title">Lightning Fast Execution</h3>
                        <p class="feature-description">
                            Built with Rust for maximum performance. Execute trades in milliseconds 
                            and never miss market opportunities.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-chart-bar"></i>
                        </div>
                        <h3 class="feature-title">Real-Time Analytics</h3>
                        <p class="feature-description">
                            Live dashboards with RSI, MACD, Bollinger Bands, and more. 
                            Make data-driven decisions with comprehensive market insights.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-exchange-alt"></i>
                        </div>
                        <h3 class="feature-title">Multi-Exchange Support</h3>
                        <p class="feature-description">
                            Trade seamlessly across Binance, Coinbase Pro, Kraken, and more. 
                            Manage all your bots from one unified platform.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-cog"></i>
                        </div>
                        <h3 class="feature-title">Customizable Strategies</h3>
                        <p class="feature-description">
                            Configure buy/sell factors, stop-loss mechanisms, and risk parameters. 
                            Fine-tune strategies to match your trading style.
                        </p>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Success Stories Section -->
    <section class="success-section">
        <div class="container">
            <h2 class="section-title">Success Stories</h2>
            <p class="section-subtitle">Real results from real traders using EpochalQuant</p>

            <div class="row mt-5">

<!-- Live Candle Demo -->
<section class="features-section" id="live-candles">
    <div class="container">
        <h2 class="section-title">Live Candle Preview</h2>
        <p class="section-subtitle">Animated demo feed adding new candles every few seconds</p>
        <div class="glass-card feature-card" style="padding: 1.5rem;">
            <canvas id="live-candle-canvas" style="width: 100%; height: 320px;"></canvas>
            <p class="mt-3" style="color: rgba(255,255,255,0.6); font-size: 0.95rem;">Values are simulated for the preview.</p>
        </div>
    </div>
</section>

                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">+247%</div>
                        <div class="success-label">ROI in 6 Months</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Started with $5,000, now managing over $17,000 in profitable trades."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- Sarah M.</p>
                    </div>
                </div>

                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">82%</div>
                        <div class="success-label">Win Rate Achieved</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Consistently profitable with EpochalQuant. The best trading bot I've used."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- Michael R.</p>
                    </div>
                </div>

                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">$50K</div>
                        <div class="success-label">Monthly Trading Volume</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Scaled from beginner to pro trader in just 3 months with EpochalQuant."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- David L.</p>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Pricing Section -->
    <section class="pricing-section" id="pricing">
        <div class="container">
            <h2 class="section-title">Simple, Transparent Pricing</h2>
            <p class="section-subtitle">Choose the perfect plan for your trading needs. Save 15% with annual billing!</p>

            <div class="row justify-content-center mt-5">
                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">FREE</p>
                        <h3 class="pricing-amount">$0<span style="font-size: 1.5rem;">/mo</span></h3>
                        <p class="pricing-period">Perfect for beginners</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 1 Trading Bot</li>
                            <li><i class="fas fa-check"></i> 2 Monte Carlo Simulations</li>
                            <li><i class="fas fa-check"></i> 2 Backtests/Day</li>
                            <li><i class="fas fa-check"></i> Community Support</li>
                        </ul>
                        
                        <a href="/dashboard" class="btn btn-outline-custom w-100">Start Free</a>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">BASIC</p>
                        <h3 class="pricing-amount">$29<span style="font-size: 1.5rem;">/mo</span></h3>
                        <p class="pricing-period">$295.80/year billed annually</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 3 Trading Bots</li>
                            <li><i class="fas fa-check"></i> 10 Simulations</li>
                            <li><i class="fas fa-check"></i> 10 Backtests/Day</li>
                            <li><i class="fas fa-check"></i> Email Support</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('basic', 'monthly')">Get Started</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card featured">
                        <div class="pricing-badge">POPULAR</div>
                        <p class="pricing-tier">PRO</p>
                        <h3 class="pricing-amount">$79<span style="font-size: 1.5rem;">/mo</span></h3>
                        <p class="pricing-period">$805.80/year billed annually</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 10 Trading Bots</li>
                            <li><i class="fas fa-check"></i> 50 Simulations</li>
                            <li><i class="fas fa-check"></i> 50 Backtests/Day</li>
                            <li><i class="fas fa-check"></i> Priority Support</li>
                        </ul>
                        
                        <button class="btn btn-primary-custom w-100" onclick="openCheckout('pro', 'monthly')">Get Started</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">ADVANCED</p>
                        <h3 class="pricing-amount">$149<span style="font-size: 1.5rem;">/mo</span></h3>
                        <p class="pricing-period">$1,519.80/year billed annually</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 25 Trading Bots</li>
                            <li><i class="fas fa-check"></i> 200 Simulations</li>
                            <li><i class="fas fa-check"></i> 200 Backtests/Day</li>
                            <li><i class="fas fa-check"></i> 24/7 Support</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('advanced', 'monthly')">Get Started</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">VIP</p>
                        <h3 class="pricing-amount">$299<span style="font-size: 1.5rem;">/mo</span></h3>
                        <p class="pricing-period">$3,052.20/year billed annually</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 50 Trading Bots</li>
                            <li><i class="fas fa-check"></i> 1000 Simulations</li>
                            <li><i class="fas fa-check"></i> 1000 Backtests/Day</li>
                            <li><i class="fas fa-check"></i> Dedicated Manager</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('vip', 'monthly')">Get Started</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">ENTERPRISE</p>
                        <h3 class="pricing-amount">Custom</h3>
                        <p class="pricing-period">White-label solution</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> Unlimited Bots</li>
                            <li><i class="fas fa-check"></i> Custom Branding</li>
                            <li><i class="fas fa-check"></i> API Access</li>
                            <li><i class="fas fa-check"></i> Custom Development</li>
                        </ul>
                        
                        <a href="mailto:sales@epochalquant.trading" class="btn btn-outline-custom w-100">Contact Sales</a>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Testimonials Section -->
    <section class="testimonials-section" id="testimonials">
        <div class="container">
            <h2 class="section-title">What Traders Say</h2>
            <p class="section-subtitle">Join thousands of satisfied traders worldwide</p>

            <div class="row mt-5">
                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "EpochalQuant transformed my trading completely. The automated strategies 
                            are incredibly effective, and I've seen consistent profits every month. 
                            Absolutely worth every penny!"
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">JD</div>
                            <div class="author-info">
                                <h5>James Davidson</h5>
                                <p>Professional Trader</p>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "The real-time analytics and multi-exchange support are game-changers. 
                            I can monitor all my trades from one dashboard. Customer support is 
                            outstanding too!"
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">EC</div>
                            <div class="author-info">
                                <h5>Emily Chen</h5>
                                <p>Crypto Investor</p>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "As a developer, I appreciate the technical excellence behind EpochalQuant. 
                            The performance is exceptional, and the security measures give me 
                            complete peace of mind."
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">MR</div>
                            <div class="author-info">
                                <h5>Marcus Rodriguez</h5>
                                <p>Software Engineer & Trader</p>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- CTA Section -->
    <section class="cta-section">
        <div class="container">
            <div class="glass-card cta-card">
                <h2 class="section-title" style="margin-bottom: 1.5rem;">Ready to Start Trading?</h2>
                <p class="section-subtitle" style="margin-bottom: 2.5rem;">
                    Join thousands of traders who trust EpochalQuant for automated cryptocurrency trading
                </p>
                <div class="d-flex justify-content-center flex-wrap">
                    <a href="/dashboard" class="btn btn-primary-custom btn-lg mr-3 mb-2">Start Free Trial</a>
                    <a href="#pricing" class="btn btn-outline-custom btn-lg mb-2">View Pricing</a>
                </div>
                <p class="mt-4" style="color: rgba(255,255,255,0.5); font-size: 0.9rem;">
                    No credit card required • 14-day free trial • Cancel anytime
                </p>
            </div>
        </div>
    </section>

    <!-- Footer -->
    <footer class="footer">
        <div class="container">
            <div class="row">
                <div class="col-lg-4 mb-4">
                    <h4 class="mb-3" style="color: var(--accent-green); font-weight: 700;">
                        <i class="fas fa-chart-line"></i> EpochalQuant
                    </h4>
                    <p style="color: rgba(255,255,255,0.6); line-height: 1.7;">
                        Professional cryptocurrency trading bot platform with advanced AI algorithms, 
                        real-time analytics, and enterprise-grade security.
                    </p>
                    <div class="social-links mt-4">
                        <a href="#"><i class="fab fa-twitter"></i></a>
                        <a href="#"><i class="fab fa-discord"></i></a>
                        <a href="#"><i class="fab fa-telegram"></i></a>
                        <a href="#"><i class="fab fa-github"></i></a>
                    </div>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Product</h5>
                    <ul class="footer-links">
                        <li><a href="#features">Features</a></li>
                        <li><a href="#pricing">Pricing</a></li>
                        <li><a href="/dashboard">Dashboard</a></li>
                        <li><a href="#">API Documentation</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Company</h5>
                    <ul class="footer-links">
                        <li><a href="#">About Us</a></li>
                        <li><a href="#">Blog</a></li>
                        <li><a href="#">Careers</a></li>
                        <li><a href="#">Contact</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Resources</h5>
                    <ul class="footer-links">
                        <li><a href="#">Help Center</a></li>
                        <li><a href="#">Community</a></li>
                        <li><a href="#">Trading Guide</a></li>
                        <li><a href="#">Security</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Legal</h5>
                    <ul class="footer-links">
                        <li><a href="#">Privacy Policy</a></li>
                        <li><a href="#">Terms of Service</a></li>
                        <li><a href="#">Cookie Policy</a></li>
                        <li><a href="#">Compliance</a></li>
                    </ul>
                </div>
            </div>
            
            <hr style="border-color: rgba(255,255,255,0.1); margin: 3rem 0 2rem;">
            
            <div class="row">
                <div class="col-md-6 text-center text-md-left">
                    <p style="color: rgba(255,255,255,0.5); margin: 0;">
                        © 2024 EpochalQuant Trading Platform. All rights reserved.
                    </p>
                </div>
                <div class="col-md-6 text-center text-md-right">
                    <p style="color: rgba(255,255,255,0.5); margin: 0;">
                        Made with <i class="fas fa-heart" style="color: var(--accent-green);"></i> for traders
                    </p>
                </div>
            </div>
        </div>
    </footer>

    
<script>
    (function() {
        const canvas = document.getElementById('live-candle-canvas');
        if (!canvas || !canvas.getContext) return;
        const ctx = canvas.getContext('2d');
        const dpr = window.devicePixelRatio || 1;
        const resize = () => {
            const width = canvas.clientWidth * dpr;
            const height = canvas.clientHeight * dpr;
            canvas.width = width;
            canvas.height = height;
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
            draw();
        };

        let candles = [];
        function seedCandles() {
            candles = [];
            let price = 230 + Math.random() * 8;
            for (let i = 0; i < 20; i++) {
                const next = makeCandle(price);
                candles.push(next);
                price = next.close;
            }
        }

        function makeCandle(prevClose) {
            const drift = (Math.random() - 0.5) * 4;
            const open = prevClose;
            const close = prevClose + drift;
            const high = Math.max(open, close) + Math.random() * 2.5;
            const low = Math.min(open, close) - Math.random() * 2.5;
            return { open, close, high, low };
        }

        function addCandle() {
            const prev = candles[candles.length - 1] || { close: 235 };
            const next = makeCandle(prev.close);
            candles.push(next);
            if (candles.length > 40) candles.shift();
            draw();
        }

        function draw() {
            if (!candles.length) return;
            ctx.clearRect(0, 0, canvas.width, canvas.height);
            const pad = 14;
            const innerW = canvas.clientWidth - pad * 2;
            const innerH = canvas.clientHeight - pad * 2;
            const max = Math.max(...candles.map(c => c.high));
            const min = Math.min(...candles.map(c => c.low));
            const span = (max - min) || 1;
            const space = Math.min(22, innerW / Math.max(1, candles.length));
            const body = Math.min(12, space * 0.6);

            candles.forEach((c, idx) => {
                const x = pad + idx * space + space / 2;
                const yHigh = pad + (max - c.high) / span * innerH;
                const yLow = pad + (max - c.low) / span * innerH;
                const yOpen = pad + (max - c.open) / span * innerH;
                const yClose = pad + (max - c.close) / span * innerH;
                const green = c.close >= c.open;
                const color = green ? '#00c48c' : '#ff6b6b';

                ctx.strokeStyle = color;
                ctx.lineWidth = 1.3;
                ctx.beginPath();
                ctx.moveTo(x, yHigh);
                ctx.lineTo(x, yLow);
                ctx.stroke();

                ctx.fillStyle = color;
                ctx.globalAlpha = idx === candles.length - 1 ? 0.95 : 0.75;
                const top = green ? yClose : yOpen;
                const bottom = green ? yOpen : yClose;
                const h = Math.max(3, bottom - top);
                ctx.fillRect(x - body / 2, top, body, h);
                ctx.globalAlpha = 1;
            });
        }

        seedCandles();
        resize();
        draw();
        const timer = setInterval(addCandle, 1500);
        window.addEventListener('resize', resize);
        window.addEventListener('beforeunload', () => clearInterval(timer));
    })();
</script>
    <!-- Scripts -->
    <script src="https://code.jquery.com/jquery-3.3.1.slim.min.js"></script>
    <script src="https://cdnjs.cloudflare.com/ajax/libs/popper.js/1.14.7/umd/popper.min.js"></script>
    <script src="https://stackpath.bootstrapcdn.com/bootstrap/4.3.1/js/bootstrap.min.js"></script>
    
    <script>
        // Navbar scroll effect
        window.addEventListener('scroll', function() {
            const navbar = document.getElementById('mainNav');
            if (window.scrollY > 50) {
                navbar.classList.add('scrolled');
            } else {
                navbar.classList.remove('scrolled');
            }
        });

        // Smooth scrolling
        document.querySelectorAll('a[href^=\"#\"]').forEach(anchor => {
            anchor.addEventListener('click', function (e) {
                e.preventDefault();
                const target = document.querySelector(this.getAttribute('href'));
                if (target) {
                    target.scrollIntoView({
                        behavior: 'smooth',
                        block: 'start'
                    });
                }
            });
        });

        // Stripe Checkout Function
        async function openCheckout(tier, billingPeriod) {
            try {
                // Show loading state
                const button = event.target;
                const originalText = button.textContent;
                button.textContent = 'Loading...';
                button.disabled = true;

                // Create checkout session
                const response = await fetch('/api/payment/create-checkout', {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json',
                    },
                    body: JSON.stringify({
                        tier: tier,
                        billing_period: billingPeriod
                    })
                });

                if (!response.ok) {
                    throw new Error('Failed to create checkout session');
                }

                const data = await response.json();
                
                // Redirect to Stripe Checkout
                if (data.url) {
                    window.location.href = data.url;
                } else {
                    throw new Error('No checkout URL received');
                }
            } catch (error) {
                console.error('Checkout error:', error);
                alert('Failed to start checkout. Please try again.');
                
                // Restore button state
                if (event && event.target) {
                    event.target.textContent = originalText;
                    event.target.disabled = false;
                }
            }
        }

        // Handle payment success/cancel redirects
        const urlParams = new URLSearchParams(window.location.search);
        if (window.location.pathname === '/payment/success' || urlParams.get('success') === 'true') {
            // Show success message
            setTimeout(() => {
                alert('Payment successful! Your account has been upgraded. Please log in to your dashboard.');
                window.location.href = '/dashboard';
            }, 500);
        } else if (window.location.pathname === '/payment/cancel' || urlParams.get('canceled') === 'true') {
            // Show cancel message
            setTimeout(() => {
                alert('Payment was cancelled. You can try again anytime from the pricing section.');
                window.location.href = '/#pricing';
            }, 500);
        }
    </script>
"###;

const HOME_BODY_HTML_PT: &str = r###"
    <!-- Navigation -->
    <nav class="navbar navbar-expand-lg fixed-top" id="mainNav">
        <div class="container">
            <a class="navbar-brand" href="/">
                <i class="fas fa-chart-line"></i> EpochalQuant
            </a>
            <button class="navbar-toggler" type="button" data-toggle="collapse" data-target="#navbarNav">
                <i class="fas fa-bars" style="color: var(--accent-green);"></i>
            </button>
            <div class="collapse navbar-collapse" id="navbarNav">
                <ul class="navbar-nav ml-auto align-items-center">
                    <li class="nav-item"><a class="nav-link" href="#features">Recursos</a></li>
                    <li class="nav-item"><a class="nav-link" href="#pricing">Planos</a></li>
                    <li class="nav-item"><a class="nav-link" href="#testimonials">Depoimentos</a></li>
                    <li class="nav-item"><a class="nav-link" href="/dashboard">Dashboard</a></li>
                    <li class="nav-item ml-3">
                        <a href="/dashboard" class="btn btn-primary-custom">Começar</a>
                    </li>
                </ul>
            </div>
        </div>
    </nav>

    <!-- Hero Section -->
    <section class="hero-section gradient-bg">
        <div class="container">
            <div class="row align-items-center">
                <div class="col-lg-6 fade-in-up">
                    <p class="hero-subtitle">O Momento Certo da Fortuna</p>
                    <h1 class="hero-title">Trading de Cripto Profissional, Automatizado</h1>
                    <p class="hero-description">
                        Bot de trading de criptomoedas com análise de mercado em tempo real, 
                        indicadores técnicos e estratégias automatizadas. Negocie com confiança 
                        usando nossa plataforma de nível empresarial.
                    </p>
                    <div class="d-flex flex-wrap gap-3 mb-4">
                        <a href="/dashboard" class="btn btn-primary-custom mr-3 mb-2">Comece a Negociar</a>
                        <a href="#features" class="btn btn-outline-custom mb-2">Saiba Mais</a>
                    </div>
                    
                    <!-- Trust Badges -->
                    <div class="trust-badges">
                        <p style="color: rgba(255,255,255,0.5); font-size: 0.9rem; margin-bottom: 1rem;">CONFIADO POR TRADERS NO MUNDO TODO</p>
                        <div class="d-flex align-items-center flex-wrap">
                            <div class="trust-badge mr-4">
                                <i class="fas fa-shield-alt" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge mr-4">
                                <i class="fas fa-lock" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge mr-4">
                                <i class="fas fa-chart-line" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge">
                                <i class="fas fa-robot" style="font-size: 2rem;"></i>
                            </div>
                        </div>
                    </div>
                </div>
                
                <div class="col-lg-6">
                    <div class="glass-card p-4" style="margin-top: 2rem;">
                        <div class="text-center mb-3">
                            <i class="fas fa-chart-line" style="font-size: 4rem; color: var(--accent-green);"></i>
                        </div>
                        <h4 class="text-center mb-4">Análise de Mercado em Tempo Real</h4>
                        <div class="row text-center">
                            <div class="col-6 mb-3">
                                <div class="stat-number" style="font-size: 2.5rem;">98%</div>
                                <div class="stat-label">Disponibilidade</div>
                            </div>
                            <div class="col-6 mb-3">
                                <div class="stat-number" style="font-size: 2.5rem;">24/7</div>
                                <div class="stat-label">Operando</div>
                            </div>
                            <div class="col-6">
                                <div class="stat-number" style="font-size: 2.5rem;">5+</div>
                                <div class="stat-label">Exchanges</div>
                            </div>
                            <div class="col-6">
                                <div class="stat-number" style="font-size: 2.5rem;">∞</div>
                                <div class="stat-label">Estratégias</div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Stats Section -->
    <section class="stats-section">
        <div class="container">
            <div class="row">
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">US$10M+</div>
                        <div class="stat-label">Volume Operado</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">5.000+</div>
                        <div class="stat-label">Traders Ativos</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">73%</div>
                        <div class="stat-label">Taxa Média de Acerto</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">500K+</div>
                        <div class="stat-label">Trades Executados</div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Features Section -->
    <section class="features-section" id="features">
        <div class="container">
            <h2 class="section-title">Por que escolher a EpochalQuant?</h2>
            <p class="section-subtitle">
                Feita para traders profissionais que exigem precisão, velocidade e confiabilidade
            </p>

            <div class="row">
                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-brain"></i>
                        </div>
                        <h3 class="feature-title">Algoritmos de IA Avançados</h3>
                        <p class="feature-description">
                            Aprendizado de máquina identifica padrões e executa ordens no momento certo para máxima rentabilidade.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-shield-alt"></i>
                        </div>
                        <h3 class="feature-title">Segurança de Banco</h3>
                        <p class="feature-description">
                            Criptografia AES-256, autenticação JWT e hashing Argon2id protegem seus dados e fundos.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-bolt"></i>
                        </div>
                        <h3 class="feature-title">Execução Rápida</h3>
                        <p class="feature-description">
                            Construído em Rust para máxima performance. Ordens em milissegundos para não perder oportunidades.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-chart-bar"></i>
                        </div>
                        <h3 class="feature-title">Analytics em Tempo Real</h3>
                        <p class="feature-description">
                            Dashboards com RSI, MACD, Bandas de Bollinger e mais. Decida com base em dados completos.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-exchange-alt"></i>
                        </div>
                        <h3 class="feature-title">Várias Exchanges</h3>
                        <p class="feature-description">
                            Negocie em Binance, Coinbase Pro, Kraken e outras. Gerencie tudo em um só lugar.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-cog"></i>
                        </div>
                        <h3 class="feature-title">Estratégias Customizáveis</h3>
                        <p class="feature-description">
                            Ajuste fatores de compra/venda, stop-loss e risco. Personalize ao seu estilo de trading.
                        </p>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Success Stories Section -->
    <section class="success-section">
        <div class="container">
            <h2 class="section-title">Histórias de Sucesso</h2>
            <p class="section-subtitle">Resultados reais de traders usando a EpochalQuant</p>

            <div class="row mt-5">

<!-- Live Candle Demo -->
<section class="features-section" id="live-candles">
    <div class="container">
        <h2 class="section-title">Prévia de Velas ao Vivo</h2>
        <p class="section-subtitle">Demo animada adicionando novas velas a cada poucos segundos</p>
        <div class="glass-card feature-card" style="padding: 1.5rem;">
            <canvas id="live-candle-canvas" style="width: 100%; height: 320px;"></canvas>
            <p class="mt-3" style="color: rgba(255,255,255,0.6); font-size: 0.95rem;">Valores simulados apenas para visualização.</p>
        </div>
    </div>
</section>

                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">+247%</div>
                        <div class="success-label">ROI em 6 meses</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Comecei com US$5.000 e agora administro mais de US$17.000 em operações lucrativas."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- Sarah M.</p>
                    </div>
                </div>

                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">82%</div>
                        <div class="success-label">Taxa de acerto</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Lucro consistente com a EpochalQuant. O melhor bot de trading que já usei."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- Michael R.</p>
                    </div>
                </div>

                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">US$50K</div>
                        <div class="success-label">Volume mensal</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Saí de iniciante para profissional em 3 meses com a EpochalQuant."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- David L.</p>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Pricing Section -->
    <section class="pricing-section" id="pricing">
        <div class="container">
            <h2 class="section-title">Preços Simples e Transparentes</h2>
            <p class="section-subtitle">Escolha o plano certo. Economize 15% no anual.</p>

            <div class="row justify-content-center mt-5">
                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">GRÁTIS</p>
                        <h3 class="pricing-amount">$0<span style="font-size: 1.5rem;">/mês</span></h3>
                        <p class="pricing-period">Perfeito para iniciantes</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 1 Bot de Trading</li>
                            <li><i class="fas fa-check"></i> 2 Simulações Monte Carlo</li>
                            <li><i class="fas fa-check"></i> 2 Backtests/dia</li>
                            <li><i class="fas fa-check"></i> Suporte da Comunidade</li>
                        </ul>
                        
                        <a href="/dashboard" class="btn btn-outline-custom w-100">Começar</a>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">BÁSICO</p>
                        <h3 class="pricing-amount">$29<span style="font-size: 1.5rem;">/mês</span></h3>
                        <p class="pricing-period">$295.80/ano no anual</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 3 Bots de Trading</li>
                            <li><i class="fas fa-check"></i> 10 Simulações</li>
                            <li><i class="fas fa-check"></i> 10 Backtests/dia</li>
                            <li><i class="fas fa-check"></i> Suporte por Email</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('basic', 'monthly')">Começar</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card featured">
                        <div class="pricing-badge">POPULAR</div>
                        <p class="pricing-tier">PRO</p>
                        <h3 class="pricing-amount">$79<span style="font-size: 1.5rem;">/mês</span></h3>
                        <p class="pricing-period">$805.80/ano no anual</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 10 Bots de Trading</li>
                            <li><i class="fas fa-check"></i> 50 Simulações</li>
                            <li><i class="fas fa-check"></i> 50 Backtests/dia</li>
                            <li><i class="fas fa-check"></i> Suporte Prioritário</li>
                        </ul>
                        
                        <button class="btn btn-primary-custom w-100" onclick="openCheckout('pro', 'monthly')">Começar</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">AVANÇADO</p>
                        <h3 class="pricing-amount">$149<span style="font-size: 1.5rem;">/mês</span></h3>
                        <p class="pricing-period">$1,519.80/ano no anual</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 25 Bots de Trading</li>
                            <li><i class="fas fa-check"></i> 200 Simulações</li>
                            <li><i class="fas fa-check"></i> 200 Backtests/dia</li>
                            <li><i class="fas fa-check"></i> Suporte 24/7</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('advanced', 'monthly')">Começar</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">VIP</p>
                        <h3 class="pricing-amount">$299<span style="font-size: 1.5rem;">/mês</span></h3>
                        <p class="pricing-period">$3,052.20/ano no anual</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 50 Bots de Trading</li>
                            <li><i class="fas fa-check"></i> 1000 Simulações</li>
                            <li><i class="fas fa-check"></i> 1000 Backtests/dia</li>
                            <li><i class="fas fa-check"></i> Gerente Dedicado</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('vip', 'monthly')">Começar</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">EMPRESARIAL</p>
                        <h3 class="pricing-amount">Sob medida</h3>
                        <p class="pricing-period">Solução white-label</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> Bots Ilimitados</li>
                            <li><i class="fas fa-check"></i> Marca Personalizada</li>
                            <li><i class="fas fa-check"></i> Acesso à API</li>
                            <li><i class="fas fa-check"></i> Desenvolvimento Customizado</li>
                        </ul>
                        
                        <a href="mailto:sales@epochalquant.trading" class="btn btn-outline-custom w-100">Fale com Vendas</a>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Testimonials Section -->
    <section class="testimonials-section" id="testimonials">
        <div class="container">
            <h2 class="section-title">O que os traders dizem</h2>
            <p class="section-subtitle">Junte-se a milhares de traders satisfeitos</p>

            <div class="row mt-5">
                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "A EpochalQuant transformou meu trading. As estratégias automáticas são muito eficazes e lucro todo mês."
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">JD</div>
                            <div class="author-info">
                                <h5>James Davidson</h5>
                                <p>Trader Profissional</p>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "Analytics em tempo real e suporte multi-exchange mudaram o jogo. Atendimento excelente!"
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">EC</div>
                            <div class="author-info">
                                <h5>Emily Chen</h5>
                                <p>Investidora de Cripto</p>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "Como desenvolvedor, aprecio a excelência técnica. Performance incrível e segurança que passa confiança."
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">MR</div>
                            <div class="author-info">
                                <h5>Marcus Rodriguez</h5>
                                <p>Engenheiro de Software & Trader</p>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- CTA Section -->
    <section class="cta-section">
        <div class="container">
            <div class="glass-card cta-card">
                <h2 class="section-title" style="margin-bottom: 1.5rem;">Pronto para começar?</h2>
                <p class="section-subtitle" style="margin-bottom: 2.5rem;">
                    Junte-se a milhares de traders que confiam na EpochalQuant para trading automatizado
                </p>
                <div class="d-flex justify-content-center flex-wrap">
                    <a href="/dashboard" class="btn btn-primary-custom btn-lg mr-3 mb-2">Teste grátis</a>
                    <a href="#pricing" class="btn btn-outline-custom btn-lg mb-2">Ver Planos</a>
                </div>
                <p class="mt-4" style="color: rgba(255,255,255,0.5); font-size: 0.9rem;">
                    Sem cartão • 14 dias grátis • Cancele quando quiser
                </p>
            </div>
        </div>
    </section>

    <!-- Footer -->
    <footer class="footer">
        <div class="container">
            <div class="row">
                <div class="col-lg-4 mb-4">
                    <h4 class="mb-3" style="color: var(--accent-green); font-weight: 700;">
                        <i class="fas fa-chart-line"></i> EpochalQuant
                    </h4>
                    <p style="color: rgba(255,255,255,0.6); line-height: 1.7;">
                        Plataforma profissional de bots de trading de criptomoedas com IA avançada, 
                        analytics em tempo real e segurança de nível empresarial.
                    </p>
                    <div class="social-links mt-4">
                        <a href="#"><i class="fab fa-twitter"></i></a>
                        <a href="#"><i class="fab fa-discord"></i></a>
                        <a href="#"><i class="fab fa-telegram"></i></a>
                        <a href="#"><i class="fab fa-github"></i></a>
                    </div>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Produto</h5>
                    <ul class="footer-links">
                        <li><a href="#features">Recursos</a></li>
                        <li><a href="#pricing">Planos</a></li>
                        <li><a href="/dashboard">Dashboard</a></li>
                        <li><a href="#">Documentação da API</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Empresa</h5>
                    <ul class="footer-links">
                        <li><a href="#">Sobre</a></li>
                        <li><a href="#">Blog</a></li>
                        <li><a href="#">Carreiras</a></li>
                        <li><a href="#">Contato</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Recursos</h5>
                    <ul class="footer-links">
                        <li><a href="#">Central de Ajuda</a></li>
                        <li><a href="#">Comunidade</a></li>
                        <li><a href="#">Guia de Trading</a></li>
                        <li><a href="#">Segurança</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Legal</h5>
                    <ul class="footer-links">
                        <li><a href="#">Privacidade</a></li>
                        <li><a href="#">Termos de Uso</a></li>
                        <li><a href="#">Cookies</a></li>
                        <li><a href="#">Conformidade</a></li>
                    </ul>
                </div>
            </div>
            
            <hr style="border-color: rgba(255,255,255,0.1); margin: 3rem 0 2rem;">
            
            <div class="row">
                <div class="col-md-6 text-center text-md-left">
                    <p style="color: rgba(255,255,255,0.5); margin: 0;">
                        © 2024 EpochalQuant Trading Platform. Todos os direitos reservados.
                    </p>
                </div>
                <div class="col-md-6 text-center text-md-right">
                    <p style="color: rgba(255,255,255,0.5); margin: 0;">
                        Feito com <i class="fas fa-heart" style="color: var(--accent-green);"></i> para traders
                    </p>
                </div>
            </div>
        </div>
    </footer>

    <!-- Scripts -->
    <script src="https://code.jquery.com/jquery-3.3.1.slim.min.js"></script>
    <script src="https://cdnjs.cloudflare.com/ajax/libs/popper.js/1.14.7/umd/popper.min.js"></script>
    <script src="https://stackpath.bootstrapcdn.com/bootstrap/4.3.1/js/bootstrap.min.js"></script>
    
    <script>
        // Navbar scroll effect
        window.addEventListener('scroll', function() {
            const navbar = document.getElementById('mainNav');
            if (window.scrollY > 50) {
                navbar.classList.add('scrolled');
            } else {
                navbar.classList.remove('scrolled');
            }
        });

        // Smooth scrolling
        document.querySelectorAll('a[href^=\"#\"]').forEach(anchor => {
            anchor.addEventListener('click', function (e) {
                e.preventDefault();
                const target = document.querySelector(this.getAttribute('href'));
                if (target) {
                    target.scrollIntoView({
                        behavior: 'smooth',
                        block: 'start'
                    });
                }
            });
        });

        // Stripe Checkout Function
        async function openCheckout(tier, billingPeriod) {
            try {
                const button = event.target;
                const originalText = button.textContent;
                button.textContent = 'Carregando...';
                button.disabled = true;

                const response = await fetch('/api/payment/create-checkout', {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json',
                    },
                    body: JSON.stringify({
                        tier: tier,
                        billing_period: billingPeriod
                    })
                });

                if (!response.ok) {
                    throw new Error('Falha ao criar sessão de pagamento');
                }

                const data = await response.json();
                
                if (data.url) {
                    window.location.href = data.url;
                } else {
                    throw new Error('Nenhuma URL recebida');
                }
            } catch (error) {
                console.error('Erro no checkout:', error);
                alert('Não foi possível iniciar o checkout. Tente novamente.');
                
                if (event && event.target) {
                    event.target.textContent = 'Carregando...';
                    event.target.disabled = false;
                }
            }
        }

        const urlParams = new URLSearchParams(window.location.search);
        if (window.location.pathname === '/payment/success' || urlParams.get('success') === 'true') {
            setTimeout(() => {
                alert('Pagamento realizado! Faça login no dashboard.');
                window.location.href = '/dashboard';
            }, 500);
        } else if (window.location.pathname === '/payment/cancel' || urlParams.get('canceled') === 'true') {
            setTimeout(() => {
                alert('Pagamento cancelado. Você pode tentar novamente nos planos.');
                window.location.href = '/#pricing';
            }, 500);
        }
    </script>
"###;

const HOME_BODY_HTML_ES: &str = r###"
    <!-- Navigation -->
    <nav class="navbar navbar-expand-lg fixed-top" id="mainNav">
        <div class="container">
            <a class="navbar-brand" href="/">
                <i class="fas fa-chart-line"></i> EpochalQuant
            </a>
            <button class="navbar-toggler" type="button" data-toggle="collapse" data-target="#navbarNav">
                <i class="fas fa-bars" style="color: var(--accent-green);"></i>
            </button>
            <div class="collapse navbar-collapse" id="navbarNav">
                <ul class="navbar-nav ml-auto align-items-center">
                    <li class="nav-item"><a class="nav-link" href="#features">Funciones</a></li>
                    <li class="nav-item"><a class="nav-link" href="#pricing">Precios</a></li>
                    <li class="nav-item"><a class="nav-link" href="#testimonials">Testimonios</a></li>
                    <li class="nav-item"><a class="nav-link" href="/dashboard">Panel</a></li>
                    <li class="nav-item ml-3">
                        <a href="/dashboard" class="btn btn-primary-custom">Empezar</a>
                    </li>
                </ul>
            </div>
        </div>
    </nav>

    <!-- Hero Section -->
    <section class="hero-section gradient-bg">
        <div class="container">
            <div class="row align-items-center">
                <div class="col-lg-6 fade-in-up">
                    <p class="hero-subtitle">Bots de trading para una nueva era</p>
                    <h1 class="hero-title">Trading Cripto Profesional y Automatizado</h1>
                    <p class="hero-description">
                        Bot de trading con análisis de mercado en tiempo real, 
                        indicadores técnicos y estrategias automáticas. Opera con confianza 
                        usando nuestra plataforma de nivel empresarial.
                    </p>
                    <div class="d-flex flex-wrap gap-3 mb-4">
                        <a href="/dashboard" class="btn btn-primary-custom mr-3 mb-2">Comienza a Operar</a>
                        <a href="#features" class="btn btn-outline-custom mb-2">Saber Más</a>
                    </div>
                    
                    <!-- Trust Badges -->
                    <div class="trust-badges">
                        <p style="color: rgba(255,255,255,0.5); font-size: 0.9rem; margin-bottom: 1rem;">CONFIADO POR TRADERS EN TODO EL MUNDO</p>
                        <div class="d-flex align-items-center flex-wrap">
                            <div class="trust-badge mr-4">
                                <i class="fas fa-shield-alt" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge mr-4">
                                <i class="fas fa-lock" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge mr-4">
                                <i class="fas fa-chart-line" style="font-size: 2rem;"></i>
                            </div>
                            <div class="trust-badge">
                                <i class="fas fa-robot" style="font-size: 2rem;"></i>
                            </div>
                        </div>
                    </div>
                </div>
                
                <div class="col-lg-6">
                    <div class="glass-card p-4" style="margin-top: 2rem;">
                        <div class="text-center mb-3">
                            <i class="fas fa-chart-line" style="font-size: 4rem; color: var(--accent-green);"></i>
                        </div>
                        <h4 class="text-center mb-4">Análisis de Mercado en Tiempo Real</h4>
                        <div class="row text-center">
                            <div class="col-6 mb-3">
                                <div class="stat-number" style="font-size: 2.5rem;">98%</div>
                                <div class="stat-label">Disponibilidad</div>
                            </div>
                            <div class="col-6 mb-3">
                                <div class="stat-number" style="font-size: 2.5rem;">24/7</div>
                                <div class="stat-label">Operando</div>
                            </div>
                            <div class="col-6">
                                <div class="stat-number" style="font-size: 2.5rem;">5+</div>
                                <div class="stat-label">Exchanges</div>
                            </div>
                            <div class="col-6">
                                <div class="stat-number" style="font-size: 2.5rem;">∞</div>
                                <div class="stat-label">Estrategias</div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Stats Section -->
    <section class="stats-section">
        <div class="container">
            <div class="row">
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">$10M+</div>
                        <div class="stat-label">Volumen Operado</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">5,000+</div>
                        <div class="stat-label">Traders Activos</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">73%</div>
                        <div class="stat-label">Tasa Media de Éxito</div>
                    </div>
                </div>
                <div class="col-md-3 col-6 mb-3">
                    <div class="stat-card">
                        <div class="stat-number">500K+</div>
                        <div class="stat-label">Operaciones Ejecutadas</div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Features Section -->
    <section class="features-section" id="features">
        <div class="container">
            <h2 class="section-title">¿Por qué elegir EpochalQuant?</h2>
            <p class="section-subtitle">
                Diseñada para traders profesionales que exigen precisión, velocidad y confiabilidad
            </p>

            <div class="row">
                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-brain"></i>
                        </div>
                        <h3 class="feature-title">IA Avanzada</h3>
                        <p class="feature-description">
                            Algoritmos de machine learning analizan patrones y ejecutan órdenes con precisión para máxima rentabilidad.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-shield-alt"></i>
                        </div>
                        <h3 class="feature-title">Seguridad Bancaria</h3>
                        <p class="feature-description">
                            Cifrado AES-256, autenticación JWT y hashing Argon2id protegen tus datos y fondos.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-bolt"></i>
                        </div>
                        <h3 class="feature-title">Ejecución Rápida</h3>
                        <p class="feature-description">
                            Construido en Rust para el máximo rendimiento. Ordenes en milisegundos para no perder oportunidades.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-chart-bar"></i>
                        </div>
                        <h3 class="feature-title">Analítica en Tiempo Real</h3>
                        <p class="feature-description">
                            Paneles con RSI, MACD, Bandas de Bollinger y más. Decide con datos completos.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-exchange-alt"></i>
                        </div>
                        <h3 class="feature-title">Multi-Exchange</h3>
                        <p class="feature-description">
                            Opera en Binance, Coinbase Pro, Kraken y más. Gestiona todos tus bots en un solo lugar.
                        </p>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card feature-card">
                        <div class="feature-icon">
                            <i class="fas fa-cog"></i>
                        </div>
                        <h3 class="feature-title">Estrategias Personalizables</h3>
                        <p class="feature-description">
                            Ajusta factores de compra/venta, stop-loss y riesgo. Personaliza a tu estilo de trading.
                        </p>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Success Stories Section -->
    <section class="success-section">
        <div class="container">
            <h2 class="section-title">Historias de Éxito</h2>
            <p class="section-subtitle">Resultados reales de traders con EpochalQuant</p>

            <div class="row mt-5">
                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">+247%</div>
                        <div class="success-label">ROI en 6 meses</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Empecé con $5,000 y ahora manejo más de $17,000 en operaciones rentables."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- Sarah M.</p>
                    </div>
                </div>

                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">82%</div>
                        <div class="success-label">Tasa de éxito</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Rentable de forma consistente con EpochalQuant. El mejor bot que he usado."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- Michael R.</p>
                    </div>
                </div>

                <div class="col-md-4 mb-4">
                    <div class="glass-card p-4 text-center">
                        <div class="success-percentage">$50K</div>
                        <div class="success-label">Volumen mensual</div>
                        <p class="mt-3" style="color: rgba(255,255,255,0.6);">
                            "Pasé de principiante a profesional en solo 3 meses con EpochalQuant."
                        </p>
                        <p class="mb-0" style="font-weight: 600;">- David L.</p>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Pricing Section -->
    <section class="pricing-section" id="pricing">
        <div class="container">
            <h2 class="section-title">Precios Simples y Transparentes</h2>
            <p class="section-subtitle">Elige el plan ideal. Ahorra 15% anual.</p>

            <div class="row justify-content-center mt-5">
                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">GRATIS</p>
                        <h3 class="pricing-amount">$0<span style="font-size: 1.5rem;">/mes</span></h3>
                        <p class="pricing-period">Perfecto para principiantes</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 1 Bot de Trading</li>
                            <li><i class="fas fa-check"></i> 2 Simulaciones Monte Carlo</li>
                            <li><i class="fas fa-check"></i> 2 Backtests/día</li>
                            <li><i class="fas fa-check"></i> Soporte de la Comunidad</li>
                        </ul>
                        
                        <a href="/dashboard" class="btn btn-outline-custom w-100">Empezar Gratis</a>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">BÁSICO</p>
                        <h3 class="pricing-amount">$29<span style="font-size: 1.5rem;">/mes</span></h3>
                        <p class="pricing-period">$295.80/año al pagar anual</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 3 Bots de Trading</li>
                            <li><i class="fas fa-check"></i> 10 Simulaciones</li>
                            <li><i class="fas fa-check"></i> 10 Backtests/día</li>
                            <li><i class="fas fa-check"></i> Soporte por Email</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('basic', 'monthly')">Comenzar</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card featured">
                        <div class="pricing-badge">POPULAR</div>
                        <p class="pricing-tier">PRO</p>
                        <h3 class="pricing-amount">$79<span style="font-size: 1.5rem;">/mes</span></h3>
                        <p class="pricing-period">$805.80/año al pagar anual</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 10 Bots de Trading</li>
                            <li><i class="fas fa-check"></i> 50 Simulaciones</li>
                            <li><i class="fas fa-check"></i> 50 Backtests/día</li>
                            <li><i class="fas fa-check"></i> Soporte Prioritario</li>
                        </ul>
                        
                        <button class="btn btn-primary-custom w-100" onclick="openCheckout('pro', 'monthly')">Comenzar</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">AVANZADO</p>
                        <h3 class="pricing-amount">$149<span style="font-size: 1.5rem;">/mes</span></h3>
                        <p class="pricing-period">$1,519.80/año al pagar anual</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 25 Bots de Trading</li>
                            <li><i class="fas fa-check"></i> 200 Simulaciones</li>
                            <li><i class="fas fa-check"></i> 200 Backtests/día</li>
                            <li><i class="fas fa-check"></i> Soporte 24/7</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('advanced', 'monthly')">Comenzar</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">VIP</p>
                        <h3 class="pricing-amount">$299<span style="font-size: 1.5rem;">/mes</span></h3>
                        <p class="pricing-period">$3,052.20/año al pagar anual</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> 50 Bots de Trading</li>
                            <li><i class="fas fa-check"></i> 1000 Simulaciones</li>
                            <li><i class="fas fa-check"></i> 1000 Backtests/día</li>
                            <li><i class="fas fa-check"></i> Gerente Dedicado</li>
                        </ul>
                        
                        <button class="btn btn-outline-custom w-100" onclick="openCheckout('vip', 'monthly')">Comenzar</button>
                    </div>
                </div>

                <div class="col-xl-2 col-lg-4 col-md-6 mb-4">
                    <div class="glass-card pricing-card">
                        <p class="pricing-tier">EMPRESA</p>
                        <h3 class="pricing-amount">A medida</h3>
                        <p class="pricing-period">Solución white-label</p>
                        
                        <ul class="pricing-features">
                            <li><i class="fas fa-check"></i> Bots Ilimitados</li>
                            <li><i class="fas fa-check"></i> Marca Personalizada</li>
                            <li><i class="fas fa-check"></i> Acceso a la API</li>
                            <li><i class="fas fa-check"></i> Desarrollo Personalizado</li>
                        </ul>
                        
                        <a href="mailto:sales@epochalquant.trading" class="btn btn-outline-custom w-100">Contactar Ventas</a>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- Testimonials Section -->
    <section class="testimonials-section" id="testimonials">
        <div class="container">
            <h2 class="section-title">Lo que dicen los traders</h2>
            <p class="section-subtitle">Únete a miles de traders satisfechos</p>

            <div class="row mt-5">
                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "EpochalQuant transformó mi trading. Las estrategias automáticas son muy efectivas y gano cada mes."
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">JD</div>
                            <div class="author-info">
                                <h5>James Davidson</h5>
                                <p>Trader Profesional</p>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "Analítica en tiempo real y soporte multi-exchange cambiaron el juego. ¡El soporte es excelente!"
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">EC</div>
                            <div class="author-info">
                                <h5>Emily Chen</h5>
                                <p>Inversora Cripto</p>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="col-lg-4 col-md-6 mb-4">
                    <div class="glass-card testimonial-card">
                        <div class="testimonial-rating">
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                            <i class="fas fa-star"></i>
                        </div>
                        <p class="testimonial-text">
                            "Como desarrollador valoro la excelencia técnica. Rendimiento increíble y seguridad confiable."
                        </p>
                        <div class="testimonial-author">
                            <div class="author-avatar">MR</div>
                            <div class="author-info">
                                <h5>Marcus Rodriguez</h5>
                                <p>Ingeniero de Software y Trader</p>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </section>

    <!-- CTA Section -->
    <section class="cta-section">
        <div class="container">
            <div class="glass-card cta-card">
                <h2 class="section-title" style="margin-bottom: 1.5rem;">¿Listo para empezar?</h2>
                <p class="section-subtitle" style="margin-bottom: 2.5rem;">
                    Únete a miles de traders que confían en EpochalQuant para trading automatizado
                </p>
                <div class="d-flex justify-content-center flex-wrap">
                    <a href="/dashboard" class="btn btn-primary-custom btn-lg mr-3 mb-2">Prueba Gratis</a>
                    <a href="#pricing" class="btn btn-outline-custom btn-lg mb-2">Ver Precios</a>
                </div>
                <p class="mt-4" style="color: rgba(255,255,255,0.5); font-size: 0.9rem;">
                    Sin tarjeta • 14 días gratis • Cancela cuando quieras
                </p>
            </div>
        </div>
    </section>

    <!-- Footer -->
    <footer class="footer">
        <div class="container">
            <div class="row">
                <div class="col-lg-4 mb-4">
                    <h4 class="mb-3" style="color: var(--accent-green); font-weight: 700;">
                        <i class="fas fa-chart-line"></i> EpochalQuant
                    </h4>
                    <p style="color: rgba(255,255,255,0.6); line-height: 1.7;">
                        Plataforma profesional de bots de trading con IA avanzada, 
                        analítica en tiempo real y seguridad de nivel empresarial.
                    </p>
                    <div class="social-links mt-4">
                        <a href="#"><i class="fab fa-twitter"></i></a>
                        <a href="#"><i class="fab fa-discord"></i></a>
                        <a href="#"><i class="fab fa-telegram"></i></a>
                        <a href="#"><i class="fab fa-github"></i></a>
                    </div>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Producto</h5>
                    <ul class="footer-links">
                        <li><a href="#features">Funciones</a></li>
                        <li><a href="#pricing">Precios</a></li>
                        <li><a href="/dashboard">Panel</a></li>
                        <li><a href="#">Documentación API</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Empresa</h5>
                    <ul class="footer-links">
                        <li><a href="#">Sobre Nosotros</a></li>
                        <li><a href="#">Blog</a></li>
                        <li><a href="#">Carreras</a></li>
                        <li><a href="#">Contacto</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Recursos</h5>
                    <ul class="footer-links">
                        <li><a href="#">Centro de Ayuda</a></li>
                        <li><a href="#">Comunidad</a></li>
                        <li><a href="#">Guía de Trading</a></li>
                        <li><a href="#">Seguridad</a></li>
                    </ul>
                </div>
                
                <div class="col-lg-2 col-md-6 mb-4">
                    <h5 class="mb-3" style="font-weight: 600;">Legal</h5>
                    <ul class="footer-links">
                        <li><a href="#">Privacidad</a></li>
                        <li><a href="#">Términos de Servicio</a></li>
                        <li><a href="#">Cookies</a></li>
                        <li><a href="#">Cumplimiento</a></li>
                    </ul>
                </div>
            </div>
            
            <hr style="border-color: rgba(255,255,255,0.1); margin: 3rem 0 2rem;">
            
            <div class="row">
                <div class="col-md-6 text-center text-md-left">
                    <p style="color: rgba(255,255,255,0.5); margin: 0;">
                        © 2024 EpochalQuant Trading Platform. Todos los derechos reservados.
                    </p>
                </div>
                <div class="col-md-6 text-center text-md-right">
                    <p style="color: rgba(255,255,255,0.5); margin: 0;">
                        Hecho con <i class="fas fa-heart" style="color: var(--accent-green);"></i> para traders
                    </p>
                </div>
            </div>
        </div>
    </footer>

    <!-- Scripts -->
    <script src="https://code.jquery.com/jquery-3.3.1.slim.min.js"></script>
    <script src="https://cdnjs.cloudflare.com/ajax/libs/popper.js/1.14.7/umd/popper.min.js"></script>
    <script src="https://stackpath.bootstrapcdn.com/bootstrap/4.3.1/js/bootstrap.min.js"></script>
    
    <script>
        window.addEventListener('scroll', function() {
            const navbar = document.getElementById('mainNav');
            if (window.scrollY > 50) {
                navbar.classList.add('scrolled');
            } else {
                navbar.classList.remove('scrolled');
            }
        });

        document.querySelectorAll('a[href^=\"#\"]').forEach(anchor => {
            anchor.addEventListener('click', function (e) {
                e.preventDefault();
                const target = document.querySelector(this.getAttribute('href'));
                if (target) {
                    target.scrollIntoView({
                        behavior: 'smooth',
                        block: 'start'
                    });
                }
            });
        });

        async function openCheckout(tier, billingPeriod) {
            try {
                const button = event.target;
                const originalText = button.textContent;
                button.textContent = 'Cargando...';
                button.disabled = true;

                const response = await fetch('/api/payment/create-checkout', {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json',
                    },
                    body: JSON.stringify({
                        tier: tier,
                        billing_period: billingPeriod
                    })
                });

                if (!response.ok) {
                    throw new Error('No se pudo crear la sesión de pago');
                }

                const data = await response.json();
                
                if (data.url) {
                    window.location.href = data.url;
                } else {
                    throw new Error('No se recibió URL de pago');
                }
            } catch (error) {
                console.error('Error de checkout:', error);
                alert('No se pudo iniciar el checkout. Intenta de nuevo.');
                
                if (event && event.target) {
                    event.target.textContent = 'Cargando...';
                    event.target.disabled = false;
                }
            }
        }

        const urlParams = new URLSearchParams(window.location.search);
        if (window.location.pathname === '/payment/success' || urlParams.get('success') === 'true') {
            setTimeout(() => {
                alert('¡Pago exitoso! Inicia sesión en tu panel.');
                window.location.href = '/dashboard';
            }, 500);
        } else if (window.location.pathname === '/payment/cancel' || urlParams.get('canceled') === 'true') {
            setTimeout(() => {
                alert('Pago cancelado. Puedes intentarlo de nuevo en los planes.');
                window.location.href = '/#pricing';
            }, 500);
        }
    </script>
"###;

fn home_html_for(lang: Language) -> &'static str {
    match lang {
        Language::EnUs => HOME_BODY_HTML_EN,
        Language::PtBr => HOME_BODY_HTML_PT,
        Language::Es => HOME_BODY_HTML_ES,
    }
}

fn localized_home_html(lang: Language) -> String {
    let lang_path = lang.as_path();
    let mut html = home_html_for(lang).to_string();

    let replacements = [
        (r#"href="/dashboard""#, format!(r#"href="/{}/dashboard""#, lang_path)),
        (r#"href="/analytics""#, format!(r#"href="/{}/analytics""#, lang_path)),
        (r#"href="/blog""#, format!(r#"href="/{}/blog""#, lang_path)),
        (r#"href="/""#, format!(r#"href="/{}""#, lang_path)),
        ("window.location.href = '/dashboard'", format!("window.location.href = '/{}/dashboard'", lang_path)),
        ("window.location.href = '/#pricing'", format!("window.location.href = '/{}#pricing'", lang_path)),
        ("window.location.pathname === '/payment/success'", format!("window.location.pathname === '/{}/payment/success'", lang_path)),
        ("window.location.pathname === '/payment/cancel'", format!("window.location.pathname === '/{}/payment/cancel'", lang_path)),
    ];

    for (from, to) in replacements {
        html = html.replace(from, &to);
    }

    html
}

#[component]
pub fn HomePage(lang: String) -> Element {
    let language = language_from_path(&lang);
    let body_html = localized_home_html(language);
    let safe_html = sanitize_html(&body_html);

    rsx! {
        div { class: "home-page-wrapper",
            div { dangerous_inner_html: "{safe_html}" }
        }
    }
}

fn sanitize_html(raw: &str) -> String {
    Builder::default().clean(raw).to_string()
}
