#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::{
    router, use_navigator, use_route, Link, Outlet, Routable, Router, RouterConfig,
};
#[cfg(feature = "ssg")]
use dioxus_router::components::HistoryProvider;
#[cfg(feature = "ssg")]
use dioxus_history::{History, MemoryHistory};
#[cfg(target_arch = "wasm32")]
use gloo_timers::future::TimeoutFuture;
#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use web_sys::{
    Element as DomElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
};

use crate::{
    branding::Branding,
    components::agent_chat_widget::AgentChatWidget,
    components::cookie_consent::CookieConsentBanner,
    components::mobile_app_prompt::MobileAppPrompt,
    i18n::{
        available_languages, detect_preferred_language, language_from_path, match_supported_language,
        t, Language,
    },
    pages::{
        agent_chat::AgentChatPage,
        bot_wizard::BotWizardPage,
        vault::VaultPage,
        analytics::AnalyticsPage,
        affiliate_earnings::AffiliateEarningsPage,
        reseller_earnings::ResellerEarningsPage,
        fund_manager::FundManagerPage,
        dashboard::DashboardPage,
        solana_dashboard::SolanaDashboardPage,
        evm_dashboard::EvmDashboardPage,
        options_dashboard::OptionsDashboardPage,
        arbitrage::ArbitragePage,
        home::HomePage,
        profile::ProfilePage,
        register::RegisterPage,
        register_success::RegisterSuccessPage,
        reset_password::ResetPasswordPage,
        privacy::PrivacyPage,
        terms::TermsPage,
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // pricing::PricingPage,
        support::SupportPage,
        copyright::CopyrightPage,
        graveyard_test::GraveyardTestPage,
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // crypto_checkout::CryptoCheckoutPage,
        marketplace::MarketplacePage,
        backtest::BacktestPage,
        markets::MarketsPage,
        scanner::ScannerPage,
        automation::AutomationPage,
        portfolio::PortfolioPage,
    },
    pages::login::LoginPage,
};

// Web/desktop-only imports: landing pages, blog, content guides, mobile-app
// download page. Each maps to a Route variant that is also cfg-gated below.
// The shared shell (navbar, account menu) renders icons on every target, so
// this import is deliberately NOT behind the web-only cfg below.
use crate::components::icon::Icon;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::components::{news_nav_item::NewsNavItem, site_banner::SiteBanner};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::pages::{
    affiliate::AffiliatePage,
    blog::{get_blog_posts, BlogPage, BlogPostPage, PostKind},
    business::BusinessPage,
    news::NewsPage,
    business_request::BusinessRequestPage,
    freebies::FreebiesPage,
    tools::{
        chart_reader::ChartReaderToolPage, hub::ToolsHubPage,
        journal_analyzer::JournalAnalyzerToolPage, portfolio_backtest::PortfolioBacktestToolPage,
        risk_card::RiskCardToolPage,
    },
    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // reseller::ResellerPage,
    trading_presets::TradingPresetsPage,
    beginner_guide::BeginnerGuidePage,
    broker_api_guide::BrokerApiGuidePage,
    bot_json_guide::BotJsonGuidePage,
    download::DownloadPage,
    arbitrage_landing::ArbitrageTerminalLandingPage,
    seo_landing::{
        CompareHubPage, ComparisonSeoPage, TradeAssetPage, TradeHubPage, TradeSeoPage,
        TradeVenuePage,
    },
};

