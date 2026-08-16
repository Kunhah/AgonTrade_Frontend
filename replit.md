# Recent Changes

## April 6, 2026 - Auth Database Fix & Marketplace Feature

### Auth Fix
- **Missing `tier` column** (`users` table): Added `tier INTEGER NOT NULL DEFAULT 0` column that was missing from the PostgreSQL `users` table. This was causing all login and password recovery requests to fail with "database error: column tier does not exist". Both `/api/auth/login` and `/api/auth/password-reset/*` endpoints are now operational.
- **Log accuracy** (`contexts/identity/presentation.rs`): Fixed misleading log line that said `same_site=Lax` when cookies actually use `SameSite=Strict`.

### Marketplace Feature
- **Backend** (`backend/src/marketplace.rs`): Full marketplace service with PostgreSQL tables (marketplace_strategies, marketplace_copies, marketplace_ratings), CRUD operations, and 9 API endpoints under `/api/marketplace/`.
- **Frontend** (`frontend/src/pages/marketplace.rs`): Strategy marketplace page with grid layout, filters, search, publish form, copy-to-config, star ratings, reviews, detail modal, pagination — all styled in DexScreener dark terminal theme.
- **Routing** (`frontend/src/app.rs`): Added `MarketplaceRoute`/`MarketplaceAuto` routes at `/marketplace` and `/:lang/marketplace` with language switching support.

## April 5, 2026 - Security Hardening & Dashboard Design Improvements

### Security Fixes
- **Email validation** (`auth.rs`, `email_service.rs`): Strengthened from bare `contains('@')` to proper RFC-aware validation — checks local part (≤64 chars, valid chars), domain (must contain dot, no leading/trailing dot), and total length (≤254 chars).
- **CSRF middleware** (`main.rs`): Removed `/api/newsletter/` and `/api/freebies/` from CSRF exemptions — only `/api/affiliate/register` remains exempt for cross-site tracking.
- **CORS hardening** (`main.rs`): Replaced `CorsLayer::permissive()` in both API and gRPC layers with an explicit allow-list that falls back to `default_origins` (localhost/dev hosts) instead of `*`.
- **Cookie SameSite** (`main.rs`): Upgraded auth token cookies from `SameSite=Lax` to `SameSite=Strict` to prevent cross-site request forgery via navigational requests.
- **IP spoofing protection** (`contexts/identity/presentation.rs`): Gated `X-Forwarded-For` / `X-Real-IP` header reading behind `TRUST_PROXY_HEADERS=1` env var — defaults to using the real peer socket address.

### Dashboard Design Improvements (`frontend/src/pages/dashboard.rs`)
- **Stats bar**: Added green left-border accent, shimmer overlay, hover lift + glow, monospace values, colored trend-change pills (`up`/`down`).
- **Bot cards**: Left-border color for active bots (`is-active-bot` class), stronger selected-state with inset glow, lateral hover slide (`translateX`).
- **Tab navigation**: Border-based transparent tabs with gradient active state and subtle box-shadow glow.
- **Indicator chips**: Added `bullish`/`bearish`/`neutral` color classes, hover transitions, colored text variants.
- **Big indicator cards**: Added `bullish`/`bearish` variants with tinted borders and backgrounds, colored value variants.
- **History table**: Zebra-row striping, colored buy/sell and profit columns (`profit-pos`, `profit-neg`, `side-buy`, `side-sell`).
- **Workspace section**: Added bottom border below tab row, improved tab layout with gradient active state.
- **Form controls**: Added `dex-form-label`, `dex-form-group` classes, focus glow ring, monospace font, styled placeholder.
- **Section titles**: Added trailing horizontal rule via `::after` pseudo-element. Added `dex-section-divider`.
- **Alerts**: Left accent border, slide-in animation, `error` variant class.
- **Topbar**: Stronger box-shadow with inner highlight, slightly larger padding.
- **Live price**: Subtle text glow; `positive`/`negative` color modifier classes.

## February 19, 2026 - CSS Polish & Visual Refinements

