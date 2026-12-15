pub mod market_data;
pub mod bot_form;
pub mod composite_form;
pub mod bot_live_data;
pub mod strategy_forms;
pub mod my_strategies;
pub mod strategy_presets;
pub mod strategy_i18n;
pub mod candle_graph;
pub mod charts;
pub mod live_candle_graph;
pub mod pro_candle_graph;
pub mod auth_panel;
pub mod upsell_popup;
pub mod free_tool_gate;
pub mod org_panel;
pub mod allowance_approval;
pub mod onchain_connect;
pub mod billing_cycle_selector;
pub mod blofin_promo_panel;
pub mod cookie_consent;
pub mod subscription_terms;
pub mod risk_disclosure;
pub mod agent_chat_widget;
pub mod mobile_app_prompt;
pub mod beginner_explain;
pub mod metrics_glossary;
pub mod captcha;
pub mod sso_login_button;
pub mod org_api_keys_panel;
pub mod developer_api_keys_panel;
pub mod org_branding_panel;
pub mod org_webhooks_panel;
pub mod org_saml_panel;
pub mod org_desks_panel;
pub mod risk_management_panel;
pub mod agon_risk_desk_panel;
pub mod org_retention_panel;
pub mod org_caps_panel;
pub mod org_sla_panel;
pub mod org_governance_panel;
pub mod org_research_panel;
pub mod org_audit_panel;
pub mod exchange_connect_button;
pub mod hyperliquid_connect;
pub mod solana_perps_connect;
pub mod solana_perps_markets;
pub mod graveyard_panel;
pub mod admin_broadcast_panel;
pub mod announcements_panel;
// News surfaces link to Route::NewsRoute, which is web/desktop-only (the mobile app ships no
// marketing/content routes), so these must be gated exactly like the pages they point at.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod news_nav_item;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod site_banner;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod whats_new_card;
pub mod compliance_audit_panel;
pub mod notification_bell;
pub mod research_panel;
pub mod validation_engine;
pub mod landing_visuals;
pub mod research_console;
// Contact-sales CTA. Has a mobile variant because the route it points at is
// web-only — see the file for why it is a component rather than an inline Link.
pub mod business_contact;
pub mod icon;

// The markets workspace: the live analytics surface, the chart reader, news
// tone, position sizing and the glossary. Built for every target — the
// dashboard hosts it and the dashboard builds for mobile too.
pub mod market_intelligence_panel;
pub mod market_tools;
pub mod chart_reader_panel;
pub mod news_tone_panel;
pub mod ai_news_panel;
pub mod sentiment_panel;
pub mod glossary_panel;
pub mod market_workspace;
pub mod data_workspace;
pub mod wallet_sign_in;
pub mod connect_to_trade;
pub mod login_methods_panel;
pub mod terminal;