// DOWNLOAD-HIDDEN (owner, 2026-11-26; audit AG-051): the Android app is not launched, so the
// "Download app" link is out of the navigation. The /download page itself still exists, but is
// `noindex` and out of the sitemap (`unlaunched_segments` in seo.rs). To bring it back, restore
// the Link below.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn download_nav_link(_language: Language) -> Element {
    // rsx! {
    //     Link {
    //         class: "nav-link",
    //         to: Route::DownloadRoute { lang: language },
    //         { t(language, "nav.download") }
    //     }
    // }
    rsx!()
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn download_nav_link(_language: Language) -> Element {
    rsx!()
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn blog_nav_item(language: Language) -> Element {
    // Two sections: short answers (always) and long-form articles, which only
    // get a nav link once there is one to read.
    let has_long_form = get_blog_posts().iter().any(|post| post.kind() == PostKind::Blog);
    rsx! {
        li { class: "nav-item",
            Link { class: "nav-link", to: Route::AnswersRoute { lang: language }, { t(language, "nav.answers") } }
        }
        if has_long_form {
            li { class: "nav-item",
                Link { class: "nav-link", to: Route::BlogRoute { lang: language }, { t(language, "nav.blog") } }
            }
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn blog_nav_item(_language: Language) -> Element { rsx!() }

// Wraps the component rather than inlining the markup: NewsNavItem owns hooks (fetch + unread
// state), so it needs its own scope instead of registering them on AppShell.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn news_nav_item(language: Language) -> Element {
    rsx! {
        NewsNavItem { lang: language }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn news_nav_item(_language: Language) -> Element { rsx!() }

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn web_only_more_links_a(language: Language) -> Element {
    rsx! {
        Link { class: "nav-link", to: Route::BeginnerGuideRoute { lang: language }, { t(language, "nav.beginner_guide") } }
        // Trading Presets temporarily hidden from the nav (route still exists).
        // Link { class: "nav-link", to: Route::TradingPresetsRoute { lang: language }, { t(language, "nav.trading_presets") } }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn web_only_more_links_a(_language: Language) -> Element { rsx!() }

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn web_only_more_links_b(language: Language) -> Element {
    rsx! {
        Link { class: "nav-link", to: Route::BrokerApiGuideRoute { lang: language }, { t(language, "nav.broker_setup") } }
        Link { class: "nav-link", to: Route::BotJsonGuideRoute { lang: language }, { t(language, "nav.bot_json_guide") } }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn web_only_more_links_b(_language: Language) -> Element { rsx!() }

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn web_only_more_links_c(language: Language) -> Element {
    rsx! {
        Link { class: "nav-link", to: Route::FreebiesRoute { lang: language }, { t(language, "nav.freebies") } }
        Link { class: "nav-link", to: Route::ToolsHubRoute { lang: language }, { t(language, "nav.tools") } }
        Link { class: "nav-link", to: Route::AffiliateRoute { lang: language }, { t(language, "nav.affiliate") } }
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // Link { class: "nav-link", to: Route::ResellerRoute { lang: language }, { t(language, "nav.reseller") } }
        Link { class: "nav-link", to: Route::BusinessRoute { lang: language }, { t(language, "nav.business") } }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn web_only_more_links_c(_language: Language) -> Element { rsx!() }
#[cfg(target_arch = "wasm32")]
use crate::{
    components::auth_panel::logout_and_redirect_home,
    utils::{
        http::{get_cookie, rest_json},
        public_jwt::decode_public_jwt_username,
    },
};

// Global CSS bundled into the binary so it works across desktop, mobile, and wasm builds.
pub const CRITICAL_BOOT_CSS: &str = r#"
:root {
  color-scheme: dark;
}

html,
body {
  min-height: 100%;
  margin: 0;
  background-color: #030712 !important;
}

body {
  color: #edf7f4;
}

#eq-cookie-banner:not(.eq-cookie-ready) {
  display: none !important;
}

/* The SSR root is painted before the WASM client tree mounts, then hidden
   once the client root has children. Suppress animations and transitions
   inside it so the SSR shows the final state without animating — otherwise
   the same animations would replay when the client tree mounts. */
[data-eq-ssr-root],
[data-eq-ssr-root] *,
[data-eq-ssr-root] *::before,
[data-eq-ssr-root] *::after {
  animation: none !important;
  transition: none !important;
}

/* Hard guarantee that the SSR snapshot and the live client tree are never on
   screen at the same time. `bootstrap.js` hides the SSR root as soon as the
   client root has children; this is the CSS backstop for when that script is
   blocked, errors, or runs late. Without it a slow hydration paints the whole
   page twice — including two `position: fixed` navbars stacked on top of each
   other, which reads as the nav text overlapping the logo.

   The `:not([data-eq-boot-failed])` guard matters: a client tree that gains a
   child but then fails to render anything usable would otherwise hide the SSR
   shell and leave a blank page with no way back. bootstrap.js sets that
   attribute on its failure path (and also empties #eq-client-root), so either
   condition alone restores the fallback. The anti-double-paint protection is
   fully retained for the healthy case. */
body:not([data-eq-boot-failed]):has(#eq-client-root > *) [data-eq-ssr-root] {
  display: none !important;
}

/* Critical navbar layout — guarantees the fixed-top horizontal bar paints
   correctly even before bootstrap.css applies, preventing the unstyled
   vertical-list flash on heavy routes (e.g. /arbitrage). Mirrors bootstrap's
   .navbar / .navbar-expand-lg so there is zero visual change once the external
   stylesheets load. Kept in sync with the inline block in frontend/index.html. */
#mainNav {
  position: fixed;
  /* `--eq-banner-h` is injected by the site banner while a strip is on screen.
     This MUST read the variable rather than hardcode 0: an `#id` selector beats
     the `.navbar.fixed-top` rule the banner ships, so a hardcoded `top: 0` here
     pinned the navbar over the strip and the banner was never visible. */
  top: var(--eq-banner-h, 0px);
  right: 0;
  left: 0;
  z-index: 1030;
  display: flex;
  align-items: center;
  padding: 0.5rem 1rem;
}
#mainNav .container {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
  margin: 0 auto;
  /* The brand keeps its intrinsic width; the nav side absorbs the squeeze. Without
     these the two flex children both refuse to shrink (everything inside is
     `white-space: nowrap`) and the nav list runs back over the logo. */
  column-gap: 1rem;
  min-width: 0;
}
#mainNav .navbar-brand {
  flex: 0 0 auto;
}
#mainNav .navbar-collapse {
  min-width: 0;
}
#mainNav .navbar-nav {
  margin: 0;
  padding-left: 0;
  list-style: none;
}
#mainNav .nav-item { list-style: none; }
/* Horizontal nav only above 1200px. Below that a logged-in user's 8+ links plus the
   account menu cannot fit on one row, so they used to overflow and paint ON TOP of the
   account menu. At <1200 the whole thing collapses to the hamburger (clean vertical
   list); at >=1200 the three zones below are bounded so nothing can overlap. */
@media (min-width: 1200px) {
  #mainNav,
  #mainNav .container { flex-wrap: nowrap; }
  #mainNav .navbar-collapse {
    display: flex !important;
    flex-basis: auto;
    flex-grow: 1;
    align-items: center;
    min-width: 0;
  }
  #mainNav .navbar-nav {
    display: flex;
    flex-direction: row;
    align-items: center;
  }
  /* Links are the only zone allowed to shrink/scroll; the More menu and the account
     actions keep their intrinsic width and sit AFTER the links, so an overlong link row
     scrolls within itself instead of spilling over the account menu. */
  #mainNav .nav-primary { flex: 1 1 auto; min-width: 0; overflow-x: auto; }
  #mainNav .nav-secondary,
  #mainNav .nav-actions { flex: 0 0 auto; }
  #mainNav .navbar-toggler { display: none; }
}
@media (max-width: 1199.98px) {
  #mainNav .navbar-collapse:not(.show) { display: none; }
}
"#;
// The large stylesheets (bootstrap, style, responsive, font-awesome, landing) used to be
// embedded here via `include_str!` and inlined into every page through `GlobalStyles`.
// That:
//   - duplicated ~340 KB into every SSG-rendered HTML page,
//   - bloated the WASM bundle by the same ~340 KB,
//   - and forced every client to re-download the bytes on every navigation.
// They're now shipped as plain `.css` files (the source-of-truth in `../css/`) and linked
// from each HTML page via `<link rel="stylesheet" href="/css/X.css?v=…">` in `ssg.rs` and
// `frontend/index.html`. The backend serves them pre-compressed with `Cache-Control:
// immutable` so they're a one-time download per origin per deploy.
pub const MOBILE_FIXES_CSS: &str = r#"
:root {
  --mobile-safe-top: env(safe-area-inset-top, 0px);
  --mobile-safe-right: env(safe-area-inset-right, 0px);
  --mobile-safe-bottom: env(safe-area-inset-bottom, 0px);
  --mobile-safe-left: env(safe-area-inset-left, 0px);
}

html,
body {
  min-height: 100%;
  min-height: 100dvh;
}

body {
  padding-left: var(--mobile-safe-left);
  padding-right: var(--mobile-safe-right);
}

*,
*::before,
*::after {
  box-sizing: border-box;
}

.app-root,
.dashboard-page,
.main-content {
  min-width: 0;
}

.app-root {
  overflow-x: clip;
}

img,
svg,
canvas,
iframe {
  max-width: 100%;
}

#eq-cookie-banner {
  opacity: 0;
  transform: translate3d(0, 1rem, 0);
  transition: opacity 360ms ease, transform 360ms ease;
  will-change: opacity, transform;
}

#eq-cookie-banner.eq-cookie-ready {
  opacity: 1;
  transform: translate3d(0, 0, 0);
  animation: eq-cookie-enter 360ms ease both;
}

@keyframes eq-cookie-enter {
  from {
    opacity: 0;
    transform: translate3d(0, 1rem, 0);
  }
  to {
    opacity: 1;
    transform: translate3d(0, 0, 0);
  }
}

.dashboard-page .main-content {
  padding-bottom: calc(1.5rem + var(--mobile-safe-bottom));
}

@media (max-width: 991px) {
  .navbar {
    padding-top: calc(0.45rem + var(--mobile-safe-top));
    padding-bottom: 0.45rem;
  }

  .navbar-compact .container {
    width: 100%;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding-left: max(0.75rem, var(--mobile-safe-left));
    padding-right: max(0.75rem, var(--mobile-safe-right));
  }

  .navbar-compact .navbar-brand {
    min-width: 0;
    max-width: calc(100% - 3.25rem);
    font-size: 1.05rem;
    gap: 0.35rem;
    letter-spacing: 0;
  }

  .navbar-compact .navbar-brand i {
    font-size: 1rem;
    flex: 0 0 auto;
  }

  .navbar-compact .navbar-brand span {
    margin-left: 0 !important;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .navbar-compact .navbar-toggler {
    width: 2.45rem;
    height: 2.45rem;
    margin-left: auto;
    padding: 0;
    display: inline-grid;
    place-items: center;
    flex: 0 0 auto;
  }

  .navbar-compact .navbar-collapse {
    flex-basis: 100%;
    max-height: calc(100dvh - 4.35rem - var(--mobile-safe-top) - var(--mobile-safe-bottom));
    overflow-y: auto;
    margin-top: 0.45rem;
    padding: 0.55rem;
    gap: 0.5rem;
    border-radius: 10px;
  }

  .navbar-compact .navbar-collapse:not(.show) {
    display: none;
  }

  .navbar-compact .navbar-collapse.show {
    display: flex;
  }

  .navbar-compact .nav-primary,
  .navbar-compact .nav-secondary {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.35rem !important;
  }

  .navbar-compact .nav-secondary {
    grid-template-columns: 1fr;
  }

  .navbar-compact .nav-actions {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.4rem;
    margin-left: 0;
  }

  .navbar-compact .nav-link,
  .navbar-compact .nav-actions .btn {
    min-height: 2.35rem;
    padding: 0.48rem 0.55rem !important;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 0.76rem;
    line-height: 1.15;
    text-align: center;
    white-space: normal;
  }

  .navbar-compact .nav-more-toggle {
    justify-content: center;
  }

  .navbar-compact .nav-more-panel {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.35rem;
    padding: 0.35rem;
  }

  .nav-more-panel {
    min-width: 0;
  }

  .language-switch,
  .language-select {
    width: 100%;
  }

  .language-switch {
    grid-column: 1 / -1;
    min-height: 2.35rem;
    padding: 0.25rem 0.45rem;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
  }

  .language-select {
    min-width: 0;
    padding: 0.32rem 0.45rem;
    font-size: 0.82rem;
  }
}

@media (max-width: 420px) {
  .navbar-compact .navbar-brand {
    font-size: 0.98rem;
  }

  .navbar-compact .nav-link,
  .navbar-compact .nav-actions .btn {
    font-size: 0.72rem;
    padding-left: 0.4rem !important;
    padding-right: 0.4rem !important;
  }
}

@media (max-width: 767px) {
  .dashboard-page .container {
    width: min(100%, 100vw - 1rem - var(--mobile-safe-left) - var(--mobile-safe-right));
    padding-left: 0.5rem;
    padding-right: 0.5rem;
  }

  .dashboard-page .auth-form {
    width: 100%;
    max-width: none;
    margin-left: 0;
    margin-right: 0;
  }
}

@media (max-width: 640px) {
  .dashboard-page .auth-form {
    padding: 1.15rem;
    border-radius: 18px;
  }

  .dashboard-page .auth-form.auth-form-register {
    max-width: 100%;
    margin-left: 0;
    margin-right: 0;
    padding: 1.15rem 0.95rem;
  }

  .dashboard-page .form-input,
  .dashboard-page .btn,
  .dashboard-page select.form-input {
    min-height: 2.75rem;
  }
}
"#;
pub const VAULT_ROUTE_SEGMENT: &str = "vault-9f3c7b";
pub const VAULT_API_PREFIX: &str = "/api/vault-9f3c7b";

#[derive(Clone, Debug, PartialEq)]
struct HeaderUser {
    username: String,
    email: String,
    tier: i32,
    is_admin: bool,
    totp_enabled: bool,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize)]
struct CurrentUserResponse {
    username: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    tier: i32,
    #[serde(default)]
    is_admin: bool,
    #[serde(default)]
    totp_enabled: bool,
}

#[cfg(target_arch = "wasm32")]
impl From<CurrentUserResponse> for HeaderUser {
    fn from(user: CurrentUserResponse) -> Self {
        Self {
            username: user.username,
            email: user.email,
            tier: user.tier,
            is_admin: user.is_admin,
            totp_enabled: user.totp_enabled,
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn bootstrap_header_user() -> Option<HeaderUser> {
    let window = web_sys::window()?;
    let bootstrap = js_sys::Reflect::get(&window, &JsValue::from_str("__eqBootstrapUser")).ok()?;
    if !bootstrap.is_null() && !bootstrap.is_undefined() {
        let json = js_sys::JSON::stringify(&bootstrap).ok()?.as_string()?;
        if let Ok(user) = serde_json::from_str::<CurrentUserResponse>(&json) {
            if !user.username.trim().is_empty() {
                return Some(user.into());
            }
        }
    }

    let token = get_cookie("access_token_public")?;
    let username = decode_public_jwt_username(&token)?;
    Some(HeaderUser {
        username,
        email: String::new(),
        tier: 0,
        is_admin: false,
        totp_enabled: true,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn bootstrap_header_user() -> Option<HeaderUser> {
    None
}

#[derive(Clone, Routable, PartialEq, Debug)]
pub enum Route {
    #[layout(AppShell)]
    #[route("/")]
    RootRedirect {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/blog")]
    BlogAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/blog/:slug")]
    BlogPostAuto { slug: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/answers")]
    AnswersAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/answers/:slug")]
    AnswerPostAuto { slug: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/news")]
    NewsAuto {},

    #[route("/dashboard")]
    DashboardAuto {},

    #[route("/funds")]
    FundsManagerAuto {},

    #[route("/solana")]
    SolanaDashboardAuto {},

    #[route("/evm")]
    EvmDashboardAuto {},

    #[route("/options")]
    OptionsDashboardAuto {},

    #[route("/arbitrage")]
    ArbitrageAuto {},

    #[route("/analytics")]
    AnalyticsAuto {},

    #[route("/agent")]
    AgentAuto {},
    #[route("/bots/new")]
    BotWizardAuto {},

    #[route("/vault-9f3c7b")]
    VaultAuto {},

    #[route("/register")]
    RegisterAuto {},

    #[route("/register/success")]
    RegisterSuccessAuto {},

    #[route("/login")]
    LoginAuto {},

    #[route("/reset-password")]
    ResetPasswordAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/freebies")]
    FreebiesAuto {},

    // The free online tools. Each has its own path because each answers a
    // different search; `/tools` alone would rank for none of them.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/tools")]
    ToolsHubAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/tools/position-size")]
    RiskCardToolAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/tools/trade-journal")]
    JournalAnalyzerToolAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/tools/portfolio-backtest")]
    PortfolioBacktestToolAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/tools/chart-reader")]
    ChartReaderToolAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/affiliate")]
    AffiliateAuto {},

    #[route("/affiliate/earnings")]
    AffiliateEarningsAuto {},

    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // #[cfg(not(any(target_os = "android", target_os = "ios")))]
    // #[route("/reseller")]
    // ResellerAuto {},

    #[route("/reseller/earnings")]
    ResellerEarningsAuto {},

    #[route("/profile")]
    ProfileAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/business")]
    BusinessAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/business/request")]
    BusinessRequestAuto {},

    #[route("/privacy")]
    PrivacyAuto {},

    #[route("/terms")]
    TermsAuto {},

    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // #[route("/pricing")]
    // PricingAuto {},

    #[route("/support")]
    SupportAuto {},

    #[route("/marketplace")]
    MarketplaceAuto {},

    #[route("/backtest")]
    BacktestAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/trading-presets")]
    TradingPresetsAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/copy-trading")]
    CopyTradingAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/beginner-guide")]
    BeginnerGuideAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/broker-api-guide")]
    BrokerApiGuideAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/bot-json-guide")]
    BotJsonGuideAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/download")]
    DownloadAuto {},

    #[route("/:lang/analytics")]
    AnalyticsRoute { lang: Language },

    #[route("/:lang/agent")]
    AgentRoute { lang: Language },
    #[route("/:lang/bots/new")]
    BotWizardRoute { lang: Language },

    #[route("/:lang/dashboard")]
    DashboardRoute { lang: Language },

    #[route("/:lang/funds")]
    FundsManagerRoute { lang: Language },

    #[route("/:lang/solana")]
    SolanaDashboardRoute { lang: Language },

    #[route("/:lang/evm")]
    EvmDashboardRoute { lang: Language },

    #[route("/:lang/options")]
    OptionsDashboardRoute { lang: Language },

    #[route("/:lang/arbitrage")]
    ArbitrageRoute { lang: Language },

    #[route("/:lang/vault-9f3c7b")]
    VaultRoute { lang: Language },

    #[route("/:lang/register")]
    RegisterRoute { lang: Language },

    #[route("/:lang/register/success")]
    RegisterSuccessRoute { lang: Language },

    #[route("/:lang/login")]
    LoginRoute { lang: Language },

    #[route("/:lang/reset-password")]
    ResetPasswordRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/freebies")]
    FreebiesRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/tools")]
    ToolsHubRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/tools/position-size")]
    RiskCardToolRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/tools/trade-journal")]
    JournalAnalyzerToolRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/tools/portfolio-backtest")]
    PortfolioBacktestToolRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/tools/chart-reader")]
    ChartReaderToolRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/affiliate")]
    AffiliateRoute { lang: Language },

    #[route("/:lang/affiliate/earnings")]
    AffiliateEarningsRoute { lang: Language },

    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // #[cfg(not(any(target_os = "android", target_os = "ios")))]
    // #[route("/:lang/reseller")]
    // ResellerRoute { lang: Language },

    #[route("/:lang/reseller/earnings")]
    ResellerEarningsRoute { lang: Language },

    #[route("/:lang/profile")]
    ProfileRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/business")]
    BusinessRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/business/request")]
    BusinessRequestRoute { lang: Language },

    #[route("/:lang/privacy")]
    PrivacyRoute { lang: Language },

    #[route("/:lang/terms")]
    TermsRoute { lang: Language },

    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // #[route("/:lang/pricing")]
    // PricingRoute { lang: Language },

    #[route("/:lang/support")]
    SupportRoute { lang: Language },

    #[route("/:lang/copyright")]
    CopyrightRoute { lang: Language },

    #[route("/:lang/graveyard-test")]
    GraveyardTestRoute { lang: Language },

    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // #[route("/:lang/payment/crypto/:invoice_id")]
    // CryptoCheckoutRoute { lang: Language, invoice_id: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/blog")]
    BlogRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/blog/:slug")]
    BlogPostRoute { lang: Language, slug: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/answers")]
    AnswersRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/answers/:slug")]
    AnswerPostRoute { lang: Language, slug: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/news")]
    NewsRoute { lang: Language },

    #[route("/:lang/marketplace")]
    MarketplaceRoute { lang: Language },

    #[route("/:lang/backtest")]
    BacktestRoute { lang: Language },

    #[route("/:lang/scanner")]
    ScannerRoute { lang: Language },

    #[route("/:lang/markets")]
    MarketsRoute { lang: Language },

    #[route("/:lang/automation")]
    AutomationRoute { lang: Language },

    // `?view=holdings|connections|defi|rebalance` deep-links a tab. Declared on the
    // route so the router keeps it instead of canonicalising it away.
    #[route("/:lang/portfolio?:view")]
    PortfolioRoute { lang: Language, view: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/trading-presets")]
    TradingPresetsRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/copy-trading")]
    CopyTradingRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/beginner-guide")]
    BeginnerGuideRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/broker-api-guide")]
    BrokerApiGuideRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/bot-json-guide")]
    BotJsonGuideRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/download")]
    DownloadRoute { lang: Language },

    // Programmatic landing pages. Ordered most-specific-first within each
    // family; segment counts differ, so `/trade`, `/trade/:asset` and
    // `/trade/:asset/:exchange` cannot shadow one another.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/trade")]
    TradeHubRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/trade/:asset")]
    TradeAssetRoute { lang: Language, asset: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/trade/:asset/:exchange")]
    TradeSeoRoute { lang: Language, asset: String, exchange: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/trade-on/:exchange")]
    TradeVenueRoute { lang: Language, exchange: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/compare")]
    CompareHubRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/arbitrage-terminal")]
    ArbitrageTerminalLandingRoute { lang: Language },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/:lang/compare/:competitor")]
    ComparisonSeoRoute { lang: Language, competitor: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/trade")]
    TradeHubAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/trade/:asset")]
    TradeAssetAuto { asset: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/trade/:asset/:exchange")]
    TradeSeoAuto { asset: String, exchange: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/trade-on/:exchange")]
    TradeVenueAuto { exchange: String },

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/compare")]
    CompareHubAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/arbitrage-terminal")]
    ArbitrageTerminalLandingAuto {},

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[route("/compare/:competitor")]
    ComparisonSeoAuto { competitor: String },

    #[route("/:lang")]
    HomeRoute { lang: Language },

    #[route("/:.._rest")]
    NotFoundPage { _rest: Vec<String> },
}

#[component]
pub fn App() -> Element {
    rsx! {
        GlobalStyles {}
        Router::<Route> {
            config: move |_| RouterConfig::default()
        }
    }
}

#[cfg(feature = "ssg")]
#[component]
pub fn AppWithHistory(path: String) -> Element {
    use std::rc::Rc;

    let history = use_signal({
        let path = path.clone();
        move || Rc::new(MemoryHistory::with_initial_path(path)) as Rc<dyn History>
    });

    rsx! {
        GlobalStyles {}
        HistoryProvider {
            history: move |_| history.read().clone(),
            Router::<Route> {}
        }
    }
}

#[component]
fn AnalyticsRoute(lang: Language) -> Element {
    rsx!( AnalyticsPage { lang } )
}

#[component]
fn AgentRoute(lang: Language) -> Element {
    rsx!( AgentChatPage { lang } )
}

#[component]
fn DashboardRoute(lang: Language) -> Element {
    rsx!( DashboardPage { lang } )
}

#[component]
fn FundsManagerAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::FundsManagerRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[component]
fn FundsManagerRoute(lang: Language) -> Element {
    rsx!( FundManagerPage { lang } )
}

#[component]
fn SolanaDashboardRoute(lang: Language) -> Element {
    rsx!( SolanaDashboardPage { lang } )
}

#[component]
fn EvmDashboardRoute(lang: Language) -> Element {
    rsx!( EvmDashboardPage { lang } )
}

#[component]
fn OptionsDashboardRoute(lang: Language) -> Element {
    rsx!( OptionsDashboardPage { lang } )
}

/// Whether the arbitrage module is exposed in the client UI.
///
/// Enabled with the arbitrage terminal (2026-10). The real enforcement is the
/// backend `ARBITRAGE_MODULE_LOCKED` env gate on the `/api/arbitrage/*` proxy;
/// this only shows the nav entry. It was previously kept off for contractual
/// reasons (arbitrage not yet offered to clients): set it back to `false`, and
/// lock the backend env, if that still applies.
pub(crate) const ARBITRAGE_UI_ENABLED: bool = true;

#[component]
fn ArbitrageRoute(lang: Language) -> Element {
    rsx!( ArbitragePage { lang } )
}

#[component]
fn VaultRoute(lang: Language) -> Element {
    rsx!( VaultPage { lang } )
}

#[component]
fn RegisterRoute(lang: Language) -> Element {
    rsx!( RegisterPage { lang } )
}

#[component]
fn RegisterSuccessRoute(lang: Language) -> Element {
    rsx!( RegisterSuccessPage { lang } )
}

#[component]
fn LoginRoute(lang: Language) -> Element {
    rsx!( LoginPage { lang } )
}

#[component]
fn ResetPasswordRoute(lang: Language) -> Element {
    rsx!( ResetPasswordPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn FreebiesRoute(lang: Language) -> Element {
    rsx!( FreebiesPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn AffiliateRoute(lang: Language) -> Element {
    rsx!( AffiliatePage { lang } )
}

#[component]
fn AffiliateEarningsRoute(lang: Language) -> Element {
    rsx!( AffiliateEarningsPage { lang } )
}

// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// #[cfg(not(any(target_os = "android", target_os = "ios")))]
// #[component]
// fn ResellerRoute(lang: Language) -> Element {
    // rsx!( ResellerPage { lang } )
// }

#[component]
fn ResellerEarningsRoute(lang: Language) -> Element {
    rsx!( ResellerEarningsPage { lang } )
}

#[component]
fn ProfileRoute(lang: Language) -> Element {
    rsx!( ProfilePage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BusinessRoute(lang: Language) -> Element {
    rsx!( BusinessPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BusinessRequestRoute(lang: Language) -> Element {
    rsx!( BusinessRequestPage { lang } )
}

#[component]
fn PrivacyRoute(lang: Language) -> Element {
    rsx!( PrivacyPage { lang } )
}

#[component]
fn TermsRoute(lang: Language) -> Element {
    rsx!( TermsPage { lang } )
}

// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// #[component]
// fn PricingRoute(lang: Language) -> Element {
    // rsx!( PricingPage { lang } )
// }

#[component]
fn SupportRoute(lang: Language) -> Element {
    rsx!( SupportPage { lang } )
}

#[component]
fn CopyrightRoute(lang: Language) -> Element {
    rsx!( CopyrightPage { lang } )
}

#[component]
fn GraveyardTestRoute(lang: Language) -> Element {
    rsx!( GraveyardTestPage { lang } )
}

// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// #[component]
// fn CryptoCheckoutRoute(lang: Language, invoice_id: String) -> Element {
    // rsx!( CryptoCheckoutPage { lang, invoice_id } )
// }

#[component]
fn MarketplaceRoute(lang: Language) -> Element {
    rsx!( MarketplacePage { lang } )
}

#[component]
fn BacktestRoute(lang: Language) -> Element {
    rsx!( BacktestPage { lang } )
}

#[component]
fn ScannerRoute(lang: Language) -> Element {
    rsx!( ScannerPage { lang } )
}

#[component]
fn MarketsRoute(lang: Language) -> Element {
    rsx!( MarketsPage { lang } )
}

#[component]
fn AutomationRoute(lang: Language) -> Element {
    rsx!( AutomationPage { lang } )
}

#[component]
fn PortfolioRoute(lang: Language, view: String) -> Element {
    rsx!( PortfolioPage { lang, view } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradingPresetsRoute(lang: Language) -> Element {
    rsx!( TradingPresetsPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn CopyTradingRoute(lang: Language) -> Element {
    // Copy-trading surface removed for compliance positioning (software-tool, not a
    // copy-trading service). The page code is retained but no longer reachable —
    // redirect to the compliant Trading Presets page.
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::TradingPresetsRoute { lang });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BeginnerGuideRoute(lang: Language) -> Element {
    rsx!( BeginnerGuidePage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BrokerApiGuideRoute(lang: Language) -> Element {
    rsx!( BrokerApiGuidePage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BotJsonGuideRoute(lang: Language) -> Element {
    rsx!( BotJsonGuidePage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn DownloadRoute(lang: Language) -> Element {
    rsx!( DownloadPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradeHubRoute(lang: Language) -> Element {
    rsx!( TradeHubPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradeAssetRoute(lang: Language, asset: String) -> Element {
    rsx!( TradeAssetPage { lang, asset } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradeSeoRoute(lang: Language, asset: String, exchange: String) -> Element {
    rsx!( TradeSeoPage { lang, asset, exchange } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradeVenueRoute(lang: Language, exchange: String) -> Element {
    rsx!( TradeVenuePage { lang, exchange } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn CompareHubRoute(lang: Language) -> Element {
    rsx!( CompareHubPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn ComparisonSeoRoute(lang: Language, competitor: String) -> Element {
    rsx!( ComparisonSeoPage { lang, competitor } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradeHubAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::TradeHubRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradeAssetAuto(asset: String) -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::TradeAssetRoute { lang: preferred, asset: asset.clone() });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradeSeoAuto(asset: String, exchange: String) -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::TradeSeoRoute { lang: preferred, asset: asset.clone(), exchange: exchange.clone() });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradeVenueAuto(exchange: String) -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::TradeVenueRoute { lang: preferred, exchange: exchange.clone() });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn CompareHubAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::CompareHubRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn ComparisonSeoAuto(competitor: String) -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::ComparisonSeoRoute { lang: preferred, competitor: competitor.clone() });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BlogRoute(lang: Language) -> Element {
    rsx!( BlogPage { lang, kind: PostKind::Blog } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BlogPostRoute(lang: Language, slug: String) -> Element {
    rsx!( BlogPostPage { lang, kind: PostKind::Blog, slug } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn AnswersRoute(lang: Language) -> Element {
    rsx!( BlogPage { lang, kind: PostKind::Answers } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn AnswerPostRoute(lang: Language, slug: String) -> Element {
    rsx!( BlogPostPage { lang, kind: PostKind::Answers, slug } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn NewsRoute(lang: Language) -> Element {
    rsx!( NewsPage { lang } )
}

#[component]
fn HomeRoute(lang: Language) -> Element {
    rsx!( HomePage { lang } )
}

#[component]
fn AppShell() -> Element {
    let route: Route = use_route();
    let router_ctx = router();
    let route_language = current_language(&route);
    let language_ctx = use_signal(|| route_language);
    use_context_provider(|| language_ctx.clone());

    // White-label branding signal. Defaults to empty (no override);
    // populated by a one-shot fetch when the active tenant is known.
    let branding_ctx = use_signal(Branding::default);
    use_context_provider(|| branding_ctx.clone());
    #[cfg(target_arch = "wasm32")]
    {
        let mut branding_ctx = branding_ctx.clone();
        use_effect(move || {
            if let Some(org_id) = crate::branding::active_tenant_org_id() {
                spawn_local(async move {
                    match crate::branding::fetch_branding(&org_id).await {
                        Ok(branding) => branding_ctx.set(branding),
                        Err(err) => {
                            // Unknown tenant or backend offline — log
                            // once and fall back to platform defaults.
                            web_sys::console::warn_1(&JsValue::from_str(&format!(
                                "branding fetch failed for tenant {org_id}: {err}"
                            )));
                        }
                    }
                });
            }
        });
    }
    // pt-br / es translation tables are fetched lazily (only en-us ships in the wasm). On an
    // in-app language switch (SPA nav to a different /{lang}/ route) the new table may not be
    // loaded yet — fetch it, then bump a tick this component reads so the localized tree
    // re-renders once it is ready. First-load languages are loaded before launch (see lib.rs),
    // so this only covers switches after first paint.
    #[cfg(target_arch = "wasm32")]
    {
        let mut i18n_tick = use_signal(|| 0u32);
        let _ = i18n_tick.read(); // subscribe AppShell so a completed load forces a re-render
        use_effect(move || {
            let lang = route_language;
            if lang != Language::EnUs && !crate::i18n::is_language_loaded(lang) {
                spawn_local(async move {
                    crate::load_language_if_needed(lang).await;
                    i18n_tick.set(i18n_tick() + 1);
                });
            }
        });
    }
    {
        let mut language_ctx = language_ctx.clone();
        use_effect(move || {
            if *language_ctx.read() != route_language {
                language_ctx.set(route_language);
            }
        });
    }
    let language = route_language;
    let lang_path = language.as_path().to_string();
    let on_home = matches!(route, Route::HomeRoute { .. });
    let mut nav_open = use_signal(|| false);
    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
    let mut header_user = use_signal(bootstrap_header_user);
    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
    let mut logout_pending = use_signal(|| false);
    let navigator = use_navigator();
    let route_for_lang_switch = route.clone();

    {
        let route = route.clone();
        use_effect(move || {
            let full = router_ctx.full_route_string();
            let prefix = router_ctx.prefix();
            debug_log(format!(
                "[router] matched route: {:?} | full_path: {} | prefix: {:?}",
                route, full, prefix
            ));
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let mut prev_route_signal = use_signal(String::new);
        let current_route_str = route.to_string();
        let prev_value = prev_route_signal.peek().clone();
        let first_mount = prev_value.is_empty();
        let route_changed = !first_mount && prev_value != current_route_str;
        if first_mount || prev_value != current_route_str {
            prev_route_signal.set(current_route_str);
        }

        if first_mount {
            use_effect(move || {
                init_scroll_reveal();
                // Tell the backend a real browser reached this page, when the
                // visitor arrived through a tracked marketing link. Runs once
                // per mount and is a no-op for ordinary traffic; the admin
                // dashboard needs it to separate people who actually saw the
                // landing page from redirects served to bots.
                crate::utils::campaign::report_landing();
            });
        }
        if route_changed {
            spawn_local(async move {
                TimeoutFuture::new(0).await;
                if let Some(window) = web_sys::window() {
                    let _ = window.scroll_to_with_x_and_y(0.0, 0.0);
                }
                reveal_all_now();
            });
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![header_user];
            move || {
                refresh_header_user(header_user);
                let Some(window) = web_sys::window() else {
                    return;
                };
                let auth_listener = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new({
                    to_owned![header_user];
                    move |_| {
                        refresh_header_user(header_user);
                    }
                }));
                let _ = window.add_event_listener_with_callback(
                    "eq-auth-changed",
                    auth_listener.as_ref().unchecked_ref(),
                );
                auth_listener.forget();
            }
        });
    }

    let handle_header_logout = {
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                if *logout_pending.read() {
                    return;
                }
                logout_pending.set(true);
                header_user.set(None);
                spawn_local(async move {
                    logout_and_redirect_home(language).await;
                });
            }
        }
    };

    // Read branding to compute the nav-brand override + the global
    // CSS variable patch. The signal is read inside rsx! so the nav
    // re-renders when the fetch resolves.
    let branding_snapshot = branding_ctx.read().clone();
    let brand_name_override = branding_snapshot.brand_name.clone();
    let brand_logo_override = branding_snapshot.logo_url.clone();
    let branding_css = branding_snapshot.css_override();

    rsx! {
        div { class: "app-root",
            // Keyboard skip link. Must be the first focusable node in the tree —
            // every route renders 8-15 nav links plus the account menu ahead of
            // the routed content, so without this a keyboard or switch user
            // re-traverses the whole header on every single navigation.
            // Visually off-screen until focused; styled in css/eq-system.css § 4.
            a {
                class: "eq-skip-link",
                href: "#eq-main",
                { t(language, "a11y.skip_to_content") }
            }
            // White-label CSS variable patch. Rendered only when a
            // branded tenant is active so unbranded pages cost zero
            // extra bytes.
            if let Some(css) = branding_css.as_ref() {
                style { dangerous_inner_html: "{css}" }
            }
            nav {
                class: "navbar navbar-expand-xl fixed-top navbar-compact",
                id: "mainNav",
                // A page can carry several `nav` landmarks; an unlabelled one is
                // announced only as "navigation", so a screen-reader user cannot
                // tell the primary header from a footer or in-page nav.
                "aria-label": t(language, "nav.primary_label"),
                div { class: "container",
                    Link { class: "navbar-brand", to: Route::HomeRoute { lang: language },
                        // `flex: 0 0 auto` so the mark keeps its aspect ratio when the brand
                        // is squeezed; spacing comes from `.navbar-brand`'s `gap`, so the
                        // label carries no margin of its own (it used to add a second 0.5rem
                        // on top of the gap).
                        if let Some(logo) = brand_logo_override.as_ref() {
                            img {
                                src: "{logo}",
                                alt: brand_name_override.clone().unwrap_or_else(|| t(language, "brand.name").to_string()),
                                style: "height: 1.5rem; width: auto; flex: 0 0 auto; display: inline-block; vertical-align: middle;",
                            }
                        } else {
                            img {
                                src: "/images/AgonTradeLogoV3(nobg).svg",
                                alt: t(language, "brand.name"),
                                style: "height: 1.5rem; width: auto; flex: 0 0 auto; display: inline-block; vertical-align: middle;",
                            }
                        }
                        span {
                            { brand_name_override.unwrap_or_else(|| t(language, "brand.name").to_string()) }
                        }
                    }
                    button {
                        class: "navbar-toggler",
                        onclick: move |_| {
                            let open = *nav_open.read();
                            nav_open.set(!open);
                        },
                        Icon { name: "menu", size: 22 }
                    }
                    div { class: format!("collapse navbar-collapse {}", if *nav_open.read() { "show" } else { "" }), id: "navbarNav",
                        ul { class: "navbar-nav nav-primary",
                            if on_home {
                                li { class: "nav-item",
                                    a {
                                        class: "nav-link",
                                        href: format!("/{}/#ai", lang_path),
                                        onclick: move |evt| {
                                            // On the home page this is an in-place scroll. On every
                                            // other route, keep the real href intact so the browser
                                            // can load the home page and then resolve the anchor.
                                            // Previously we prevented that default unconditionally,
                                            // making this button appear to do nothing outside home.
                                            if on_home {
                                                evt.prevent_default();
                                                scroll_to_anchor("ai");
                                            }
                                        },
                                        { t(language, "home.nav.ai") }
                                    }
                                }
                                // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                // li { class: "nav-item",
                                    // a {
                                        // class: "nav-link",
                                        // href: format!("/{}/#pricing", lang_path),
                                        // onclick: move |evt| {
                                            // // See the Features link above: do not cancel navigation
                                            // // when the target section is on a different route.
                                            // if on_home {
                                                // evt.prevent_default();
                                                // scroll_to_anchor("pricing");
                                            // }
                                        // },
                                        // { t(language, "home.nav.pricing") }
                                    // }
                                // }
                            } else {
                                li { class: "nav-item", Link { class: "nav-link", to: Route::HomeRoute { lang: language }, { t(language, "nav.home") } } }
                            }
                            { blog_nav_item(language) }
                            { news_nav_item(language) }
                            // Options nav entry hidden for now (route and page still live);
                            // Arbitrage takes its slot so it sits early in the scrollable
                            // primary nav instead of being clipped off the end.
                            li { class: "nav-item",
                                if ARBITRAGE_UI_ENABLED && header_user.read().is_some() {
                                    Link { class: "nav-link", to: Route::ArbitrageRoute { lang: language }, { t(language, "nav.arbitrage") } }
                                }
                            }
                            // Market scanner + automation hub — shown to any
                            // logged-in user; the pages themselves render locked
                            // states for features above the user's plan.
                            li { class: "nav-item",
                                if header_user.read().is_some() {
                                    Link { class: "nav-link", to: Route::ScannerRoute { lang: language }, "Scanner" }
                                }
                            }
                            // The market-analytics surface: heatmaps, funding,
                            // open interest, order flow, liquidation maps, the
                            // chart reader, news tone. Sits beside Scanner
                            // because it answers the same kind of question.
                            li { class: "nav-item",
                                if header_user.read().is_some() {
                                    Link { class: "nav-link", to: Route::MarketsRoute { lang: language }, "Markets" }
                                }
                            }
                            li { class: "nav-item",
                                if header_user.read().is_some() {
                                    Link { class: "nav-link", to: Route::AutomationRoute { lang: language }, "Automation" }
                                }
                            }
                            li { class: "nav-item",
                                // Fund (asset-manager) dashboard. Shown only to Fund (5) and
                                // Enterprise (6+) tiers — mirrors the backend require_fund_tier
                                // gate and the page-level gate in FundManagerPage.
                                if header_user.read().as_ref().is_some_and(|u| u.tier >= 5) {
                                    Link { class: "nav-link", to: Route::FundsManagerRoute { lang: language }, "Funds" }
                                }
                            }
                        }
                        ul { class: "navbar-nav nav-secondary",
                            // Keep the dashboard entry out of `nav-primary`: that is deliberately
                            // the horizontally-scrollable overflow region on tight desktop widths.
                            // A primary item could therefore be clipped halfway (or entirely) while
                            // the rest of the header stayed visible.
                            // Portfolio sits here, not in `nav-primary`, for the same reason:
                            // it is a daily destination and must never scroll out of view.
                            if header_user.read().is_some() {
                                li { class: "nav-item nav-panel-item",
                                    Link { class: "nav-link", to: Route::PortfolioRoute { lang: language, view: String::new() }, { t(language, "nav.portfolio") } }
                                }
                            }
                            li { class: "nav-item nav-panel-item",
                                if header_user.read().is_some() {
                                    Link { class: "nav-link", to: Route::DashboardRoute { lang: language }, { t(language, "dashboard.title") } }
                                } else {
                                    Link { class: "nav-link", to: Route::LoginRoute { lang: language }, { t(language, "dashboard.title") } }
                                }
                            }
                            li { class: "nav-item nav-more",
                                details { class: "nav-more-menu",
                                    summary { class: "nav-link nav-more-toggle", { t(language, "nav.more") } }
                                    div { class: "nav-more-panel",
                                        { web_only_more_links_a(language) }
                                        Link { class: "nav-link", to: Route::BacktestRoute { lang: language }, { t(language, "nav.backtest") } }
                                        { web_only_more_links_b(language) }
                                        { download_nav_link(language) }
                                        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                        // Link { class: "nav-link", to: Route::PricingRoute { lang: language }, { t(language, "nav.pricing") } }
                                        Link { class: "nav-link", to: Route::RegisterRoute { lang: language }, { t(language, "nav.register") } }
                                        { web_only_more_links_c(language) }
                                        Link { class: "nav-link", to: Route::SupportRoute { lang: language }, { t(language, "nav.support") } }
                                        Link { class: "nav-link", to: Route::ProfileRoute { lang: language }, { t(language, "nav.profile") } }
                                    }
                                }
                            }
                        }
                        div { class: "nav-actions",
                            if header_user.read().is_some() {
                                Link {
                                    class: "btn btn-primary-custom nav-cta nav-create-bot",
                                    to: Route::BotWizardRoute { lang: language },
                                    "aria-label": t(language, "nav.create_bot"),
                                    "+ "
                                    { t(language, "nav.create_bot") }
                                }
                                crate::components::notification_bell::NotificationBell { lang: language }
                            }
                            if let Some(user) = header_user.read().clone() {
                                HeaderAccountMenu {
                                    lang: language,
                                    user,
                                    logout_pending: *logout_pending.read(),
                                    on_logout: handle_header_logout,
                                }
                            } else {
                                Link { class: "btn btn-outline-custom", to: Route::LoginRoute { lang: language }, { t(language, "nav.login") } }
                                Link { class: "btn btn-primary-custom nav-cta", to: Route::RegisterRoute { lang: language }, { t(language, "home.cta.start") } }
                            }
                            div { class: "language-switch",
                                Icon { name: "globe", size: 16 }
                                label { class: "sr-only", r#for: "language-select", { t(language, "nav.language") } }
                                select {
                                    class: "language-select",
                                    id: "language-select",
                                    key: "{language.as_path()}",
                                    value: language.as_path(),
                                    onchange: {
                                        let route_for_lang_switch = route_for_lang_switch.clone();
                                        move |evt| {
                                            let value = evt.value().clone();
                                            let next_lang = language_from_path(&value);
                                            let target = route_for_language(&route_for_lang_switch, next_lang);
                                            let target_path = target.to_string();
                                            #[cfg(target_arch = "wasm32")]
                                            let scroll_y = web_sys::window()
                                                .and_then(|w| w.scroll_y().ok())
                                                .unwrap_or(0.0);
                                            navigator.replace(target);
                                            #[cfg(target_arch = "wasm32")]
                                            if let Some(window) = web_sys::window() {
                                                spawn_local(async move {
                                                    TimeoutFuture::new(0).await;
                                                    window.scroll_to_with_x_and_y(0.0, scroll_y);
                                                });
                                            }
                                            debug_log(format!("[lang] change -> {}", target_path));
                                        }
                                    },
                                    for lang in available_languages().iter() {
                                        option {
                                            value: lang.as_path(),
                                            selected: *lang == language,
                                            { lang.label() }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(user) = header_user.read().clone() {
                if user.is_admin && !user.totp_enabled {
                    div {
                        class: "alert alert-warning",
                        style: "margin: 5rem 1rem 0; border-radius: 12px; display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; padding: 0.9rem 1.1rem; background: linear-gradient(135deg, rgba(241,178,80,0.12), rgba(58,38,8,0.5)); border: 1px solid rgba(241,178,80,0.4); color: #f6d79a;",
                        Icon { name: "shield-check", size: 20 }
                        span { style: "flex: 1 1 240px;",
                            { t(language, "admin.mfa.warning") }
                        }
                        Link {
                            class: "btn btn-primary-custom btn-sm",
                            to: Route::ProfileRoute { lang: language },
                            { t(language, "admin.mfa.cta") }
                        }
                    }
                }
            }
            // SuspenseBoundary gives lazy-loaded route chunks (when built with the `wasm-split`
            // feature under `dx`) a loading fallback while their wasm downloads. With wasm-split
            // off (the wasm-pack build) nothing suspends, so this renders the Outlet directly.
            // The routed content is the page's `main` landmark and the skip
            // link's target. `tabindex: -1` makes it programmatically focusable
            // so the skip actually moves focus rather than only scrolling —
            // without it the browser jumps the viewport but leaves the caret
            // back in the header, and the next Tab returns there.
            main { id: "eq-main", tabindex: "-1",
                SuspenseBoundary {
                    fallback: |_| rsx! {
                        div {
                            class: "eq-route-loading",
                            // `role`/`aria-live` so a screen reader announces the
                            // route chunk loading instead of reading silence.
                            role: "status",
                            "aria-live": "polite",
                            style: "display:flex;align-items:center;justify-content:center;min-height:50vh;color:#8fd8ff;font-size:0.95rem;letter-spacing:0.02em;",
                            "Loading\u{2026}"
                        }
                    },
                    Outlet::<Route> {}
                }
            }
            MobileAppPrompt { lang: language }
            CookieConsentBanner { lang: language }
            AgentChatWidget { lang: language }
            { site_banner_slot(language, &route) }
        }
    }
}

#[derive(Props, Clone, PartialEq)]
struct HeaderAccountMenuProps {
    lang: Language,
    user: HeaderUser,
    logout_pending: bool,
    on_logout: EventHandler<MouseEvent>,
}

#[component]
fn HeaderAccountMenu(props: HeaderAccountMenuProps) -> Element {
    let language = props.lang;
    let username = props.user.username.clone();
    let email = props.user.email.clone();
    let tier = tier_label(props.user.tier, language);
    let initials = account_initials(&username, &email);
    let subtitle = if email.trim().is_empty() {
        tier.to_string()
    } else {
        email.clone()
    };
    let settings_label = t(language, "nav.settings");
    // The wallet the user trades from, shown so they can see which one is
    // connected without opening the dashboard.
    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
    let mut wallet_address = use_signal(|| Option::<String>::None);
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        spawn_local(async move {
            if let Ok(value) =
                crate::utils::http::rest_json::<serde_json::Value>("GET", "/api/wallet/me", None).await
            {
                if value.get("linked").and_then(|v| v.as_bool()).unwrap_or(false) {
                    wallet_address.set(
                        value
                            .get("wallet_address")
                            .and_then(|v| v.as_str())
                            .map(str::to_string),
                    );
                }
            }
        });
    });
    let logout_label = if props.logout_pending {
        t(language, "nav.logout_pending")
    } else {
        t(language, "nav.logout")
    };

    rsx! {
        details { class: "nav-account-menu", style: "position: relative;",
            summary {
                class: "btn btn-outline-custom nav-account-summary",
                style: "display: inline-flex; align-items: center; gap: 0.55rem; min-height: 2.65rem; max-width: 17rem; padding: 0.45rem 0.7rem; list-style: none;",
                span {
                    style: "display: inline-flex; align-items: center; justify-content: center; width: 1.8rem; height: 1.8rem; border-radius: 999px; background: rgba(0, 178, 252, 0.126); color: var(--accent-brand); font-weight: 800; font-size: 0.74rem; flex: 0 0 auto;",
                    "{initials}"
                }
                span { style: "display: flex; flex-direction: column; min-width: 0; text-align: left;",
                    span { style: "overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-light); font-weight: 700; line-height: 1.1;", "{username}" }
                    span { style: "overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-muted); font-size: 0.72rem; line-height: 1.2;", "{tier}" }
                }
                Icon { name: "settings", size: 15 }
            }
            div {
                class: "nav-account-panel",
                style: "position: absolute; right: 0; top: calc(100% + 0.55rem); z-index: 1100; width: min(19rem, calc(100vw - 1.5rem)); padding: 0.85rem; border: 1px solid var(--glass-border); border-radius: 8px; background: rgba(8, 17, 27, 0.98); box-shadow: 0 18px 42px rgba(0,0,0,0.28); display: grid; gap: 0.65rem;",
                div { style: "display: flex; align-items: center; gap: 0.7rem; min-width: 0; padding-bottom: 0.65rem; border-bottom: 1px solid rgba(255,255,255,0.08);",
                    span {
                        style: "display: inline-flex; align-items: center; justify-content: center; width: 2.35rem; height: 2.35rem; border-radius: 999px; background: rgba(0, 178, 252, 0.126); color: var(--accent-brand); font-weight: 800; flex: 0 0 auto;",
                        "{initials}"
                    }
                    span { style: "display: flex; flex-direction: column; min-width: 0;",
                        span { style: "overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-light); font-weight: 800;", "{username}" }
                        span { style: "overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-muted); font-size: 0.82rem;", "{subtitle}" }
                    }
                }
                Link { class: "btn btn-outline-custom", style: "justify-content: flex-start; width: 100%;", to: Route::DashboardRoute { lang: language },
                    Icon { name: "activity", size: 15 }
                    { t(language, "dashboard.title") }
                }
                Link { class: "btn btn-outline-custom", style: "justify-content: flex-start; width: 100%;", to: Route::ProfileRoute { lang: language },
                    Icon { name: "settings", size: 15 }
                    "{settings_label}"
                }
                a {
                    class: "btn btn-outline-custom",
                    style: "justify-content: flex-start; width: 100%; display: flex; gap: 0.5rem;",
                    href: format!("/{}/dashboard?tab=connections", language.as_path()),
                    Icon { name: "key", size: 15 }
                    span { style: "display: flex; flex-direction: column; text-align: left; min-width: 0;",
                        { t(language, "nav.connections") }
                        span { style: "color: var(--text-muted); font-size: 0.76rem; font-family: 'IBM Plex Mono', monospace;",
                            match wallet_address.read().as_deref() {
                                Some(addr) => crate::utils::wallet_auth::short_address(addr),
                                None => t(language, "nav.wallet_not_connected").to_string(),
                            }
                        }
                    }
                }
                if props.user.is_admin {
                    Link { class: "btn btn-outline-custom", style: "justify-content: flex-start; width: 100%;", to: Route::VaultRoute { lang: language },
                        Icon { name: "lock", size: 15 }
                        { t(language, "nav.vault") }
                    }
                }
                button {
                    r#type: "button",
                    class: "btn btn-primary-custom",
                    style: "justify-content: flex-start; width: 100%;",
                    disabled: props.logout_pending,
                    onclick: move |evt| props.on_logout.call(evt),
                    Icon { name: "log-out", size: 15 }
                    "{logout_label}"
                }
            }
        }
    }
}

fn tier_label(tier: i32, lang: Language) -> &'static str {
    match tier {
        1 => t(lang, "tier.basic"),
        2 => t(lang, "tier.pro"),
        3 => t(lang, "tier.advanced"),
        4 => t(lang, "tier.vip"),
        5 => t(lang, "tier.fund"),
        6 => t(lang, "tier.enterprise"),
        _ => t(lang, "tier.free"),
    }
}

fn account_initials(username: &str, email: &str) -> String {
    let source = if username.trim().is_empty() {
        email.trim()
    } else {
        username.trim()
    };
    let mut chars = source
        .split(|ch: char| ch == '_' || ch == '-' || ch == '.' || ch == '@' || ch.is_whitespace())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    if chars.is_empty() {
        chars.push('U');
    }
    chars
}

#[cfg(target_arch = "wasm32")]
fn refresh_header_user(mut header_user: Signal<Option<HeaderUser>>) {
    spawn_local(async move {
        match fetch_header_user_with_refresh().await {
            Ok(user) => header_user.set(Some(user)),
            Err(_) => header_user.set(bootstrap_header_user()),
        }
    });
}

#[cfg(target_arch = "wasm32")]
async fn fetch_header_user_with_refresh() -> Result<HeaderUser, String> {
    match rest_json::<CurrentUserResponse>("GET", "/api/users/me", None).await {
        Ok(user) => return Ok(user.into()),
        Err(first_err) => {
            if crate::utils::auth_refresh::refresh_session().await.is_err() {
                return Err(first_err);
            }
        }
    }
    rest_json::<CurrentUserResponse>("GET", "/api/users/me", None)
        .await
        .map(Into::into)
}

#[component]
fn NotFoundPage(_rest: Vec<String>) -> Element {
    let navigator = use_navigator();
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let lang = _rest
        .first()
        .and_then(|f| match_supported_language(f))
        .unwrap_or(preferred);
    let attempted_path = if _rest.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", _rest.join("/"))
    };

    rsx! {
        div { class: "container", style: "padding: 6rem 0 3rem;",
            div { class: "text-center",
                h1 { style: "color: var(--text-light); font-size: 3rem; font-weight: 700; margin-bottom: 0.5rem;", { t(lang, "notfound.code") } }
                p { style: "color: var(--text-muted); margin-bottom: 1.5rem;", { t(lang, "notfound.message") } }
                div { class: "d-flex justify-content-center", style: "gap: 0.75rem;",
                    Link { class: "btn btn-primary-custom", to: Route::HomeRoute { lang }, { t(lang, "notfound.home") } }
                    Link { class: "btn btn-outline-custom", to: Route::DashboardRoute { lang }, { t(lang, "notfound.dashboard") } }
                    button {
                        class: "btn btn-outline-custom",
                        onclick: move |_| navigator.go_back(),
                        { t(lang, "notfound.back") }
                    }
                }
                p { style: "color: var(--text-muted); margin-top: 1rem;", "Tried: {attempted_path}" }
            }
        }
    }
}

#[component]
fn RootRedirect() -> Element {
    let navigator = use_navigator();
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);

    use_effect(move || {
        navigator.replace(Route::HomeRoute { lang: preferred });
        // Fallback for cases where the router doesn't update the URL on first load.
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(window) = web_sys::window() {
                let expected = format!("/{}", preferred.as_path());
                if window.location().pathname().ok().as_deref() != Some(&expected) {
                    let _ = window.location().set_href(&expected);
                }
            }
        }
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BlogAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::BlogRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn AnswersAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::AnswersRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn AnswerPostAuto(slug: String) -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    let slug = slug.clone();

    use_effect(move || {
        navigator.replace(Route::AnswerPostRoute { lang: preferred, slug: slug.clone() });
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BlogPostAuto(slug: String) -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    let slug = slug.clone();

    use_effect(move || {
        navigator.replace(Route::BlogPostRoute { lang: preferred, slug: slug.clone() });
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn NewsAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::NewsRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn DashboardAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::DashboardRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn SolanaDashboardAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::SolanaDashboardRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn EvmDashboardAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::EvmDashboardRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn ArbitrageAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::ArbitrageRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn OptionsDashboardAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::OptionsDashboardRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn AnalyticsAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::AnalyticsRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn BotWizardAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::BotWizardRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[component]
fn BotWizardRoute(lang: Language) -> Element {
    rsx!( BotWizardPage { lang } )
}

#[component]
fn AgentAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::AgentRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn DebugOverlay(route: Route, lang: Language) -> Element {
    // Collect runtime info to render on screen for debugging navigation/hydration.
    let href = current_location();
    let route_str = route.to_string();
    rsx! {
        div {
            class: "router-debug-overlay",
            style: "position: fixed; bottom: 12px; left: 12px; z-index: 9999; background: rgba(10,10,10,0.85); color: #a6e1ff; padding: 10px 12px; border: 1px solid rgba(0, 178, 252, 0.245); border-radius: 8px; font-family: monospace; font-size: 12px; max-width: 320px; word-break: break-all;",
            div { "route: {route:?}" }
            div { "route string: {route_str}" }
            div { "lang: {lang:?}" }
            if let Some(href) = href {
                div { "location.href: {href}" }
            }
            div { "history prefix: {router().prefix().unwrap_or_else(|| \"<none>\".into())}" }
            div { "history current: {router().full_route_string()}" }
        }
    }
}

fn current_location() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        use web_sys::Window;
        let win: Window = web_sys::window()?;
        Some(win.location().href().ok()?)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

fn debug_log(msg: impl std::fmt::Display) {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::console::log_1(&format!("{}", msg).into());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        println!("{}", msg);
    }
}

fn scroll_to_anchor(id: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(document) = window.document() else {
            return;
        };
        let selector = format!("#{}", id);
        if let Ok(Some(node)) = document.query_selector(&selector) {
            if let Ok(element) = node.dyn_into::<DomElement>() {
                element.scroll_into_view_with_bool(true);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
    }
}

#[cfg(target_arch = "wasm32")]
fn reveal_all_now() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    if let Some(root) = document.document_element() {
        let _ = root.class_list().add_1("reveal-ready");
    }
    let Ok(nodes) = document.query_selector_all(".reveal-on-scroll") else {
        return;
    };
    for i in 0..nodes.length() {
        let Some(node) = nodes.item(i) else {
            continue;
        };
        let Ok(element) = node.dyn_into::<DomElement>() else {
            continue;
        };
        let _ = element.class_list().add_1("is-visible");
    }
}

#[cfg(target_arch = "wasm32")]
fn init_scroll_reveal() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Ok(nodes) = document.query_selector_all(".reveal-on-scroll:not(.is-visible)") else {
        return;
    };
    if nodes.length() == 0 {
        return;
    }
    // Skip the entrance animation for anything already in (or above) the viewport
    // by marking it visible before `reveal-ready` is applied. The SSR already
    // showed this content in its final state, so animating it back in on
    // hydration would just look like the page reloading.
    let viewport_height = window
        .inner_height()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    for i in 0..nodes.length() {
        let Some(node) = nodes.item(i) else { continue };
        let Ok(element) = node.dyn_into::<DomElement>() else { continue };
        let rect = element.get_bounding_client_rect();
        if rect.top() < viewport_height && rect.bottom() > 0.0 {
            let _ = element.class_list().add_1("is-visible");
        }
    }
    if let Some(root) = document.document_element() {
        let _ = root.class_list().add_1("reveal-ready");
    }

    let callback = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    let target = entry.target();
                    let _ = target.class_list().add_1("is-visible");
                    let _ = observer.unobserve(&target);
                }
            }
        },
    );

    let mut options = IntersectionObserverInit::new();
    options.threshold(&JsValue::from_f64(0.22));
    options.root_margin("0px 0px -8% 0px");

    let Ok(observer) = IntersectionObserver::new_with_options(
        callback.as_ref().unchecked_ref(),
        &options,
    ) else {
        return;
    };

    for i in 0..nodes.length() {
        let Some(node) = nodes.item(i) else {
            continue;
        };
        let Ok(element) = node.dyn_into::<DomElement>() else {
            continue;
        };
        let _ = observer.observe(&element);
    }

    callback.forget();
    std::mem::forget(observer);
}

#[component]
fn VaultAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::VaultRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn RegisterAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::RegisterRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn RegisterSuccessAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::RegisterSuccessRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn LoginAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::LoginRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn ResetPasswordAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::ResetPasswordRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn ArbitrageTerminalLandingRoute(lang: Language) -> Element {
    rsx!( ArbitrageTerminalLandingPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn ArbitrageTerminalLandingAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::ArbitrageTerminalLandingRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn ToolsHubRoute(lang: Language) -> Element {
    rsx!( ToolsHubPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn RiskCardToolRoute(lang: Language) -> Element {
    rsx!( RiskCardToolPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn JournalAnalyzerToolRoute(lang: Language) -> Element {
    rsx!( JournalAnalyzerToolPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn PortfolioBacktestToolRoute(lang: Language) -> Element {
    rsx!( PortfolioBacktestToolPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn ChartReaderToolRoute(lang: Language) -> Element {
    rsx!( ChartReaderToolPage { lang } )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn ToolsHubAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::ToolsHubRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn RiskCardToolAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::RiskCardToolRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn JournalAnalyzerToolAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::JournalAnalyzerToolRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn PortfolioBacktestToolAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::PortfolioBacktestToolRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn ChartReaderToolAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::ChartReaderToolRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn FreebiesAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::FreebiesRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn AffiliateAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::AffiliateRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn AffiliateEarningsAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::AffiliateEarningsRoute { lang: preferred });
    });

    rsx!( div {} )
}

// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// #[cfg(not(any(target_os = "android", target_os = "ios")))]
// #[component]
// fn ResellerAuto() -> Element {
    // let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    // let navigator = use_navigator();

    // use_effect(move || {
        // navigator.replace(Route::ResellerRoute { lang: preferred });
    // });

    // rsx!( div {} )
// }

#[component]
fn ResellerEarningsAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::ResellerEarningsRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn ProfileAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::ProfileRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BusinessAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::BusinessRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BusinessRequestAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::BusinessRequestRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn PrivacyAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::PrivacyRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn TermsAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::TermsRoute { lang: preferred });
    });

    rsx!( div {} )
}

// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// #[component]
// fn PricingAuto() -> Element {
    // let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    // let navigator = use_navigator();

    // use_effect(move || {
        // navigator.replace(Route::PricingRoute { lang: preferred });
    // });

    // rsx!( div {} )
// }

#[component]
fn SupportAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::SupportRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn MarketplaceAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::MarketplaceRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn BacktestAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::BacktestRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn TradingPresetsAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::TradingPresetsRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn CopyTradingAuto() -> Element {
    // Copy-trading surface removed for compliance positioning; redirect to Trading Presets.
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::TradingPresetsRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BeginnerGuideAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::BeginnerGuideRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BrokerApiGuideAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::BrokerApiGuideRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn BotJsonGuideAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::BotJsonGuideRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
fn DownloadAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    use_effect(move || {
        navigator.replace(Route::DownloadRoute { lang: preferred });
    });
    rsx!( div {} )
}

#[cfg(test)]
mod tests {
    use super::Route;
    use crate::i18n::Language;
    use std::str::FromStr;

    #[test]
    fn parses_known_static_routes() {
        assert!(matches!(Route::from_str("/"), Ok(Route::RootRedirect {})));
        assert!(matches!(Route::from_str("/dashboard"), Ok(Route::DashboardAuto {})));
        assert!(matches!(Route::from_str("/options"), Ok(Route::OptionsDashboardAuto {})));
        assert!(matches!(Route::from_str("/analytics"), Ok(Route::AnalyticsAuto {})));
        assert!(matches!(Route::from_str("/agent"), Ok(Route::AgentAuto {})));
        assert!(matches!(Route::from_str("/vault-9f3c7b"), Ok(Route::VaultAuto {})));
        assert!(matches!(Route::from_str("/register"), Ok(Route::RegisterAuto {})));
        assert!(matches!(Route::from_str("/register/success"), Ok(Route::RegisterSuccessAuto {})));
        assert!(matches!(Route::from_str("/login"), Ok(Route::LoginAuto {})));
        assert!(matches!(Route::from_str("/reset-password"), Ok(Route::ResetPasswordAuto {})));
        assert!(matches!(Route::from_str("/profile"), Ok(Route::ProfileAuto {})));
        assert!(matches!(Route::from_str("/privacy"), Ok(Route::PrivacyAuto {})));
        assert!(matches!(Route::from_str("/terms"), Ok(Route::TermsAuto {})));
        assert!(matches!(Route::from_str("/backtest"), Ok(Route::BacktestAuto {})));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            assert!(matches!(Route::from_str("/blog"), Ok(Route::BlogAuto {})));
            assert!(matches!(Route::from_str("/answers"), Ok(Route::AnswersAuto {})));
            assert!(matches!(Route::from_str("/answers/example-post"), Ok(Route::AnswerPostAuto { slug }) if slug == "example-post"));
            assert!(matches!(Route::from_str("/blog/example-post"), Ok(Route::BlogPostAuto { slug }) if slug == "example-post"));
            assert!(matches!(Route::from_str("/freebies"), Ok(Route::FreebiesAuto {})));
            assert!(matches!(Route::from_str("/affiliate"), Ok(Route::AffiliateAuto {})));
            // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
            // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
            // assert!(matches!(Route::from_str("/reseller"), Ok(Route::ResellerAuto {})));
            assert!(matches!(Route::from_str("/business"), Ok(Route::BusinessAuto {})));
            assert!(matches!(Route::from_str("/business/request"), Ok(Route::BusinessRequestAuto {})));
            assert!(matches!(Route::from_str("/trading-presets"), Ok(Route::TradingPresetsAuto {})));
            assert!(matches!(Route::from_str("/beginner-guide"), Ok(Route::BeginnerGuideAuto {})));
            assert!(matches!(Route::from_str("/broker-api-guide"), Ok(Route::BrokerApiGuideAuto {})));
            assert!(matches!(Route::from_str("/bot-json-guide"), Ok(Route::BotJsonGuideAuto {})));
            assert!(matches!(Route::from_str("/download"), Ok(Route::DownloadAuto {})));
        }
    }

    #[test]
    fn parses_language_routes() {
        assert!(matches!(
            Route::from_str("/en-us/dashboard"),
            Ok(Route::DashboardRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/pt-br/analytics"),
            Ok(Route::AnalyticsRoute { lang }) if lang == Language::PtBr
        ));
        assert!(matches!(
            Route::from_str("/en-us/agent"),
            Ok(Route::AgentRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/vault-9f3c7b"),
            Ok(Route::VaultRoute { lang }) if lang == Language::EnUs
        ));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert!(matches!(
            Route::from_str("/en-us/blog/example-post"),
            Ok(Route::BlogPostRoute { lang, slug }) if lang == Language::EnUs && slug == "example-post"
        ));
        assert!(matches!(
            Route::from_str("/en-us/register"),
            Ok(Route::RegisterRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/register/success"),
            Ok(Route::RegisterSuccessRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/login"),
            Ok(Route::LoginRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/reset-password"),
            Ok(Route::ResetPasswordRoute { lang }) if lang == Language::EnUs
        ));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert!(matches!(
            Route::from_str("/en-us/freebies"),
            Ok(Route::FreebiesRoute { lang }) if lang == Language::EnUs
        ));
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // #[cfg(not(any(target_os = "android", target_os = "ios")))]
        // assert!(matches!(
            // Route::from_str("/en-us/reseller"),
            // Ok(Route::ResellerRoute { lang }) if lang == Language::EnUs
        // ));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert!(matches!(
            Route::from_str("/en-us/affiliate"),
            Ok(Route::AffiliateRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/profile"),
            Ok(Route::ProfileRoute { lang }) if lang == Language::EnUs
        ));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert!(matches!(
            Route::from_str("/en-us/business"),
            Ok(Route::BusinessRoute { lang }) if lang == Language::EnUs
        ));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert!(matches!(
            Route::from_str("/en-us/business/request"),
            Ok(Route::BusinessRequestRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/privacy"),
            Ok(Route::PrivacyRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/terms"),
            Ok(Route::TermsRoute { lang }) if lang == Language::EnUs
        ));
    }

    #[test]
    fn falls_back_to_not_found_for_unknown() {
        assert!(matches!(
            Route::from_str("/made-up/segment"),
            Ok(Route::NotFoundPage { _rest }) if _rest == vec!["made-up".to_string(), "segment".to_string()]
        ));
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[test]
    fn announcement_banner_includes_signed_in_product_routes() {
        assert!(super::shows_site_banner(&Route::DashboardRoute {
            lang: Language::EnUs,
        }));
        assert!(super::shows_site_banner(&Route::ProfileRoute {
            lang: Language::EnUs,
        }));
        assert!(super::shows_site_banner(&Route::VaultRoute {
            lang: Language::EnUs,
        }));
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[test]
    fn announcement_banner_stays_off_focused_auth_and_checkout_routes() {
        assert!(!super::shows_site_banner(&Route::LoginRoute {
            lang: Language::EnUs,
        }));
        assert!(!super::shows_site_banner(&Route::RegisterRoute {
            lang: Language::EnUs,
        }));
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // assert!(!super::shows_site_banner(&Route::CryptoCheckoutRoute {
            // lang: Language::EnUs,
            // invoice_id: "invoice-123".to_string(),
        // }));
    }
}

#[component]
fn GlobalStyles() -> Element {
    // Only the boot-critical and mobile-fix overrides ship inline; the five large
    // stylesheets (bootstrap, font-awesome, style, responsive, landing — ~340 KB combined)
    // are now served externally via `<link rel="stylesheet">` tags in the HTML <head>,
    // emitted by `ssg.rs` and by `frontend/index.html`. Inlining them here would have:
    //   - duplicated ~340 KB into every page's SSR HTML body, and
    //   - bloated the WASM bundle by the same amount (these were `include_str!` consts).
    // Browsers cache the external files across the entire SPA and serve them
    // pre-compressed (Brotli-11) once per origin.
    rsx! {
        style { "{CRITICAL_BOOT_CSS}" }
        style { "{MOBILE_FIXES_CSS}" }
    }
}

fn current_language(route: &Route) -> Language {
    match route {
        // Routes available on every target.
        Route::HomeRoute { lang }
        | Route::AnalyticsRoute { lang }
        | Route::AgentRoute { lang }
        | Route::BotWizardRoute { lang }
        | Route::DashboardRoute { lang }
        | Route::SolanaDashboardRoute { lang }
        | Route::EvmDashboardRoute { lang }
        | Route::OptionsDashboardRoute { lang }
        | Route::ArbitrageRoute { lang }
        | Route::VaultRoute { lang }
        | Route::RegisterRoute { lang }
        | Route::RegisterSuccessRoute { lang }
        | Route::LoginRoute { lang }
        | Route::ResetPasswordRoute { lang }
        | Route::AffiliateEarningsRoute { lang }
        | Route::ResellerEarningsRoute { lang }
        | Route::FundsManagerRoute { lang }
        | Route::ProfileRoute { lang }
        | Route::PrivacyRoute { lang }
        | Route::TermsRoute { lang }
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // | Route::PricingRoute { lang }
        | Route::SupportRoute { lang }
        | Route::CopyrightRoute { lang }
        | Route::GraveyardTestRoute { lang }
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // | Route::CryptoCheckoutRoute { lang, .. }
        | Route::MarketplaceRoute { lang }
        | Route::BacktestRoute { lang }
        | Route::ScannerRoute { lang }
        | Route::MarketsRoute { lang }
        | Route::AutomationRoute { lang }
        | Route::PortfolioRoute { lang, .. } => *lang,

        // Web/desktop-only landing-page + content routes.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BlogRoute { lang }
        | Route::BlogPostRoute { lang, .. }
        | Route::AnswersRoute { lang }
        | Route::AnswerPostRoute { lang, .. }
        | Route::NewsRoute { lang }
        | Route::FreebiesRoute { lang }
        | Route::ToolsHubRoute { lang }
        | Route::ArbitrageTerminalLandingRoute { lang }
        | Route::RiskCardToolRoute { lang }
        | Route::JournalAnalyzerToolRoute { lang }
        | Route::PortfolioBacktestToolRoute { lang }
        | Route::ChartReaderToolRoute { lang }
        | Route::AffiliateRoute { lang }
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // | Route::ResellerRoute { lang }
        | Route::BusinessRoute { lang }
        | Route::BusinessRequestRoute { lang }
        | Route::TradingPresetsRoute { lang }
        | Route::CopyTradingRoute { lang }
        | Route::BeginnerGuideRoute { lang }
        | Route::BrokerApiGuideRoute { lang }
        | Route::BotJsonGuideRoute { lang }
        | Route::DownloadRoute { lang }
        | Route::TradeHubRoute { lang }
        | Route::TradeAssetRoute { lang, .. }
        | Route::TradeSeoRoute { lang, .. }
        | Route::TradeVenueRoute { lang, .. }
        | Route::CompareHubRoute { lang }
        | Route::ComparisonSeoRoute { lang, .. } => *lang,

        // Auto (no-lang) variants available on every target.
        Route::DashboardAuto {}
        | Route::SolanaDashboardAuto {}
        | Route::EvmDashboardAuto {}
        | Route::OptionsDashboardAuto {}
        | Route::ArbitrageAuto {}
        | Route::AnalyticsAuto {}
        | Route::AgentAuto {}
        | Route::BotWizardAuto {}
        | Route::VaultAuto {}
        | Route::RegisterAuto {}
        | Route::RegisterSuccessAuto {}
        | Route::LoginAuto {}
        | Route::ResetPasswordAuto {}
        | Route::AffiliateEarningsAuto {}
        | Route::ResellerEarningsAuto {}
        | Route::ProfileAuto {}
        | Route::PrivacyAuto {}
        | Route::TermsAuto {}
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // | Route::PricingAuto {}
        | Route::SupportAuto {}
        | Route::MarketplaceAuto {}
        | Route::FundsManagerAuto {}
        | Route::BacktestAuto {} => detect_preferred_language().unwrap_or(Language::EnUs),

        // Auto variants only present on web/desktop.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BlogAuto {}
        | Route::BlogPostAuto { .. }
        | Route::AnswersAuto {}
        | Route::AnswerPostAuto { .. }
        | Route::NewsAuto {}
        | Route::FreebiesAuto {}
        | Route::ToolsHubAuto {}
        | Route::ArbitrageTerminalLandingAuto {}
        | Route::RiskCardToolAuto {}
        | Route::JournalAnalyzerToolAuto {}
        | Route::PortfolioBacktestToolAuto {}
        | Route::ChartReaderToolAuto {}
        | Route::AffiliateAuto {}
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // | Route::ResellerAuto {}
        | Route::BusinessAuto {}
        | Route::BusinessRequestAuto {}
        | Route::TradingPresetsAuto {}
        | Route::CopyTradingAuto {}
        | Route::BeginnerGuideAuto {}
        | Route::BrokerApiGuideAuto {}
        | Route::BotJsonGuideAuto {}
        | Route::DownloadAuto {}
        | Route::TradeHubAuto {}
        | Route::TradeAssetAuto { .. }
        | Route::TradeSeoAuto { .. }
        | Route::TradeVenueAuto { .. }
        | Route::CompareHubAuto {}
        | Route::ComparisonSeoAuto { .. } => detect_preferred_language().unwrap_or(Language::EnUs),

        Route::NotFoundPage { _rest } => {
            if let Some(first) = _rest.first() {
                language_from_path(first)
            } else {
                Language::EnUs
            }
        }
        Route::RootRedirect {} => detect_preferred_language().unwrap_or(Language::EnUs),
    }
}

/// Renders the announcement strip on every web route where it will not interrupt an
/// authentication or checkout flow. This deliberately includes signed-in product pages: the
/// banner is the immediate, prominent announcement surface for active users.
///
/// The mobile app has no `NewsRoute` for the strip to link at, so it gets an empty slot.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn site_banner_slot(language: Language, route: &Route) -> Element {
    if shows_site_banner(route) {
        rsx! { SiteBanner { lang: language } }
    } else {
        rsx!()
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn site_banner_slot(_language: Language, _route: &Route) -> Element {
    rsx!()
}

/// Whether the global announcement strip may appear on this route.
///
/// Product routes intentionally remain eligible. Restricting the strip to marketing pages makes
/// time-sensitive updates and account-related promotions invisible to people already using the
/// product. Focused authentication and payment flows are the only exclusions.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn shows_site_banner(route: &Route) -> bool {
    // The banner shows almost everywhere, INCLUDING the logged-in product pages
    // (dashboard, profile, vault, …). It used to be marketing-only, but a promo
    // whose call-to-action lives on the Profile page is useless if the strip is
    // hidden on every page a signed-in user actually visits.
    //
    // Only auth and checkout flows are excluded: a promo strip over the login,
    // register, password-reset, or crypto-checkout screens is a distraction at
    // the exact moment the user is trying to complete a focused task.
    !matches!(
        route,
        Route::LoginAuto {}
            | Route::LoginRoute { .. }
            | Route::RegisterAuto {}
            | Route::RegisterRoute { .. }
            | Route::RegisterSuccessAuto {}
            | Route::RegisterSuccessRoute { .. }
            | Route::ResetPasswordAuto {}
            | Route::ResetPasswordRoute { .. }
            // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
            // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
            // | Route::CryptoCheckoutRoute { .. }
    )
}

fn route_for_language(route: &Route, language: Language) -> Route {
    match route {
        Route::HomeRoute { .. } | Route::RootRedirect {} => Route::HomeRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BlogAuto {} | Route::BlogRoute { .. } => Route::BlogRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BlogPostAuto { slug } | Route::BlogPostRoute { slug, .. } => {
            Route::BlogPostRoute { lang: language, slug: slug.clone() }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::AnswersAuto {} | Route::AnswersRoute { .. } => Route::AnswersRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::AnswerPostAuto { slug } | Route::AnswerPostRoute { slug, .. } => {
            Route::AnswerPostRoute { lang: language, slug: slug.clone() }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::NewsAuto {} | Route::NewsRoute { .. } => Route::NewsRoute { lang: language },
        Route::DashboardAuto {} | Route::DashboardRoute { .. } => Route::DashboardRoute { lang: language },
        Route::FundsManagerAuto {} | Route::FundsManagerRoute { .. } => Route::FundsManagerRoute { lang: language },
        Route::SolanaDashboardAuto {} | Route::SolanaDashboardRoute { .. } => Route::SolanaDashboardRoute { lang: language },
        Route::EvmDashboardAuto {} | Route::EvmDashboardRoute { .. } => Route::EvmDashboardRoute { lang: language },
        Route::OptionsDashboardAuto {} | Route::OptionsDashboardRoute { .. } => Route::OptionsDashboardRoute { lang: language },
        Route::ArbitrageAuto {} | Route::ArbitrageRoute { .. } => Route::ArbitrageRoute { lang: language },
        Route::AnalyticsAuto {} | Route::AnalyticsRoute { .. } => Route::AnalyticsRoute { lang: language },
        Route::AgentAuto {} | Route::AgentRoute { .. } => Route::AgentRoute { lang: language },
        Route::BotWizardAuto {} | Route::BotWizardRoute { .. } => Route::BotWizardRoute { lang: language },
        Route::VaultAuto {} | Route::VaultRoute { .. } => Route::VaultRoute { lang: language },
        Route::RegisterAuto {} | Route::RegisterRoute { .. } => Route::RegisterRoute { lang: language },
        Route::RegisterSuccessAuto {} | Route::RegisterSuccessRoute { .. } => {
            Route::RegisterSuccessRoute { lang: language }
        }
        Route::LoginAuto {} | Route::LoginRoute { .. } => Route::LoginRoute { lang: language },
        Route::ResetPasswordAuto {} | Route::ResetPasswordRoute { .. } => {
            Route::ResetPasswordRoute { lang: language }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::FreebiesAuto {} | Route::FreebiesRoute { .. } => Route::FreebiesRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::ToolsHubAuto {} | Route::ToolsHubRoute { .. } => Route::ToolsHubRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::ArbitrageTerminalLandingAuto {} | Route::ArbitrageTerminalLandingRoute { .. } => {
            Route::ArbitrageTerminalLandingRoute { lang: language }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::RiskCardToolAuto {} | Route::RiskCardToolRoute { .. } => {
            Route::RiskCardToolRoute { lang: language }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::JournalAnalyzerToolAuto {} | Route::JournalAnalyzerToolRoute { .. } => {
            Route::JournalAnalyzerToolRoute { lang: language }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::PortfolioBacktestToolAuto {} | Route::PortfolioBacktestToolRoute { .. } => {
            Route::PortfolioBacktestToolRoute { lang: language }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::ChartReaderToolAuto {} | Route::ChartReaderToolRoute { .. } => {
            Route::ChartReaderToolRoute { lang: language }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::AffiliateAuto {} | Route::AffiliateRoute { .. } => Route::AffiliateRoute { lang: language },
        Route::AffiliateEarningsAuto {} | Route::AffiliateEarningsRoute { .. } => Route::AffiliateEarningsRoute { lang: language },
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // #[cfg(not(any(target_os = "android", target_os = "ios")))]
        // Route::ResellerAuto {} | Route::ResellerRoute { .. } => Route::ResellerRoute { lang: language },
        Route::ResellerEarningsAuto {} | Route::ResellerEarningsRoute { .. } => Route::ResellerEarningsRoute { lang: language },
        Route::ProfileAuto {} | Route::ProfileRoute { .. } => Route::ProfileRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BusinessAuto {} | Route::BusinessRoute { .. } => Route::BusinessRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BusinessRequestAuto {} | Route::BusinessRequestRoute { .. } => Route::BusinessRequestRoute { lang: language },
        Route::PrivacyAuto {} | Route::PrivacyRoute { .. } => Route::PrivacyRoute { lang: language },
        Route::TermsAuto {} | Route::TermsRoute { .. } => Route::TermsRoute { lang: language },
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // Route::PricingAuto {} | Route::PricingRoute { .. } => Route::PricingRoute { lang: language },
        Route::SupportAuto {} | Route::SupportRoute { .. } => Route::SupportRoute { lang: language },
        Route::CopyrightRoute { .. } => Route::CopyrightRoute { lang: language },
        Route::GraveyardTestRoute { .. } => Route::GraveyardTestRoute { lang: language },
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // Route::CryptoCheckoutRoute { invoice_id, .. } => Route::CryptoCheckoutRoute { lang: language, invoice_id: invoice_id.clone() },
        Route::MarketplaceAuto {} | Route::MarketplaceRoute { .. } => Route::MarketplaceRoute { lang: language },
        Route::BacktestAuto {} | Route::BacktestRoute { .. } => Route::BacktestRoute { lang: language },
        Route::ScannerRoute { .. } => Route::ScannerRoute { lang: language },
        Route::MarketsRoute { .. } => Route::MarketsRoute { lang: language },
        Route::AutomationRoute { .. } => Route::AutomationRoute { lang: language },
        Route::PortfolioRoute { view, .. } => Route::PortfolioRoute { lang: language, view: view.clone() },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::TradingPresetsAuto {} | Route::TradingPresetsRoute { .. } => Route::TradingPresetsRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::CopyTradingAuto {} | Route::CopyTradingRoute { .. } => Route::CopyTradingRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BeginnerGuideAuto {} | Route::BeginnerGuideRoute { .. } => Route::BeginnerGuideRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BrokerApiGuideAuto {} | Route::BrokerApiGuideRoute { .. } => Route::BrokerApiGuideRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::BotJsonGuideAuto {} | Route::BotJsonGuideRoute { .. } => Route::BotJsonGuideRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::DownloadAuto {} | Route::DownloadRoute { .. } => Route::DownloadRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::TradeHubAuto {} | Route::TradeHubRoute { .. } => Route::TradeHubRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::TradeAssetAuto { asset } | Route::TradeAssetRoute { asset, .. } => Route::TradeAssetRoute { lang: language, asset: asset.clone() },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::TradeSeoAuto { asset, exchange } | Route::TradeSeoRoute { asset, exchange, .. } => Route::TradeSeoRoute { lang: language, asset: asset.clone(), exchange: exchange.clone() },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::TradeVenueAuto { exchange } | Route::TradeVenueRoute { exchange, .. } => Route::TradeVenueRoute { lang: language, exchange: exchange.clone() },
        // Comparison pages are English-only. The route still carries the
        // requested locale so the switcher keeps working, and `comparison_seo`
        // emits an en-us canonical so search engines consolidate on one URL.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::CompareHubAuto {} | Route::CompareHubRoute { .. } => Route::CompareHubRoute { lang: language },
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        Route::ComparisonSeoAuto { competitor } | Route::ComparisonSeoRoute { competitor, .. } => Route::ComparisonSeoRoute { lang: language, competitor: competitor.clone() },
        Route::NotFoundPage { .. } => Route::HomeRoute { lang: language },
    }
}