Comprehensive CSS modernization pass across all pages (CSS-only, no Rust changes):
- **Global polish**: Custom dark scrollbar, antialiased font rendering, green text selection, accessibility (prefers-reduced-motion)
- **CSS custom properties**: Added consistent transition timing (--transition-fast, --transition-smooth), shadow tokens, border-radius tokens
- **Glass cards**: Subtler hover with inner glow, refined shadow depth, smoother translateY
- **Button micro-interactions**: ::before overlay on primary buttons, active scale(0.98), outline button glow on hover
- **Dashboard stat cards**: Gradient overlay on hover, smoother transitions, subtle depth shadow
- **Auth forms**: Gradient accent line at top, deeper glass background, enhanced focus states
- **Loading states**: Animated green spinner for dashboard loading indicators
- **Active bot status**: Pulsing green glow animation on status indicators
- **Bot items**: Subtle translateX on hover for list feel
- **Testimonials**: Large decorative quote mark, avatar shadow
- **Pricing cards**: Hover translateY, featured card gradient background and enhanced glow
- **Pricing features list**: Subtle row separators, hover highlight
- **Footer**: Gradient background, decorative green accent line at top
- **Social links**: Icon backgrounds with border on hover
- **CTA card**: Decorative gradient border overlay
- **Alerts**: Styled alert-success/alert-danger with animations
- **Blog content**: Styled code, blockquote, links within blog posts
- **Affiliate page**: Pill hover states, commission card hover animations, card accent lines

## January 7, 2026 - Modern UI Styling Update

