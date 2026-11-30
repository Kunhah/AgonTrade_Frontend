// Modules below this comment build for *all* targets (web, desktop, mobile).
// Anything gated with `#[cfg(not(any(target_os = "android", target_os = "ios")))]`
// is web/desktop-only — marketing landing pages, blog content, etc.

pub mod home;
pub mod dashboard;
pub mod bot_wizard;
pub mod solana_dashboard;
pub mod evm_dashboard;
pub mod options_dashboard;
pub mod arbitrage;
pub mod analytics;
pub mod agent_chat;
pub mod vault;
pub mod register;
pub mod register_success;
pub mod login;
pub mod reset_password;
pub mod affiliate_earnings;
pub mod reseller_earnings;
pub mod fund_manager;
pub mod profile;
pub mod privacy;
pub mod terms;
// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// pub mod pricing;
pub mod copyright;
pub mod support;
// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// pub mod crypto_checkout;
pub mod marketplace;
pub mod backtest;
pub mod scanner;
pub mod markets;
pub mod automation;
pub mod portfolio;

// Web/desktop-only: marketing & content pages.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod blog;
#[cfg(all(feature = "ssg", not(target_arch = "wasm32")))]
mod blog_answers;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod news;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod freebies;
// The free online tools (`/tools/...`). Web/desktop only: the mobile app has
// the same jobs built in and does not need a metered browser copy.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod tools;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod affiliate;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
// PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
// frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
// pub mod reseller;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod business;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod business_request;
// Always compiled (not mobile-gated): the dashboard "Strategies" tab embeds
// BeginnerQuizPanel from here, and the dashboard builds for every target.
pub mod beginner_guide;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod broker_api_guide;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod bot_json_guide;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod trading_presets;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod copy_trading;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod download;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod seo_landing;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod arbitrage_landing;