Comprehensive CSS overhaul with modern dark theme:
- **Enhanced color palette**: Updated to deeper darks (#060a10, #0f1722) with vibrant green accents (#00c896, #00f5b4)
- **Improved navbar**: Sleek sticky navbar with backdrop blur, mobile-responsive hamburger menu, and underline hover effects
- **Glass card effects**: Refined glass morphism with subtle blur and glow effects on hover
- **Button styling**: Modern gradient buttons with rounded corners (12px) and hover glow effects
- **Responsive design**: Comprehensive mobile breakpoints at 992px, 768px, and 576px for all components
- **Dashboard styling**: Glass card backgrounds, gradient stat numbers, improved form styling with focus states
- **Typography**: Using Inter font family with proper weight hierarchy (300-900)
- **Removed debug overlay**: Production builds no longer show the debug route overlay

## January 7, 2026 - Real-Time Candle Charts

Added support for real-time candlestick data:
- **LiveCandleGraph component** (`frontend/src/components/live_candle_graph.rs`): New component that connects to WebSockets for real-time candle data
- **Binance WebSocket integration**: Homepage connects to Binance public WebSocket streams (`wss://stream.binance.com:9443/ws`) to show live market data for a random trading pair (BTC, ETH, BNB, SOL, etc.)
- **Trading Bot WebSocket support**: Dashboard uses existing WebSocket infrastructure to receive candle data from trading bots
- **DataSource enum**: Supports three modes - `Binance { symbol, interval }`, `TradingBot { bot_id, ws_url }`, and `Mock`
- **No API keys required**: Binance public streams are free and don't require authentication for market data

## January 7, 2026 - Routing & Deployment Fixes
- **Fixed routing layout annotations**: Added missing `#[layout(AppShell)]` annotations to `DashboardPage`, `BlogPage`, and `HomePage` routes in `frontend/src/app.rs`
- **Fixed Docker asset path mismatch**: Backend was looking for assets in `web-dist/` but Dockerfile was building to `frontend/dist`. Updated Dockerfile to build to `web-dist/` and copy index.html template
- **Made backend paths configurable**: Backend now uses environment variables (`WEB_DIST_DIR`, `IMAGES_DIR`, `STATIC_DIR`) for asset paths, with fallback to compile-time paths for local development
- **Added SSG build to Dockerfile**: Docker build now runs the SSG binary to generate pre-rendered HTML pages with full SEO content (meta tags, Open Graph, structured data) for all languages and routes

## January 7, 2026 - Replit Migration
- **Auth Service Refactored**: Replaced ScyllaDB/Cassandra dependency with in-memory storage for development. The auth service now works without external database connections.
- **Removed scylla crate**: The `scylla` dependency was removed from `backend/Cargo.toml` to simplify deployment
- **Updated docker-compose.yml**: Removed Cassandra service dependency for simpler deployment
- **Updated Dockerfile**: Removed unnecessary GTK/WebKit build dependencies since we only build for web target

# Overview

EpochalQuant is a comprehensive cryptocurrency trading platform with two main components: a sophisticated Rust-based trading bot backend and a modern web frontend. The trading bot is designed for automated trading across multiple cryptocurrency exchanges with enterprise-grade security, horizontal scaling capabilities, and real-time market data processing. The frontend provides a user interface for managing trading operations and monitoring bot performance.

# User Preferences

Preferred communication style: Simple, everyday language.

# System Architecture

## Trading Bot Backend (Rust)
- **Multi-threaded Trading Engine**: Each cryptocurrency pair runs in its own thread, enabling concurrent trading across multiple assets simultaneously
- **Multi-broker Support**: Abstract broker interface supporting major exchanges including Binance (Spot/Futures), Coinbase Pro, Kraken, and Kraken Futures
- **Advanced Trading Strategies**: Sensitivity-based decision making with configurable buy/sell factors, multiple stop-loss mechanisms (partial, lower-half average, last-price), and adaptive threshold systems
- **Instance Coordination**: Python-based TCP server for managing multiple bot instances and preventing resource conflicts in distributed deployments
- **Security Architecture**: Argon2id password hashing, JWT authentication, AES-256-GCM encryption for API keys, rate limiting, and comprehensive input validation

## Frontend Web Application
- **Modern Web Stack**: Built with Dioxus (Rust-based web framework) for reactive user interfaces
- **Bootstrap Integration**: Uses Bootstrap 4.3.1 for responsive design and UI components
- **Font Awesome**: Icon library for enhanced user interface elements
- **Real-time Communication**: WebSocket integration for live market data and trading updates

## Data Processing Pipeline
- **Real-time Market Data**: WebSocket connections for streaming price data from exchange APIs
- **Historical Analysis**: Backtesting framework with CSV-based historical data processing
- **Performance Metrics**: Comprehensive strategy validation and risk assessment tools

## Deployment and Scaling
- **Docker Containerization**: Production-ready containerized deployment with horizontal scaling support
- **Database Integration**: PostgreSQL for persistent data storage and bot distribution across instances
- **Configuration Management**: Environment-based configuration with secure API key management

## Development Tools
- **Build System**: Cargo-based Rust build system with extensive dependency management
- **Code Generation**: Procedural macros for compile-time code generation and optimization
- **Testing Framework**: Comprehensive testing infrastructure for strategy validation

# External Dependencies

## Cryptocurrency Exchange APIs
- **Binance API**: Primary exchange integration for both spot and futures trading with real-time market data streaming
- **Coinbase Pro API**: Professional trading platform integration with advanced order types
- **Kraken API**: Secure exchange integration for both spot and derivatives trading

## Database Systems
- **In-Memory Auth (Development)**: For development/demo purposes, the auth service uses in-memory storage that doesn't require external databases
- **PostgreSQL**: Primary database for persistent storage, user management, and bot coordination across distributed instances (optional for production)

## Web Technologies
- **Dioxus Framework**: Rust-based web framework for building reactive user interfaces
- **WebSocket Protocols**: Real-time bidirectional communication for live market data and trading updates
- **HTTP/HTTPS**: REST API communication with exchange endpoints and frontend-backend communication

## Security and Cryptography
- **JWT Libraries**: Token-based authentication and session management
- **AES Encryption**: Military-grade encryption for sensitive data protection
- **Argon2id**: Industry-standard password hashing with salt protection

## Development and Build Tools
- **Cargo**: Rust package manager and build system
- **Docker**: Container platform for deployment and scaling
- **Bootstrap**: CSS framework for responsive web design
- **Font Awesome**: Icon library for user interface enhancements