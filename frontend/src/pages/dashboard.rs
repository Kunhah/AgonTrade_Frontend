#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};

#[cfg(target_arch = "wasm32")]
use dioxus_router::{use_navigator, Link};
#[cfg(target_arch = "wasm32")]
use js_sys::Math;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use web_sys::console;

use crate::app::Route;
#[cfg(target_arch = "wasm32")]
use crate::components::allowance_approval::looks_like_allowance_error;
use crate::components::allowance_approval::AllowanceApprovalCard;
use crate::components::bot_form::{
    BotForm, BotResearchKind, BotResearchRequest, StatusKind, StoredCredentialOption,
    SupportedBrokerOption,
};
use crate::components::notification_bell::NotificationBell;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::components::whats_new_card::WhatsNewCard;
use crate::components::risk_disclosure::RiskDisclosureBanner;
use crate::components::strategy_presets::BuiltInStrategiesSection;
use crate::pages::beginner_guide::BeginnerQuizPanel;
use crate::components::live_candle_graph::{BotRealtimeSnapshot, DataSource, LiveCandleGraph};
use crate::components::market_data::MarketDataWidget;
use crate::components::org_panel::OrgPanel;
use crate::pages::evm_dashboard::EvmDashboardEmbed;
use crate::pages::solana_dashboard::SolanaDashboardEmbed;
use crate::components::strategy_forms::{
    CopyTradingFormCard, DCAFormCard, LimitOrderFormCard, SniperFormCard,
};
#[cfg(target_arch = "wasm32")]
use crate::grpc;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, dashboard_seo};
use crate::utils::usage::UsageSnapshot;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_bytes, grpc_json, grpc_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::usage::parse_usage_snapshot;

pub use legacy::TradingBotData;

const RESEARCH_ADVANCED_TEMPLATE: &str = include_str!("./historical_test_config.full.json");

const DASHBOARD_CSS: &str = r#"
                    .dex-shell {
                        max-width: 1600px;
                        margin: 0 auto;
                        padding: 0 clamp(0.55rem, 2.6vw, 1.15rem) 4.25rem;
                        background:
                            radial-gradient(circle at top right, rgba(0, 178, 252, 0.056), transparent 32%),
                            radial-gradient(circle at top left, rgba(77, 208, 225, 0.08), transparent 30%),
                            linear-gradient(180deg, rgba(4, 8, 18, 0.98), rgba(2, 4, 10, 0.99));
                        border: 1px solid rgba(255,255,255,0.05);
                        border-radius: clamp(18px, 4vw, 28px);
                        box-shadow: 0 28px 64px rgba(0,0,0,0.42);
                        position: relative;
                        overflow: hidden;
                    }

                    .dex-shell::before {
                        content: '';
                        position: absolute;
                        inset: 0;
                        background:
                            linear-gradient(90deg, rgba(255,255,255,0.02) 1px, transparent 1px),
                            linear-gradient(rgba(255,255,255,0.015) 1px, transparent 1px);
                        background-size: 48px 48px;
                        mask-image: linear-gradient(180deg, rgba(0,0,0,0.45), transparent 85%);
                        pointer-events: none;
                    }

                    .dex-shell::after {
                        content: '';
                        position: absolute;
                        top: 0;
                        left: 1.2rem;
                        right: 1.2rem;
                        height: 1px;
                        background: linear-gradient(90deg, transparent, rgba(0, 178, 252, 0.245), transparent);
                        pointer-events: none;
                    }

                    .dex-topbar {
                        display: grid;
                        grid-template-columns: minmax(0, 1.3fr) minmax(280px, 0.7fr);
                        gap: 1rem;
                        padding: clamp(0.9rem, 2.8vw, 1.15rem) clamp(0.85rem, 3.2vw, 1.4rem) clamp(1rem, 3vw, 1.2rem);
                        margin-bottom: 1.2rem;
                        background:
                            linear-gradient(135deg, rgba(8, 14, 26, 0.98), rgba(10, 20, 36, 0.96)),
                            radial-gradient(circle at top right, rgba(0, 178, 252, 0.063), transparent 40%);
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: clamp(18px, 4vw, 22px);
                        backdrop-filter: blur(16px);
                        box-shadow: 0 4px 24px rgba(0,0,0,0.3), inset 0 1px 0 rgba(255,255,255,0.04);
                        position: relative;
                        overflow: hidden;
                    }

                    .dex-topbar-left {
                        display: flex;
                        align-items: flex-start;
                        gap: 1rem;
                        min-width: 0;
                    }

                    .dex-topbar-identity {
                        display: flex;
                        gap: 1rem;
                        align-items: flex-start;
                        min-width: 0;
                    }

                    .dex-topbar-mark {
                        width: 54px;
                        height: 54px;
                        border-radius: 18px;
                        border: 1px solid rgba(0, 178, 252, 0.154);
                        background:
                            linear-gradient(135deg, rgba(0, 178, 252, 0.126), rgba(0, 178, 252, 0.042)),
                            linear-gradient(180deg, rgba(255,255,255,0.04), rgba(255,255,255,0.02));
                        color: #00b2fc;
                        display: grid;
                        place-items: center;
                        font-size: 1.1rem;
                        font-weight: 800;
                        letter-spacing: -0.04em;
                        box-shadow: inset 0 1px 0 rgba(255,255,255,0.05);
                        flex-shrink: 0;
                    }

                    .dex-logo-badge {
                        display: flex;
                        align-items: flex-start;
                        gap: 0.2rem;
                        color: #f8fafc;
                        font-weight: 800;
                        font-size: clamp(1.25rem, 4.2vw, 1.7rem);
                        letter-spacing: -0.04em;
                        flex-direction: column;
                        line-height: 0.98;
                        min-width: 0;
                    }

                    .dex-logo-kicker {
                        color: rgba(148, 163, 184, 0.74);
                        font-size: 0.68rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.18em;
                    }

                    .dex-logo-name {
                        color: #f8fafc;
                    }

                    .dex-topbar-stack {
                        display: flex;
                        flex-direction: column;
                        min-width: 0;
                    }

                    .dex-topbar-copy {
                        margin-top: 0.7rem;
                        max-width: 38rem;
                        color: rgba(226, 232, 240, 0.76);
                        font-size: clamp(0.86rem, 2.6vw, 0.95rem);
                        line-height: 1.7;
                    }

                    .dex-user-info {
                        display: flex;
                        flex-direction: column;
                    }

                    .dex-username {
                        color: #f8fafc;
                        font-weight: 700;
                        font-size: 0.88rem;
                    }

                    .dex-tier {
                        color: #00b2fc;
                        font-size: 0.72rem;
                        font-weight: 600;
                        letter-spacing: 0.04em;
                        text-transform: uppercase;
                    }

                    .dex-topbar-meta {
                        display: flex;
                        align-items: center;
                        gap: 0.75rem;
                        flex-wrap: wrap;
                        margin-top: 0.95rem;
                    }

                    .dex-topbar-nav {
                        display: flex;
                        gap: 0.55rem;
                        flex-wrap: wrap;
                        min-width: 0;
                    }

                    .dex-topbar-link {
                        display: inline-flex;
                        align-items: center;
                        gap: 0.45rem;
                        padding: 0.72rem 0.98rem;
                        border-radius: 14px;
                        border: 1px solid rgba(255,255,255,0.07);
                        background: linear-gradient(180deg, rgba(255,255,255,0.03), rgba(255,255,255,0.015));
                        color: rgba(226,232,240,0.82);
                        text-decoration: none;
                        font-size: 0.82rem;
                        font-weight: 700;
                        letter-spacing: 0.03em;
                        transition: transform 140ms ease, border-color 140ms ease, color 140ms ease, box-shadow 140ms ease;
                    }

                    .dex-topbar-link:hover {
                        transform: translateY(-1px);
                        color: #f8fafc;
                        border-color: rgba(0, 178, 252, 0.154);
                        box-shadow: 0 10px 24px rgba(0,0,0,0.16);
                    }

                    .dex-topbar-link.is-quiet {
                        color: rgba(148,163,184,0.88);
                    }

                    .dex-topbar-panel {
                        min-height: 100%;
                        padding: 1rem 1.05rem;
                        border-radius: 18px;
                        border: 1px solid rgba(255,255,255,0.07);
                        background:
                            linear-gradient(180deg, rgba(255,255,255,0.045), rgba(255,255,255,0.02)),
                            radial-gradient(circle at top right, rgba(0, 178, 252, 0.07), transparent 45%);
                        display: flex;
                        flex-direction: column;
                        justify-content: space-between;
                        gap: 1rem;
                    }

                    .dex-topbar-panel-kicker {
                        color: rgba(148, 163, 184, 0.65);
                        font-size: 0.68rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.14em;
                    }

                    .dex-topbar-panel-title {
                        color: #f8fafc;
                        font-size: 1rem;
                        font-weight: 700;
                        letter-spacing: -0.02em;
                        margin-top: 0.3rem;
                    }

                    .dex-topbar-panel-copy {
                        color: rgba(226, 232, 240, 0.7);
                        font-size: 0.84rem;
                        line-height: 1.6;
                        margin-top: 0.45rem;
                    }

                    .dex-topbar-panel-grid {
                        display: grid;
                        grid-template-columns: repeat(2, minmax(0, 1fr));
                        gap: 0.75rem;
                    }

                    .dex-topbar-metric {
                        padding-top: 0.75rem;
                        border-top: 1px solid rgba(255,255,255,0.07);
                    }

                    .dex-topbar-metric-value {
                        color: #f8fafc;
                        font-size: 1.15rem;
                        font-weight: 800;
                        letter-spacing: -0.03em;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-topbar-metric-label {
                        color: rgba(148, 163, 184, 0.62);
                        font-size: 0.66rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.12em;
                        margin-top: 0.2rem;
                    }

                    .dex-stats-bar {
                        display: grid;
                        grid-template-columns: repeat(4, minmax(0, 1fr));
                        gap: 0.85rem;
                        margin-bottom: 1.25rem;
                    }

                    .dex-stat {
                        padding: 1rem 1rem 1rem 1.1rem;
                        background:
                            linear-gradient(135deg, rgba(10, 18, 32, 0.95), rgba(6, 12, 22, 0.98)),
                            linear-gradient(180deg, rgba(255,255,255,0.02), transparent);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-left: 3px solid rgba(0, 178, 252, 0.315);
                        border-radius: 18px;
                        position: relative;
                        overflow: hidden;
                        transition: border-color 200ms ease, box-shadow 200ms ease, transform 150ms ease;
                    }

                    .dex-stat:hover {
                        border-color: rgba(0, 178, 252, 0.245);
                        border-left-color: rgba(0, 178, 252, 0.8);
                        box-shadow: 0 4px 20px rgba(0, 178, 252, 0.056), 0 0 0 1px rgba(0, 178, 252, 0.056);
                        transform: translateY(-1px);
                    }

                    .dex-stat::after {
                        content: '';
                        position: absolute;
                        inset: 0;
                        background: linear-gradient(135deg, rgba(0, 178, 252, 0.028) 0%, transparent 60%);
                        pointer-events: none;
                    }

                    .dex-stat-val {
                        display: block;
                        color: #f8fafc;
                        font-size: 1.55rem;
                        font-weight: 800;
                        letter-spacing: -0.035em;
                        line-height: 1;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-stat-lbl {
                        display: block;
                        color: rgba(148, 163, 184, 0.6);
                        font-size: 0.7rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.08em;
                        margin-top: 0.38rem;
                    }

                    .dex-stat-change {
                        display: inline-flex;
                        align-items: center;
                        gap: 0.2rem;
                        font-size: 0.7rem;
                        font-weight: 700;
                        margin-top: 0.25rem;
                        padding: 0.1rem 0.4rem;
                        border-radius: 999px;
                    }

                    .dex-stat-change.up {
                        color: #00b2fc;
                        background: rgba(0, 178, 252, 0.07);
                    }

                    .dex-stat-change.down {
                        color: #ff7070;
                        background: rgba(255, 112, 112, 0.1);
                    }

                    .dex-layout {
                        display: grid;
                        grid-template-columns: 276px 1fr;
                        gap: 1rem;
                        align-items: start;
                        margin-bottom: 1.15rem;
                        min-width: 0;
                    }

                    .dex-bot-sidebar {
                        display: flex;
                        flex-direction: column;
                        gap: 0.6rem;
                        position: sticky;
                        top: 1.5rem;
                        max-height: calc(100vh - 2.5rem);
                        overflow-y: auto;
                        scrollbar-width: thin;
                        scrollbar-color: rgba(0, 178, 252, 0.21) transparent;
                    }

                    .dex-create-btn {
                        display: flex;
                        align-items: center;
                        justify-content: flex-start;
                        gap: 0.8rem;
                        width: 100%;
                        padding: 1rem 1.05rem;
                        background:
                            linear-gradient(135deg, rgba(0, 178, 252, 0.154), rgba(0, 178, 252, 0.056)),
                            linear-gradient(180deg, rgba(255,255,255,0.04), rgba(255,255,255,0.02));
                        border: 1px solid rgba(0, 178, 252, 0.196);
                        border-radius: 22px;
                        color: #f8fafc;
                        font-weight: 700;
                        font-size: 0.88rem;
                        cursor: pointer;
                        transition: opacity 150ms ease, transform 100ms ease, box-shadow 150ms ease, border-color 150ms ease;
                        text-align: left;
                        box-shadow: inset 0 0 0 1px rgba(0, 178, 252, 0.056), 0 12px 28px rgba(0,0,0,0.2);
                    }

                    .dex-create-btn:hover {
                        transform: translateY(-1px);
                        border-color: rgba(0, 178, 252, 0.294);
                        box-shadow: inset 0 0 0 1px rgba(0, 178, 252, 0.084), 0 16px 34px rgba(0,0,0,0.24);
                    }

                    .dex-create-plus {
                        width: 42px;
                        height: 42px;
                        border-radius: 14px;
                        border: 1px solid rgba(0, 178, 252, 0.182);
                        background: rgba(255,255,255,0.06);
                        color: #00b2fc;
                        display: grid;
                        place-items: center;
                        font-size: 1.3rem;
                        font-weight: 800;
                        flex-shrink: 0;
                        box-shadow: inset 0 1px 0 rgba(255,255,255,0.06);
                    }

                    .dex-create-copy {
                        display: flex;
                        flex-direction: column;
                        gap: 0.18rem;
                    }

                    .dex-create-title {
                        color: #f8fafc;
                        font-size: 0.92rem;
                        font-weight: 800;
                        letter-spacing: -0.02em;
                    }

                    .dex-create-subtitle {
                        color: rgba(148, 163, 184, 0.72);
                        font-size: 0.72rem;
                        letter-spacing: 0.08em;
                        text-transform: uppercase;
                    }

                    .dex-bot-card {
                        padding: 0.85rem 0.95rem 0.85rem 1rem;
                        background: rgba(10, 18, 32, 0.85);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-left: 3px solid rgba(148, 163, 184, 0.2);
                        border-radius: 14px;
                        cursor: pointer;
                        transition: border-color 170ms ease, background 170ms ease, box-shadow 170ms ease, transform 120ms ease;
                        position: relative;
                    }

                    .dex-bot-card:hover {
                        border-color: rgba(0, 178, 252, 0.175);
                        border-left-color: rgba(0, 178, 252, 0.5);
                        background: rgba(0, 178, 252, 0.028);
                        transform: translateX(2px);
                    }

                    .dex-bot-card.is-selected {
                        border-color: rgba(0, 178, 252, 0.28);
                        border-left-color: #00b2fc;
                        background: rgba(0, 178, 252, 0.049);
                        box-shadow: 0 2px 16px rgba(0, 178, 252, 0.07), inset 0 0 0 1px rgba(0, 178, 252, 0.084);
                    }

                    .dex-bot-card.is-active-bot {
                        border-left-color: rgba(0, 178, 252, 0.7);
                    }

                    .dex-bot-card-top {
                        display: flex;
                        align-items: center;
                        justify-content: space-between;
                        gap: 0.5rem;
                        margin-bottom: 0.55rem;
                    }

                    .dex-bot-name {
                        color: #f8fafc;
                        font-weight: 700;
                        font-size: 0.88rem;
                        white-space: nowrap;
                        overflow: hidden;
                        text-overflow: ellipsis;
                    }

                    .dex-bot-symbol {
                        color: rgba(148, 163, 184, 0.7);
                        font-size: 0.76rem;
                        margin-top: 0.12rem;
                    }

                    .dex-status-dot {
                        display: inline-block;
                        width: 7px;
                        height: 7px;
                        border-radius: 50%;
                        margin-right: 0.3rem;
                    }

                    .dex-status-dot.active {
                        background: #00b2fc;
                        box-shadow: 0 0 6px #00b2fc;
                        animation: pulse-dot 2s ease-in-out infinite;
                    }

                    .dex-status-dot.inactive {
                        background: rgba(148, 163, 184, 0.4);
                    }

                    @keyframes pulse-dot {
                        0%, 100% { opacity: 1; }
                        50% { opacity: 0.4; }
                    }

                    .dex-bot-params {
                        display: grid;
                        grid-template-columns: 1fr 1fr;
                        gap: 0.3rem;
                        margin-bottom: 0.55rem;
                    }

                    .dex-param {
                        padding: 0.32rem 0.5rem;
                        background: rgba(255,255,255,0.03);
                        border-radius: 7px;
                        display: flex;
                        flex-direction: column;
                    }

                    .dex-param-lbl {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.66rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.05em;
                    }

                    .dex-param-val {
                        color: #f8fafc;
                        font-size: 0.78rem;
                        font-weight: 600;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    /* Reveal control for the action row. The six action buttons
                     * stay hidden until this is clicked, keeping each card
                     * compact. The chevron flips when the row is open. */
                    .dex-bot-actions-toggle {
                        display: inline-flex;
                        align-items: center;
                        justify-content: center;
                        gap: 0.4rem;
                        width: 100%;
                        margin-top: 0.1rem;
                        padding: 0.35rem 0.6rem;
                        min-height: 28px;
                        border-radius: 8px;
                        border: 1px solid rgba(148, 163, 184, 0.2);
                        background: rgba(148, 163, 184, 0.06);
                        color: rgba(203, 213, 225, 0.85);
                        font-size: 0.72rem;
                        font-weight: 700;
                        letter-spacing: 0.02em;
                        line-height: 1;
                        cursor: pointer;
                        transition: background 140ms ease, border-color 140ms ease,
                                    color 140ms ease;
                    }

                    .dex-bot-actions-toggle:hover {
                        background: rgba(148, 163, 184, 0.12);
                        border-color: rgba(148, 163, 184, 0.4);
                        color: #e2e8f0;
                    }

                    .dex-bot-actions-toggle:focus-visible {
                        outline: 2px solid rgba(0, 178, 252, 0.55);
                        outline-offset: 2px;
                    }

                    .dex-bot-actions-toggle i {
                        font-size: 0.68rem;
                        opacity: 0.9;
                    }

                    .dex-bot-actions-chevron {
                        transition: transform 180ms ease;
                    }

                    .dex-bot-actions-toggle.is-open .dex-bot-actions-chevron {
                        transform: rotate(180deg);
                    }

                    .dex-bot-actions {
                        display: grid;
                        margin-top: 0.4rem;
                        /* Two rows × two columns so every button has room for
                         * an icon + label. Row 1: primary actions (Start/Stop
                         * and Delete). Row 2: research (Backtest and Monte
                         * Carlo). Icon-only buttons were unreadable. */
                        grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
                        grid-auto-rows: 1fr;
                        align-items: stretch;
                        gap: 0.3rem;
                    }

                    .dex-bot-action-btn {
                        display: inline-flex;
                        align-items: center;
                        justify-content: center;
                        gap: 0.35rem;
                        padding: 0.4rem 0.55rem;
                        min-height: 30px;
                        min-width: 0;
                        border-radius: 8px;
                        font-size: 0.74rem;
                        font-weight: 700;
                        letter-spacing: 0.01em;
                        line-height: 1;
                        cursor: pointer;
                        white-space: nowrap;
                        overflow: hidden;
                        text-overflow: ellipsis;
                        transition: background 140ms ease, color 140ms ease,
                                    border-color 140ms ease, box-shadow 140ms ease,
                                    transform 90ms ease;
                    }

                    /* `is-icon` is retained for legacy callers, but inside the
                     * new 2-row layout we want full-width labelled buttons —
                     * override the prior fixed width so labels show up. */
                    .dex-bot-action-btn.is-icon {
                        width: auto;
                        padding: 0.6rem 0.7rem;
                    }

                    .dex-bot-action-btn:hover {
                        transform: translateY(-1px);
                    }

                    .dex-bot-action-btn:active {
                        transform: translateY(0);
                    }

                    .dex-bot-action-btn:focus-visible {
                        outline: 2px solid rgba(0, 178, 252, 0.55);
                        outline-offset: 2px;
                    }

                    .dex-bot-action-btn i {
                        font-size: 0.72rem;
                        opacity: 0.95;
                    }

                    .dex-bot-toggle {
                        border: 1px solid transparent;
                    }

                    .dex-bot-toggle.start {
                        background: linear-gradient(180deg, rgba(0, 178, 252, 0.154), rgba(0, 178, 252, 0.084));
                        color: #00b2fc;
                        border-color: rgba(0, 178, 252, 0.294);
                        box-shadow: inset 0 1px 0 rgba(255,255,255,0.06);
                    }

                    .dex-bot-toggle.start:hover {
                        background: linear-gradient(180deg, rgba(0, 178, 252, 0.224), rgba(0, 178, 252, 0.126));
                        color: #5cf2c4;
                        border-color: rgba(0, 178, 252, 0.6);
                        box-shadow: 0 4px 14px rgba(0, 178, 252, 0.126),
                                    inset 0 1px 0 rgba(255,255,255,0.08);
                    }

                    .dex-bot-toggle.stop {
                        background: linear-gradient(180deg, rgba(255, 80, 80, 0.2), rgba(255, 80, 80, 0.1));
                        color: #ff8a8a;
                        border-color: rgba(255, 80, 80, 0.4);
                        box-shadow: inset 0 1px 0 rgba(255,255,255,0.05);
                    }

                    .dex-bot-toggle.stop:hover {
                        background: linear-gradient(180deg, rgba(255, 80, 80, 0.3), rgba(255, 80, 80, 0.16));
                        color: #ffa3a3;
                        border-color: rgba(255, 80, 80, 0.55);
                        box-shadow: 0 4px 14px rgba(255, 80, 80, 0.2),
                                    inset 0 1px 0 rgba(255,255,255,0.07);
                    }

                    /* Animated live/simulation segmented switch. A sliding knob
                     * glides between the SIM and LIVE halves; colors shift
                     * (amber = paper, green = live) and a busy pulse plays while
                     * the PUT is in flight. */
                    .dex-mode-switch {
                        position: relative;
                        display: inline-flex;
                        align-items: center;
                        width: 100%;
                        min-height: 30px;
                        padding: 2px;
                        border-radius: 8px;
                        cursor: pointer;
                        border: 1px solid rgba(148, 163, 184, 0.28);
                        background: rgba(15, 23, 42, 0.55);
                        overflow: hidden;
                        user-select: none;
                        -webkit-tap-highlight-color: transparent;
                        transition: border-color 160ms ease, box-shadow 160ms ease;
                    }

                    .dex-mode-switch:hover {
                        border-color: rgba(148, 163, 184, 0.5);
                    }

                    .dex-mode-switch:focus-visible {
                        outline: 2px solid rgba(0, 178, 252, 0.55);
                        outline-offset: 2px;
                    }

                    .dex-mode-switch__knob {
                        position: absolute;
                        top: 2px;
                        bottom: 2px;
                        left: 2px;
                        width: calc(50% - 2px);
                        border-radius: 6px;
                        z-index: 0;
                        transition: transform 260ms cubic-bezier(0.34, 1.56, 0.64, 1),
                                    background 200ms ease, box-shadow 200ms ease;
                    }

                    .dex-mode-switch.is-sim .dex-mode-switch__knob {
                        transform: translateX(0);
                        background: linear-gradient(180deg, rgba(250, 204, 21, 0.30), rgba(250, 204, 21, 0.14));
                        box-shadow: 0 2px 10px rgba(250, 204, 21, 0.20), inset 0 1px 0 rgba(255,255,255,0.06);
                    }

                    .dex-mode-switch.is-live .dex-mode-switch__knob {
                        transform: translateX(100%);
                        background: linear-gradient(180deg, rgba(0, 178, 252, 0.224), rgba(0, 178, 252, 0.112));
                        box-shadow: 0 2px 10px rgba(0, 178, 252, 0.168), inset 0 1px 0 rgba(255,255,255,0.08);
                    }

                    .dex-mode-switch__opt {
                        position: relative;
                        z-index: 1;
                        flex: 1;
                        display: inline-flex;
                        align-items: center;
                        justify-content: center;
                        gap: 0.3rem;
                        font-size: 0.66rem;
                        font-weight: 800;
                        letter-spacing: 0.04em;
                        text-transform: uppercase;
                        color: rgba(148, 163, 184, 0.65);
                        transition: color 180ms ease, transform 180ms ease;
                    }

                    .dex-mode-switch__opt i {
                        font-size: 0.72rem;
                    }

                    .dex-mode-switch.is-sim .dex-mode-switch__opt.sim {
                        color: #fde68a;
                    }

                    .dex-mode-switch.is-live .dex-mode-switch__opt.live {
                        color: #5cf2c4;
                    }

                    .dex-mode-switch.is-busy {
                        opacity: 0.7;
                        pointer-events: none;
                    }

                    .dex-mode-switch.is-busy .dex-mode-switch__knob {
                        animation: dex-switch-pulse 0.85s ease-in-out infinite;
                    }

                    @keyframes dex-switch-pulse {
                        0%, 100% { opacity: 1; }
                        50% { opacity: 0.4; }
                    }

                    .dex-bot-research {
                        background: rgba(0, 178, 252, 0.056);
                        color: rgba(140, 235, 195, 0.95);
                        border: 1px solid rgba(0, 178, 252, 0.196);
                    }

                    .dex-bot-research:hover {
                        background: rgba(0, 178, 252, 0.14);
                        color: #aef5d2;
                        border-color: rgba(0, 178, 252, 0.5);
                        box-shadow: 0 4px 14px rgba(0, 178, 252, 0.084);
                    }

                    .dex-bot-research.montecarlo {
                        background: rgba(140, 130, 255, 0.08);
                        color: rgba(190, 180, 255, 0.95);
                        border: 1px solid rgba(140, 130, 255, 0.28);
                    }

                    .dex-bot-research.montecarlo:hover {
                        background: rgba(140, 130, 255, 0.2);
                        color: #d3ccff;
                        border-color: rgba(140, 130, 255, 0.5);
                        box-shadow: 0 4px 14px rgba(140, 130, 255, 0.14);
                    }

                    .dex-bot-publish {
                        background: rgba(96, 165, 250, 0.08);
                        color: rgba(147, 197, 253, 0.95);
                        border: 1px solid rgba(96, 165, 250, 0.28);
                    }

                    .dex-bot-publish:hover {
                        background: rgba(96, 165, 250, 0.2);
                        color: #bfdbfe;
                        border-color: rgba(96, 165, 250, 0.5);
                        box-shadow: 0 4px 14px rgba(96, 165, 250, 0.12);
                    }

                    .dex-bot-delete {
                        background: rgba(255, 80, 80, 0.06);
                        color: rgba(255, 132, 132, 0.9);
                        border: 1px solid rgba(255, 80, 80, 0.22);
                    }

                    .dex-bot-delete:hover {
                        background: rgba(255, 80, 80, 0.22);
                        color: #ff9b9b;
                        border-color: rgba(255, 80, 80, 0.5);
                        box-shadow: 0 4px 14px rgba(255, 80, 80, 0.18);
                    }

                    @media (max-width: 480px) {
                        .dex-bot-action-btn {
                            min-height: 34px;
                            font-size: 0.78rem;
                        }
                    }

                    /* Spinner used inside a running Backtest/MC button and in
                     * the sidebar's research banner. Matches the bot-form
                     * spinner sizing for visual consistency. */
                    .dex-bot-spinner {
                        display: inline-block;
                        width: 0.95em;
                        height: 0.95em;
                        margin-right: 0.45rem;
                        vertical-align: -0.15em;
                        border: 2px solid rgba(255, 255, 255, 0.25);
                        border-top-color: #00b2fc;
                        border-radius: 50%;
                        animation: dex-bot-spin 0.7s linear infinite;
                    }
                    @keyframes dex-bot-spin { to { transform: rotate(360deg); } }

                    .dex-research-banner {
                        display: flex;
                        align-items: center;
                        gap: 0.5rem;
                        padding: 0.55rem 0.7rem;
                        border-radius: 10px;
                        font-size: 0.8rem;
                        line-height: 1.35;
                        border: 1px solid transparent;
                    }
                    .dex-research-banner.is-info {
                        background: rgba(59, 130, 246, 0.12);
                        color: #bfdbfe;
                        border-color: rgba(59, 130, 246, 0.35);
                    }
                    .dex-research-banner.is-success {
                        background: rgba(34, 197, 94, 0.12);
                        color: #bbf7d0;
                        border-color: rgba(34, 197, 94, 0.35);
                    }
                    .dex-research-banner.is-error {
                        background: rgba(239, 68, 68, 0.12);
                        color: #fecaca;
                        border-color: rgba(239, 68, 68, 0.4);
                    }
                    .dex-research-banner-msg {
                        flex: 1 1 auto;
                        min-width: 0;
                        overflow-wrap: anywhere;
                    }
                    .dex-research-banner-close {
                        flex: 0 0 auto;
                        width: 22px;
                        height: 22px;
                        padding: 0;
                        border: none;
                        background: transparent;
                        color: inherit;
                        opacity: 0.65;
                        cursor: pointer;
                        font-size: 0.85rem;
                        line-height: 1;
                        border-radius: 4px;
                    }
                    .dex-research-banner-close:hover {
                        opacity: 1;
                        background: rgba(255, 255, 255, 0.08);
                    }

                    .dex-main-panel {
                        display: flex;
                        flex-direction: column;
                        gap: 1rem;
                        min-width: 0;
                        padding: clamp(0.4rem, 1.8vw, 0.5rem);
                        background: linear-gradient(180deg, rgba(8, 14, 26, 0.94), rgba(5, 10, 20, 0.94));
                        border: 1px solid rgba(255,255,255,0.05);
                        border-radius: clamp(20px, 4vw, 28px);
                        box-shadow: inset 0 1px 0 rgba(255,255,255,0.02);
                        position: relative;
                        overflow: hidden;
                    }

                    .dex-bot-header {
                        display: flex;
                        align-items: center;
                        justify-content: space-between;
                        gap: 1rem;
                        flex-wrap: wrap;
                        padding: clamp(0.85rem, 2.8vw, 1rem) clamp(0.85rem, 3vw, 1.2rem);
                        background: linear-gradient(135deg, rgba(8, 14, 26, 0.97), rgba(10, 20, 36, 0.95));
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: clamp(16px, 4vw, 20px);
                    }

                    .dex-pair-icon {
                        width: 42px;
                        height: 42px;
                        border-radius: 12px;
                        background: linear-gradient(135deg, #00b2fc, #006b50);
                        display: grid;
                        place-items: center;
                        color: #051510;
                        font-weight: 800;
                        font-size: 0.82rem;
                        flex-shrink: 0;
                    }

                    .dex-pair-name {
                        color: #f8fafc;
                        font-weight: 800;
                        font-size: clamp(1rem, 3.2vw, 1.15rem);
                        letter-spacing: -0.01em;
                    }

                    .dex-pair-sub {
                        color: rgba(148, 163, 184, 0.7);
                        font-size: 0.76rem;
                        margin-top: 0.12rem;
                    }

                    .dex-price-block {
                        text-align: right;
                    }

                    .dex-live-price {
                        color: #f8fafc;
                        font-size: clamp(1.2rem, 4.4vw, 1.65rem);
                        font-weight: 800;
                        font-family: "IBM Plex Mono", monospace;
                        letter-spacing: -0.03em;
                        line-height: 1;
                        text-shadow: 0 0 20px rgba(0, 178, 252, 0.14);
                    }

                    .dex-live-price.positive { color: #3fcf9b; }
                    .dex-live-price.negative { color: #ff7070; }

                    .dex-header-chips {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.6rem;
                    }

                    .dex-chip {
                        padding: 0.32rem 0.7rem;
                        background: rgba(255,255,255,0.04);
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 8px;
                        display: flex;
                        flex-direction: column;
                        align-items: center;
                        min-width: 72px;
                    }

                    .dex-chip-lbl {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.66rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.05em;
                    }

                    .dex-chip-val {
                        color: #f8fafc;
                        font-size: 0.84rem;
                        font-weight: 700;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-tab-nav {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.35rem;
                        padding: 0.55rem;
                        background: rgba(4, 8, 18, 0.92);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 20px;
                        min-width: 0;
                    }

                    .dex-tab-btn {
                        min-width: 132px;
                        padding: 0.78rem 1.55rem;
                        border-radius: 18px;
                        border: 1px solid transparent;
                        background: transparent;
                        color: rgba(148, 163, 184, 0.65);
                        font-size: 0.84rem;
                        font-weight: 700;
                        cursor: pointer;
                        transition: background 150ms ease, color 150ms ease, border-color 150ms ease, transform 120ms ease;
                        white-space: nowrap;
                        letter-spacing: 0.01em;
                        text-align: center;
                    }

                    .dex-tab-btn:hover {
                        background: rgba(255,255,255,0.05);
                        color: #e2e8f0;
                        border-color: rgba(255,255,255,0.06);
                        transform: translateY(-1px);
                    }

                    .dex-tab-btn.active {
                        background: linear-gradient(135deg, rgba(0, 178, 252, 0.112), rgba(0, 178, 252, 0.056));
                        color: #00b2fc;
                        border-color: rgba(0, 178, 252, 0.21);
                        box-shadow: 0 1px 8px rgba(0, 178, 252, 0.084);
                    }

                    .dex-chart-wrap {
                        background: transparent;
                        border: 0;
                        border-radius: 0;
                        overflow: hidden;
                        min-width: 0;
                    }

                    /* ── Chart + breakdown row ─────────────────────────────── */
                    .dex-chart-row {
                        display: grid;
                        grid-template-columns: minmax(0, 1fr) 272px;
                        gap: 0.75rem;
                        align-items: start;
                        min-width: 0;
                    }

                    .dex-breakdown {
                        display: flex;
                        flex-direction: column;
                        gap: 0.7rem;
                        padding: 0.9rem 0.95rem;
                        border-radius: 16px;
                        background: linear-gradient(180deg, rgba(15, 23, 42, 0.72), rgba(15, 23, 42, 0.5));
                        border: 1px solid rgba(255, 255, 255, 0.06);
                        min-width: 0;
                    }
                    .dex-breakdown-head {
                        display: flex;
                        flex-direction: column;
                        gap: 0.15rem;
                    }
                    .dex-breakdown-title {
                        font-size: 0.82rem;
                        font-weight: 700;
                        color: var(--text-light, #f8fafc);
                    }
                    .dex-breakdown-scope {
                        font-size: 0.68rem;
                        letter-spacing: 0.05em;
                        text-transform: uppercase;
                        color: var(--text-muted, #94a3b8);
                    }
                    .dex-breakdown-empty {
                        font-size: 0.76rem;
                        color: var(--text-muted, #94a3b8);
                        padding: 0.6rem 0;
                    }

                    /* Win/loss ratio meter. A 2px surface gap separates the two
                       fills so they never read as one continuous bar. */
                    .dex-meter {
                        display: flex;
                        gap: 2px;
                        height: 10px;
                        border-radius: 999px;
                        overflow: hidden;
                        background: rgba(148, 163, 184, 0.14);
                    }
                    .dex-meter-fill { height: 100%; }
                    .dex-meter-fill.is-win  { background: #6ee7b7; }
                    .dex-meter-fill.is-loss { background: #f43f5e; }

                    .dex-breakdown-legend {
                        display: flex;
                        flex-direction: column;
                        gap: 0.3rem;
                    }
                    .dex-legend-row {
                        display: flex;
                        align-items: center;
                        gap: 0.45rem;
                        font-size: 0.74rem;
                    }
                    .dex-legend-dot {
                        width: 8px;
                        height: 8px;
                        border-radius: 50%;
                        flex-shrink: 0;
                    }
                    .dex-legend-dot.is-win  { background: #6ee7b7; }
                    .dex-legend-dot.is-loss { background: #f43f5e; }
                    .dex-legend-lbl {
                        color: var(--text-muted, #94a3b8);
                        flex: 1;
                        min-width: 0;
                    }
                    .dex-legend-val {
                        color: var(--text-light, #f8fafc);
                        font-weight: 600;
                        font-variant-numeric: tabular-nums;
                    }

                    .dex-breakdown-table {
                        display: flex;
                        flex-direction: column;
                        border-top: 1px solid rgba(255, 255, 255, 0.06);
                    }
                    .dex-bd-row {
                        display: flex;
                        align-items: center;
                        justify-content: space-between;
                        gap: 0.5rem;
                        padding: 0.42rem 0;
                        font-size: 0.74rem;
                        border-bottom: 1px solid rgba(255, 255, 255, 0.04);
                    }
                    .dex-bd-row:last-child { border-bottom: 0; }
                    .dex-bd-key { color: var(--text-muted, #94a3b8); }
                    .dex-bd-val {
                        color: var(--text-light, #f8fafc);
                        font-weight: 700;
                        font-variant-numeric: tabular-nums;
                    }
                    .dex-bd-val.is-pos { color: #6ee7b7; }
                    .dex-bd-val.is-neg { color: #f43f5e; }

                    @media (max-width: 1200px) {
                        .dex-chart-row { grid-template-columns: minmax(0, 1fr); }
                    }

                    .dex-indicator-strip {
                        display: grid;
                        grid-template-columns: repeat(6, minmax(0, 1fr));
                        gap: 0.42rem;
                        padding: 0.45rem 0 0;
                        background: transparent;
                        border-top: 0;
                    }

                    .dex-ind-chip {
                        padding: 0.38rem 0.5rem;
                        background: rgba(255,255,255,0.022);
                        border: 1px solid rgba(255,255,255,0.045);
                        border-radius: 9px;
                        transition: border-color 150ms ease, background 150ms ease;
                        min-width: 0;
                    }

                    .dex-ind-chip:hover {
                        background: rgba(255,255,255,0.035);
                        border-color: rgba(255,255,255,0.08);
                    }

                    .dex-ind-chip.bullish {
                        border-color: rgba(63, 207, 155, 0.2);
                        background: rgba(63, 207, 155, 0.04);
                    }

                    .dex-ind-chip.bearish {
                        border-color: rgba(255, 112, 112, 0.2);
                        background: rgba(255, 112, 112, 0.04);
                    }

                    .dex-ind-lbl {
                        color: rgba(148, 163, 184, 0.5);
                        font-size: 0.58rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.07em;
                        white-space: nowrap;
                        overflow: hidden;
                        text-overflow: ellipsis;
                    }

                    .dex-ind-val {
                        color: #f8fafc;
                        font-size: 0.76rem;
                        font-weight: 700;
                        font-family: "IBM Plex Mono", monospace;
                        margin-top: 0.08rem;
                        white-space: nowrap;
                        overflow: hidden;
                        text-overflow: ellipsis;
                    }

                    .dex-ind-val.bullish { color: #3fcf9b; }
                    .dex-ind-val.bearish { color: #ff7070; }
                    .dex-ind-val.neutral { color: #60a5fa; }

                    .dex-indicators-grid {
                        display: grid;
                        grid-template-columns: repeat(3, minmax(0, 1fr));
                        gap: 0.75rem;
                        padding: clamp(0.8rem, 2.8vw, 1rem);
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                    }

                    .dex-big-ind {
                        padding: 1rem 1.1rem;
                        background: rgba(255,255,255,0.025);
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 12px;
                        transition: border-color 150ms ease, box-shadow 150ms ease;
                    }

                    .dex-big-ind:hover {
                        border-color: rgba(255,255,255,0.12);
                        box-shadow: 0 2px 12px rgba(0,0,0,0.2);
                    }

                    .dex-big-ind.bullish {
                        border-color: rgba(63, 207, 155, 0.2);
                        background: rgba(63, 207, 155, 0.04);
                    }

                    .dex-big-ind.bearish {
                        border-color: rgba(255, 112, 112, 0.2);
                        background: rgba(255, 112, 112, 0.04);
                    }

                    .dex-big-ind-lbl {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.72rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.08em;
                        margin-bottom: 0.4rem;
                    }

                    .dex-big-ind-val {
                        color: #f8fafc;
                        font-size: 1.55rem;
                        font-weight: 800;
                        font-family: "IBM Plex Mono", monospace;
                        letter-spacing: -0.03em;
                        line-height: 1;
                    }

                    .dex-big-ind-val.bullish { color: #3fcf9b; }
                    .dex-big-ind-val.bearish { color: #ff7070; }

                    .dex-big-ind-sub {
                        color: rgba(148, 163, 184, 0.45);
                        font-size: 0.75rem;
                        margin-top: 0.3rem;
                    }

                    .dex-history-table {
                        width: 100%;
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                        overflow-x: auto;
                        overflow-y: hidden;
                        -webkit-overflow-scrolling: touch;
                    }

                    .dex-history-head {
                        display: grid;
                        grid-template-columns: 0.7fr 0.8fr 1fr 1fr 1.1fr 1.1fr 1.3fr;
                        gap: 0.5rem;
                        padding: 0.7rem 1rem;
                        background: rgba(255,255,255,0.03);
                        border-bottom: 1px solid rgba(255,255,255,0.06);
                        min-width: 48rem;
                    }

                    .dex-history-head span {
                        color: rgba(148, 163, 184, 0.5);
                        font-size: 0.7rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.06em;
                    }

                    .dex-history-row {
                        display: grid;
                        grid-template-columns: 0.7fr 0.8fr 1fr 1fr 1.1fr 1.1fr 1.3fr;
                        gap: 0.5rem;
                        padding: 0.65rem 1rem;
                        border-bottom: 1px solid rgba(255,255,255,0.04);
                        transition: background 120ms ease;
                        min-width: 48rem;
                    }

                    .dex-history-row:nth-child(even) {
                        background: rgba(255,255,255,0.012);
                    }

                    .dex-history-row:hover {
                        background: rgba(255,255,255,0.04);
                    }

                    .dex-history-row span {
                        color: #cbd5e1;
                        font-size: 0.82rem;
                        font-family: "IBM Plex Mono", monospace;
                        display: flex;
                        align-items: center;
                    }

                    .dex-history-row span.profit-pos { color: #3fcf9b; }
                    .dex-history-row span.profit-neg { color: #ff7070; }
                    .dex-history-row span.side-buy { color: #3fcf9b; font-weight: 700; }
                    .dex-history-row span.side-sell { color: #ff7070; font-weight: 700; }

                    /* ── Historic view: performance summary strip ───────── */
                    .dex-hist-summary {
                        display: grid;
                        grid-template-columns: repeat(auto-fit, minmax(8.5rem, 1fr));
                        gap: 0.6rem;
                        margin-bottom: 1rem;
                    }

                    .dex-hist-stat {
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 12px;
                        padding: 0.7rem 0.85rem;
                    }

                    .dex-hist-stat-lbl {
                        color: rgba(148, 163, 184, 0.6);
                        font-size: 0.66rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.06em;
                        margin-bottom: 0.3rem;
                    }

                    .dex-hist-stat-val {
                        color: #e2e8f0;
                        font-size: 1.05rem;
                        font-weight: 700;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-hist-stat-val.pos { color: #00b2fc; }
                    .dex-hist-stat-val.neg { color: #ff7070; }
                    .dex-hist-stat-val.warn { color: #f5b14c; }

                    .dex-hist-section-title {
                        display: flex;
                        align-items: center;
                        justify-content: space-between;
                        margin: 1.2rem 0 0.6rem;
                        color: rgba(226, 232, 240, 0.92);
                        font-size: 0.82rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.05em;
                    }

                    .dex-hist-section-title .dex-hist-count {
                        font-size: 0.72rem;
                        font-weight: 600;
                        color: rgba(148, 163, 184, 0.7);
                        text-transform: none;
                        letter-spacing: 0;
                    }

                    .dex-hist-section-title .dex-hist-count.err {
                        color: #ff7070;
                    }

                    /* ── Historic view: technical events / API errors ───── */
                    .dex-events-panel {
                        width: 100%;
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                        overflow: hidden;
                    }

                    .dex-event-row {
                        display: grid;
                        grid-template-columns: 6.5rem 7rem 1fr 8.5rem;
                        gap: 0.6rem;
                        padding: 0.6rem 1rem;
                        border-bottom: 1px solid rgba(255,255,255,0.04);
                        align-items: baseline;
                        min-width: 38rem;
                    }

                    .dex-event-row:nth-child(even) {
                        background: rgba(255,255,255,0.012);
                    }

                    .dex-event-row.is-error {
                        background: rgba(255, 112, 112, 0.06);
                    }

                    .dex-event-badge {
                        font-size: 0.7rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.04em;
                        padding: 0.15rem 0.45rem;
                        border-radius: 6px;
                        text-align: center;
                        align-self: center;
                    }

                    .dex-event-badge.ok {
                        color: #00b2fc;
                        background: rgba(0, 178, 252, 0.084);
                    }

                    .dex-event-badge.err {
                        color: #ff7070;
                        background: rgba(255, 112, 112, 0.14);
                    }

                    .dex-event-badge.neutral {
                        color: rgba(148, 163, 184, 0.85);
                        background: rgba(148, 163, 184, 0.12);
                    }

                    .dex-event-ctx {
                        color: #cbd5e1;
                        font-size: 0.78rem;
                        font-family: "IBM Plex Mono", monospace;
                        align-self: center;
                    }

                    .dex-event-reason {
                        color: rgba(226, 232, 240, 0.85);
                        font-size: 0.8rem;
                        line-height: 1.35;
                        word-break: break-word;
                    }

                    .dex-event-reason.err { color: #ffb4b4; }

                    .dex-event-reason .dex-event-muted {
                        color: rgba(148, 163, 184, 0.55);
                        font-style: italic;
                    }

                    .dex-event-time {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.74rem;
                        font-family: "IBM Plex Mono", monospace;
                        text-align: right;
                        align-self: center;
                    }

                    .dex-trade-panel {
                        display: grid;
                        grid-template-columns: 1fr 1fr;
                        gap: 0.85rem;
                    }

                    .dex-trade-card {
                        padding: clamp(0.95rem, 3vw, 1.2rem);
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                    }

                    .dex-trade-card.buy {
                        border-color: rgba(0, 178, 252, 0.126);
                    }

                    .dex-trade-card.sell {
                        border-color: rgba(255, 90, 90, 0.18);
                    }

                    .dex-trade-title {
                        font-weight: 700;
                        font-size: 1rem;
                        margin-bottom: 1rem;
                    }

                    .dex-trade-title.buy { color: #00b2fc; }
                    .dex-trade-title.sell { color: #ff7070; }

                    .dex-trade-input {
                        width: 100%;
                        padding: 0.75rem 1rem;
                        background: rgba(255,255,255,0.04);
                        border: 1px solid rgba(255,255,255,0.1);
                        border-radius: 10px;
                        color: #f8fafc;
                        font-size: 0.95rem;
                        font-family: "IBM Plex Mono", monospace;
                        margin-bottom: 0.75rem;
                        box-sizing: border-box;
                    }

                    .dex-trade-input:focus {
                        outline: none;
                        border-color: rgba(0, 178, 252, 0.28);
                    }

                    .dex-trade-btn {
                        width: 100%;
                        min-width: 180px;
                        padding: 1rem 1.7rem;
                        border: none;
                        border-radius: 22px;
                        font-size: 0.9rem;
                        font-weight: 700;
                        cursor: pointer;
                        transition: opacity 120ms ease, transform 80ms ease, box-shadow 140ms ease;
                    }

                    .dex-trade-btn:hover {
                        box-shadow: 0 10px 26px rgba(0,0,0,0.18);
                    }

                    .dex-trade-btn:active {
                        transform: scale(0.98);
                    }

                    .dex-trade-btn.buy {
                        background: linear-gradient(135deg, #00b2fc, #00a07a);
                        color: #051510;
                    }

                    .dex-trade-btn.sell {
                        background: linear-gradient(135deg, #ff6060, #cc3333);
                        color: #fff;
                    }

                    .dex-trade-status {
                        font-size: 0.78rem;
                        margin-top: 0.5rem;
                        color: rgba(148, 163, 184, 0.8);
                    }

                    .dex-research-grid {
                        display: grid;
                        grid-template-columns: repeat(2, minmax(0, 1fr));
                        gap: 0.85rem;
                    }

                    .dex-research-card {
                        padding: 1rem 1.05rem;
                        background: linear-gradient(135deg, rgba(10, 18, 32, 0.95), rgba(6, 12, 22, 0.98));
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                    }

                    .dex-research-metrics {
                        display: grid;
                        grid-template-columns: repeat(2, minmax(0, 1fr));
                        gap: 0.65rem;
                        margin-top: 0.85rem;
                    }

                    .dex-research-metric {
                        padding: 0.7rem 0.75rem;
                        border-radius: 12px;
                        background: rgba(15, 23, 42, 0.7);
                        border: 1px solid rgba(255,255,255,0.05);
                    }

                    .dex-research-bars {
                        display: flex;
                        flex-direction: column;
                        gap: 0.5rem;
                        margin-top: 0.9rem;
                    }

                    .dex-research-bar {
                        display: grid;
                        grid-template-columns: 120px 1fr 56px;
                        gap: 0.7rem;
                        align-items: center;
                    }

                    .dex-research-fill {
                        height: 10px;
                        border-radius: 999px;
                        background: linear-gradient(90deg, rgba(0, 178, 252, 0.315), rgba(77, 208, 225, 0.9));
                    }

                    /* Research tab action buttons — medium pill style with a
                     * tinted background instead of the saturated trade-button
                     * gradient. Sized between `.dex-workspace-tab` and the
                     * full-width `.dex-trade-btn`: prominent enough to invite
                     * a click but not the visual centerpiece of the panel. */
                    .dex-research-action {
                        display: inline-flex;
                        align-items: center;
                        gap: 0.55rem;
                        padding: 0.7rem 1.5rem;
                        min-width: 200px;
                        justify-content: center;
                        border-radius: 12px;
                        font-size: 0.92rem;
                        font-weight: 600;
                        letter-spacing: 0.01em;
                        cursor: pointer;
                        transition: background 140ms ease, color 140ms ease,
                                    border-color 140ms ease, transform 90ms ease,
                                    box-shadow 140ms ease;
                    }
                    .dex-research-action i {
                        font-size: 0.88rem;
                        opacity: 0.9;
                    }
                    .dex-research-action:hover {
                        transform: translateY(-1px);
                    }
                    .dex-research-action:active {
                        transform: translateY(0);
                    }
                    .dex-research-action.backtest {
                        background: rgba(0, 178, 252, 0.056);
                        color: rgba(140, 235, 195, 0.95);
                        border: 1px solid rgba(0, 178, 252, 0.196);
                    }
                    .dex-research-action.backtest:hover {
                        background: rgba(0, 178, 252, 0.112);
                        color: #aef5d2;
                        border-color: rgba(0, 178, 252, 0.5);
                        box-shadow: 0 6px 16px rgba(0, 178, 252, 0.098);
                    }
                    .dex-research-action.montecarlo {
                        background: rgba(140, 130, 255, 0.08);
                        color: rgba(190, 180, 255, 0.95);
                        border: 1px solid rgba(140, 130, 255, 0.28);
                    }
                    .dex-research-action.montecarlo:hover {
                        background: rgba(140, 130, 255, 0.18);
                        color: #d3ccff;
                        border-color: rgba(140, 130, 255, 0.5);
                        box-shadow: 0 6px 16px rgba(140, 130, 255, 0.16);
                    }
                    .dex-research-action:disabled {
                        cursor: not-allowed;
                        opacity: 0.5;
                        transform: none;
                    }

                    /* Forced same-row layout for Backtest + MC result cards.
                     * `.dex-research-grid` stacks on narrow screens; here we
                     * keep them side-by-side down to 720px, then flow to one
                     * column so a single full-width card still fills the
                     * panel. `minmax(0, 1fr)` lets either child shrink rather
                     * than overflowing the row. */
                    .dex-research-pair {
                        display: grid;
                        grid-template-columns: repeat(2, minmax(0, 1fr));
                        gap: 0.85rem;
                        align-items: start;
                    }
                    @media (max-width: 720px) {
                        .dex-research-pair {
                            grid-template-columns: 1fr;
                        }
                    }

                    /* Loading skeleton shown in the research-tab slot for
                     * whichever kind is currently in flight. Same chrome as
                     * the rich card so the layout doesn't jump when the
                     * result arrives. Animated shimmer on each placeholder. */
                    .dex-research-skeleton {
                        position: relative;
                        padding: 1.15rem 1.2rem 1.2rem 1.5rem;
                        border-radius: 18px;
                        border: 1px solid rgba(255, 255, 255, 0.06);
                        background: linear-gradient(160deg, rgba(13, 22, 38, 0.96), rgba(7, 13, 24, 0.99));
                        box-shadow: 0 18px 40px rgba(0, 0, 0, 0.42);
                        overflow: hidden;
                    }
                    .dex-research-skeleton::before {
                        content: "";
                        position: absolute;
                        left: 0; top: 0; bottom: 0;
                        width: 4px;
                        background: linear-gradient(180deg, rgba(0, 178, 252, 0.7), rgba(77, 208, 225, 0.4));
                        opacity: 0.65;
                    }
                    .dex-research-skeleton__head {
                        display: flex;
                        align-items: center;
                        gap: 0.6rem;
                    }
                    .dex-research-skeleton__spinner {
                        width: 1.05em;
                        height: 1.05em;
                        border: 2px solid rgba(255, 255, 255, 0.18);
                        border-top-color: #00b2fc;
                        border-radius: 50%;
                        animation: dex-research-spin 0.8s linear infinite;
                    }
                    @keyframes dex-research-spin { to { transform: rotate(360deg); } }
                    .dex-research-skeleton__label {
                        color: rgba(203, 213, 225, 0.88);
                        font-size: 0.86rem;
                        font-weight: 600;
                        letter-spacing: 0.02em;
                    }
                    .dex-research-skeleton__hero,
                    .dex-research-skeleton__tile,
                    .dex-research-skeleton__chart {
                        background: linear-gradient(
                            90deg,
                            rgba(255, 255, 255, 0.03) 0%,
                            rgba(255, 255, 255, 0.08) 50%,
                            rgba(255, 255, 255, 0.03) 100%
                        );
                        background-size: 200% 100%;
                        animation: dex-shimmer 1.4s ease-in-out infinite;
                        border-radius: 12px;
                    }
                    @keyframes dex-shimmer {
                        0%   { background-position: 200% 0; }
                        100% { background-position: -200% 0; }
                    }
                    .dex-research-skeleton__hero { height: 78px; margin-top: 0.95rem; }
                    .dex-research-skeleton__grid {
                        display: grid;
                        grid-template-columns: repeat(2, minmax(0, 1fr));
                        gap: 0.55rem;
                        margin-top: 0.9rem;
                    }
                    .dex-research-skeleton__tile { height: 52px; }
                    .dex-research-skeleton__chart { height: 140px; margin-top: 0.8rem; }

                    .dex-workspace {
                        background:
                            radial-gradient(circle at top right, rgba(0, 178, 252, 0.035), transparent 28%),
                            linear-gradient(180deg, rgba(8, 14, 26, 0.97), rgba(5, 10, 20, 0.99));
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 22px;
                        padding: clamp(0.9rem, 3vw, 1.35rem);
                        box-shadow: 0 14px 36px rgba(0,0,0,0.24);
                    }

                    .dex-workspace-tabs {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.5rem;
                        margin-bottom: 1.15rem;
                        padding: 0.4rem;
                        background: rgba(2, 8, 16, 0.55);
                        border: 1px solid rgba(255,255,255,0.05);
                        border-radius: 14px;
                        min-width: 0;
                    }

                    .dex-workspace-tab {
                        min-width: 132px;
                        padding: 0.62rem 1.15rem;
                        border-radius: 10px;
                        border: 1px solid transparent;
                        background: transparent;
                        color: rgba(148, 163, 184, 0.78);
                        font-weight: 700;
                        font-size: 0.86rem;
                        cursor: pointer;
                        transition: transform 120ms ease, border-color 140ms ease, background 140ms ease, color 140ms ease, box-shadow 140ms ease;
                        letter-spacing: 0.01em;
                        text-align: center;
                        text-decoration: none;
                        position: relative;
                    }

                    .dex-workspace-tab:hover {
                        border-color: rgba(0, 178, 252, 0.154);
                        background: rgba(255,255,255,0.04);
                        color: #e2e8f0;
                        transform: translateY(-1px);
                    }

                    .dex-workspace-tab:focus-visible {
                        outline: none;
                        border-color: rgba(0, 178, 252, 0.55);
                        box-shadow: 0 0 0 3px rgba(0, 178, 252, 0.126);
                    }

                    .dex-workspace-tab.active {
                        border-color: rgba(0, 178, 252, 0.294);
                        background: linear-gradient(135deg, rgba(0, 178, 252, 0.14), rgba(0, 178, 252, 0.056));
                        color: #a6e1ff;
                        box-shadow: 0 4px 18px rgba(0, 178, 252, 0.126), inset 0 0 0 1px rgba(0, 178, 252, 0.07);
                    }

                    .dex-workspace-tab.active::after {
                        content: "";
                        position: absolute;
                        left: 18%;
                        right: 18%;
                        bottom: -4px;
                        height: 2px;
                        border-radius: 2px;
                        background: linear-gradient(90deg, transparent, #00b2fc, transparent);
                    }

                    .dex-subtab-bar {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.4rem;
                        margin-bottom: 0.9rem;
                        min-width: 0;
                    }

                    .dex-subtab {
                        min-width: 118px;
                        padding: 0.68rem 1.15rem;
                        border-radius: 18px;
                        border: 1px solid rgba(255,255,255,0.07);
                        background: rgba(255,255,255,0.02);
                        color: rgba(148, 163, 184, 0.65);
                        font-size: 0.8rem;
                        font-weight: 700;
                        cursor: pointer;
                        text-align: center;
                    }

                    .dex-subtab.active {
                        border-color: rgba(0, 178, 252, 0.245);
                        background: rgba(0, 178, 252, 0.056);
                        color: #00b2fc;
                    }

                    .dex-empty-state {
                        display: flex;
                        flex-direction: column;
                        align-items: center;
                        justify-content: center;
                        gap: 0.75rem;
                        min-height: 340px;
                        color: rgba(148, 163, 184, 0.4);
                        font-size: 0.9rem;
                        text-align: center;
                    }

                    .dex-empty-icon {
                        font-size: 2.5rem;
                        opacity: 0.35;
                    }

                    .dex-form-grid {
                        display: grid;
                        grid-template-columns: 1fr 1fr;
                        gap: 0.65rem;
                    }

                    .dex-form-label {
                        display: block;
                        color: rgba(148, 163, 184, 0.6);
                        font-size: 0.72rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.07em;
                        margin-bottom: 0.3rem;
                    }

                    .dex-form-group {
                        display: flex;
                        flex-direction: column;
                    }

                    .dex-form-control {
                        padding: 0.65rem 0.9rem;
                        background: rgba(255,255,255,0.04);
                        border: 1px solid rgba(255,255,255,0.09);
                        border-radius: 10px;
                        color: #f8fafc;
                        font-size: 0.88rem;
                        width: 100%;
                        box-sizing: border-box;
                        transition: border-color 150ms ease, box-shadow 150ms ease;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-form-control:focus {
                        outline: none;
                        border-color: rgba(0, 178, 252, 0.315);
                        box-shadow: 0 0 0 3px rgba(0, 178, 252, 0.056);
                        background: rgba(0, 178, 252, 0.021);
                    }

                    .dex-form-control::placeholder {
                        color: rgba(148, 163, 184, 0.3);
                    }

                    select.dex-form-control option {
                        background: #0f1722;
                        color: #f8fafc;
                    }

                    .dex-section-title {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.72rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.08em;
                        margin-bottom: 0.65rem;
                        display: flex;
                        align-items: center;
                        gap: 0.5rem;
                    }

                    .dex-section-title::after {
                        content: '';
                        flex: 1;
                        height: 1px;
                        background: rgba(255,255,255,0.05);
                    }

                    .dex-section-divider {
                        height: 1px;
                        background: rgba(255,255,255,0.05);
                        margin: 0.85rem 0;
                    }

                    .dex-upsell-overlay {
                        position: fixed;
                        inset: 0;
                        background: rgba(0,0,0,0.7);
                        display: grid;
                        place-items: center;
                        z-index: 1000;
                        backdrop-filter: blur(6px);
                    }

                    .dex-upsell-modal {
                        width: min(860px, calc(100vw - 2rem));
                        max-height: calc(100vh - 4rem);
                        overflow-y: auto;
                        padding: 1.6rem;
                        background: linear-gradient(180deg, rgba(10, 18, 34, 0.99), rgba(6, 12, 24, 1));
                        border: 1px solid rgba(0, 178, 252, 0.14);
                        border-radius: 22px;
                        box-shadow: 0 32px 80px rgba(0,0,0,0.5), 0 0 0 1px rgba(0, 178, 252, 0.056);
                    }

                    .dex-upsell-title {
                        color: #f8fafc;
                        font-size: 1.35rem;
                        font-weight: 800;
                        margin: 0 0 0.5rem;
                    }

                    .dex-close-btn {
                        float: right;
                        background: rgba(255,255,255,0.08);
                        border: none;
                        border-radius: 14px;
                        color: #f8fafc;
                        padding: 0.5rem 0.95rem;
                        cursor: pointer;
                        font-size: 0.85rem;
                    }

                    .dex-badge-success {
                        display: inline-flex;
                        align-items: center;
                        padding: 0.2rem 0.55rem;
                        border-radius: 999px;
                        background: rgba(0, 178, 252, 0.084);
                        color: #00b2fc;
                        font-size: 0.7rem;
                        font-weight: 700;
                        letter-spacing: 0.04em;
                    }

                    .dex-badge-mode {
                        display: inline-flex;
                        align-items: center;
                        padding: 0.2rem 0.55rem;
                        border-radius: 999px;
                        background: rgba(96, 165, 250, 0.12);
                        color: #60a5fa;
                        font-size: 0.7rem;
                        font-weight: 700;
                    }

                    .dex-alert {
                        padding: 0.7rem 0.95rem 0.7rem 1.1rem;
                        border-radius: 10px;
                        background: rgba(0, 178, 252, 0.049);
                        border: 1px solid rgba(0, 178, 252, 0.14);
                        border-left: 3px solid #00b2fc;
                        color: #8fd8ff;
                        font-size: 0.84rem;
                        margin-bottom: 0.85rem;
                        animation: slide-in-down 0.25s ease;
                    }

                    .dex-alert.error {
                        background: rgba(255, 80, 80, 0.07);
                        border-color: rgba(255, 80, 80, 0.2);
                        border-left-color: #ff7070;
                        color: #ffa0a0;
                    }

                    @keyframes slide-in-down {
                        from { opacity: 0; transform: translateY(-6px); }
                        to { opacity: 1; transform: translateY(0); }
                    }

                    .dex-indicator-panel {
                        padding: clamp(0.8rem, 2.8vw, 1rem);
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                    }

                    @media (max-width: 1100px) {
                        .dex-topbar {
                            grid-template-columns: 1fr;
                        }
                        .dex-topbar-identity {
                            align-items: flex-start;
                        }
                        .dex-layout {
                            grid-template-columns: 240px 1fr;
                        }
                        .dex-indicator-strip {
                            grid-template-columns: repeat(3, minmax(0, 1fr));
                        }
                    }

                    @media (max-width: 860px) {
                        .dex-shell {
                            padding-bottom: 3rem;
                        }
                        .dex-topbar-left {
                            flex-direction: column;
                            gap: 0.85rem;
                        }
                        .dex-topbar-copy {
                            max-width: none;
                        }
                        .dex-layout {
                            grid-template-columns: 1fr;
                        }
                        .dex-bot-sidebar {
                            position: static;
                            max-height: none;
                            display: grid;
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                        }
                        .dex-create-btn {
                            grid-column: 1 / -1;
                        }
                        .dex-bot-header {
                            align-items: flex-start;
                        }
                        .dex-price-block {
                            width: 100%;
                            text-align: left;
                        }
                        .dex-topbar-panel-grid {
                            grid-template-columns: 1fr;
                        }
                        .dex-stats-bar {
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                        }
                        .dex-tab-btn,
                        .dex-workspace-tab,
                        .dex-subtab,
                        .dex-trade-btn {
                            min-width: 0;
                            width: 100%;
                        }
                        .dex-indicators-grid {
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                        }
                        .dex-trade-panel {
                            grid-template-columns: 1fr;
                        }
                        .dex-research-grid {
                            grid-template-columns: 1fr;
                        }
                        .dex-research-metrics {
                            grid-template-columns: 1fr;
                        }
                        .dex-research-bar {
                            grid-template-columns: 96px 1fr 44px;
                        }
                        .dex-form-grid {
                            grid-template-columns: 1fr;
                        }
                    }

                    @media (max-width: 640px) {
                        .dex-shell {
                            border-radius: 0;
                            border-left: 0;
                            border-right: 0;
                            padding-left: 0.4rem;
                            padding-right: 0.4rem;
                        }
                        .dex-topbar {
                            gap: 0.8rem;
                            margin-bottom: 0.9rem;
                        }
                        .dex-topbar-identity {
                            gap: 0.75rem;
                        }
                        .dex-topbar-mark {
                            width: 46px;
                            height: 46px;
                            border-radius: 14px;
                            font-size: 1rem;
                        }
                        .dex-topbar-meta {
                            gap: 0.6rem;
                            margin-top: 0.75rem;
                        }
                        .dex-topbar-nav {
                            width: 100%;
                        }
                        .dex-topbar-link {
                            flex: 1 1 100%;
                            justify-content: center;
                            padding: 0.68rem 0.85rem;
                            font-size: 0.78rem;
                        }
                        .dex-stats-bar {
                            gap: 0.65rem;
                        }
                        .dex-stat {
                            padding: 0.85rem 0.85rem 0.85rem 0.95rem;
                        }
                        .dex-stat-val {
                            font-size: 1.28rem;
                        }
                        .dex-bot-sidebar {
                            grid-template-columns: 1fr;
                        }
                        .dex-bot-card:hover {
                            transform: none;
                        }
                        .dex-bot-params {
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                        }
                        .dex-header-chips {
                            display: grid;
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                            width: 100%;
                        }
                        .dex-chip {
                            min-width: 0;
                        }
                        .dex-tab-nav,
                        .dex-workspace-tabs,
                        .dex-subtab-bar {
                            gap: 0.35rem;
                        }
                        .dex-tab-btn,
                        .dex-workspace-tab,
                        .dex-subtab {
                            padding-left: 0.9rem;
                            padding-right: 0.9rem;
                            font-size: 0.78rem;
                        }
                        .dex-indicator-strip {
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                        }
                        .dex-indicators-grid {
                            grid-template-columns: 1fr;
                        }
                        .dex-big-ind {
                            padding: 0.85rem 0.9rem;
                        }
                        .dex-big-ind-val {
                            font-size: 1.25rem;
                        }
                        .dex-history-head,
                        .dex-history-row {
                            min-width: 36rem;
                            padding-left: 0.75rem;
                            padding-right: 0.75rem;
                        }
                        .dex-research-card {
                            padding: 0.85rem 0.9rem;
                        }
                        .dex-research-bar {
                            grid-template-columns: 82px 1fr 40px;
                            gap: 0.5rem;
                        }
                        .dex-trade-input {
                            padding: 0.68rem 0.85rem;
                            font-size: 0.9rem;
                        }
                        .dex-trade-btn {
                            min-width: 0;
                            padding: 0.9rem 1.1rem;
                        }
                        .dex-upsell-modal {
                            width: min(860px, calc(100vw - 1rem));
                            max-height: calc(100vh - 1rem);
                            padding: 1rem;
                            border-radius: 18px;
                        }
                    }

                    @media (max-width: 480px) {
                        .dex-shell {
                            padding-left: 0.25rem;
                            padding-right: 0.25rem;
                        }
                        .dex-topbar,
                        .dex-main-panel,
                        .dex-workspace {
                            border-radius: 16px;
                        }
                        .dex-stats-bar {
                            grid-template-columns: 1fr;
                        }
                        .dex-bot-header {
                            gap: 0.8rem;
                        }
                        .dex-header-chips {
                            grid-template-columns: 1fr;
                        }
                        .dex-tab-btn,
                        .dex-workspace-tab,
                        .dex-subtab,
                        .dex-trade-btn {
                            border-radius: 14px;
                        }
                        .dex-indicator-strip {
                            grid-template-columns: 1fr;
                        }
                        .dex-history-head,
                        .dex-history-row {
                            min-width: 33rem;
                        }
                    }

                    /* ── Cockpit (greeting + KPIs + actions) ──────────────────────── */
                    .dex-cockpit {
                        display: grid;
                        grid-template-columns: minmax(0, 1fr);
                        gap: 1rem;
                        padding: 1.25rem 1.4rem;
                        border-radius: 20px;
                        background: linear-gradient(135deg, rgba(16, 185, 129, 0.06), rgba(15, 23, 42, 0.65));
                        border: 1px solid rgba(255, 255, 255, 0.08);
                    }
                    .dex-cockpit-row {
                        display: flex;
                        flex-wrap: wrap;
                        align-items: center;
                        gap: 0.75rem;
                        justify-content: space-between;
                    }
                    .dex-cockpit-greeting {
                        display: flex;
                        flex-wrap: wrap;
                        align-items: center;
                        gap: 0.6rem;
                    }
                    .dex-cockpit-hello {
                        font-size: 1.35rem;
                        font-weight: 700;
                        color: var(--text-light, #f8fafc);
                        line-height: 1.1;
                    }
                    .dex-cockpit-divider {
                        width: 4px;
                        height: 4px;
                        border-radius: 50%;
                        background: rgba(255, 255, 255, 0.25);
                    }
                    .dex-cockpit-tier {
                        display: inline-flex;
                        align-items: center;
                        gap: 0.35rem;
                        padding: 0.22rem 0.6rem;
                        border-radius: 999px;
                        background: rgba(99, 102, 241, 0.15);
                        color: #a5b4fc;
                        font-size: 0.8rem;
                        font-weight: 600;
                        letter-spacing: 0.04em;
                    }
                    .dex-cockpit-tier.is-admin {
                        background: rgba(244, 114, 182, 0.16);
                        color: #f9a8d4;
                    }
                    .dex-cockpit-live {
                        display: inline-flex;
                        align-items: center;
                        gap: 0.4rem;
                        padding: 0.22rem 0.6rem;
                        border-radius: 999px;
                        background: rgba(16, 185, 129, 0.12);
                        color: #6ee7b7;
                        font-size: 0.78rem;
                        font-weight: 600;
                        letter-spacing: 0.04em;
                        text-transform: uppercase;
                    }
                    .dex-cockpit-live.is-idle {
                        background: rgba(148, 163, 184, 0.12);
                        color: #cbd5e1;
                    }
                    .dex-cockpit-live::before {
                        content: "";
                        display: inline-block;
                        width: 8px;
                        height: 8px;
                        border-radius: 50%;
                        background: currentColor;
                        box-shadow: 0 0 0 4px rgba(16, 185, 129, 0.18);
                        animation: dex-pulse 2s infinite;
                    }
                    .dex-cockpit-live.is-idle::before {
                        animation: none;
                        box-shadow: none;
                        opacity: 0.6;
                    }
                    @keyframes dex-pulse {
                        0%, 100% { box-shadow: 0 0 0 4px rgba(16, 185, 129, 0.18); }
                        50%      { box-shadow: 0 0 0 6px rgba(16, 185, 129, 0.05); }
                    }

                    .dex-cockpit-kpis {
                        display: grid;
                        grid-template-columns: repeat(6, minmax(0, 1fr));
                        gap: 0.7rem;
                    }
                    /* Period filter row above the stat cards. */
                    .dex-cockpit-toolbar {
                        display: flex;
                        align-items: center;
                        flex-wrap: wrap;
                        gap: 0.6rem;
                    }
                    .dex-toolbar-note {
                        font-size: 0.72rem;
                        color: var(--text-muted, #94a3b8);
                    }
                    .dex-kpi-period {
                        display: inline-flex;
                        gap: 2px;
                        padding: 3px;
                        border-radius: 10px;
                        background: rgba(15, 23, 42, 0.6);
                        border: 1px solid rgba(255, 255, 255, 0.06);
                    }
                    .dex-period-btn {
                        appearance: none;
                        border: 0;
                        background: transparent;
                        color: var(--text-muted, #94a3b8);
                        font-size: 0.74rem;
                        font-weight: 700;
                        letter-spacing: 0.02em;
                        padding: 0.3rem 0.66rem;
                        border-radius: 7px;
                        cursor: pointer;
                        line-height: 1;
                        transition: background 0.12s ease, color 0.12s ease;
                    }
                    .dex-period-btn:hover { color: #e2e8f0; }
                    .dex-period-btn.active {
                        background: rgba(16, 185, 129, 0.16);
                        color: #6ee7b7;
                    }
                    .dex-kpi {
                        position: relative;
                        display: flex;
                        flex-direction: column;
                        gap: 0.35rem;
                        padding: 0.95rem 1.05rem;
                        border-radius: 16px;
                        background: linear-gradient(180deg, rgba(15, 23, 42, 0.72), rgba(15, 23, 42, 0.5));
                        border: 1px solid rgba(255, 255, 255, 0.06);
                        overflow: hidden;
                        transition: transform 0.12s ease, border-color 0.15s ease, box-shadow 0.15s ease;
                    }
                    .dex-kpi::before {
                        content: "";
                        position: absolute;
                        inset: 0 auto 0 0;
                        width: 3px;
                        background: linear-gradient(180deg, #34d399, #10b981);
                        opacity: 0.55;
                    }
                    .dex-kpi:hover {
                        transform: translateY(-2px);
                        border-color: rgba(255, 255, 255, 0.14);
                        box-shadow: 0 12px 26px rgba(0, 0, 0, 0.28);
                    }
                    .dex-kpi-label {
                        font-size: 0.72rem;
                        letter-spacing: 0.06em;
                        text-transform: uppercase;
                        color: var(--text-muted, #94a3b8);
                    }
                    .dex-kpi-value {
                        font-size: 1.55rem;
                        font-weight: 800;
                        color: var(--text-light, #f8fafc);
                        line-height: 1.1;
                        font-variant-numeric: tabular-nums;
                    }
                    .dex-kpi-value.is-positive { color: #34d399; }
                    .dex-kpi-value.is-negative { color: #f87171; }
                    .dex-kpi-trend {
                        display: inline-flex;
                        align-items: center;
                        gap: 0.35rem;
                        align-self: flex-start;
                        padding: 0.18rem 0.5rem;
                        border-radius: 999px;
                        font-size: 0.72rem;
                        font-weight: 600;
                        letter-spacing: 0.01em;
                        background: rgba(148, 163, 184, 0.12);
                        color: #cbd5e1;
                    }
                    .dex-kpi--loading { gap: 0.5rem; }
                    .dex-kpi-skel {
                        display: block;
                        background: linear-gradient(
                            90deg,
                            rgba(255, 255, 255, 0.03) 0%,
                            rgba(255, 255, 255, 0.08) 50%,
                            rgba(255, 255, 255, 0.03) 100%
                        );
                        background-size: 200% 100%;
                        animation: dex-shimmer 1.4s ease-in-out infinite;
                        border-radius: 7px;
                    }
                    .dex-kpi-skel--label { width: 55%; height: 0.7rem; }
                    .dex-kpi-skel--value { width: 72%; height: 1.5rem; margin: 0.2rem 0; }
                    .dex-kpi-skel--trend { width: 40%; height: 1rem; border-radius: 999px; }
                    .dex-kpi-trend.up   { background: rgba(16, 185, 129, 0.14); color: #6ee7b7; }
                    .dex-kpi-trend.down { background: rgba(248, 113, 113, 0.14); color: #fca5a5; }
                    .dex-kpi-trend i { font-size: 0.66rem; }
                    .dex-kpi-meta {
                        font-size: 0.78rem;
                        color: var(--text-muted, #94a3b8);
                    }
                    /* Stat-card trend sparkline: sits flush at the card's foot,
                       stretched to full width. Decorative reinforcement only —
                       the value and trend pill above carry the actual reading. */
                    .dex-kpi-spark {
                        display: block;
                        width: 100%;
                        height: 26px;
                        margin-top: auto;
                        overflow: visible;
                    }

                    .dex-cockpit-actions {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.5rem;
                    }
                    .dex-cta {
                        appearance: none;
                        border: 1px solid rgba(255, 255, 255, 0.1);
                        background: rgba(255, 255, 255, 0.03);
                        color: var(--text-light, #f8fafc);
                        padding: 0.55rem 0.95rem;
                        border-radius: 10px;
                        font-size: 0.88rem;
                        font-weight: 600;
                        cursor: pointer;
                        text-decoration: none;
                        display: inline-flex;
                        align-items: center;
                        gap: 0.45rem;
                        transition: background 0.15s, border-color 0.15s, transform 0.05s;
                    }
                    .dex-cta:hover {
                        background: rgba(255, 255, 255, 0.07);
                        border-color: rgba(255, 255, 255, 0.18);
                    }
                    .dex-cta:active { transform: translateY(1px); }
                    .dex-cta--primary {
                        background: linear-gradient(135deg, #10b981, #059669);
                        border-color: transparent;
                        color: #04130a;
                    }
                    .dex-cta--primary:hover {
                        background: linear-gradient(135deg, #34d399, #10b981);
                    }
                    .dex-cta--ghost { color: var(--text-muted, #94a3b8); }

                    /* Six across only while each card still has room for a long
                       currency value (e.g. +$125,245.30); 3×2 below that. */
                    @media (max-width: 1440px) {
                        .dex-cockpit-kpis { grid-template-columns: repeat(3, minmax(0, 1fr)); }
                    }
                    @media (max-width: 780px) {
                        .dex-cockpit-kpis { grid-template-columns: repeat(2, minmax(0, 1fr)); }
                    }
                    @media (max-width: 560px) {
                        .dex-cockpit { padding: 1rem; }
                        .dex-cockpit-hello { font-size: 1.15rem; }
                        .dex-kpi { padding: 0.7rem 0.8rem; }
                        .dex-kpi-value { font-size: 1.3rem; }
                        .dex-cta { padding: 0.5rem 0.8rem; font-size: 0.82rem; }
                        .dex-period-btn { padding: 0.26rem 0.5rem; font-size: 0.68rem; }
                        .dex-toolbar-note { display: none; }
                    }
"#;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct Bot {
    id: String,
    name: String,
    symbol: String,
    broker: Option<String>,
    is_active: bool,
    simulation_mode: bool,
    profit: Option<f64>,
    total_trades: Option<i32>,
    winning_trades: Option<i32>,
    /// User-chosen label for the saved API credential (e.g. "real binance" vs
    /// "test binance"). Shown on the bot card so the user can tell at a glance
    /// which keys are driving the bot — without this it's easy to follow a
    /// leader with the wrong (unfunded) account and silently trade nothing.
    #[serde(default)]
    credential_label: Option<String>,
}

/// Venue name for a bot. Wallet venues (the DEX route or perps protocol the
/// engine picked) all read as "Your wallet".
fn venue_display(language: Language, broker: Option<&str>) -> String {
    match broker.map(str::trim).filter(|b| !b.is_empty()) {
        None => "—".to_string(),
        Some(b) if crate::components::bot_form::is_wallet_venue(b) => {
            t(language, "wizard.venue.wallet").to_string()
        }
        Some(b) => crate::pages::bot_wizard::exchange_label(b),
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BrokerInfo {
    slug: String,
    name: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct CurrentUserResponse {
    #[serde(default)]
    username: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    tier: i32,
    #[serde(default)]
    is_admin: bool,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    two_factor_enabled: bool,
    #[serde(default)]
    email_two_factor_enabled: bool,
    #[serde(default)]
    totp_enabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AdminUserRow {
    #[serde(default)]
    id: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    tier: i32,
    #[serde(default)]
    is_active: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BusinessMetricMonth {
    #[serde(default)]
    month: String,
    #[serde(default)]
    revenue_net: f64,
    #[serde(default)]
    mrr: f64,
    #[serde(default)]
    arr: f64,
    #[serde(default)]
    churn_rate: f64,
    #[serde(default)]
    active_subscriptions: i32,
    #[serde(default)]
    new_subscriptions: i32,
    #[serde(default)]
    trials_started: i32,
    #[serde(default)]
    trials_converted: i32,
    gross_margin: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Stats {
    total_bots: usize,
    active_bots: usize,
    total_profit: f64,
    win_rate: f64,
}

/// Account-wide activity summary from `GET /api/account/activity`: realized P&L
/// bucketed by recency plus current open positions & their dollar exposure.
/// Powers the cockpit's period-P&L toggle and open-positions card. Every field
/// defaults so a partial/empty response never breaks the dashboard.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AccountActivity {
    #[serde(default)]
    periods: ActivityPeriods,
    /// Trailing 30 UTC days of realized activity, oldest first — the series
    /// behind the stat-card sparklines.
    #[serde(default)]
    daily: Vec<DailyPoint>,
    #[serde(default)]
    open_positions: u32,
    #[serde(default)]
    exposure_usd: f64,
}

/// Realized totals for each window the P&L toggle offers.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct ActivityPeriods {
    #[serde(default)]
    today: PeriodStats,
    #[serde(default)]
    week: PeriodStats,
    #[serde(default)]
    month: PeriodStats,
    #[serde(default)]
    all: PeriodStats,
}

/// Realized-trade totals for one window, incl. the win/loss split that feeds
/// the breakdown panel.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct PeriodStats {
    #[serde(default)]
    pnl: f64,
    #[serde(default)]
    trades: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    losses: u32,
    #[serde(default)]
    avg_win: f64,
    #[serde(default)]
    avg_loss: f64,
    /// `None` when there are no losing trades — profit factor is undefined, not
    /// infinite, and the UI renders it as "--" rather than inventing a number.
    #[serde(default)]
    profit_factor: Option<f64>,
    #[serde(default)]
    win_rate: f64,
}

/// One UTC day of realized activity.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct DailyPoint {
    #[serde(default)]
    pnl: f64,
    /// Running cumulative P&L across the window — the equity-style sparkline.
    #[serde(default)]
    cum_pnl: f64,
    #[serde(default)]
    trades: u32,
}

impl AccountActivity {
    /// Realized totals for a given period selection.
    fn for_period(&self, period: PnlPeriod) -> &PeriodStats {
        match period {
            PnlPeriod::Today => &self.periods.today,
            PnlPeriod::Week => &self.periods.week,
            PnlPeriod::Month => &self.periods.month,
            PnlPeriod::All => &self.periods.all,
        }
    }

    /// Cumulative-P&L series for the equity sparkline on the P&L card.
    fn cum_series(&self) -> Vec<f64> {
        self.daily.iter().map(|d| d.cum_pnl).collect()
    }

    /// Per-day trade counts for the sparkline on the trades card.
    fn trades_series(&self) -> Vec<f64> {
        self.daily.iter().map(|d| d.trades as f64).collect()
    }
}

/// Selected window for the cockpit's P&L KPI toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PnlPeriod {
    Today,
    Week,
    Month,
    All,
}

impl PnlPeriod {
    const ALL: [PnlPeriod; 4] =
        [PnlPeriod::Today, PnlPeriod::Week, PnlPeriod::Month, PnlPeriod::All];

    /// i18n key for the toggle button label.
    fn label_key(self) -> &'static str {
        match self {
            PnlPeriod::Today => "dashboard.cockpit.period.today",
            PnlPeriod::Week => "dashboard.cockpit.period.week",
            PnlPeriod::Month => "dashboard.cockpit.period.month",
            PnlPeriod::All => "dashboard.cockpit.period.all",
        }
    }

    /// i18n key for the KPI card sub-label (period-scoped realized trades).
    fn meta_key(self) -> &'static str {
        match self {
            PnlPeriod::Today => "dashboard.cockpit.period.meta_today",
            PnlPeriod::Week => "dashboard.cockpit.period.meta_week",
            PnlPeriod::Month => "dashboard.cockpit.period.meta_month",
            PnlPeriod::All => "dashboard.cockpit.period.meta_all",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct AdminOverview {
    total_users: usize,
    active_users: usize,
    active_bots: usize,
    revenue_net: f64,
    mrr: f64,
    arr: f64,
    active_subscriptions: i32,
    trial_conversion: f64,
    churn_rate: f64,
    gross_margin: Option<f64>,
    month: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct Indicators {
    rsi: Option<f64>,
    macd: Option<f64>,
    ema: Option<f64>,
    ema_long: Option<f64>,
    vwap: Option<f64>,
    signal: Option<f64>,
    bollinger_upper: Option<f64>,
    bollinger_lower: Option<f64>,
    tenkan_sen: Option<f64>,
    kijun_sen: Option<f64>,
    senkou_span_a: Option<f64>,
    senkou_span_b: Option<f64>,
    buy_strength: Option<f64>,
    sell_strength: Option<f64>,
    recommendation: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BotPerformanceResponse {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    simulation_mode: bool,
    #[serde(default)]
    performance: BotPerformanceSummary,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BotPerformanceSummary {
    #[serde(default)]
    total_trades: i32,
    #[serde(default)]
    winning_trades: i32,
    #[serde(default)]
    losing_trades: i32,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    total_profit_loss: f64,
    #[serde(default)]
    average_profit_loss: f64,
    #[serde(default)]
    best_trade: f64,
    #[serde(default)]
    worst_trade: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct TradeHistoryItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    order_type: String,
    #[serde(default, deserialize_with = "deserialize_f64_from_any")]
    quantity: f64,
    #[serde(default, deserialize_with = "deserialize_f64_from_any")]
    price: f64,
    #[serde(default, deserialize_with = "deserialize_f64_from_any")]
    total_amount: f64,
    #[serde(default, deserialize_with = "deserialize_optional_f64_from_any")]
    profit_loss: Option<f64>,
    #[serde(default)]
    timestamp: String,
    /// "FILLED" for a confirmed fill, "FAILED" for a rejected/aborted attempt.
    /// Empty for legacy rows (rendered as a normal fill).
    #[serde(default)]
    status: String,
    /// Broker/risk rejection reason on a FAILED row.
    #[serde(default)]
    error_message: Option<String>,
}

impl TradeHistoryItem {
    /// True when this row is a recorded *failed* attempt (broker rejection,
    /// risk denial, etc.) rather than a real fill.
    fn is_failed(&self) -> bool {
        self.status.eq_ignore_ascii_case("FAILED")
    }
}

/// One entry from the bot decision journal (`GET /api/bots/{id}/decisions`).
/// Surfaced in the history tab as a "why no trade" / near-miss diagnostic so an
/// operator can see what a paper bot decided each evaluation even when it
/// produced zero fills. Every field defaults so older/partial rows never break
/// deserialization. Mirrors `BotDecisionItem` on the analytics page.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BotDecisionItem {
    #[serde(default)]
    timestamp: String,
    /// Action code: WARMUP, HOLD, ENTER, EXIT, REBALANCE, TRADE, SUPPRESSED,
    /// REGIME_HOLD, NO_SIGNAL, ERROR.
    #[serde(default)]
    action: String,
    /// Plain-language explanation of the decision.
    #[serde(default)]
    reason: String,
    #[serde(default)]
    recommendation: Option<String>,
    #[serde(default)]
    confidence: Option<String>,
    #[serde(default)]
    rsi: Option<String>,
    #[serde(default)]
    price: Option<String>,
    #[serde(default)]
    trend_ma: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BotDecisionsResponse {
    #[serde(default)]
    decisions: Vec<BotDecisionItem>,
}

/// One order-lifecycle event for a bot, as returned by
/// `GET /api/bots/{bot_id}/orders`. Carries the technical `reason` string
/// recorded when an exchange/broker API rejects or fails an order, so the
/// historic view can surface API error messages — not just successful fills.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BotOrderEvent {
    #[serde(default)]
    event_id: String,
    #[serde(default)]
    order_id: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    metadata: Option<serde_json::Value>,
    #[serde(default)]
    created_at: String,
}

impl BotOrderEvent {
    /// True when this event represents a technical failure / API error
    /// rather than a normal fill or status transition.
    fn is_error(&self) -> bool {
        let s = self.status.to_ascii_lowercase();
        s.contains("reject")
            || s.contains("fail")
            || s.contains("error")
            || s.contains("cancel")
            || s.contains("expire")
    }

    /// Best-effort symbol pulled from the event metadata for context.
    fn symbol(&self) -> Option<String> {
        self.metadata
            .as_ref()
            .and_then(|m| m.get("symbol"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    /// Best-effort side ("buy"/"sell") pulled from the event metadata.
    fn side(&self) -> Option<String> {
        self.metadata
            .as_ref()
            .and_then(|m| m.get("side"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }
}

#[derive(Clone, Debug, Deserialize)]
struct MlPredictionResult {
    success: bool,
    bot_id: String,
    prediction: f64,
    threshold: f64,
    signal: i32,
    direction: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct MlStatusResult {
    success: bool,
    bot_id: String,
    ml_enabled: bool,
    sample_size: usize,
    candle_pattern: Option<String>,
    prediction: Option<f64>,
    threshold: Option<f64>,
    signal: Option<i32>,
    direction: Option<String>,
    feedback_score: i32,
    feedback_label: String,
    last_realized_profit_loss: Option<f64>,
    avg_realized_profit_loss: f64,
    realized_win_rate: f64,
    total_trades: i64,
    winning_trades: i64,
    total_profit_loss: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct MarketDataState {
    price: Option<f64>,
    volume: Option<f64>,
    change_24h: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct CopySource {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    broker: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    simulation_mode: bool,
    #[serde(default)]
    total_trades: i32,
    #[serde(default)]
    winning_trades: i32,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    profit: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
struct HistogramBucket {
    #[serde(default)]
    start: f64,
    #[serde(default)]
    end: f64,
    #[serde(default)]
    count: u32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
struct BacktestRun {
    #[serde(default)]
    id: String,
    #[serde(default)]
    backtest_name: String,
    #[serde(default)]
    start_date: String,
    #[serde(default)]
    end_date: String,
    #[serde(default)]
    initial_balance: f64,
    #[serde(default)]
    final_balance: f64,
    #[serde(default)]
    profit_loss: f64,
    #[serde(default)]
    return_pct: f64,
    #[serde(default)]
    total_trades: u32,
    #[serde(default)]
    round_trips: u32,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    max_drawdown: f64,
    sharpe_ratio: Option<f64>,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    created_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
struct MonteCarloRun {
    #[serde(default)]
    id: String,
    #[serde(default)]
    simulation_name: String,
    #[serde(default)]
    iterations: u32,
    #[serde(default)]
    initial_balance: f64,
    #[serde(default)]
    final_balance_avg: f64,
    #[serde(default)]
    final_balance_std: f64,
    calibrated_mu: Option<f64>,
    calibrated_sigma: Option<f64>,
    final_balance_min: Option<f64>,
    final_balance_p05: Option<f64>,
    final_balance_p25: Option<f64>,
    final_balance_p50: Option<f64>,
    final_balance_p75: Option<f64>,
    final_balance_p95: Option<f64>,
    final_balance_max: Option<f64>,
    #[serde(default)]
    max_drawdown: f64,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    loss_rate: f64,
    sharpe_ratio: Option<f64>,
    #[serde(default)]
    outcome_histogram: Vec<HistogramBucket>,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    created_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct BacktestCreatePayload {
    /// `None` triggers backend PREVIEW mode (no persistence, results returned inline).
    #[serde(skip_serializing_if = "Option::is_none")]
    bot_id: Option<String>,
    backtest_name: String,
    initial_balance: f64,
    start_date: String,
    end_date: String,
    parameters: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct MonteCarloCreatePayload {
    /// `None` triggers backend PREVIEW mode (no persistence, results returned inline).
    #[serde(skip_serializing_if = "Option::is_none")]
    bot_id: Option<String>,
    simulation_name: String,
    iterations: u32,
    initial_balance: f64,
    parameters: serde_json::Value,
    /// `"stochastic"` (legacy default — fast GBM market envelope, ignores
    /// strategy parameters) or `"strategy_replay"` (runs the user's actual
    /// strategy on N synthetic OHLC paths). Bot-form preview defaults to
    /// `strategy_replay` so the user sees how their bot would behave.
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct WalkForwardCreatePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    bot_id: Option<String>,
    initial_balance: f64,
    n_segments: u32,
    parameters: serde_json::Value,
}

/// Payload for the unified research report — the full validation battery
/// (backtest + timing permutation + walk-forward + Monte Carlo) with an
/// APPROVED / REJECTED / NEEDS_MORE_DATA decision.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct ResearchReportCreatePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    bot_id: Option<String>,
    initial_balance: f64,
    n_segments: u32,
    parameters: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct CredentialRow {
    credential_id: String,
    broker: String,
    label: String,
    is_active: bool,
}

// Decrypted broker credential the dashboard fetches when the user clicks
// "Edit" on a saved key. Backend returns it via /api/credentials/:id/reveal
// and audits the access in the credential_vault audit log.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct RevealedCredential {
    credential_id: String,
    broker: String,
    label: String,
    api_key: String,
    secret_key: String,
    #[serde(default)]
    passphrase: Option<String>,
}

// Usage snapshot parsing/formatting is shared with the Profile page — see
// `crate::utils::usage`. Keeping one key list there is what makes both screens list every
// limit the engine actually enforces.

#[derive(Clone, Debug, Default, PartialEq)]
struct RecentInvoice {
    invoice_id: String,
    chain: String,
    token_symbol: String,
    amount_display: String,
    recipient: String,
    expires_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CredentialCreatePayload {
    broker: String,
    label: String,
    api_key: String,
    secret_key: String,
    passphrase: Option<String>,
    is_testnet: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CredentialRotatePayload {
    api_key: String,
    secret_key: String,
    passphrase: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct RiskLimitPayload {
    org_id: Option<String>,
    scope_type: String,
    scope_id: String,
    max_position_size: Option<f64>,
    max_daily_loss: Option<f64>,
    max_notional_per_order: Option<f64>,
    max_daily_notional: Option<f64>,
    max_open_orders: Option<i32>,
    max_leverage: Option<i32>,
    allowed_margin_types: Option<Vec<String>>,
    kill_switch: Option<bool>,
    is_paused: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct RiskLimitResponse {
    max_position_size: Option<f64>,
    max_daily_loss: Option<f64>,
    max_notional_per_order: Option<f64>,
    max_daily_notional: Option<f64>,
    max_open_orders: Option<i32>,
    max_leverage: Option<i32>,
    #[serde(default)]
    allowed_margin_types: Vec<String>,
    kill_switch: Option<bool>,
    is_paused: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct AuditEvent {
    event_id: String,
    actor_id: String,
    action: String,
    resource: String,
    created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct OrderEvent {
    event_id: String,
    status: String,
    #[serde(default)]
    reason: Option<String>,
    created_at: String,
}

#[derive(Clone, Debug, PartialEq)]
struct IndicatorDescriptor {
    name: &'static str,
    category: &'static str,
    description: &'static str,
}

#[component]
pub fn DashboardPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = dashboard_seo(language);
    use_effect(move || apply_seo(&seo_content));
    #[cfg(target_arch = "wasm32")]
    let navigator = use_navigator();

    // Seed identity signals from the synchronous bootstrap hint so the
    // "Session checking…" gate doesn't flash whenever we already have
    // enough info to render the shell. The async fetch in the auth-check
    // effect still runs and corrects any stale fields.
    let bootstrap_hint = bootstrap_user_hint();
    let bootstrap_username = bootstrap_hint
        .as_ref()
        .map(|u| u.username.clone())
        .unwrap_or_default();
    let bootstrap_email = bootstrap_hint
        .as_ref()
        .map(|u| u.email.clone())
        .unwrap_or_default();
    let bootstrap_tier = bootstrap_hint.as_ref().map(|u| u.tier).unwrap_or(0);
    let bootstrap_is_admin = bootstrap_hint.as_ref().map(|u| u.is_admin).unwrap_or(false);
    let bootstrap_email_verified = bootstrap_hint
        .as_ref()
        .map(|u| u.email_verified)
        .unwrap_or(false);
    let bootstrap_two_factor_enabled = bootstrap_hint
        .as_ref()
        .map(|u| u.two_factor_enabled)
        .unwrap_or(false);

    let username = use_signal(move || bootstrap_username);
    let user_email = use_signal(move || bootstrap_email);
    let user_tier = use_signal(move || bootstrap_tier);
    let is_admin_user = use_signal(move || bootstrap_is_admin);
    let user_email_verified = use_signal(move || bootstrap_email_verified);
    let user_two_factor_enabled = use_signal(move || bootstrap_two_factor_enabled);
    let auth_checked = use_signal(|| cfg!(not(target_arch = "wasm32")));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = &auth_checked;

    let bots = use_signal(Vec::<Bot>::new);
    let brokers = use_signal(Vec::<BrokerInfo>::new);
    let mut credentials = use_signal(Vec::<CredentialRow>::new);
    let stats = use_signal(Stats::default);
    // False until the first account fetch resolves, so the KPI row shows a
    // skeleton instead of an all-zero "wiped account" flash on first paint.
    let stats_loaded = use_signal(|| false);
    let indicators = use_signal(Indicators::default);
    // Latest indicators keyed by bot id, so every bot card can show live
    // RSI/MACD/EMA/Signal without first being clicked. `indicators` above
    // stays the single-bot signal that feeds the expanded detail panel.
    let bot_indicators = use_signal(std::collections::HashMap::<String, Indicators>::new);
    let market_data = use_signal(MarketDataState::default);
    // Account-wide activity summary (period P&L + open positions/exposure) that
    // powers the cockpit cards, plus the currently-selected P&L window.
    let mut activity = use_signal(AccountActivity::default);
    let pnl_period = use_signal(|| PnlPeriod::Today);
    let trade_history = use_signal(Vec::<TradeHistoryItem>::new);
    // Decision journal for the selected bot — surfaced in the history tab so a
    // paper bot with zero fills still shows *why* it isn't trading (near misses).
    let bot_decisions = use_signal(Vec::<BotDecisionItem>::new);
    let copy_sources = use_signal(Vec::<CopySource>::new);
    let selected_copy_source_id = use_signal(|| Option::<String>::None);
    let copy_panel_open = use_signal(|| true);
    let backtests = use_signal(Vec::<BacktestRun>::new);
    let simulations = use_signal(Vec::<MonteCarloRun>::new);
    let admin_overview = use_signal(AdminOverview::default);

    let selected_bot_id = use_signal(|| Option::<String>::None);
    // Per-bot action-row visibility. The card's six action buttons stay hidden
    // until the user clicks the card's "Actions" toggle; this holds the set of
    // bot ids whose action row is currently revealed.
    let expanded_actions = use_signal(std::collections::HashSet::<String>::new);
    // Bot ids with an in-flight start/stop request, so the toggle can't be double-fired.
    let toggling_bots = use_signal(std::collections::HashSet::<String>::new);
    // Last start/stop failure per bot, shown on its card until the next try.
    // A bot that silently stays stopped is worse than a visible reason.
    let bot_errors = use_signal(std::collections::HashMap::<String, String>::new);
    // Live bot whose Stop was clicked: stopping never closes positions, so the
    // card asks first and offers the Sell form.
    let stop_confirm = use_signal(|| Option::<String>::None);
    // Per-bot research progress. When `Some((bot_id, kind))` the sidebar shows
    // a spinner inside that specific button and disables both research
    // buttons on the card. `saved_bot_research_status` carries the last
    // "running" / "done" / "error" message so the user sees feedback at the
    // top of the sidebar even before scrolling to the research tab.
    let saved_bot_research_in_flight =
        use_signal(|| Option::<(String, BotResearchKind)>::None);
    let saved_bot_research_status = use_signal(|| Option::<(String, StatusKind)>::None);
    // Most-recent saved-bot research response (raw JSON from the backend),
    // tagged with the bot it ran against and the kind. Rendered at the top of
    // the Research tab via the same rich card the create-bot form uses, so
    // the user sees the full SVG-charted result immediately after clicking.
    let last_saved_research_result =
        use_signal(|| Option::<(String, BotResearchKind, serde_json::Value)>::None);
    let loading = use_signal(|| false);
    let show_create_bot = use_signal(|| false);
    let show_allowance = use_signal(|| false);
    // "Publish to Marketplace" flow for an existing bot. `publish_bot_target`
    // holds (bot_id, name, symbol, broker); `publish_bot_config` is the full
    // bot config fetched from GET /api/bots/{id} and stored verbatim as the
    // listing's config_json.
    let publish_bot_target =
        use_signal(|| Option::<(String, String, String, String)>::None);
    let publish_bot_config = use_signal(|| Option::<serde_json::Value>::None);
    let mut publish_bot_title = use_signal(String::new);
    let mut publish_bot_desc = use_signal(String::new);
    let mut publish_bot_type = use_signal(|| "momentum".to_string());
    let mut publish_bot_risk = use_signal(|| "medium".to_string());
    let publish_bot_busy = use_signal(|| false);
    let mut active_workspace = use_signal(|| "build".to_string());
    // Connections tab: "wallet" shows the wallet approval steps, "exchange"
    // the API-key form. Editing a key or arriving from the bot form's
    // "register a key" button switches it to "exchange".
    let mut connect_method = use_signal(|| "wallet".to_string());
    // Sub-tab of the Data workspace; lifted here so the cockpit's sentiment
    // chip can open it straight on Sentiment.
    let data_tab = use_signal(|| "sentiment".to_string());
    // Deep links: `?tab=connections|build|markets|…` opens that workspace tab,
    // `?bot=<id>` selects a bot (the wizard lands here after creating one).
    #[cfg(target_arch = "wasm32")]
    {
        let mut selected_bot_id = selected_bot_id;
        let mut active_workspace = active_workspace;
        let mut connect_method = connect_method;
        use_hook(move || {
            if let Some(tab) = crate::utils::navigation::decoded_query_param("tab") {
                let key = match tab.as_str() {
                    "connections" | "brokers" => "brokers",
                    "build" | "builder" => "build",
                    other => other,
                };
                active_workspace.set(key.to_string());
            }
            if let Some(method) = crate::utils::navigation::decoded_query_param("method") {
                if method == "exchange" || method == "wallet" || method == "solana" {
                    connect_method.set(method);
                }
            }
            if let Some(bot) = crate::utils::navigation::decoded_query_param("bot") {
                if !bot.trim().is_empty() {
                    selected_bot_id.set(Some(bot));
                }
            }
        });
    }
    // Strategy-template id chosen from the "Strategies" workspace's
    // "Use this strategy" button; passed to the build-workspace BotForm, which
    // applies it. None until the user picks one.
    let mut pending_strategy = use_signal(|| Option::<String>::None);
    // `(broker, symbol)` chosen from a market list's "Create bot" button; the
    // build-workspace BotForm opens on it.
    let mut pending_market = use_signal(|| Option::<(String, String)>::None);
    let mut chart_interval = use_signal(|| "5m".to_string());

    let create_notice = use_signal(|| Option::<String>::None);
    let metrics_status = use_signal(|| Option::<String>::None);
    let mut credential_status = use_signal(|| Option::<String>::None);
    let risk_status = use_signal(|| Option::<String>::None);
    let audit_status = use_signal(|| Option::<String>::None);
    let lifecycle_status = use_signal(|| Option::<String>::None);
    let report_status = use_signal(|| Option::<String>::None);
    let admin_status = use_signal(|| Option::<String>::None);
    let research_status = use_signal(|| Option::<String>::None);
    let copytrade_status = use_signal(|| Option::<String>::None);
    // ML panel state. `ml_status` is the most recent /ml/status payload
    // (Value rather than a typed struct so we don't have to mirror every
    // backend field), `ml_backtest` is the most recent /ml/backtest report,
    // and `ml_message` is the inline status line for both train + backtest
    // actions.
    let ml_status_data = use_signal(|| Option::<serde_json::Value>::None);
    let ml_backtest_data = use_signal(|| Option::<serde_json::Value>::None);
    let ml_message = use_signal(|| Option::<String>::None);
    let ml_busy = use_signal(|| false);
    // Showcase strategies: fetched from /api/public/copy-trading/sources
    // (the curated, validated public copy-trading bots). The previous
    // worker-computed /api/marketplace/featured-leaders feed had real
    // backtest values but they were dominated by losing strategies
    // (-2% to +1% monthly); the public feed is hand-curated with
    // validated parameters and produces meaningfully positive returns.
    let featured_leaders_data = use_signal(Vec::<PublicLeader>::new);
    let featured_leaders_load_status =
        use_signal(|| FeaturedLeadersLoadStatus::Loading);
    // Copy-trade follow mode. Defaults to LIVE (false) to match the backend —
    // the copy bot binds to a real connected broker key, so paper trading is
    // an explicit opt-in via the toggle in the copy section header.
    let copy_simulation_mode = use_signal(|| false);
    let usage_status = use_signal(|| Option::<String>::None);
    let billing_status = use_signal(|| Option::<String>::None);

    let audit_events = use_signal(Vec::<AuditEvent>::new);
    let lifecycle_events = use_signal(Vec::<OrderEvent>::new);
    // Per-bot order lifecycle / API-error events shown in the history tab.
    let mut bot_order_events = use_signal(Vec::<BotOrderEvent>::new);
    let report_json = use_signal(|| Option::<String>::None);
    let usage_snapshot = use_signal(UsageSnapshot::default);
    let recent_invoices = use_signal(Vec::<RecentInvoice>::new);
    let mut active_strategy = use_signal(|| "limit".to_string());
    let mut active_operations = use_signal(|| "reports".to_string());
    // Solana vs EVM sub-tab inside the unified "Blockchain" workspace tab.
    let mut active_chain = use_signal(|| "evm".to_string());
    let bot_performance = use_signal(|| Option::<BotPerformanceResponse>::None);
    let mut active_bot_tab = use_signal(|| "chart".to_string());
    // Full creation config (incl. indicator_config / preset metadata) for the
    // selected bot, lazily fetched the first time the "Config" tab is opened
    // for that bot. `_loaded_for` guards against re-fetching on every render.
    let bot_config_view = use_signal(|| Option::<serde_json::Value>::None);
    let bot_config_loading = use_signal(|| false);
    let bot_config_loaded_for = use_signal(|| Option::<String>::None);
    let mut research_mode = use_signal(|| "simple".to_string());
    let mut research_run_name = use_signal(|| "Strategy research".to_string());
    let mut research_start_date = use_signal(|| "2024-01-01".to_string());
    let mut research_end_date = use_signal(|| "2024-12-31".to_string());
    let mut research_symbol = use_signal(|| "BTCUSDT".to_string());
    let mut research_timeframe = use_signal(|| "5m".to_string());
    let mut research_initial_balance = use_signal(|| "10000".to_string());
    let mut research_max_candles = use_signal(|| "1500".to_string());
    let mut research_threshold = use_signal(|| "0.95".to_string());
    let mut research_sensitivity_buy = use_signal(|| "1.0".to_string());
    let mut research_sensitivity_sell = use_signal(|| "1.0".to_string());
    let mut research_fee_bps = use_signal(|| "6.0".to_string());
    let mut research_slippage_bps = use_signal(|| "10.0".to_string());
    let mut research_iterations = use_signal(|| "100".to_string());
    let mut research_horizon_steps = use_signal(|| "288".to_string());
    let mut research_trades_per_step = use_signal(|| "0.15".to_string());
    let mut research_advanced_config = use_signal(|| RESEARCH_ADVANCED_TEMPLATE.to_string());
    let mut buy_amount = use_signal(String::new);
    let mut sell_amount = use_signal(String::new);
    let buy_status = use_signal(|| Option::<String>::None);
    let sell_status = use_signal(|| Option::<String>::None);
    // In-flight guards so a live manual order can't be double-submitted by rapid clicks.
    let buy_busy = use_signal(|| false);
    let sell_busy = use_signal(|| false);
    let mut ml_prediction = use_signal(|| Option::<f64>::None);
    let mut ml_signal = use_signal(|| Option::<i32>::None);
    let mut ml_threshold = use_signal(|| Option::<f64>::None);
    let mut ml_feedback = use_signal(|| Option::<MlStatusResult>::None);
    let mut ml_status = use_signal(|| Option::<String>::None);
    let mut ml_train_status = use_signal(|| Option::<String>::None);

    let mut credential_broker = use_signal(String::new);
    let mut credential_label = use_signal(String::new);
    let mut credential_api_key = use_signal(String::new);
    let mut credential_secret_key = use_signal(String::new);
    let mut credential_passphrase = use_signal(String::new);
    // Keys are for the exchange testnet/sandbox (routes this credential's bots to
    // testnet endpoints). Off = real (mainnet) trading.
    let mut credential_is_testnet = use_signal(|| false);
    // Selected EVM chain for on-chain brokers. Default to polygon since
    // that's the lowest-fee option and the chain we recommend for first-time
    // bot wallets in the broker setup guide.
    let mut credential_chain = use_signal(|| "polygon".to_string());
    // When set, the form is editing an existing credential rather than
    // creating a new one. Save will hit /rotate to keep the credential_id
    // (and any bots already wired to it) intact.
    let mut editing_credential_id = use_signal(|| Option::<String>::None);

    let mut rotate_credential_id = use_signal(String::new);
    let mut rotate_api_key = use_signal(String::new);
    let mut rotate_secret_key = use_signal(String::new);
    let mut rotate_passphrase = use_signal(String::new);
    let billing_portal_loading = use_signal(|| false);
    let security_loading = use_signal(|| false);

    let mut risk_scope_type = use_signal(|| "bot".to_string());
    let mut risk_scope_id = use_signal(String::new);
    let mut risk_org_id = use_signal(String::new);
    let mut risk_max_position_size = use_signal(String::new);
    let mut risk_max_daily_loss = use_signal(String::new);
    let mut risk_max_notional = use_signal(String::new);
    let mut risk_max_daily_notional = use_signal(String::new);
    let mut risk_max_open_orders = use_signal(String::new);
    let mut risk_max_leverage = use_signal(String::new);
    let mut risk_allowed_margin_types = use_signal(String::new);
    let mut risk_kill_switch = use_signal(|| false);
    let mut risk_paused = use_signal(|| false);

    let mut lifecycle_order_id = use_signal(String::new);
    let mut report_bot_id = use_signal(String::new);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                auth_checked,
                username,
                user_email,
                user_tier,
                is_admin_user,
                user_email_verified,
                user_two_factor_enabled,
                bots,
                brokers,
                credentials,
                stats,
                stats_loaded,
                selected_bot_id,
                selected_copy_source_id,
                credential_status,
                usage_snapshot,
                usage_status,
                recent_invoices,
                copy_sources,
                copytrade_status
            ];
            let navigator = navigator.clone();
            move || {
                if *auth_checked.read() {
                    return;
                }
                spawn_local(async move {
                    let mut user = fetch_current_user().await.ok();
                    if user.is_none() && refresh_session().await.is_ok() {
                        user = fetch_current_user().await.ok();
                    }
                    let Some(user) = user else {
                        auth_checked.set(true);
                        navigator.replace(Route::LoginRoute { lang: language });
                        return;
                    };

                    username.set(user.username);
                    user_email.set(user.email);
                    user_tier.set(user.tier);
                    is_admin_user.set(user.is_admin);
                    user_email_verified.set(user.email_verified);
                    user_two_factor_enabled.set(user.two_factor_enabled);

                    let bot_list = fetch_bots().await.unwrap_or_default();
                    let broker_list = fetch_brokers().await.unwrap_or_default();
                    let credential_list = fetch_credentials().await.unwrap_or_default();
                    let (bot_list, selected_id, default_bot_status) =
                        prepare_dashboard_default_bot(bot_list).await;
                    if let Ok(snapshot) = fetch_tier_usage(language).await {
                        usage_snapshot.set(snapshot);
                        usage_status.set(Some(t(language, "dashboard.status.usage_loaded").to_string()));
                    }
                    recent_invoices.set(load_recent_invoices());

                    stats.set(compute_stats(&bot_list));
                    activity.set(fetch_account_activity().await.unwrap_or_default());
                    stats_loaded.set(true);
                    let selected_id = selected_id.or_else(|| default_selected_bot_id(&bot_list));
                    selected_bot_id.set(selected_id.clone());
                    bots.set(bot_list);
                    brokers.set(broker_list);
                    credentials.set(credential_list);
                    if let Ok(sources) = fetch_copy_sources().await {
                        if selected_id.is_none() {
                            selected_copy_source_id.set(random_copy_source_id(&sources));
                        }
                        copy_sources.set(sources);
                        copytrade_status.set(
                            default_bot_status.clone().or_else(|| {
                                Some(t(language, "dashboard.status.public_copy_sources_loaded").to_string())
                            }),
                        );
                    } else if default_bot_status.is_some() {
                        copytrade_status.set(default_bot_status);
                    }
                    credential_status.set(Some(t(language, "dashboard.status.credentials_loaded").to_string()));
                    auth_checked.set(true);
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                auth_checked,
                is_admin_user,
                admin_overview,
                admin_status,
                stats
            ];
            move || {
                if !*auth_checked.read() || !*is_admin_user.read() {
                    return;
                }
                let active_bots = stats.read().active_bots;
                spawn_local(async move {
                    admin_status.set(Some(t(language, "dashboard.status.admin_loading").to_string()));
                    match fetch_admin_overview(active_bots).await {
                        Ok(next) => {
                            admin_overview.set(next);
                            admin_status.set(Some(t(language, "dashboard.status.admin_live").to_string()));
                        }
                        Err(err) => admin_status.set(Some(err)),
                    }
                });
            }
        });

        // Public leaders: fire-and-forget on mount. The endpoint is
        // gRPC-proxied through the Frontend backend; data comes from the
        // bot's curated public copy-trading source registry with full
        // backtest + Monte Carlo metadata.
        use_effect({
            to_owned![featured_leaders_data, featured_leaders_load_status];
            move || {
                spawn_local(async move {
                    featured_leaders_load_status.set(FeaturedLeadersLoadStatus::Loading);
                    match fetch_public_leaders().await {
                        Ok(items) => {
                            featured_leaders_data.set(items);
                            featured_leaders_load_status.set(FeaturedLeadersLoadStatus::Loaded);
                        }
                        Err(err) => {
                            featured_leaders_load_status
                                .set(FeaturedLeadersLoadStatus::Error(err));
                        }
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                username,
                bots,
                selected_bot_id,
                indicators,
                market_data,
                trade_history,
                bot_decisions,
                bot_performance,
                backtests,
                simulations,
                metrics_status,
                research_status,
                show_allowance,
                ml_prediction,
                ml_signal,
                ml_threshold,
                ml_feedback,
                ml_status
            ];
            move || {
                if username.read().is_empty() {
                    return;
                }

                let selected = selected_bot_id
                    .read()
                    .clone()
                    .and_then(|id| bots.read().iter().find(|bot| bot.id == id).cloned())
                    .or_else(|| bots.read().first().cloned());

                let Some(bot) = selected else {
                    indicators.set(Indicators::default());
                    market_data.set(MarketDataState::default());
                    trade_history.set(Vec::new());
                    bot_decisions.set(Vec::new());
                    bot_performance.set(None);
                    backtests.set(Vec::new());
                    simulations.set(Vec::new());
                    ml_prediction.set(None);
                    ml_signal.set(None);
                    ml_threshold.set(None);
                    ml_feedback.set(None);
                    ml_status.set(None);
                    metrics_status.set(None);
                    research_status.set(None);
                    show_allowance.set(false);
                    return;
                };

                metrics_status.set(Some(format!("{} {}", t(language, "dashboard.status.watching"), bot.name)));
                research_status.set(Some(format!("{} {}", t(language, "dashboard.status.loading_research_for"), bot.name)));
                show_allowance.set(is_onchain_live_bot(&bot));

                // These per-bot endpoints are all independent and individually
                // cheap (single-partition reads). Awaiting them one after another
                // made a bot's load time the *sum* of ~9 HTTP round-trips, which is
                // why the history (trades/decisions/orders) felt slow — it waited
                // behind indicators + market snapshot and blocked everything after.
                // Fire each as its own task so they run concurrently instead.
                let bot_id = bot.id.clone();
                {
                    let bot_id = bot_id.clone();
                    spawn_local(async move {
                        if let Ok(next) = fetch_bot_indicators(&bot_id).await {
                            indicators.set(next);
                        }
                    });
                }
                spawn_local(async move {
                    if let Ok(next) = fetch_bot_market_snapshot(&bot).await {
                        market_data.set(next);
                    }
                });
                {
                    let bot_id = bot_id.clone();
                    spawn_local(async move {
                        if let Ok(next) = fetch_trade_history(&bot_id).await {
                            trade_history.set(next);
                        } else {
                            trade_history.set(Vec::new());
                        }
                    });
                }
                {
                    let bot_id = bot_id.clone();
                    spawn_local(async move {
                        match fetch_bot_decisions(&bot_id).await {
                            Ok(next) => bot_decisions.set(next),
                            Err(_) => bot_decisions.set(Vec::new()),
                        }
                    });
                }
                {
                    let bot_id = bot_id.clone();
                    spawn_local(async move {
                        match fetch_bot_order_events(&bot_id).await {
                            Ok(next) => bot_order_events.set(next),
                            Err(_) => bot_order_events.set(Vec::new()),
                        }
                    });
                }
                {
                    let bot_id = bot_id.clone();
                    spawn_local(async move {
                        match fetch_bot_performance(&bot_id).await {
                            Ok(next) => bot_performance.set(Some(next)),
                            Err(_) => bot_performance.set(None),
                        }
                    });
                }
                {
                    let bot_id = bot_id.clone();
                    spawn_local(async move {
                        match fetch_ml_status(&bot_id).await {
                            Ok(next) => {
                                ml_prediction.set(next.prediction);
                                ml_threshold.set(next.threshold);
                                ml_signal.set(next.signal);
                                ml_status.set(Some(if next.ml_enabled {
                                    next.direction
                                        .clone()
                                        .map(|direction| format!("{direction} signal ready"))
                                        .unwrap_or_else(|| t(language, "dashboard.status.ml_model_ready").to_string())
                                } else {
                                    t(language, "dashboard.status.ml_disabled").to_string()
                                }));
                                ml_feedback.set(Some(next));
                            }
                            Err(err) => {
                                ml_status.set(Some(format!("ML status unavailable: {err}")));
                                ml_feedback.set(None);
                            }
                        }
                    });
                }
                {
                    let bot_id = bot_id.clone();
                    spawn_local(async move {
                        match fetch_bot_backtests(&bot_id).await {
                            Ok(next) => backtests.set(next),
                            Err(_) => backtests.set(Vec::new()),
                        }
                    });
                }
                spawn_local(async move {
                    match fetch_bot_simulations(&bot_id).await {
                        Ok(next) => simulations.set(next),
                        Err(_) => simulations.set(Vec::new()),
                    }
                    research_status.set(Some(t(language, "dashboard.status.research_loaded").to_string()));
                });
            }
        });
    }

    // Fetch indicators for every bot (not just the selected one) so all cards
    // render live RSI/MACD/EMA/Signal up front. Re-runs whenever the bot list
    // changes; per-bot fetches are spawned concurrently and a user only has a
    // handful of bots, so the fan-out is cheap.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![username, bots, bot_indicators];
            move || {
                if username.read().is_empty() {
                    return;
                }
                let mut bot_indicators = bot_indicators;
                let ids: Vec<String> = bots.read().iter().map(|bot| bot.id.clone()).collect();
                // Drop indicators for bots that no longer exist.
                bot_indicators
                    .write()
                    .retain(|id, _| ids.iter().any(|bid| bid == id));
                for id in ids {
                    let mut bot_indicators = bot_indicators;
                    spawn_local(async move {
                        if let Ok(next) = fetch_bot_indicators(&id).await {
                            bot_indicators.write().insert(id, next);
                        }
                    });
                }
            }
        });
    }

    let selected_bot = selected_bot_id
        .read()
        .clone()
        .and_then(|id| bots.read().iter().find(|bot| bot.id == id).cloned())
        .or_else(|| bots.read().first().cloned());

    // Lazily load the selected bot's full creation config when the Config tab is
    // active. Re-runs when the tab or the selected bot changes; the per-id guard
    // means switching back to an already-loaded bot is instant.
    {
        to_owned![
            active_bot_tab,
            selected_bot_id,
            bots,
            bot_config_view,
            bot_config_loading,
            bot_config_loaded_for
        ];
        use_effect(move || {
            if active_bot_tab.read().as_str() != "config" {
                return;
            }
            let Some(id) = selected_bot_id
                .read()
                .clone()
                .or_else(|| bots.read().first().map(|bot| bot.id.clone()))
            else {
                return;
            };
            if bot_config_loaded_for.peek().as_deref() == Some(id.as_str()) {
                return;
            }
            #[cfg(target_arch = "wasm32")]
            {
                let mut bot_config_view = bot_config_view;
                let mut bot_config_loading = bot_config_loading;
                let mut bot_config_loaded_for = bot_config_loaded_for;
                bot_config_loading.set(true);
                bot_config_view.set(None);
                spawn_local(async move {
                    match grpc_text("GET", &format!("/api/bots/{}", id), None).await {
                        Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                            Ok(v) => bot_config_view.set(Some(v)),
                            Err(_) => bot_config_view.set(None),
                        },
                        Err(_) => bot_config_view.set(None),
                    }
                    bot_config_loaded_for.set(Some(id));
                    bot_config_loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (id, bot_config_view, bot_config_loading, bot_config_loaded_for);
            }
        });
    }

    {
        let selected_symbol = selected_bot
            .as_ref()
            .map(|bot| bot.symbol.clone())
            .unwrap_or_else(|| "BTCUSDT".to_string());
        let selected_timeframe = "5m".to_string();
        use_effect({
            to_owned![
                research_symbol,
                research_timeframe,
                research_advanced_config
            ];
            move || {
                research_symbol.set(selected_symbol.clone());
                research_timeframe.set(selected_timeframe.clone());
                research_advanced_config.set(advanced_research_template(
                    Some(&selected_symbol),
                    Some(&selected_timeframe),
                ));
            }
        });
    }

    let broker_options = brokers
        .read()
        .iter()
        .map(|broker| SupportedBrokerOption {
            slug: broker.slug.clone(),
            label: broker.name.clone(),
        })
        .collect::<Vec<_>>();

    // Fallback used by the credential vault when the gRPC broker list hasn't
    // loaded yet (or returned empty), so the broker picker is never blank.
    // Mirrors `build_brokers()` in AgonTrade_Bot/src/grpc/mod.rs — keep in
    // sync when adding/removing supported brokers server-side.
    let displayed_broker_options: Vec<SupportedBrokerOption> = if broker_options.is_empty() {
        [
            ("binance_spot", "Binance Spot"),
            ("binance_futures", "Binance Futures"),
            ("coinbase", "Coinbase"),
            ("kraken", "Kraken"),
            ("kucoin", "KuCoin"),
            ("okx", "OKX"),
            ("bybit", "Bybit"),
            ("bitget", "Bitget (USDT-M perps)"),
            ("blofin", "BloFin (USDT-M perps)"),
            ("mexc", "MEXC"),
            ("coinex", "CoinEx"),
            ("coinw", "CoinW"),
            ("pacifica", "Solana Perps"),
        ]
        .iter()
        .map(|(slug, label)| SupportedBrokerOption {
            slug: (*slug).to_string(),
            label: (*label).to_string(),
        })
        .collect()
    } else {
        broker_options.clone()
    };
    // The wallet is one venue to the user. Which DEX or perps protocol fills
    // a wallet order is decided by the trading engine, so those names never
    // appear in a picker; "Your wallet" stands for all of them.
    let displayed_broker_options: Vec<SupportedBrokerOption> = std::iter::once(SupportedBrokerOption {
        slug: "wallet".to_string(),
        label: t(language, "wizard.venue.wallet_default").to_string(),
    })
    .chain(
        displayed_broker_options
            .into_iter()
            .filter(|opt| !crate::components::bot_form::is_wallet_venue(&opt.slug)),
    )
    .collect();
    let credential_options = credentials
        .read()
        .iter()
        .filter(|item| item.is_active)
        .map(|item| StoredCredentialOption {
            credential_id: item.credential_id.clone(),
            broker: item.broker.clone(),
            label: item.label.clone(),
        })
        .collect::<Vec<_>>();
    let indicator_catalog = available_indicators();
    let is_enterprise_user = has_enterprise_access(*user_tier.read());
    let strategy_key = active_strategy.read().clone();
    let operation_key = active_operations.read().clone();
    let workspace_key = active_workspace.read().clone();
    let (strategy_title, strategy_copy) = strategy_explainer(language, &strategy_key);
    let (operations_title, operations_copy) = operations_explainer(language, &operation_key);

    let selected_source = selected_copy_source_id
        .read()
        .as_ref()
        .and_then(|source_id| {
            copy_sources
                .read()
                .iter()
                .find(|source| source.bot_id == *source_id)
                .cloned()
        })
        .or_else(|| copy_sources.read().first().cloned());

    let chart_interval_value = chart_interval.read().clone();
    let chart_source = selected_bot
        .as_ref()
        .filter(|bot| bot.is_active)
        .map(|bot| DataSource::TradingBot {
            bot_id: bot.id.clone(),
            ws_url: format!("/ws/{}", bot.id),
            symbol: Some(normalize_chart_symbol(&bot.symbol)),
            interval: Some(chart_interval_value.clone()),
        })
        .unwrap_or_else(|| DataSource::Binance {
            symbol: "BTCUSDT".to_string(),
            interval: chart_interval_value.clone(),
        });
    let handle_bot_snapshot = {
        to_owned![indicators, market_data];
        move |snapshot: BotRealtimeSnapshot| {
            indicators.with_mut(|next| {
                if let Some(value) = snapshot.rsi {
                    next.rsi = Some(value);
                }
                if let Some(value) = snapshot.macd {
                    next.macd = Some(value);
                }
                if let Some(value) = snapshot.ema_short {
                    next.ema = Some(value);
                }
                if let Some(value) = snapshot.ema_long {
                    next.ema_long = Some(value);
                }
                if let Some(value) = snapshot.vwap {
                    next.vwap = Some(value);
                }
                if let Some(value) = snapshot.signal {
                    next.signal = Some(value);
                }
                if let Some(value) = snapshot.bollinger_upper {
                    next.bollinger_upper = Some(value);
                }
                if let Some(value) = snapshot.bollinger_lower {
                    next.bollinger_lower = Some(value);
                }
                if let Some(value) = snapshot.ichimoku.tenkan_sen {
                    next.tenkan_sen = Some(value);
                }
                if let Some(value) = snapshot.ichimoku.kijun_sen {
                    next.kijun_sen = Some(value);
                }
                if let Some(value) = snapshot.ichimoku.senkou_span_a {
                    next.senkou_span_a = Some(value);
                }
                if let Some(value) = snapshot.ichimoku.senkou_span_b {
                    next.senkou_span_b = Some(value);
                }
                if let Some(value) = snapshot.signals.buy_strength {
                    next.buy_strength = Some(value);
                }
                if let Some(value) = snapshot.signals.sell_strength {
                    next.sell_strength = Some(value);
                }
                if let Some(value) = snapshot.signals.recommendation.clone() {
                    next.recommendation = Some(value);
                }
            });
            market_data.with_mut(|next| {
                if let Some(value) = snapshot.price {
                    next.price = Some(value);
                }
                if let Some(value) = snapshot.volume {
                    next.volume = Some(value);
                }
                if let Some(value) = snapshot.change_24h {
                    next.change_24h = Some(value);
                }
            });
        }
    };
    let follow_public_source = {
        to_owned![copytrade_status, copy_sources, bots, selected_bot_id];
        move |source_bot_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let mut status = copytrade_status.clone();
                let mut sources = copy_sources.clone();
                let mut bots = bots.clone();
                let mut selected_bot_id = selected_bot_id.clone();
                // Snapshot the pre-follow bot ids so we can find the newly-
                // created copy bot and auto-select it. Without this, the
                // dashboard panel keeps showing whatever was selected
                // before the click — which looks to the user like every
                // click loads the same bot.
                let known_bot_ids: std::collections::HashSet<String> = bots
                    .read()
                    .iter()
                    .map(|b| b.id.clone())
                    .collect();
                console::log_1(
                    &format!(
                        "[follow_public_source] click — source_bot_id={source_bot_id}, pre-follow bot count={}",
                        known_bot_ids.len()
                    )
                    .into(),
                );
                spawn_local(async move {
                    let api_result = follow_copy_source(&source_bot_id).await;
                    match api_result {
                        Ok(message) => {
                            console::log_1(
                                &format!(
                                    "[follow_public_source] follow_copy_source OK for {source_bot_id} → {message}"
                                )
                                .into(),
                            );
                            status.set(Some(message));
                            if let Ok(next) = fetch_copy_sources().await {
                                sources.set(next);
                            }
                            // Refetch bots and auto-select the newest one
                            // so the dashboard panel updates without a
                            // page reload. Previously the panel kept
                            // showing the cached selection and users had
                            // to F5 to see the new bot.
                            match fetch_bots().await {
                                Ok(updated) => {
                                    let post_ids: Vec<&str> =
                                        updated.iter().map(|b| b.id.as_str()).collect();
                                    let new_bots: Vec<&Bot> = updated
                                        .iter()
                                        .filter(|b| !known_bot_ids.contains(&b.id))
                                        .collect();
                                    console::log_1(
                                        &format!(
                                            "[follow_public_source] fetch_bots OK — count {} → {}, ids={post_ids:?}, new_bots={:?}",
                                            known_bot_ids.len(),
                                            updated.len(),
                                            new_bots
                                                .iter()
                                                .map(|b| (b.id.as_str(), b.name.as_str()))
                                                .collect::<Vec<_>>(),
                                        )
                                        .into(),
                                    );
                                    let new_bot_id = new_bots.first().map(|b| b.id.clone());
                                    bots.set(updated);
                                    if let Some(id) = new_bot_id {
                                        console::log_1(
                                            &format!(
                                                "[follow_public_source] auto-selecting new bot id={id}"
                                            )
                                            .into(),
                                        );
                                        selected_bot_id.set(Some(id));
                                    } else {
                                        console::warn_1(
                                            &format!(
                                                "[follow_public_source] no new bot id found after follow of {source_bot_id} — server may have returned a duplicate or assigned to the same existing bot"
                                            )
                                            .into(),
                                        );
                                    }
                                }
                                Err(e) => {
                                    console::warn_1(
                                        &format!(
                                            "[follow_public_source] fetch_bots failed after follow: {e}"
                                        )
                                        .into(),
                                    );
                                }
                            }
                        }
                        Err(err) => {
                            console::warn_1(
                                &format!(
                                    "[follow_public_source] follow_copy_source FAILED for {source_bot_id}: {err}"
                                )
                                .into(),
                            );
                            status.set(Some(err));
                        }
                    }
                });
            }
        }
    };

    let copy_featured_bot = {
        to_owned![copytrade_status, credentials, bots, copy_simulation_mode];
        move |args: CopyFeaturedArgs| {
            let mut status = copytrade_status.clone();
            let bot_name = args.leader_name.clone();
            let simulation_mode = *copy_simulation_mode.read();

            // Cheap pre-check: no credentials at all → tell the user before
            // round-tripping. The real broker-class match happens server-side
            // (we don't classify credentials on the client beyond their broker
            // string, and the bot is the source of truth for that mapping).
            if credentials.read().is_empty() {
                status.set(Some(format!(
                    "{} {bot_name}",
                    t(language, "dashboard.copy.connect_key_first")
                )));
                return;
            }

            status.set(Some(format!(
                "{} {bot_name}…",
                t(language, "dashboard.copy.creating_copy_bot"),
            )));

            #[cfg(target_arch = "wasm32")]
            {
                let leader_id = args.leader_id.clone();
                let mut bots = bots.clone();
                let mut status = status.clone();
                spawn_local(async move {
                    match follow_featured_leader(&leader_id, None, simulation_mode).await {
                        Ok(resp) => {
                            // Refresh the bot list so the user can see the new
                            // copy bot show up immediately in the sidebar.
                            if let Ok(updated) = fetch_bots().await {
                                bots.set(updated);
                            }
                            // Prefer the backend's message — it already spells out
                            // the exchange, the key used, and LIVE vs SIMULATION.
                            // Fall back to composing from fields if absent.
                            if let Some(message) = resp.get("message").and_then(|v| v.as_str()) {
                                status.set(Some(message.to_string()));
                            } else {
                                let symbol = resp.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
                                let broker = resp.get("broker").and_then(|v| v.as_str()).unwrap_or("");
                                let credential_label = resp
                                    .get("credential_label")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("");
                                let mode = if resp.get("simulation_mode").and_then(|v| v.as_bool()).unwrap_or(false) {
                                    "SIMULATION"
                                } else {
                                    "LIVE"
                                };
                                status.set(Some(format!(
                                    "{} {bot_name} → {credential_label} ({broker} · {symbol}) [{mode}]. {}",
                                    t(language, "dashboard.copy.created_prefix"),
                                    t(language, "dashboard.copy.created_suffix"),
                                )));
                            }
                        }
                        Err(FollowFeaturedError::NoCompatibleBroker { hint, .. }) => {
                            // Bot returned a structured 422 — surface the hint
                            // (e.g. "Connect a futures API key…") prefixed with
                            // ⚠ so the dashboard's status panel renders it as a
                            // warning row with the broker-api-guide CTA.
                            status.set(Some(format!("⚠ {hint}")));
                        }
                        Err(FollowFeaturedError::CredentialMismatch { hint, .. }) => {
                            status.set(Some(format!("⚠ {hint}")));
                        }
                        Err(FollowFeaturedError::NotFound) => {
                            status.set(Some(format!(
                                "⚠ {} \"{bot_name}\" {}",
                                t(language, "dashboard.copy.leader_not_found_prefix"),
                                t(language, "dashboard.copy.leader_not_found_suffix"),
                            )));
                        }
                        Err(FollowFeaturedError::Other(err)) => {
                            status.set(Some(format!(
                                "⚠ {} {err}",
                                t(language, "dashboard.copy.create_failed_prefix"),
                            )));
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            { let _ = args; let _ = bots; }
        }
    };

    let run_research_backtest = {
        to_owned![
            selected_bot,
            research_run_name,
            research_start_date,
            research_end_date,
            research_symbol,
            research_timeframe,
            research_initial_balance,
            research_max_candles,
            research_threshold,
            research_sensitivity_buy,
            research_sensitivity_sell,
            research_fee_bps,
            research_slippage_bps,
            research_iterations,
            research_horizon_steps,
            research_trades_per_step,
            research_mode,
            research_advanced_config,
            research_status,
            backtests,
            simulations
        ];
        move |_: MouseEvent| {
            let selected_bot = selected_bot.clone();
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let Some(bot) = selected_bot.as_ref() else {
                    research_status.set(Some(t(language, "dashboard.research.select_bot_first").to_string()));
                    return;
                };

                let parameters = if research_mode.read().as_str() == "advanced" {
                    match serde_json::from_str::<serde_json::Value>(
                        research_advanced_config.read().as_str(),
                    ) {
                        Ok(value) => value,
                        Err(err) => {
                            research_status
                                .set(Some(format!("{} {err}", t(language, "dashboard.research.advanced_invalid"))));
                            return;
                        }
                    }
                } else {
                    beginner_research_config(
                        research_symbol.read().as_str(),
                        research_timeframe.read().as_str(),
                        optional_usize(research_max_candles.read().as_str()),
                        optional_f64(research_initial_balance.read().as_str()).unwrap_or(10_000.0),
                        optional_f64(research_threshold.read().as_str()).unwrap_or(0.95),
                        optional_f64(research_sensitivity_buy.read().as_str()).unwrap_or(1.0),
                        optional_f64(research_sensitivity_sell.read().as_str()).unwrap_or(1.0),
                        optional_f64(research_fee_bps.read().as_str()).unwrap_or(6.0),
                        optional_f64(research_slippage_bps.read().as_str()).unwrap_or(10.0),
                        optional_usize(research_iterations.read().as_str()).unwrap_or(100),
                        optional_usize(research_horizon_steps.read().as_str()).unwrap_or(288),
                        optional_f64(research_trades_per_step.read().as_str()).unwrap_or(0.15),
                    )
                };

                let initial_balance = parameters
                    .get("backtest")
                    .and_then(|value| value.get("initial_balance"))
                    .and_then(|value| value.as_f64())
                    .unwrap_or_else(|| {
                        optional_f64(research_initial_balance.read().as_str()).unwrap_or(10_000.0)
                    });
                let name = if research_run_name.read().trim().is_empty() {
                    format!("{} backtest", bot.name)
                } else {
                    format!("{} backtest", research_run_name.read().trim())
                };

                let payload = BacktestCreatePayload {
                    bot_id: Some(bot.id.clone()),
                    backtest_name: name,
                    initial_balance,
                    start_date: research_start_date.read().trim().to_string(),
                    end_date: research_end_date.read().trim().to_string(),
                    parameters,
                };

                research_status.set(Some(t(language, "dashboard.research.running_backtest").to_string()));
                match create_backtest_run(payload).await {
                    Ok(_) => {
                        backtests.set(fetch_bot_backtests(&bot.id).await.unwrap_or_default());
                        simulations.set(fetch_bot_simulations(&bot.id).await.unwrap_or_default());
                        research_status.set(Some(t(language, "dashboard.research.backtest_completed").to_string()));
                    }
                    Err(err) => research_status.set(Some(err)),
                }
            });
        }
    };

    let run_research_simulation = {
        to_owned![
            selected_bot,
            research_run_name,
            research_symbol,
            research_timeframe,
            research_initial_balance,
            research_max_candles,
            research_threshold,
            research_sensitivity_buy,
            research_sensitivity_sell,
            research_fee_bps,
            research_slippage_bps,
            research_iterations,
            research_horizon_steps,
            research_trades_per_step,
            research_mode,
            research_advanced_config,
            research_status,
            backtests,
            simulations
        ];
        move |_: MouseEvent| {
            let selected_bot = selected_bot.clone();
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let Some(bot) = selected_bot.as_ref() else {
                    research_status.set(Some(t(language, "dashboard.research.select_bot_first").to_string()));
                    return;
                };

                let parameters = if research_mode.read().as_str() == "advanced" {
                    match serde_json::from_str::<serde_json::Value>(
                        research_advanced_config.read().as_str(),
                    ) {
                        Ok(value) => value,
                        Err(err) => {
                            research_status
                                .set(Some(format!("{} {err}", t(language, "dashboard.research.advanced_invalid"))));
                            return;
                        }
                    }
                } else {
                    beginner_research_config(
                        research_symbol.read().as_str(),
                        research_timeframe.read().as_str(),
                        optional_usize(research_max_candles.read().as_str()),
                        optional_f64(research_initial_balance.read().as_str()).unwrap_or(10_000.0),
                        optional_f64(research_threshold.read().as_str()).unwrap_or(0.95),
                        optional_f64(research_sensitivity_buy.read().as_str()).unwrap_or(1.0),
                        optional_f64(research_sensitivity_sell.read().as_str()).unwrap_or(1.0),
                        optional_f64(research_fee_bps.read().as_str()).unwrap_or(6.0),
                        optional_f64(research_slippage_bps.read().as_str()).unwrap_or(10.0),
                        optional_usize(research_iterations.read().as_str()).unwrap_or(100),
                        optional_usize(research_horizon_steps.read().as_str()).unwrap_or(288),
                        optional_f64(research_trades_per_step.read().as_str()).unwrap_or(0.15),
                    )
                };

                let initial_balance = parameters
                    .get("monte_carlo")
                    .and_then(|value| value.get("initial_balance"))
                    .and_then(|value| value.as_f64())
                    .unwrap_or_else(|| {
                        optional_f64(research_initial_balance.read().as_str()).unwrap_or(10_000.0)
                    });
                let iterations = parameters
                    .get("monte_carlo")
                    .and_then(|value| value.get("iterations"))
                    .and_then(|value| value.as_u64())
                    .unwrap_or_else(|| {
                        optional_usize(research_iterations.read().as_str()).unwrap_or(100) as u64
                    }) as u32;
                let name = if research_run_name.read().trim().is_empty() {
                    format!("{} simulation", bot.name)
                } else {
                    format!("{} simulation", research_run_name.read().trim())
                };

                let payload = MonteCarloCreatePayload {
                    bot_id: Some(bot.id.clone()),
                    simulation_name: name,
                    iterations,
                    initial_balance,
                    parameters,
                    mode: None, // dashboard research panel: keep legacy stochastic for back-compat
                };

                research_status.set(Some(t(language, "dashboard.research.running_monte_carlo").to_string()));
                match create_monte_carlo_run(payload).await {
                    Ok(_) => {
                        backtests.set(fetch_bot_backtests(&bot.id).await.unwrap_or_default());
                        simulations.set(fetch_bot_simulations(&bot.id).await.unwrap_or_default());
                        research_status.set(Some(t(language, "dashboard.research.monte_carlo_completed").to_string()));
                    }
                    Err(err) => research_status.set(Some(err)),
                }
            });
        }
    };

    // Walk-forward runner for the Research tab. Same parameter assembly as
    // the backtest/MC runners (advanced JSON wins, beginner form otherwise);
    // the result lands in last_saved_research_result so the tab's result grid
    // renders the full walk-forward card with verdict + significance.
    let run_research_walk_forward = {
        to_owned![
            selected_bot,
            research_symbol,
            research_timeframe,
            research_initial_balance,
            research_max_candles,
            research_threshold,
            research_sensitivity_buy,
            research_sensitivity_sell,
            research_fee_bps,
            research_slippage_bps,
            research_iterations,
            research_horizon_steps,
            research_trades_per_step,
            research_mode,
            research_advanced_config,
            research_status,
            last_saved_research_result,
            saved_bot_research_in_flight
        ];
        move |_: MouseEvent| {
            let selected_bot = selected_bot.clone();
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let Some(bot) = selected_bot.as_ref() else {
                    research_status.set(Some(t(language, "dashboard.research.select_bot_first").to_string()));
                    return;
                };
                let parameters = if research_mode.read().as_str() == "advanced" {
                    match serde_json::from_str::<serde_json::Value>(
                        research_advanced_config.read().as_str(),
                    ) {
                        Ok(value) => value,
                        Err(err) => {
                            research_status
                                .set(Some(format!("{} {err}", t(language, "dashboard.research.advanced_invalid"))));
                            return;
                        }
                    }
                } else {
                    beginner_research_config(
                        research_symbol.read().as_str(),
                        research_timeframe.read().as_str(),
                        optional_usize(research_max_candles.read().as_str()),
                        optional_f64(research_initial_balance.read().as_str()).unwrap_or(10_000.0),
                        optional_f64(research_threshold.read().as_str()).unwrap_or(0.95),
                        optional_f64(research_sensitivity_buy.read().as_str()).unwrap_or(1.0),
                        optional_f64(research_sensitivity_sell.read().as_str()).unwrap_or(1.0),
                        optional_f64(research_fee_bps.read().as_str()).unwrap_or(6.0),
                        optional_f64(research_slippage_bps.read().as_str()).unwrap_or(10.0),
                        optional_usize(research_iterations.read().as_str()).unwrap_or(100),
                        optional_usize(research_horizon_steps.read().as_str()).unwrap_or(288),
                        optional_f64(research_trades_per_step.read().as_str()).unwrap_or(0.15),
                    )
                };
                let initial_balance =
                    optional_f64(research_initial_balance.read().as_str()).unwrap_or(10_000.0);
                let payload = WalkForwardCreatePayload {
                    bot_id: Some(bot.id.clone()),
                    initial_balance,
                    n_segments: 6,
                    parameters,
                };
                saved_bot_research_in_flight
                    .set(Some((bot.id.clone(), BotResearchKind::WalkForward)));
                research_status.set(Some(
                    "Running robustness test (6 contiguous segments)…".to_string(),
                ));
                match run_walk_forward_with_result(payload).await {
                    Ok(value) => {
                        let summary = value
                            .get("summary")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| "Robustness test complete.".to_string());
                        research_status.set(Some(summary));
                        last_saved_research_result.set(Some((
                            bot.id.clone(),
                            BotResearchKind::WalkForward,
                            value,
                        )));
                    }
                    Err(err) => research_status.set(Some(err)),
                }
                saved_bot_research_in_flight.set(None);
            });
        }
    };

    // Full research-report runner for the Research tab: the complete battery
    // (backtest + causal permutation + walk-forward + Monte Carlo) with the
    // APPROVED / REJECTED / NEEDS_MORE_DATA decision.
    let run_research_report_tab = {
        to_owned![
            selected_bot,
            research_symbol,
            research_timeframe,
            research_initial_balance,
            research_max_candles,
            research_threshold,
            research_sensitivity_buy,
            research_sensitivity_sell,
            research_fee_bps,
            research_slippage_bps,
            research_iterations,
            research_horizon_steps,
            research_trades_per_step,
            research_mode,
            research_advanced_config,
            research_status,
            last_saved_research_result,
            saved_bot_research_in_flight
        ];
        move |_: MouseEvent| {
            let selected_bot = selected_bot.clone();
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let Some(bot) = selected_bot.as_ref() else {
                    research_status.set(Some(t(language, "dashboard.research.select_bot_first").to_string()));
                    return;
                };
                let parameters = if research_mode.read().as_str() == "advanced" {
                    match serde_json::from_str::<serde_json::Value>(
                        research_advanced_config.read().as_str(),
                    ) {
                        Ok(value) => value,
                        Err(err) => {
                            research_status
                                .set(Some(format!("{} {err}", t(language, "dashboard.research.advanced_invalid"))));
                            return;
                        }
                    }
                } else {
                    beginner_research_config(
                        research_symbol.read().as_str(),
                        research_timeframe.read().as_str(),
                        optional_usize(research_max_candles.read().as_str()),
                        optional_f64(research_initial_balance.read().as_str()).unwrap_or(10_000.0),
                        optional_f64(research_threshold.read().as_str()).unwrap_or(0.95),
                        optional_f64(research_sensitivity_buy.read().as_str()).unwrap_or(1.0),
                        optional_f64(research_sensitivity_sell.read().as_str()).unwrap_or(1.0),
                        optional_f64(research_fee_bps.read().as_str()).unwrap_or(6.0),
                        optional_f64(research_slippage_bps.read().as_str()).unwrap_or(10.0),
                        optional_usize(research_iterations.read().as_str()).unwrap_or(100),
                        optional_usize(research_horizon_steps.read().as_str()).unwrap_or(288),
                        optional_f64(research_trades_per_step.read().as_str()).unwrap_or(0.15),
                    )
                };
                let initial_balance =
                    optional_f64(research_initial_balance.read().as_str()).unwrap_or(10_000.0);
                let payload = ResearchReportCreatePayload {
                    bot_id: Some(bot.id.clone()),
                    initial_balance,
                    n_segments: 6,
                    parameters,
                };
                saved_bot_research_in_flight
                    .set(Some((bot.id.clone(), BotResearchKind::ResearchReport)));
                research_status.set(Some(
                    "Compiling research report (backtest, causal permutation, walk-forward, Monte Carlo)…"
                        .to_string(),
                ));
                match run_research_report_with_result(payload).await {
                    Ok(value) => {
                        let verdict = value
                            .get("decision")
                            .and_then(|d| d.get("verdict"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("complete");
                        research_status.set(Some(format!("Research report: {verdict}")));
                        last_saved_research_result.set(Some((
                            bot.id.clone(),
                            BotResearchKind::ResearchReport,
                            value,
                        )));
                    }
                    Err(err) => research_status.set(Some(err)),
                }
                saved_bot_research_in_flight.set(None);
            });
        }
    };

    let bot_form_research = {
        to_owned![selected_bot, research_status, backtests, simulations];
        move |req: BotResearchRequest| {
            #[cfg(target_arch = "wasm32")]
            {
                let selected_bot = selected_bot.clone();
                let mut research_status = research_status.clone();
                let mut backtests = backtests.clone();
                let mut simulations = simulations.clone();
                let set_form_status = req.set_form_status;
                let set_form_result = req.set_form_result;
                spawn_local(async move {
                    // The create-bot form's research buttons ALWAYS preview the
                    // bot the user is in the middle of authoring — never the
                    // dashboard's currently selected bot. Binding them to the
                    // selected bot was a regression that made the buttons run
                    // someone else's parameters and persist results against the
                    // wrong row. To run a backtest on a *saved* bot, use the
                    // dedicated backtest/MC buttons on that bot's card.
                    let target_bot_id: Option<String> = None;
                    let _ = selected_bot;
                    let target_bot_name: String = "preview".to_string();
                    let preview_mode = true;
                    // Build the runner-config envelope the backend's
                    // `runner_config_from_parameters` expects. Logic:
                    //   1. Always start from the form (lenient builder uses
                    //      defaults so blank required fields don't crash).
                    //   2. If the user typed advanced JSON, decide what it is:
                    //        - A complete envelope (`bot` / `backtest` /
                    //          `monte_carlo` / `symbol` keys present) → send
                    //          as-is so power users keep full control.
                    //        - A partial flat payload → merge it on top of
                    //          the form-derived flat payload, then wrap.
                    //   3. If advanced is missing / empty / "{}" → wrap the
                    //      form payload directly. This is the "default config"
                    //      path the user asked for: no advanced needed, the
                    //      basic form is enough to get a usable backtest.
                    let parameters = {
                        let advanced_value: Option<serde_json::Value> = req
                            .advanced_payload
                            .as_deref()
                            .and_then(|adv| serde_json::from_str(adv).ok());
                        let advanced_is_envelope = advanced_value
                            .as_ref()
                            .map(|v| {
                                v.get("bot").is_some()
                                    || v.get("backtest").is_some()
                                    || v.get("monte_carlo").is_some()
                                    || v.get("symbol").is_some()
                            })
                            .unwrap_or(false);
                        if advanced_is_envelope {
                            // Power-user mode: forward verbatim.
                            advanced_value.unwrap()
                        } else {
                            let flat = crate::components::bot_form::bot_payload_from_form_or_default(
                                &req.form,
                            );
                            let merged = match req.advanced_payload.as_deref() {
                                Some(adv) => {
                                    crate::components::bot_form::merge_form_with_advanced(
                                        flat, adv,
                                    )
                                }
                                None => flat,
                            };
                            wrap_form_payload_as_runner_config(&req.form, merged)
                        }
                    };
                    let initial_balance = parameters
                        .get("backtest")
                        .and_then(|v| v.get("initial_balance"))
                        .and_then(|v| v.as_f64())
                        .or_else(|| parameters.get("initial_balance").and_then(|v| v.as_f64()))
                        .unwrap_or(10_000.0);
                    match req.kind {
                        BotResearchKind::Backtest => {
                            // Year-long window. The backend now ignores the
                            // date filter and uses whatever klines the broker
                            // returns (most-recent N), but the dates are still
                            // persisted on the result row — make them reflect
                            // the user's actual intent of "long backtest".
                            let start = chrono_today_offset_days(-365);
                            let end = chrono_today_offset_days(0);
                            let payload = BacktestCreatePayload {
                                bot_id: target_bot_id.clone(),
                                backtest_name: format!("{} backtest (form)", target_bot_name),
                                initial_balance,
                                start_date: start,
                                end_date: end,
                                parameters,
                            };
                            let running_msg = t(language, "dashboard.research.running_backtest_form").to_string();
                            set_form_status.call((running_msg.clone(), StatusKind::Info));
                            research_status.set(Some(running_msg));
                            match run_backtest_with_result(payload).await {
                                Ok(value) => {
                                    let summary = format_backtest_summary(&value, preview_mode);
                                    set_form_status.call((summary.clone(), StatusKind::Success));
                                    set_form_result.call(value.clone());
                                    if let Some(bot_id) = target_bot_id.as_ref() {
                                        backtests.set(
                                            fetch_bot_backtests(bot_id).await.unwrap_or_default(),
                                        );
                                        simulations.set(
                                            fetch_bot_simulations(bot_id).await.unwrap_or_default(),
                                        );
                                    }
                                    research_status.set(Some(summary));
                                }
                                Err(err) => {
                                    set_form_status.call((err.clone(), StatusKind::Error));
                                    research_status.set(Some(err));
                                }
                            }
                        }
                        BotResearchKind::MonteCarlo => {
                            let payload = MonteCarloCreatePayload {
                                bot_id: target_bot_id.clone(),
                                simulation_name: format!("{} simulation (form)", target_bot_name),
                                // Strategy-replay is per-iteration expensive (each
                                // iteration is a full backtest on synthetic OHLC),
                                // but the user wants a meaningful distribution. 300
                                // is enough for a smooth histogram and stable VaR
                                // tails. Tier limits will cap further if needed.
                                iterations: 300,
                                initial_balance,
                                parameters,
                                // Stochastic with strategy-aware mu/sigma override
                                // (re-derived from the backtest equity curve) so the
                                // preview matches the catalog's profit-probability.
                                mode: None,
                            };
                            let running_msg = t(language, "dashboard.research.running_monte_carlo_form").to_string();
                            set_form_status.call((running_msg.clone(), StatusKind::Info));
                            research_status.set(Some(running_msg));
                            match run_monte_carlo_with_result(payload).await {
                                Ok(value) => {
                                    let summary = format_monte_carlo_summary(&value, preview_mode);
                                    set_form_status.call((summary.clone(), StatusKind::Success));
                                    set_form_result.call(value.clone());
                                    if let Some(bot_id) = target_bot_id.as_ref() {
                                        backtests.set(
                                            fetch_bot_backtests(bot_id).await.unwrap_or_default(),
                                        );
                                        simulations.set(
                                            fetch_bot_simulations(bot_id).await.unwrap_or_default(),
                                        );
                                    }
                                    research_status.set(Some(summary));
                                }
                                Err(err) => {
                                    set_form_status.call((err.clone(), StatusKind::Error));
                                    research_status.set(Some(err));
                                }
                            }
                        }
                        BotResearchKind::WalkForward => {
                            let payload = WalkForwardCreatePayload {
                                bot_id: target_bot_id.clone(),
                                initial_balance,
                                n_segments: 6,
                                parameters,
                            };
                            let running_msg = "Running robustness test (6 contiguous segments)…".to_string();
                            set_form_status.call((running_msg.clone(), StatusKind::Info));
                            research_status.set(Some(running_msg));
                            match run_walk_forward_with_result(payload).await {
                                Ok(value) => {
                                    let summary = value
                                        .get("summary")
                                        .and_then(|v| v.as_str())
                                        .map(str::to_string)
                                        .unwrap_or_else(|| "Robustness test complete.".to_string());
                                    set_form_status.call((summary.clone(), StatusKind::Success));
                                    set_form_result.call(value.clone());
                                    research_status.set(Some(summary));
                                }
                                Err(err) => {
                                    set_form_status.call((err.clone(), StatusKind::Error));
                                    research_status.set(Some(err));
                                }
                            }
                        }
                        BotResearchKind::ResearchReport => {
                            let payload = ResearchReportCreatePayload {
                                bot_id: target_bot_id.clone(),
                                initial_balance,
                                n_segments: 6,
                                parameters,
                            };
                            let running_msg =
                                "Compiling research report (backtest, causal permutation, walk-forward, Monte Carlo)…"
                                    .to_string();
                            set_form_status.call((running_msg.clone(), StatusKind::Info));
                            research_status.set(Some(running_msg));
                            match run_research_report_with_result(payload).await {
                                Ok(value) => {
                                    let verdict = value
                                        .get("decision")
                                        .and_then(|d| d.get("verdict"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("complete");
                                    let summary = format!("Research report: {verdict}");
                                    set_form_status.call((summary.clone(), StatusKind::Success));
                                    set_form_result.call(value.clone());
                                    research_status.set(Some(summary));
                                }
                                Err(err) => {
                                    set_form_status.call((err.clone(), StatusKind::Error));
                                    research_status.set(Some(err));
                                }
                            }
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = req;
            }
        }
    };

    let open_create = {
        let mut show_create_bot = show_create_bot.clone();
        move |_: MouseEvent| {
            #[cfg(target_arch = "wasm32")]
            console::log_1(&"Open create clicked".into());
            show_create_bot.set(true)
        }
    };
    let close_create = {
        let mut show_create_bot = show_create_bot.clone();
        move |_: MouseEvent| show_create_bot.set(false)
    };

    let on_created = {
        to_owned![
            bots,
            brokers,
            credentials,
            stats,
            selected_bot_id,
            create_notice,
            show_create_bot
        ];
        move |message: String| {
            create_notice.set(Some(message));
            show_create_bot.set(false);
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let bot_list = fetch_bots().await.unwrap_or_default();
                let broker_list = fetch_brokers().await.unwrap_or_default();
                let credential_list = fetch_credentials().await.unwrap_or_default();
                selected_bot_id.set(bot_list.last().map(|bot| bot.id.clone()));
                stats.set(compute_stats(&bot_list));
                bots.set(bot_list);
                brokers.set(broker_list);
                credentials.set(credential_list);
            });
        }
    };

    let on_toggle_bot = {
        to_owned![bots, stats, selected_bot_id, show_allowance, toggling_bots, bot_errors];
        move |(bot_id, start): (String, bool)| {
            // Ignore repeat clicks while this bot's start/stop is already in flight.
            if toggling_bots.read().contains(&bot_id) {
                return;
            }
            #[cfg(target_arch = "wasm32")]
            {
                console::log_1(&format!("Toggle bot {} to {}", bot_id, start).into());
                // Don't flip the page-wide `loading` flag — the sidebar hides
                // the entire bot list (and every action button) while it's
                // true, so the user feels like the page froze. Mutate the bot
                // list in place when the request completes instead.
                spawn_local({
                    to_owned![toggling_bots];
                    async move {
                        toggling_bots.with_mut(|set| {
                            set.insert(bot_id.clone());
                        });
                        let result = if start {
                            grpc::start_bot(&bot_id).await
                        } else {
                            grpc::stop_bot(&bot_id).await
                        };
                        match result {
                            Err(err) => {
                                if start && looks_like_allowance_error(&err) {
                                    show_allowance.set(true);
                                }
                                let msg = crate::utils::http::friendly_error_message(&err);
                                bot_errors.with_mut(|m| {
                                    m.insert(bot_id.clone(), msg);
                                });
                            }
                            Ok(()) => {
                                bot_errors.with_mut(|m| {
                                    m.remove(&bot_id);
                                });
                            }
                        }
                        let bot_list = fetch_bots().await.unwrap_or_default();
                        toggling_bots.with_mut(|set| {
                            set.remove(&bot_id);
                        });
                        selected_bot_id.set(Some(bot_id));
                        stats.set(compute_stats(&bot_list));
                        bots.set(bot_list);
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (&bot_id, start);
            }
        }
    };

    let on_delete_bot = {
        to_owned![bots, stats, selected_bot_id];
        move |bot_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let confirmed = web_sys::window()
                    .and_then(|w| {
                        w.confirm_with_message(t(language, "dashboard.bot.delete_confirm")).ok()
                    })
                    .unwrap_or(false);
                if !confirmed {
                    return;
                }
                console::log_1(&format!("Delete bot {}", bot_id).into());
                // Same rationale as on_toggle_bot — keep the page interactive
                // while the DELETE is in flight.
                spawn_local(async move {
                    let _ = grpc::delete_bot(&bot_id).await;
                    let bot_list = fetch_bots().await.unwrap_or_default();
                    if selected_bot_id.read().as_deref() == Some(bot_id.as_str()) {
                        selected_bot_id.set(bot_list.last().map(|bot| bot.id.clone()));
                    }
                    stats.set(compute_stats(&bot_list));
                    bots.set(bot_list);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = &bot_id;
            }
        }
    };

    // Flip an existing bot between live and simulation (paper) trading.
    // Mirrors on_delete_bot's structure: PUT the new flag, then refresh the
    // bot list so the header badge updates immediately.
    // Holds the bot_id whose mode switch is mid-flight, so its switch can show
    // a busy pulse and ignore further clicks until the PUT + refresh settle.
    let sim_toggle_in_flight = use_signal(|| Option::<String>::None);

    let on_toggle_simulation = {
        to_owned![bots, stats, selected_bot_id, sim_toggle_in_flight];
        move |(bot_id, simulation_mode): (String, bool)| {
            #[cfg(target_arch = "wasm32")]
            {
                let mut sim_toggle_in_flight = sim_toggle_in_flight;
                sim_toggle_in_flight.set(Some(bot_id.clone()));
                spawn_local(async move {
                    if let Err(err) = update_bot_simulation_mode(&bot_id, simulation_mode).await {
                        console::warn_1(
                            &format!("toggle simulation for {bot_id} failed: {err}").into(),
                        );
                    }
                    let bot_list = fetch_bots().await.unwrap_or_default();
                    selected_bot_id.set(Some(bot_id));
                    stats.set(compute_stats(&bot_list));
                    bots.set(bot_list);
                    sim_toggle_in_flight.set(None);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (&bot_id, simulation_mode);
                let _ = sim_toggle_in_flight;
            }
        }
    };

    // Open the "Publish to Marketplace" modal for an existing bot and fetch its
    // full config (incl. indicator_config) so it can be snapshotted into a free
    // marketplace listing. Mirrors on_delete_bot: captures only Copy signals.
    let mut open_publish_to_marketplace = {
        to_owned![
            publish_bot_target,
            publish_bot_config,
            publish_bot_title,
            publish_bot_desc,
            create_notice
        ];
        move |(id, name, symbol, broker): (String, String, String, String)| {
            publish_bot_title.set(name.clone());
            publish_bot_desc.set(String::new());
            publish_bot_config.set(None);
            publish_bot_target.set(Some((id.clone(), name, symbol, broker)));
            #[cfg(target_arch = "wasm32")]
            {
                let mut publish_bot_config = publish_bot_config;
                let mut create_notice = create_notice;
                spawn_local(async move {
                    match grpc_text("GET", &format!("/api/bots/{}", id), None).await {
                        Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                            Ok(v) => publish_bot_config.set(Some(v)),
                            Err(_) => create_notice
                                .set(Some(t(language, "dashboard.publish.config_error").to_string())),
                        },
                        Err(e) => create_notice.set(Some(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = id;
            }
        }
    };

    // Confirm publishing: build a free CreateStrategyRequest from the bot's
    // config + the modal's title/description/type/risk, then POST it.
    let submit_publish_to_marketplace = {
        to_owned![
            publish_bot_target,
            publish_bot_config,
            publish_bot_title,
            publish_bot_desc,
            publish_bot_type,
            publish_bot_risk,
            publish_bot_busy,
            create_notice
        ];
        move |_: MouseEvent| {
            #[cfg(target_arch = "wasm32")]
            {
                let Some((_, _, symbol, broker)) = publish_bot_target.read().clone() else {
                    return;
                };
                let Some(config) = publish_bot_config.read().clone() else {
                    return;
                };
                let title = publish_bot_title.read().trim().to_string();
                if title.is_empty() {
                    create_notice.set(Some(t(language, "dashboard.publish.title_required").to_string()));
                    return;
                }
                let desc = publish_bot_desc.read().trim().to_string();
                let stype = publish_bot_type.read().clone();
                let risk = publish_bot_risk.read().clone();
                let pair = symbol_to_strategy_pair(&symbol);
                let exchange = if broker.trim().is_empty() {
                    "binance".to_string()
                } else {
                    broker
                };
                let timeframe = config
                    .get("timeframe")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("1h")
                    .to_string();
                let config_json = config.to_string();
                let mut publish_bot_busy = publish_bot_busy;
                let mut publish_bot_target = publish_bot_target;
                let mut create_notice = create_notice;
                publish_bot_busy.set(true);
                spawn_local(async move {
                    let body = serde_json::json!({
                        "title": title,
                        "description": desc,
                        "pair": pair,
                        "exchange": exchange,
                        "timeframe": timeframe,
                        "strategy_type": stype,
                        "risk_level": risk,
                        "config_json": config_json,
                        "is_public": true,
                        "price_cents": 0,
                    });
                    match grpc_text("POST", "/api/marketplace/strategies", Some(body.to_string())).await {
                        Ok(_) => {
                            create_notice.set(Some(t(language, "dashboard.publish.success").to_string()));
                            publish_bot_target.set(None);
                        }
                        Err(e) => create_notice.set(Some(e)),
                    }
                    publish_bot_busy.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = &publish_bot_target;
            }
        }
    };

    let refresh_credentials = {
        to_owned![credentials, credential_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                credential_status.set(Some(t(language, "dashboard.status.credentials_loading").to_string()));
                match fetch_credentials().await {
                    Ok(items) => {
                        credentials.set(items);
                        credential_status.set(Some(t(language, "dashboard.status.credentials_loaded").to_string()));
                    }
                    Err(err) => credential_status.set(Some(err)),
                }
            });
        }
    };

    // The save action is now defined inline at the button site in the Brokers
    // workspace panel — keeps the validation, payload-building, and post-save
    // refresh next to the only place that fires it.

    let rotate_credential_action = {
        to_owned![
            rotate_credential_id,
            rotate_api_key,
            rotate_secret_key,
            rotate_passphrase,
            credential_status,
            refresh_credentials
        ];
        move |_: MouseEvent| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let credential_id = rotate_credential_id.read().trim().to_string();
                if credential_id.is_empty() {
                    credential_status.set(Some(t(language, "dashboard.status.credential_id_required").to_string()));
                    return;
                }
                let payload = CredentialRotatePayload {
                    api_key: rotate_api_key.read().trim().to_string(),
                    secret_key: rotate_secret_key.read().trim().to_string(),
                    passphrase: optional_string(rotate_passphrase.read().as_str()),
                };
                credential_status.set(Some(t(language, "dashboard.status.rotating_credential").to_string()));
                match rotate_credential(&credential_id, payload).await {
                    Ok(_) => refresh_credentials(()),
                    Err(err) => credential_status.set(Some(err)),
                }
            });
        }
    };

    let mut revoke_credential_action = {
        to_owned![credential_status, credentials];
        move |credential_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let confirmed = web_sys::window()
                    .and_then(|window| window.confirm_with_message(t(language, "dashboard.status.revoke_confirm")).ok())
                    .unwrap_or(false);
                if !confirmed {
                    credential_status.set(Some(t(language, "dashboard.status.credential_revoke_cancelled").to_string()));
                    return;
                }
                spawn_local(async move {
                    credential_status.set(Some(t(language, "dashboard.status.revoking_credential").to_string()));
                    match revoke_credential(&credential_id).await {
                        Ok(_) => match fetch_credentials().await {
                            Ok(items) => {
                                credentials.set(items);
                                credential_status.set(Some(t(language, "dashboard.status.credential_revoked").to_string()));
                            }
                            Err(err) => credential_status.set(Some(err)),
                        },
                        Err(err) => credential_status.set(Some(err)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = &credential_id;
        }
    };

    let save_risk_limits_action = {
        to_owned![
            risk_scope_type,
            risk_scope_id,
            risk_org_id,
            risk_max_position_size,
            risk_max_daily_loss,
            risk_max_notional,
            risk_max_daily_notional,
            risk_max_open_orders,
            risk_max_leverage,
            risk_allowed_margin_types,
            risk_kill_switch,
            risk_paused,
            risk_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let payload = RiskLimitPayload {
                    org_id: optional_string(risk_org_id.read().as_str()),
                    scope_type: risk_scope_type.read().trim().to_string(),
                    scope_id: risk_scope_id.read().trim().to_string(),
                    max_position_size: optional_f64(risk_max_position_size.read().as_str()),
                    max_daily_loss: optional_f64(risk_max_daily_loss.read().as_str()),
                    max_notional_per_order: optional_f64(risk_max_notional.read().as_str()),
                    max_daily_notional: optional_f64(risk_max_daily_notional.read().as_str()),
                    max_open_orders: optional_i32(risk_max_open_orders.read().as_str()),
                    max_leverage: optional_i32(risk_max_leverage.read().as_str()),
                    allowed_margin_types: parse_csv_list(risk_allowed_margin_types.read().as_str()),
                    kill_switch: Some(*risk_kill_switch.read()),
                    is_paused: Some(*risk_paused.read()),
                };
                risk_status.set(Some(t(language, "dashboard.status.risk_saving").to_string()));
                match upsert_risk_limits(payload).await {
                    Ok(_) => risk_status.set(Some(t(language, "dashboard.status.risk_saved").to_string())),
                    Err(err) => risk_status.set(Some(err)),
                }
            });
        }
    };

    let load_risk_limits_action = {
        to_owned![
            risk_scope_type,
            risk_scope_id,
            risk_org_id,
            risk_max_position_size,
            risk_max_daily_loss,
            risk_max_notional,
            risk_max_daily_notional,
            risk_max_open_orders,
            risk_max_leverage,
            risk_allowed_margin_types,
            risk_kill_switch,
            risk_paused,
            risk_status
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                risk_status.set(Some(t(language, "dashboard.status.risk_loading").to_string()));
                match fetch_risk_limits(
                    risk_scope_type.read().as_str(),
                    risk_scope_id.read().as_str(),
                    risk_org_id.read().as_str(),
                )
                .await
                {
                    Ok(limit) => {
                        risk_max_position_size.set(format_optional_f64(limit.max_position_size));
                        risk_max_daily_loss.set(format_optional_f64(limit.max_daily_loss));
                        risk_max_notional.set(format_optional_f64(limit.max_notional_per_order));
                        risk_max_daily_notional.set(format_optional_f64(limit.max_daily_notional));
                        risk_max_open_orders.set(format_optional_i32(limit.max_open_orders));
                        risk_max_leverage.set(format_optional_i32(limit.max_leverage));
                        risk_allowed_margin_types.set(limit.allowed_margin_types.join(", "));
                        risk_kill_switch.set(limit.kill_switch.unwrap_or(false));
                        risk_paused.set(limit.is_paused.unwrap_or(false));
                        risk_status.set(Some(t(language, "dashboard.status.risk_loaded").to_string()));
                    }
                    Err(err) => risk_status.set(Some(err)),
                }
            });
        }
    };

    let refresh_audit_action = {
        to_owned![audit_events, audit_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                audit_status.set(Some(t(language, "dashboard.status.audit_loading").to_string()));
                match fetch_audit_events().await {
                    Ok(items) => {
                        audit_events.set(items);
                        audit_status.set(Some(t(language, "dashboard.status.audit_loaded").to_string()));
                    }
                    Err(err) => audit_status.set(Some(err)),
                }
            });
        }
    };

    let refresh_usage_action = {
        to_owned![usage_snapshot, usage_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                usage_status.set(Some(t(language, "dashboard.status.usage_loading").to_string()));
                match fetch_tier_usage(language).await {
                    Ok(snapshot) => {
                        usage_snapshot.set(snapshot);
                        usage_status.set(Some(t(language, "dashboard.status.usage_loaded").to_string()));
                    }
                    Err(err) => usage_status.set(Some(err)),
                }
            });
        }
    };

    let open_billing_portal_action = {
        to_owned![billing_portal_loading, billing_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                billing_portal_loading.set(true);
                billing_status.set(Some(t(language, "dashboard.status.billing_opening").to_string()));
                match open_billing_portal().await {
                    Ok(_) => billing_status.set(Some(t(language, "dashboard.status.billing_opened").to_string())),
                    Err(err) => billing_status.set(Some(err)),
                }
                billing_portal_loading.set(false);
            });
        }
    };

    let load_lifecycle_action = {
        to_owned![lifecycle_order_id, lifecycle_events, lifecycle_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let order_id = lifecycle_order_id.read().trim().to_string();
                if order_id.is_empty() {
                    lifecycle_status.set(Some(t(language, "dashboard.status.order_id_required").to_string()));
                    return;
                }
                lifecycle_status.set(Some(t(language, "dashboard.status.lifecycle_loading").to_string()));
                match fetch_order_lifecycle(&order_id).await {
                    Ok(items) => {
                        lifecycle_events.set(items);
                        lifecycle_status.set(Some(t(language, "dashboard.status.lifecycle_loaded").to_string()));
                    }
                    Err(err) => lifecycle_status.set(Some(err)),
                }
            });
        }
    };

    let fetch_report_action = {
        to_owned![report_bot_id, report_json, report_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let bot_id = report_bot_id.read().trim().to_string();
                if bot_id.is_empty() {
                    report_status.set(Some(t(language, "dashboard.status.bot_id_required").to_string()));
                    return;
                }
                report_status.set(Some(t(language, "dashboard.status.report_loading").to_string()));
                match fetch_report_json(&bot_id).await {
                    Ok(json) => {
                        report_json.set(Some(json));
                        report_status.set(Some(t(language, "dashboard.status.report_loaded").to_string()));
                    }
                    Err(err) => report_status.set(Some(err)),
                }
            });
        }
    };

    let download_report_action = {
        to_owned![report_bot_id, report_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let bot_id = report_bot_id.read().trim().to_string();
                if bot_id.is_empty() {
                    report_status.set(Some(t(language, "dashboard.status.bot_id_required").to_string()));
                    return;
                }
                report_status.set(Some(t(language, "dashboard.status.csv_downloading").to_string()));
                match download_report_csv(&bot_id).await {
                    Ok(_) => report_status.set(Some(t(language, "dashboard.status.csv_started").to_string())),
                    Err(err) => report_status.set(Some(err)),
                }
            });
        }
    };

    let logout = {
        #[cfg(target_arch = "wasm32")]
        let navigator = navigator.clone();
        to_owned![
            username,
            user_tier,
            is_admin_user,
            bots,
            brokers,
            credentials,
            stats,
            selected_bot_id,
            indicators,
            market_data,
            trade_history,
            bot_performance
        ];
        move |_| {
            username.set(String::new());
            user_tier.set(0);
            is_admin_user.set(false);
            bots.set(Vec::new());
            brokers.set(Vec::new());
            credentials.set(Vec::new());
            stats.set(Stats::default());
            selected_bot_id.set(None);
            indicators.set(Indicators::default());
            market_data.set(MarketDataState::default());
            trade_history.set(Vec::new());
            bot_performance.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let _ = navigator;
                spawn_local(async move {
                    crate::components::auth_panel::logout_and_redirect_home(language).await;
                });
            }
        }
    };

    let execute_buy = {
        to_owned![buy_amount, buy_status, buy_busy, selected_bot_id];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            console::log_1(&"Execute buy clicked".into());
            if *buy_busy.read() {
                return;
            }
            let bot_id = selected_bot_id.read().clone().unwrap_or_default();
            let amount = buy_amount.read().trim().to_string();
            if bot_id.is_empty() {
                buy_status.set(Some(t(language, "dashboard.trade.no_bot_selected").to_string()));
                return;
            }
            if amount.is_empty() {
                buy_status.set(Some(t(language, "dashboard.trade.enter_buy_amount").to_string()));
                return;
            }
            buy_status.set(Some(format!("{} {} {}", t(language, "dashboard.trade.buy_submitted"), amount, t(language, "dashboard.trade.units"))));
            buy_busy.set(true);
            #[cfg(target_arch = "wasm32")]
            spawn_local({
                to_owned![buy_busy];
                async move {
                    let body = format!(
                        r#"{{"bot_id":"{}","side":"buy","quantity":"{}"}}"#,
                        bot_id, amount
                    );
                    match grpc_text("POST", "/api/bots/manual-order", Some(body)).await {
                        Ok(_) => buy_status.set(Some(format!("{} {} {}.", t(language, "dashboard.trade.buy_placed"), amount, t(language, "dashboard.trade.units")))),
                        Err(err) => buy_status.set(Some(format!("{} {}", t(language, "dashboard.trade.buy_error"), err))),
                    }
                    buy_busy.set(false);
                }
            });
            #[cfg(not(target_arch = "wasm32"))]
            buy_busy.set(false);
        }
    };

    let execute_sell = {
        to_owned![sell_amount, sell_status, sell_busy, selected_bot_id];
        move |_| {
            if *sell_busy.read() {
                return;
            }
            let bot_id = selected_bot_id.read().clone().unwrap_or_default();
            let amount = sell_amount.read().trim().to_string();
            if bot_id.is_empty() {
                sell_status.set(Some(t(language, "dashboard.trade.no_bot_selected").to_string()));
                return;
            }
            if amount.is_empty() {
                sell_status.set(Some(t(language, "dashboard.trade.enter_sell_amount").to_string()));
                return;
            }
            sell_status.set(Some(format!("{} {} {}", t(language, "dashboard.trade.sell_submitted"), amount, t(language, "dashboard.trade.units"))));
            sell_busy.set(true);
            #[cfg(target_arch = "wasm32")]
            spawn_local({
                to_owned![sell_busy];
                async move {
                    let body = format!(
                        r#"{{"bot_id":"{}","side":"sell","quantity":"{}"}}"#,
                        bot_id, amount
                    );
                    match grpc_text("POST", "/api/bots/manual-order", Some(body)).await {
                        Ok(_) => sell_status.set(Some(format!("{} {} {}.", t(language, "dashboard.trade.sell_placed"), amount, t(language, "dashboard.trade.units")))),
                        Err(err) => sell_status.set(Some(format!("{} {}", t(language, "dashboard.trade.sell_error"), err))),
                    }
                    sell_busy.set(false);
                }
            });
            #[cfg(not(target_arch = "wasm32"))]
            sell_busy.set(false);
        }
    };

    let bot_tab_key = active_bot_tab.read().clone();
    // Plain closure — Dioxus auto-converts `Fn(T)` into the
    // `Option<EventHandler<T>>` prop and into `Some(...)`. Receives the
    // currently-selected broker slug from the bot form so the Brokers panel
    // pre-selects it in its own dropdown. Signal::set requires a `mut`
    // binding even though Signal itself is Copy.
    let switch_to_brokers = {
        let mut active_workspace = active_workspace;
        let mut credential_broker = credential_broker;
        move |broker_slug: String| {
            if !broker_slug.trim().is_empty() {
                credential_broker.set(broker_slug);
            }
            // Solana Perps connects with a wallet signature, not pasted keys.
            let solana = credential_broker.peek().eq_ignore_ascii_case("pacifica");
            connect_method.set(if solana { "solana" } else { "exchange" }.to_string());
            active_workspace.set("brokers".to_string());
        }
    };
    let solana_connected = credentials
        .read()
        .iter()
        .any(|c| c.is_active && c.broker.eq_ignore_ascii_case("pacifica"));

    let workspace_panel = if workspace_key == "build" {
        rsx! {
            div {
                if !*loading.read() && bots.read().is_empty() {
                    div { class: "eq-panel eq-panel--accent eq-panel--no-crosshair", style: "display: grid; gap: 0.75rem; margin-bottom: 1.25rem;",
                        h2 { class: "eq-display eq-display--md", style: "margin: 0;", { t(language, "dashboard.empty.title") } }
                        p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;", { t(language, "dashboard.empty.body") } }
                        div { style: "display: flex; flex-wrap: wrap; gap: 0.6rem;",
                            Link { class: "btn btn-primary", to: Route::BotWizardRoute { lang: language }, { t(language, "dashboard.empty.create_first") } }
                            button {
                                r#type: "button",
                                class: "btn btn-outline-custom",
                                onclick: {
                                    let mut active_workspace = active_workspace;
                                    move |_| active_workspace.set("brokers".to_string())
                                },
                                { t(language, "dashboard.empty.connect_wallet") }
                            }
                        }
                    }
                }
                div { class: "dex-section-title", style: "margin-bottom: 0.65rem;", { t(language, "dashboard.workspace.build_new_bot") } }
                // Profit/risk disclaimer kept in-context, directly above the form
                // (compact variant) so it stays visible at the point of creation.
                RiskDisclosureBanner { lang: language, compact: true }
                BotForm {
                    on_created: on_created,
                    on_research: bot_form_research.clone(),
                    on_register_credential: switch_to_brokers,
                    credentials: credential_options.clone(),
                    // Use the fallback-aware list so the broker selector is never
                    // empty even when the gRPC catalog hasn't loaded — without this
                    // the picker would appear blank on cold loads despite the
                    // user already having connected brokers.
                    brokers: displayed_broker_options.clone(),
                    // "Strategies" tab → "Use this strategy" sets this; the form
                    // applies the matching validated template.
                    preset: ReadOnlySignal::from(pending_strategy),
                    // Markets → Solana Perps → "Create bot" sets this.
                    prefill: ReadOnlySignal::from(pending_market),
                }
            }
        }
    } else if workspace_key == "markets" {
        // Everything the platform can measure about a market that is not a bot.
        // Hosted as one workspace tab with its own sub-tabs rather than five
        // more tabs up here: the tab strip is already at the width a phone can
        // hold, and these five belong together.
        rsx! {
            crate::components::market_workspace::MarketWorkspace {
                lang: language,
                solana_connected,
                on_connect_solana: move |_| {
                    connect_method.set("solana".to_string());
                    active_workspace.set("brokers".to_string());
                },
                on_trade_solana: move |symbol: String| {
                    pending_market.set(Some(("pacifica".to_string(), symbol)));
                    active_workspace.set("build".to_string());
                },
                on_funding_solana: move |_| {
                    crate::pages::arbitrage::OPEN_FUNDING_SCREEN.store(true, std::sync::atomic::Ordering::Relaxed);
                    active_workspace.set("scanners".to_string());
                },
            }
        }
    } else if workspace_key == "scanners" {
        // Market scanners (funding, spreads, routes) are research, so they
        // sit under Markets rather than inside the arbitrage terminal.
        rsx! {
            crate::pages::arbitrage::ArbitragePage { lang: language, embedded: true, only: "scanners" }
        }
    } else if workspace_key == "latency" {
        rsx! {
            crate::pages::arbitrage::ArbitragePage { lang: language, embedded: true, only: "latency" }
        }
    } else if workspace_key == "arbitrage" {
        // The arbitrage terminal, in place. It is also still reachable as its
        // own page at /arbitrage, which old links and bookmarks point to.
        rsx! {
            crate::pages::arbitrage::ArbitragePage { lang: language, embedded: true }
        }
    } else if workspace_key == "data" {
        // Every input a bot can act on: sentiment, the unified data layer and
        // the indicator / feature-key reference.
        rsx! {
            crate::components::data_workspace::DataWorkspace { tab: data_tab }
        }
    } else if workspace_key == "strategies" {
        rsx! {
            div {
                // The user's own strategy entities — the lifecycle surface —
                // above the validated catalog they can start from.
                crate::components::my_strategies::MyStrategiesSection { lang: language }
                div { class: "dex-section-title", style: "margin-bottom: 0.65rem;", { t(language, "dashboard.strategies.presets_title") } }
                BuiltInStrategiesSection {
                    lang: language,
                    on_use: {
                        let mut pending_strategy = pending_strategy;
                        let mut active_workspace = active_workspace;
                        move |id: String| {
                            pending_strategy.set(Some(id));
                            active_workspace.set("build".to_string());
                        }
                    },
                }
                // Inline guided quiz (no redirect) — recommends a validated
                // strategy and explains how to run it, right here in the tab.
                div { style: "margin-top: 1.5rem;",
                    div { class: "dex-section-title", style: "margin-bottom: 0.5rem;", { t(language, "dashboard.strategies.find_title") } }
                    BeginnerQuizPanel { lang: language }
                }
            }
        }
    } else if workspace_key == "portfolio" {
        rsx! {
            crate::pages::portfolio::PortfolioWorkspace { lang: language, embedded: true }
        }
    } else if workspace_key == "automation" {
        rsx! {
            div {
                div { class: "dex-subtab-bar",
                    button {
                        r#type: "button",
                        class: if strategy_key == "limit" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("limit".to_string()),
                        { t(language, "dashboard.automation.limit") }
                    }
                    button {
                        r#type: "button",
                        class: if strategy_key == "dca" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("dca".to_string()),
                        { t(language, "dashboard.automation.dca") }
                    }
                    button {
                        r#type: "button",
                        class: if strategy_key == "copy" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("copy".to_string()),
                        { t(language, "dashboard.automation.copy") }
                    }
                    button {
                        r#type: "button",
                        class: if strategy_key == "sniper" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("sniper".to_string()),
                        { t(language, "dashboard.automation.sniper") }
                    }
                }
                {
                    match strategy_key.as_str() {
                        "limit" => rsx! { LimitOrderFormCard {} },
                        "dca" => rsx! { DCAFormCard {} },
                        "copy" => rsx! { CopyTradingFormCard {} },
                        "sniper" => rsx! { SniperFormCard {} },
                        _ => rsx! { LimitOrderFormCard {} },
                    }
                }
            }
        }
    } else if workspace_key == "options" {
        // Crypto options trading, embedded as a first-class workspace tab so it
        // is reachable from the main dashboard (not just the separate /options page).
        rsx! {
            crate::pages::options_dashboard::OptionsDashboardPage { lang: language }
        }
    } else if workspace_key == "operations" {
        rsx! {
            div {
                div { class: "dex-subtab-bar",
                    button {
                        r#type: "button",
                        class: if operation_key == "reports" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("reports".to_string()),
                        { t(language, "dashboard.operations.reports") }
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "audit" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("audit".to_string()),
                        { t(language, "dashboard.operations.audit") }
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "usage" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("usage".to_string()),
                        { t(language, "dashboard.operations.usage") }
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "security" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("security".to_string()),
                        { t(language, "dashboard.operations.security") }
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "lifecycle" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("lifecycle".to_string()),
                        { t(language, "dashboard.operations.lifecycle") }
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "risk_mgmt" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("risk_mgmt".to_string()),
                        { t(language, "dashboard.operations.risk_mgmt") }
                    }
                    // Credentials moved to its own top-level "Brokers" workspace tab
                    // for discoverability — this sub-tab is intentionally gone.
                    if is_enterprise_user {
                        button {
                            r#type: "button",
                            class: if operation_key == "risk" { "dex-subtab active" } else { "dex-subtab" },
                            onclick: move |_| active_operations.set("risk".to_string()),
                            { t(language, "dashboard.operations.risk") }
                        }
                        button {
                            r#type: "button",
                            class: if operation_key == "organization" { "dex-subtab active" } else { "dex-subtab" },
                            onclick: move |_| active_operations.set("organization".to_string()),
                            { t(language, "dashboard.operations.organization") }
                        }
                    }
                }
                if operation_key == "audit" {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", { t(language, "dashboard.audit_events") } }
                        button { r#type: "button", class: "dex-workspace-tab", onclick: refresh_audit_action, { t(language, "dashboard.refresh") } }
                        if let Some(status) = audit_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-top: 0.4rem;", "{status}" }
                        }
                        for item in audit_events.read().iter().take(10) {
                            div { style: "padding: 0.4rem 0; border-bottom: 1px solid rgba(255,255,255,0.04); font-size: 0.82rem; color: #e2e8f0; font-family: 'IBM Plex Mono', monospace;",
                                "{item.action} · {item.resource} · {item.created_at}"
                            }
                        }
                    }
                } else if operation_key == "usage" {
                    div { class: "dex-indicator-panel",
                        div { style: "display: flex; justify-content: space-between; gap: 1rem; align-items: center; flex-wrap: wrap;" ,
                            div { class: "dex-section-title", { t(language, "dashboard.plan_usage") } }
                            button { r#type: "button", class: "dex-workspace-tab", onclick: refresh_usage_action, { t(language, "dashboard.refresh") } }
                        }
                        if let Some(status) = usage_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-top: 0.4rem;", "{status}" }
                        }
                        if !usage_snapshot.read().tier_label.is_empty() {
                            div { style: "margin-top: 0.55rem; color: #f8fafc; font-weight: 700;", "{t(language, \"dashboard.tier\")}: {usage_snapshot.read().tier_label}" }
                        }
                        div { class: "dex-form-grid", style: "margin-top: 0.75rem;" ,
                            for item in usage_snapshot.read().items.iter() {
                                div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02);" ,
                                    div { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em;", "{item.label}" }
                                    // Remaining first — see the matching panel in profile.rs.
                                    div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.25rem;", { item.headline(language) } }
                                    if let Some(fraction) = item.fraction_used() {
                                        div {
                                            style: "margin-top: 0.4rem; height: 4px; border-radius: 999px; background: rgba(255,255,255,0.08); overflow: hidden;",
                                            div {
                                                style: format!(
                                                    "height: 100%; width: {:.1}%; border-radius: 999px; background: {};",
                                                    fraction * 100.0,
                                                    if fraction >= 0.9 { "#f87171" } else if fraction >= 0.75 { "#fbbf24" } else { "#34d399" },
                                                ),
                                            }
                                        }
                                        div { style: "margin-top: 0.3rem; color: rgba(148,163,184,0.72); font-size: 0.74rem;", { item.used_line(language) } }
                                    }
                                    if let Some(caption) = usage_snapshot.read().reset_caption(language, item) {
                                        div { style: "margin-top: 0.2rem; color: rgba(148,163,184,0.72); font-size: 0.72rem;", "{caption}" }
                                    }
                                }
                            }
                        }
                    }
                } else if operation_key == "security" {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", { t(language, "dashboard.security_billing") } }
                        if let Some(status) = billing_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-top: 0.35rem;", "{status}" }
                        }
                        div { class: "dex-form-grid", style: "margin-top: 0.75rem;" ,
                            div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02);" ,
                                div { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em;", { t(language, "dashboard.security.email") } }
                                div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.25rem;", "{user_email.read()}" }
                            }
                            div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02);" ,
                                div { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em;", { t(language, "dashboard.security.email_verification") } }
                                div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.25rem;", { if *user_email_verified.read() { t(language, "dashboard.security.verified") } else { t(language, "dashboard.security.pending") } } }
                            }
                            div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02);" ,
                                div { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em;", { t(language, "dashboard.security.two_factor") } }
                                div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.25rem;", { if *user_two_factor_enabled.read() { t(language, "dashboard.security.enabled") } else { t(language, "dashboard.security.disabled") } } }
                            }
                        }
                        div { style: "display: flex; gap: 0.6rem; margin-top: 0.8rem; flex-wrap: wrap;" ,
                            a {
                                class: "dex-workspace-tab",
                                href: format!("/{}/profile", language.as_path()),
                                { t(language, "dashboard.security.manage_mfa") }
                            }
                            button { r#type: "button", class: "dex-workspace-tab active", onclick: open_billing_portal_action, disabled: *billing_portal_loading.read(), { if *billing_portal_loading.read() { t(language, "dashboard.security.opening_billing") } else { t(language, "dashboard.security.open_billing") } } }
                        }
                        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                        // div { style: "margin-top: 1rem; display: grid; gap: 0.65rem;" ,
                            // for invoice in recent_invoices.read().iter() {
                                // a {
                                    // href: format!("/{}/payment/crypto/{}", language.as_path(), invoice.invoice_id),
                                    // style: "display: block; padding: 0.75rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02); text-decoration: none;",
                                    // div { style: "color: #f8fafc; font-weight: 700;", "{invoice.token_symbol} on {invoice.chain}" }
                                    // div { style: "color: rgba(148,163,184,0.7); margin-top: 0.25rem;", "{invoice.amount_display}" }
                                    // div { style: "color: rgba(148,163,184,0.55); margin-top: 0.2rem; font-size: 0.8rem;", "{invoice.invoice_id} | {t(language, \"dashboard.security.expires\")} {invoice.expires_at}" }
                                // }
                            // }
                            // if recent_invoices.read().is_empty() {
                                // div { style: "color: rgba(148,163,184,0.6); font-size: 0.82rem;", { t(language, "dashboard.security.no_invoices") } }
                            // }
                        // }
                    }
                } else if operation_key == "lifecycle" {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", { t(language, "dashboard.order_lifecycle") } }
                        input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.order_id\")}", value: "{lifecycle_order_id.read()}", oninput: move |evt| lifecycle_order_id.set(evt.value()) }
                        div { style: "margin-top: 0.5rem;",
                            button { r#type: "button", class: "dex-workspace-tab", onclick: load_lifecycle_action, { t(language, "dashboard.load") } }
                        }
                        if let Some(status) = lifecycle_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-top: 0.4rem;", "{status}" }
                        }
                        for item in lifecycle_events.read().iter().take(10) {
                            div { style: "padding: 0.4rem 0; border-bottom: 1px solid rgba(255,255,255,0.04); font-size: 0.82rem; color: #e2e8f0;",
                                "{item.status} · {item.created_at}"
                            }
                        }
                    }
                } else if operation_key == "risk_mgmt" {
                    crate::components::risk_management_panel::RiskManagementPanel { lang: language }
                    crate::components::agon_risk_desk_panel::AgonRiskDeskPanel { lang: language }
                } else if operation_key == "risk" && is_enterprise_user {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", { t(language, "dashboard.risk_controls") } }
                        if let Some(status) = risk_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.4rem;", "{status}" }
                        }
                        div { class: "dex-form-grid",
                            input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.risk.scope_type\")}", value: "{risk_scope_type.read()}", oninput: move |evt| risk_scope_type.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.risk.scope_id\")}", value: "{risk_scope_id.read()}", oninput: move |evt| risk_scope_id.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.risk.max_position_size\")}", value: "{risk_max_position_size.read()}", oninput: move |evt| risk_max_position_size.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.risk.max_daily_loss\")}", value: "{risk_max_daily_loss.read()}", oninput: move |evt| risk_max_daily_loss.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.risk.max_leverage\")}", value: "{risk_max_leverage.read()}", oninput: move |evt| risk_max_leverage.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.risk.max_open_orders\")}", value: "{risk_max_open_orders.read()}", oninput: move |evt| risk_max_open_orders.set(evt.value()) }
                        }
                        label { style: "display: flex; gap: 0.4rem; margin-top: 0.5rem; color: rgba(148,163,184,0.7); font-size: 0.83rem; align-items: center;",
                            input { r#type: "checkbox", checked: *risk_kill_switch.read(), onclick: move |_| { let n = !*risk_kill_switch.peek(); risk_kill_switch.set(n); } }
                            { t(language, "dashboard.risk.kill_switch") }
                        }
                        label { style: "display: flex; gap: 0.4rem; margin-top: 0.35rem; color: rgba(148,163,184,0.7); font-size: 0.83rem; align-items: center;",
                            input { r#type: "checkbox", checked: *risk_paused.read(), onclick: move |_| { let n = !*risk_paused.peek(); risk_paused.set(n); } }
                            { t(language, "dashboard.risk.pause_trading") }
                        }
                        div { style: "display: flex; gap: 0.5rem; margin-top: 0.6rem; flex-wrap: wrap;",
                            button { r#type: "button", class: "dex-workspace-tab", onclick: load_risk_limits_action, { t(language, "dashboard.risk.load_limits") } }
                            button { r#type: "button", class: "dex-workspace-tab active", onclick: save_risk_limits_action, { t(language, "dashboard.risk.save_limits") } }
                        }
                    }
                } else if operation_key == "organization" && is_enterprise_user {
                    // Fund / Enterprise workspace: organizations, RBAC, SAML SSO,
                    // white-label branding, trading desks, webhooks, API keys, and
                    // per-org caps/retention/SLA — all composed inside OrgPanel.
                    OrgPanel { tier: *user_tier.read(), lang: language }
                } else {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", { t(language, "dashboard.bot_reports") } }
                        if let Some(status) = report_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.4rem;", "{status}" }
                        }
                        input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.bot_id\")}", value: "{report_bot_id.read()}", oninput: move |evt| report_bot_id.set(evt.value()) }
                        div { style: "display: flex; gap: 0.5rem; margin-top: 0.6rem; flex-wrap: wrap;",
                            button { r#type: "button", class: "dex-workspace-tab", onclick: fetch_report_action, { t(language, "dashboard.preview") } }
                            button { r#type: "button", class: "dex-workspace-tab active", onclick: download_report_action, { t(language, "dashboard.download_csv") } }
                        }
                        if let Some(json) = report_json.read().clone() {
                            textarea { class: "dex-form-control", rows: "8", readonly: true, value: "{json}", style: "margin-top: 0.5rem; font-family: 'IBM Plex Mono', monospace; font-size: 0.78rem;" }
                        }
                    }
                }
            }
        }
    } else if workspace_key == "brokers" {
        // Top-level credentials manager. Lives at the same nav depth as
        // Builder / Automation / Operations so users can register their broker
        // API keys without digging into Operations → Credentials. The bot form's
        // "Register a new broker API key" button switches the workspace to
        // this panel.
        let creds_snapshot = credentials.read().clone();
        let active_count = creds_snapshot.iter().filter(|c| c.is_active).count();
        let revoked_count = creds_snapshot.len() - active_count;
        let method = connect_method.read().clone();
        rsx! {
            div { class: "cx",
                style { {CONNECTIONS_CSS} }
                div { class: "cx-head",
                    div {
                        h2 { { t(language, "dashboard.workspace.brokers") } }
                        p {
                            { t(language, "dashboard.conn.subtitle") } " "
                            { broker_setup_guide_link(language) }
                        }
                    }
                    div { class: "cx-stats",
                        span { class: if active_count > 0 { "cx-stat on" } else { "cx-stat" },
                            strong { "{active_count}" }
                            { t(language, "dashboard.conn.active") }
                        }
                        if revoked_count > 0 {
                            span { class: "cx-stat",
                                strong { "{revoked_count}" }
                                { t(language, "dashboard.conn.revoked") }
                            }
                        }
                    }
                }
                if let Some(status) = credential_status.read().clone() {
                    {
                        let lower = status.to_lowercase();
                        let is_error = lower.contains("failed")
                            || lower.contains("error")
                            || lower.contains("required")
                            || lower.contains("http 4")
                            || lower.contains("http 5")
                            || lower.starts_with("pick ")
                            || lower.starts_with("add a ");
                        let style = if is_error {
                            "padding: 0.65rem 0.8rem; border-radius: 10px; border: 1px solid rgba(255, 71, 87, 0.32); background: rgba(255, 71, 87, 0.08); color: #ffb3ba; font-size: 0.86rem; line-height: 1.5; margin-bottom: 0.7rem;"
                        } else {
                            "padding: 0.6rem 0.8rem; border-radius: 10px; border: 1px solid rgba(63, 207, 155, 0.22); background: rgba(63, 207, 155, 0.06); color: var(--gain-light); font-size: 0.86rem; line-height: 1.5; margin-bottom: 0.7rem;"
                        };
                        rsx! { div { style: "{style}", "{status}" } }
                    }
                }

                // ── Existing credentials ──────────────────────────────────────
                section {
                    h3 { class: "cx-section-title", { t(language, "dashboard.conn.yours") } }
                    if creds_snapshot.is_empty() {
                        div { class: "cx-empty",
                            i { class: "fas fa-plug", "aria-hidden": "true" }
                            strong { { t(language, "dashboard.conn.empty_title") } }
                            span { { t(language, "dashboard.conn.empty_body") } }
                        }
                    } else {
                        div { class: "cx-grid",
                            for item in creds_snapshot.iter() {
                                {
                                    let cid_for_revoke = item.credential_id.clone();
                                    let cid_for_edit = item.credential_id.clone();
                                    let label_text = item.label.clone();
                                    let broker_label = displayed_broker_options
                                        .iter()
                                        .find(|o| o.slug == item.broker)
                                        .map(|o| o.label.clone())
                                        .unwrap_or_else(|| item.broker.clone());
                                    let initial = broker_label.chars().next().unwrap_or('?').to_uppercase().to_string();
                                    let cid_label = item.credential_id.clone();
                                    let cid_short: String = cid_label.chars().take(8).collect();
                                    let is_active = item.is_active;
                                    rsx! {
                                        div { class: if is_active { "cx-card" } else { "cx-card off" },
                                            span { class: "cx-avatar", "aria-hidden": "true", "{initial}" }
                                            div { style: "min-width: 0;",
                                                div { class: "cx-name", title: "{label_text}", "{label_text}" }
                                                div { class: "cx-meta",
                                                    span { "{broker_label}" }
                                                    span { "·" }
                                                    span { title: "{cid_label}", style: "font-family: 'IBM Plex Mono', monospace;", "{cid_short}" }
                                                }
                                            }
                                            span { class: if is_active { "cx-pill ok" } else { "cx-pill off" },
                                                { if is_active { t(language, "dashboard.brokers.active") } else { t(language, "dashboard.brokers.revoked") } }
                                            }
                                            if is_active {
                                                div { class: "cx-actions",
                                                    // Edit pulls the decrypted credential via
                                                    // /api/credentials/:id/reveal and pre-fills the
                                                    // form. Save then routes through /rotate so the
                                                    // credential_id stays stable for any wired bots.
                                                    button {
                                                        r#type: "button",
                                                        class: "cx-btn",
                                                        onclick: move |_| {
                                                            let cid = cid_for_edit.clone();
                                                            credential_status.set(Some(t(language, "dashboard.brokers.loading_credential").to_string()));
                                                            #[cfg(target_arch = "wasm32")]
                                                            spawn_local(async move {
                                                                match reveal_credential(&cid).await {
                                                                    Ok(revealed) => {
                                                                        credential_broker.set(revealed.broker);
                                                                        credential_label.set(revealed.label);
                                                                        credential_api_key.set(revealed.api_key);
                                                                        credential_secret_key.set(revealed.secret_key);
                                                                        credential_passphrase.set(revealed.passphrase.unwrap_or_default());
                                                                        editing_credential_id.set(Some(revealed.credential_id));
                                                                        connect_method.set("exchange".to_string());
                                                                        credential_status.set(Some(t(language, "dashboard.brokers.editing_credential").to_string()));
                                                                        // Bring the now-filled form into view.
                                                                        if let Some(el) = web_sys::window()
                                                                            .and_then(|w| w.document())
                                                                            .and_then(|d| d.get_element_by_id("cx-add"))
                                                                        {
                                                                            el.scroll_into_view();
                                                                        }
                                                                    }
                                                                    Err(err) => credential_status.set(Some(format!("{} {err}", t(language, "dashboard.brokers.load_failed")))),
                                                                }
                                                            });
                                                            #[cfg(not(target_arch = "wasm32"))]
                                                            { let _ = cid; }
                                                        },
                                                        i { class: "fas fa-pen", "aria-hidden": "true" }
                                                        { t(language, "dashboard.brokers.edit") }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: "cx-btn danger",
                                                        onclick: move |_| revoke_credential_action(cid_for_revoke.clone()),
                                                        i { class: "fas fa-ban", "aria-hidden": "true" }
                                                        { t(language, "dashboard.brokers.revoke") }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // ── Add a connection ──────────────────────────────────────────
                section { id: "cx-add",
                    h3 { class: "cx-section-title", { t(language, "dashboard.conn.add") } }
                    div { class: "cx-methods", role: "radiogroup", "aria-label": t(language, "dashboard.conn.add"),
                        button {
                            r#type: "button",
                            role: "radio",
                            class: "cx-method",
                            "aria-checked": if method == "wallet" { "true" } else { "false" },
                            onclick: move |_| connect_method.set("wallet".to_string()),
                            span { class: "ic", i { class: "fas fa-wallet", "aria-hidden": "true" } }
                            span { class: "t",
                                { t(language, "connect.choice.wallet") }
                                span { class: "eq-pill eq-pill--accent", style: "font-size: 0.68rem;", { t(language, "connect.choice.recommended") } }
                            }
                            span { class: "b", { t(language, "connect.choice.wallet_body") } }
                        }
                        button {
                            r#type: "button",
                            role: "radio",
                            class: "cx-method",
                            "aria-checked": if method == "exchange" { "true" } else { "false" },
                            onclick: move |_| connect_method.set("exchange".to_string()),
                            span { class: "ic", i { class: "fas fa-key", "aria-hidden": "true" } }
                            span { class: "t", { t(language, "connect.choice.exchange") } }
                            span { class: "b", { t(language, "connect.choice.exchange_body") } }
                        }
                        button {
                            r#type: "button",
                            role: "radio",
                            class: "cx-method",
                            "aria-checked": if method == "solana" { "true" } else { "false" },
                            onclick: move |_| connect_method.set("solana".to_string()),
                            span { class: "ic", i { class: "fas fa-bolt", "aria-hidden": "true" } }
                            span { class: "t", { t(language, "connect.choice.solana") } }
                            span { class: "b", { t(language, "connect.choice.solana_body") } }
                        }
                    }
                    if method == "wallet" {
                        crate::components::connect_to_trade::ConnectToTradePanel { lang: language, embedded: true }
                    } else if method == "solana" {
                        crate::components::solana_perps_connect::SolanaPerpsConnect {
                            language,
                            on_connected: {
                                let mut refresh_credentials = refresh_credentials.clone();
                                move |_id: String| refresh_credentials(())
                            },
                        }
                    } else {
                        // ── Add new credential ────────────────────────────────────────
                        // Two shapes depending on broker family:
                        //   - CEX (Binance, Coinbase, etc.): API key + secret + optional
                        //     passphrase. Saved via /api/credentials.
                        //   - On-chain (PancakeSwap, SushiSwap, GMX V2): no static keys.
                        //     Capture wallet address + chain for display; the user runs
                        //     the on-chain approval below via AllowanceApprovalCard.
                        {
                            let selected_broker = credential_broker.read().clone();
                            let selected_chain = credential_chain.read().clone();
                            let is_onchain = is_onchain_broker_slug(&selected_broker);
                            let chain_explorer = chain_explorer_info(&selected_chain);
                            rsx! {
                                div { class: "dex-indicator-panel", style: "padding: 1.15rem 1.2rem; margin-bottom: 1rem;",
                                    div { style: "color: var(--text-light); font-weight: 700; font-size: 1rem; margin-bottom: 0.7rem;", { t(language, "dashboard.brokers.add_new_key") } }
                                    div { class: "dex-form-grid",
                                        div {
                                            label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.broker") } }
                                            select {
                                                class: "dex-form-control",
                                                value: "{selected_broker}",
                                                onchange: move |evt| credential_broker.set(evt.value()),
                                                option { value: "", disabled: true, { t(language, "dashboard.brokers.select_broker") } }
                                                for opt in displayed_broker_options.iter().filter(|o| o.slug != "wallet") {
                                                    option { value: "{opt.slug}", "{opt.label}" }
                                                }
                                            }
                                            // Per-exchange "Connect" button + setup checklist.
                                            // Renders nothing for on-chain or unsupported brokers,
                                            // so the manual paste form below stays the fallback.
                                            crate::components::exchange_connect_button::ExchangeConnectButton {
                                                language: language,
                                                broker_slug: selected_broker.clone(),
                                            }
                                        }
                                        div {
                                            label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.label") } }
                                            input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.brokers.label_placeholder\")}",
                                                value: "{credential_label.read()}",
                                                oninput: move |evt| credential_label.set(evt.value()) }
                                        }
                                        if is_onchain {
                                            // For on-chain brokers we capture the wallet
                                            // address only — there's no secret to share
                                            // with the platform. Auth happens by signing.
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.network") } }
                                                select {
                                                    class: "dex-form-control",
                                                    value: "{selected_chain}",
                                                    onchange: move |evt| credential_chain.set(evt.value()),
                                                    for (slug, label) in supported_chains().iter() {
                                                        option { value: "{slug}", "{label}" }
                                                    }
                                                }
                                            }
                                            div { style: "grid-column: 1 / -1;",
                                                label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.wallet_public_address") } }
                                                input { class: "dex-form-control", r#type: "text", placeholder: "{t(language, \"dashboard.brokers.wallet_placeholder\")}", autocomplete: "off",
                                                    value: "{credential_api_key.read()}",
                                                    oninput: move |evt| credential_api_key.set(evt.value()) }
                                                small { style: "display: block; color: rgba(148,163,184,0.7); margin-top: 0.3rem; font-size: 0.78rem; line-height: 1.5;",
                                                    { t(language, "dashboard.brokers.wallet_help") } }
                                            }
                                        } else {
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.api_key") } }
                                                input { class: "dex-form-control", r#type: "password", placeholder: "{t(language, \"dashboard.brokers.api_key_placeholder\")}", autocomplete: "off",
                                                    value: "{credential_api_key.read()}",
                                                    oninput: move |evt| credential_api_key.set(evt.value()) }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.api_secret") } }
                                                input { class: "dex-form-control", r#type: "password", placeholder: "{t(language, \"dashboard.brokers.api_secret_placeholder\")}", autocomplete: "off",
                                                    value: "{credential_secret_key.read()}",
                                                    oninput: move |evt| credential_secret_key.set(evt.value()) }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.passphrase_optional") } }
                                                input { class: "dex-form-control", r#type: "password", placeholder: "{t(language, \"dashboard.brokers.passphrase_help\")}", autocomplete: "off",
                                                    value: "{credential_passphrase.read()}",
                                                    oninput: move |evt| credential_passphrase.set(evt.value()) }
                                            }
                                            label {
                                                style: "display: flex; gap: 0.5rem; align-items: flex-start; cursor: pointer; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-top: 0.2rem;",
                                                input {
                                                    r#type: "checkbox",
                                                    checked: *credential_is_testnet.read(),
                                                    onchange: move |_| { let v = *credential_is_testnet.read(); credential_is_testnet.set(!v); },
                                                }
                                                span { { t(language, "dashboard.conn.testnet") } }
                                            }
                                        }
                                    }
                                    div { style: "display: flex; gap: 0.5rem; margin-top: 0.85rem; flex-wrap: wrap; align-items: center;",
                                        // Inline closure so the save action is colocated with
                                        // the button — the previous indirection through a
                                        // top-of-function closure made the click handler a
                                        // moving target during refactors and broke silently.
                                        button {
                                            r#type: "button",
                                            class: "dex-workspace-tab active",
                                            onclick: move |_| {
                                                let broker = credential_broker.read().trim().to_string();
                                                let label = credential_label.read().trim().to_string();
                                                let api_key = credential_api_key.read().trim().to_string();
                                                let secret_key = credential_secret_key.read().trim().to_string();
                                                let passphrase = optional_string(credential_passphrase.read().as_str());
                                                let is_testnet = *credential_is_testnet.read();
                                                let editing_id = editing_credential_id.read().clone();

                                                if broker.is_empty() {
                                                    credential_status.set(Some(t(language, "dashboard.brokers.pick_broker").to_string()));
                                                    return;
                                                }
                                                if label.is_empty() {
                                                    credential_status.set(Some(t(language, "dashboard.brokers.add_label").to_string()));
                                                    return;
                                                }
                                                let onchain = is_onchain_broker_slug(&broker);
                                                if !onchain && (api_key.is_empty() || secret_key.is_empty()) {
                                                    credential_status.set(Some(t(language, "dashboard.brokers.api_required").to_string()));
                                                    return;
                                                }
                                                if onchain && api_key.is_empty() {
                                                    credential_status.set(Some(t(language, "dashboard.brokers.wallet_required").to_string()));
                                                    return;
                                                }

                                                credential_status.set(Some(t(language, "dashboard.brokers.saving_credential").to_string()));

                                                // When editing an existing credential we go through
                                                // /rotate so the credential_id stays the same and any
                                                // bots already wired to it keep working. Creating a
                                                // new credential always uses POST /api/credentials.
                                                if let Some(cid) = editing_id {
                                                    let rotate_payload = CredentialRotatePayload {
                                                        api_key: api_key.clone(),
                                                        secret_key: if onchain { String::new() } else { secret_key.clone() },
                                                        passphrase: passphrase.clone(),
                                                    };

                                                    #[cfg(target_arch = "wasm32")]
                                                    spawn_local(async move {
                                                        match rotate_credential(&cid, rotate_payload).await {
                                                            Ok(_) => match fetch_credentials().await {
                                                                Ok(items) => {
                                                                    credentials.set(items);
                                                                    credential_broker.set(String::new());
                                                                    credential_label.set(String::new());
                                                                    credential_api_key.set(String::new());
                                                                    credential_secret_key.set(String::new());
                                                                    credential_passphrase.set(String::new());
                                                                    editing_credential_id.set(None);
                                                                    credential_status.set(Some(t(language, "dashboard.brokers.credential_saved").to_string()));
                                                                }
                                                                Err(err) => credential_status.set(Some(format!("{} {err}", t(language, "dashboard.brokers.save_failed_refresh")))),
                                                            },
                                                            Err(err) => credential_status.set(Some(format!("{} {err}", t(language, "dashboard.brokers.save_failed")))),
                                                        }
                                                    });
                                                    #[cfg(not(target_arch = "wasm32"))]
                                                    { let _ = rotate_payload; let _ = cid; }
                                                } else {
                                                    let payload = CredentialCreatePayload {
                                                        broker: broker.clone(),
                                                        label: label.clone(),
                                                        api_key: api_key.clone(),
                                                        // On-chain has no secret; send empty.
                                                        secret_key: if onchain { String::new() } else { secret_key.clone() },
                                                        passphrase: passphrase.clone(),
                                                        is_testnet,
                                                    };

                                                    #[cfg(target_arch = "wasm32")]
                                                    spawn_local(async move {
                                                        match create_credential(payload).await {
                                                            Ok(_) => match fetch_credentials().await {
                                                                Ok(items) => {
                                                                    credentials.set(items);
                                                                    credential_broker.set(String::new());
                                                                    credential_label.set(String::new());
                                                                    credential_api_key.set(String::new());
                                                                    credential_secret_key.set(String::new());
                                                                    credential_passphrase.set(String::new());
                                                                    credential_is_testnet.set(false);
                                                                    credential_status.set(Some(t(language, "dashboard.brokers.credential_saved").to_string()));
                                                                }
                                                                Err(err) => credential_status.set(Some(format!("{} {err}", t(language, "dashboard.brokers.save_failed_refresh")))),
                                                            },
                                                            Err(err) => credential_status.set(Some(format!("{} {err}", t(language, "dashboard.brokers.save_failed")))),
                                                        }
                                                    });
                                                    #[cfg(not(target_arch = "wasm32"))]
                                                    { let _ = payload; }
                                                }
                                            },
                                            {
                                                if editing_credential_id.read().is_some() {
                                                    t(language, "dashboard.brokers.save_changes")
                                                } else {
                                                    t(language, "dashboard.brokers.save_key")
                                                }
                                            }
                                        }
                                        if editing_credential_id.read().is_some() {
                                            button {
                                                r#type: "button",
                                                class: "dex-workspace-tab",
                                                onclick: move |_| {
                                                    editing_credential_id.set(None);
                                                    credential_broker.set(String::new());
                                                    credential_label.set(String::new());
                                                    credential_api_key.set(String::new());
                                                    credential_secret_key.set(String::new());
                                                    credential_passphrase.set(String::new());
                                                    credential_status.set(None);
                                                },
                                                { t(language, "dashboard.brokers.cancel_edit") }
                                            }
                                        }
                                        button { r#type: "button", class: "dex-workspace-tab", onclick: move |_| refresh_credentials(()), { t(language, "dashboard.brokers.refresh_list") } }
                                    }
                                    // On-chain brokers need a one-time approval so the
                                    // trading contract can move tokens on the user's behalf.
                                    // Includes a transparency block linking the contract on
                                    // the network's block explorer so users can verify the
                                    // code (and the "transfer back" guarantee) themselves.
                                    if is_onchain {
                                        div { style: "margin-top: 1rem; padding: 0.95rem 1.05rem; border-radius: 12px; border: 1px solid rgba(0, 178, 252, 0.126); background: rgba(0, 178, 252, 0.035);",
                                            div { style: "color: var(--text-light); font-weight: 700; font-size: 0.95rem; margin-bottom: 0.4rem;",
                                                "{t(language, \"dashboard.brokers.verify_contract_title\")} " { chain_explorer.display_name } }
                                            p { style: "color: rgba(148,163,184,0.85); font-size: 0.85rem; line-height: 1.55; margin: 0 0 0.65rem;",
                                                "{t(language, \"dashboard.brokers.verify_contract_body\")} " { chain_explorer.display_name } "." }
                                            if let Some(spender) = chain_explorer.spender_address {
                                                {
                                                    let explorer_link = format!("{}/address/{}", chain_explorer.explorer_base, spender);
                                                    rsx! {
                                                        div { style: "display: flex; flex-wrap: wrap; gap: 0.45rem; align-items: center; font-family: 'IBM Plex Mono', monospace; font-size: 0.8rem;",
                                                            span { style: "color: rgba(148,163,184,0.7);", { t(language, "dashboard.brokers.trading_contract") } }
                                                            a {
                                                                href: "{explorer_link}",
                                                                target: "_blank",
                                                                rel: "noopener noreferrer",
                                                                style: "color: var(--accent-brand-light); text-decoration: underline; word-break: break-all;",
                                                                "{spender}"
                                                            }
                                                        }
                                                    }
                                                }
                                            } else {
                                                p { style: "color: rgba(148,163,184,0.7); font-size: 0.82rem; margin: 0;",
                                                    { t(language, "dashboard.brokers.protocol_level") } }
                                            }
                                        }
                                        div { style: "margin-top: 1rem;",
                                            AllowanceApprovalCard { lang: language }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // ── Rotate (advanced) ─────────────────────────────────────────
                details { class: "dex-indicator-panel", style: "padding: 1.15rem 1.2rem;",
                    summary { style: "cursor: pointer; color: var(--accent-brand-light); font-weight: 700; font-size: 0.92rem;", { t(language, "dashboard.brokers.rotate_keys") } }
                    p { style: "margin: 0.55rem 0 0.85rem; color: rgba(148,163,184,0.78); font-size: 0.84rem; line-height: 1.5;",
                        { t(language, "dashboard.brokers.rotate_help") } }
                    {
                        let active_creds: Vec<_> = credentials
                            .read()
                            .iter()
                            .filter(|c| c.is_active)
                            .cloned()
                            .collect();
                        if active_creds.is_empty() {
                            rsx! {
                                div { style: "color: rgba(148,163,184,0.7); font-size: 0.84rem;",
                                    { t(language, "dashboard.brokers.no_active_keys") } }
                            }
                        } else {
                            rsx! {
                                div { class: "dex-form-grid",
                                    div {
                                        label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.credential_to_rotate") } }
                                        select {
                                            class: "dex-form-control",
                                            value: "{rotate_credential_id.read()}",
                                            onchange: move |evt| rotate_credential_id.set(evt.value()),
                                            option { value: "", disabled: true, { t(language, "dashboard.brokers.select_saved_key") } }
                                            for cred in active_creds.iter() {
                                                option { value: "{cred.credential_id}", "{cred.label} ({cred.broker})" }
                                            }
                                        }
                                    }
                                    div {
                                        label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.new_api_key") } }
                                        input { class: "dex-form-control", r#type: "password", placeholder: "{t(language, \"dashboard.brokers.new_api_key\")}", autocomplete: "off",
                                            value: "{rotate_api_key.read()}",
                                            oninput: move |evt| rotate_api_key.set(evt.value()) }
                                    }
                                    div {
                                        label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.new_api_secret") } }
                                        input { class: "dex-form-control", r#type: "password", placeholder: "{t(language, \"dashboard.brokers.new_api_secret\")}", autocomplete: "off",
                                            value: "{rotate_secret_key.read()}",
                                            oninput: move |evt| rotate_secret_key.set(evt.value()) }
                                    }
                                    div {
                                        label { style: "display: block; font-size: 0.8rem; color: rgba(148,163,184,0.85); margin-bottom: 0.3rem; font-weight: 600;", { t(language, "dashboard.brokers.new_passphrase") } }
                                        input { class: "dex-form-control", r#type: "password", placeholder: "{t(language, \"dashboard.brokers.coinbase_only\")}", autocomplete: "off",
                                            value: "{rotate_passphrase.read()}",
                                            oninput: move |evt| rotate_passphrase.set(evt.value()) }
                                    }
                                }
                                div { style: "margin-top: 0.7rem;",
                                    button { r#type: "button", class: "dex-workspace-tab", onclick: rotate_credential_action, { t(language, "dashboard.brokers.rotate_keys_action") } }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else if workspace_key == "blockchain" {
        let chain_key = active_chain.read().clone();
        rsx! {
            div {
                div { class: "dex-subtab-bar",
                    button {
                        r#type: "button",
                        class: if chain_key == "evm" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_chain.set("evm".to_string()),
                        "EVM"
                    }
                    button {
                        r#type: "button",
                        class: if chain_key == "solana" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_chain.set("solana".to_string()),
                        "Solana"
                    }
                }
                if chain_key == "solana" {
                    SolanaDashboardEmbed { lang: language }
                } else {
                    EvmDashboardEmbed { lang: language }
                }
            }
        }
    } else if workspace_key == "marketplace" {
        rsx! {
            div {
                div { class: "dex-section-title", { t(language, "dashboard.marketplace.title") } }
                div { style: "display: grid; gap: 0.7rem;",
                    for pack in marketplace_packs(*user_tier.read()).into_iter() {
                        div { class: "dex-indicator-panel",
                            div { style: "display: flex; justify-content: space-between; gap: 1rem; align-items: flex-start; flex-wrap: wrap;",
                                div {
                                    div { style: "color: #f8fafc; font-weight: 700; font-size: 0.95rem;", "{pack.name}" }
                                    div { style: "color: rgba(148,163,184,0.7); font-size: 0.82rem; margin-top: 0.2rem;", "{pack.summary}" }
                                    div { style: "color: rgba(148,163,184,0.52); font-size: 0.78rem; margin-top: 0.35rem;", "{pack.metrics}" }
                                }
                                span {
                                    style: if pack.unlocked { "color: #00b2fc;" } else { "color: rgba(148,163,184,0.4);" },
                                    { if pack.unlocked { format!("Included | {}", pack.badge) } else { format!("Locked | {}", pack.badge) } }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else if *is_admin_user.read() {
        rsx! {
            div {
                if let Some(status) = admin_status.read().clone() {
                    div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.65rem;", "{status}" }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 0.75rem;",
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", "{admin_overview.read().total_users}" }
                        span { class: "dex-stat-lbl", "Users" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", "{admin_overview.read().active_users}" }
                        span { class: "dex-stat-lbl", "Active" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", { format!("${:.0}", admin_overview.read().mrr) } }
                        span { class: "dex-stat-lbl", "MRR" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", { format!("${:.0}", admin_overview.read().arr) } }
                        span { class: "dex-stat-lbl", "ARR" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", { format!("{:.1}%", admin_overview.read().churn_rate) } }
                        span { class: "dex-stat-lbl", "Churn" }
                    }
                }
            }
        }
    } else {
        rsx! {}
    };

    let bot_sidebar = rsx! {
        div { class: "dex-bot-sidebar",
            Link { class: "dex-create-btn", to: Route::BotWizardRoute { lang: language },
                span { class: "dex-create-plus", "+" }
                span { class: "dex-create-copy",
                    span { class: "dex-create-title", { t(language, "dashboard.sidebar.create_bot") } }
                    span { class: "dex-create-subtitle", { t(language, "dashboard.sidebar.wizard_subtitle") } }
                }
            }
            button {
                r#type: "button",
                class: "dex-create-advanced",
                style: "background: none; border: 0; color: var(--text-muted); font-size: 0.8rem; text-decoration: underline; cursor: pointer; padding: 0.25rem 0; justify-self: start;",
                onclick: open_create,
                { t(language, "wizard.advanced_link") }
            }
            // Per-bot research progress banner. Shown while a backtest/MC is
            // in flight (Info), or for ~the next render after it finishes
            // (Success / Error). Color follows StatusKind: blue / green / red.
            if let Some((msg, kind)) = saved_bot_research_status.read().clone() {
                {
                    let in_flight = saved_bot_research_in_flight.read().is_some();
                    let kind_class = match kind {
                        StatusKind::Info => "is-info",
                        StatusKind::Success => "is-success",
                        StatusKind::Error => "is-error",
                    };
                    rsx! {
                        div { class: format!("dex-research-banner {}", kind_class),
                            if in_flight {
                                span { class: "dex-bot-spinner", aria_hidden: "true" }
                            }
                            span { class: "dex-research-banner-msg", "{msg}" }
                            if !in_flight {
                                button {
                                    r#type: "button",
                                    class: "dex-research-banner-close",
                                    "aria-label": t(language, "common.close"),
                                    onclick: {
                                        let mut status_banner = saved_bot_research_status.clone();
                                        move |_| status_banner.set(None)
                                    },
                                    "✕"
                                }
                            }
                        }
                    }
                }
            }
            if *loading.read() {
                div { style: "color: rgba(148,163,184,0.6); font-size: 0.83rem; text-align: center; padding: 0.5rem;", { t(language, "dashboard.sidebar.loading") } }
            } else if bots.read().is_empty() {
                div { style: "color: rgba(148,163,184,0.7); font-size: 0.85rem; text-align: center; padding: 1rem 0; display: grid; gap: 0.6rem;",
                    { t(language, "dashboard.empty.no_bots") }
                    Link { class: "btn btn-primary", to: Route::BotWizardRoute { lang: language }, { t(language, "dashboard.empty.create_first") } }
                }
            } else {
                for bot in bots.read().iter().cloned() {
                    {
                        let is_sel = selected_bot_id.read().as_deref() == Some(bot.id.as_str());
                        let bot_id_click = bot.id.clone();
                        // Per-bot indicators from the map (populated for every
                        // bot up front), so cards show live values without a
                        // click. "--" only while this bot's fetch is pending.
                        let card_ind = bot_indicators.read().get(&bot.id).cloned().unwrap_or_default();
                        let rsi_str = card_ind.rsi
                            .map(|v| format!("{:.1}", v))
                            .unwrap_or_else(|| "--".to_string());
                        let macd_str = card_ind.macd
                            .map(|v| format!("{:.4}", v))
                            .unwrap_or_else(|| "--".to_string());
                        let ema_str = card_ind.ema
                            .map(|v| format!("{:.2}", v))
                            .unwrap_or_else(|| "--".to_string());
                        let signal_str = card_ind.recommendation
                            .clone()
                            .unwrap_or_else(|| "--".to_string());
                        let pnl_str = format!("${:.2}", bot.profit.unwrap_or(0.0));
                        let win_str = bot_win_rate(&bot);
                        let broker_str = venue_display(language, bot.broker.as_deref());
                        let credential_label = bot.credential_label.clone();
                        let actions_open = expanded_actions.read().contains(&bot.id);
                        rsx! {
                            div {
                                class: if is_sel { "dex-bot-card is-selected" } else if bot.is_active { "dex-bot-card is-active-bot" } else { "dex-bot-card" },
                                onclick: {
                                    let mut sel = selected_bot_id.clone();
                                    move |_| {
                                        sel.set(Some(bot_id_click.clone()));
                                    }
                                },
                                div { class: "dex-bot-card-top",
                                    div {
                                        div { class: "dex-bot-name", "{bot.name}" }
                                        div { class: "dex-bot-symbol",
                                            span {
                                                class: if bot.is_active { "dex-status-dot active" } else { "dex-status-dot inactive" },
                                            }
                                            "{bot.symbol} · {broker_str}"
                                        }
                                        if let Some(label) = credential_label.as_ref() {
                                            div {
                                                class: "dex-bot-credential",
                                                style: "color: rgba(148,163,184,0.75); font-size: 0.72rem; margin-top: 0.15rem;",
                                                title: "Saved API key bound to this bot",
                                                i { class: "fas fa-key", style: "margin-right: 0.3rem; opacity: 0.7;" }
                                                "API: {label}"
                                            }
                                        }
                                    }
                                    div { style: "display: flex; flex-direction: column; align-items: flex-end; gap: 0.25rem;",
                                        if bot.simulation_mode {
                                            span { class: "dex-badge-mode", "SIM" }
                                        } else {
                                            span { class: "dex-badge-success", "LIVE" }
                                        }
                                        span { style: "color: rgba(148,163,184,0.5); font-size: 0.68rem;", "P&L: {pnl_str}" }
                                    }
                                }
                                div { class: "dex-bot-params",
                                    div { class: "dex-param",
                                        span { class: "dex-param-lbl", "RSI" }
                                        span { class: "dex-param-val", "{rsi_str}" }
                                    }
                                    div { class: "dex-param",
                                        span { class: "dex-param-lbl", "MACD" }
                                        span { class: "dex-param-val", "{macd_str}" }
                                    }
                                    div { class: "dex-param",
                                        span { class: "dex-param-lbl", "EMA" }
                                        span { class: "dex-param-val", "{ema_str}" }
                                    }
                                    div { class: "dex-param",
                                        span { class: "dex-param-lbl", "Signal" }
                                        span { class: "dex-param-val", "{signal_str}" }
                                    }
                                    div { class: "dex-param",
                                        span { class: "dex-param-lbl", "Win%" }
                                        span { class: "dex-param-val", "{win_str}" }
                                    }
                                    div { class: "dex-param",
                                        span { class: "dex-param-lbl", "Trades" }
                                        span { class: "dex-param-val", "{bot.total_trades.unwrap_or(0)}" }
                                    }
                                }
                                button {
                                    r#type: "button",
                                    class: if actions_open { "dex-bot-actions-toggle is-open" } else { "dex-bot-actions-toggle" },
                                    "aria-expanded": if actions_open { "true" } else { "false" },
                                    title: t(language, "dashboard.bot.actions_toggle"),
                                    onclick: {
                                        let bot_id_actions = bot.id.clone();
                                        let mut expanded = expanded_actions.clone();
                                        move |evt: MouseEvent| {
                                            evt.stop_propagation();
                                            let mut set = expanded.read().clone();
                                            if !set.remove(&bot_id_actions) {
                                                set.insert(bot_id_actions.clone());
                                            }
                                            expanded.set(set);
                                        }
                                    },
                                    i { class: "fas fa-sliders-h" }
                                    span { { t(language, "dashboard.bot.actions_toggle") } }
                                    i { class: "fas fa-chevron-down dex-bot-actions-chevron" }
                                }
                                if actions_open {
                                div { class: "dex-bot-actions",
                                    // Row 1: primary state (start/stop) and delete.
                                    button {
                                        r#type: "button",
                                        class: if bot.is_active { "dex-bot-action-btn dex-bot-toggle stop" } else { "dex-bot-action-btn dex-bot-toggle start" },
                                        title: if bot.is_active { t(language, "dashboard.bot.toggle.stop") } else { t(language, "dashboard.bot.toggle.start") },
                                        disabled: toggling_bots.read().contains(&bot.id),
                                        onclick: {
                                            let bot_id_toggle = bot.id.clone();
                                            let is_active = bot.is_active;
                                            let is_live = !bot.simulation_mode;
                                            let mut stop_confirm = stop_confirm;
                                            move |evt: MouseEvent| {
                                                evt.stop_propagation();
                                                if is_active && is_live {
                                                    stop_confirm.set(Some(bot_id_toggle.clone()));
                                                } else {
                                                    on_toggle_bot((bot_id_toggle.clone(), !is_active));
                                                }
                                            }
                                        },
                                        i { class: if toggling_bots.read().contains(&bot.id) { "fas fa-spinner fa-spin" } else if bot.is_active { "fas fa-stop" } else { "fas fa-play" } }
                                        span { { if bot.is_active { t(language, "dashboard.bot.toggle.stop") } else { t(language, "dashboard.bot.toggle.start") } } }
                                    }
                                    button {
                                        r#type: "button",
                                        class: "dex-bot-action-btn dex-bot-delete",
                                        title: t(language, "dashboard.bot.delete"),
                                        "aria-label": t(language, "dashboard.bot.delete"),
                                        onclick: {
                                            let bot_id_delete = bot.id.clone();
                                            move |evt: MouseEvent| {
                                                evt.stop_propagation();
                                                on_delete_bot(bot_id_delete.clone());
                                            }
                                        },
                                        i { class: "fas fa-trash-can" }
                                        span { { t(language, "dashboard.bot.delete") } }
                                    }
                                    {
                                        let sim_now = bot.simulation_mode;
                                        let busy = sim_toggle_in_flight
                                            .read()
                                            .as_deref()
                                            == Some(bot.id.as_str());
                                        let switch_class = format!(
                                            "dex-mode-switch {}{}",
                                            if sim_now { "is-sim" } else { "is-live" },
                                            if busy { " is-busy" } else { "" },
                                        );
                                        let bot_id_sim = bot.id.clone();
                                        rsx! {
                                            button {
                                                r#type: "button",
                                                class: "{switch_class}",
                                                role: "switch",
                                                "aria-checked": if sim_now { "false" } else { "true" },
                                                "aria-label": "Toggle live or simulation trading",
                                                title: if sim_now { "Currently SIMULATION (paper). Click to switch this bot to LIVE trading." } else { "Currently LIVE. Click to switch this bot to SIMULATION (paper) trading." },
                                                onclick: move |evt: MouseEvent| {
                                                    evt.stop_propagation();
                                                    if !busy {
                                                        on_toggle_simulation((bot_id_sim.clone(), !sim_now));
                                                    }
                                                },
                                                span { class: "dex-mode-switch__knob" }
                                                span { class: "dex-mode-switch__opt sim",
                                                    i { class: "fas fa-flask" }
                                                    "Sim"
                                                }
                                                span { class: "dex-mode-switch__opt live",
                                                    i { class: "fas fa-bolt" }
                                                    "Live"
                                                }
                                            }
                                        }
                                    }
                                    button {
                                        r#type: "button",
                                        class: "dex-bot-action-btn dex-bot-publish",
                                        title: t(language, "dashboard.bot.publish_marketplace_title"),
                                        "aria-label": t(language, "dashboard.bot.publish_marketplace_title"),
                                        onclick: {
                                            let bot_id_pub = bot.id.clone();
                                            let bot_name_pub = bot.name.clone();
                                            let bot_symbol_pub = bot.symbol.clone();
                                            let bot_broker_pub = bot.broker.clone().unwrap_or_default();
                                            move |evt: MouseEvent| {
                                                evt.stop_propagation();
                                                open_publish_to_marketplace((
                                                    bot_id_pub.clone(),
                                                    bot_name_pub.clone(),
                                                    bot_symbol_pub.clone(),
                                                    bot_broker_pub.clone(),
                                                ));
                                            }
                                        },
                                        i { class: "fas fa-store" }
                                        span { { t(language, "dashboard.bot.publish_marketplace") } }
                                    }
                                    if stop_confirm.read().as_deref() == Some(bot.id.as_str()) {
                                        div { role: "alertdialog", style: "flex-basis: 100%; display: grid; gap: 0.4rem; padding: 0.6rem; border-radius: 10px; background: rgba(251, 191, 36, 0.08); border: 1px solid rgba(251, 191, 36, 0.35);",
                                            span { style: "font-size: 0.8rem; color: var(--text-light); line-height: 1.4;", { t(language, "dashboard.bot.stop_confirm") } }
                                            div { style: "display: flex; flex-wrap: wrap; gap: 0.4rem;",
                                                button {
                                                    r#type: "button",
                                                    class: "dex-bot-action-btn",
                                                    onclick: {
                                                        let id = bot.id.clone();
                                                        let mut stop_confirm = stop_confirm;
                                                        move |evt: MouseEvent| {
                                                            evt.stop_propagation();
                                                            stop_confirm.set(None);
                                                            on_toggle_bot((id.clone(), false));
                                                        }
                                                    },
                                                    { t(language, "dashboard.bot.stop_keep") }
                                                }
                                                button {
                                                    r#type: "button",
                                                    class: "dex-bot-action-btn",
                                                    onclick: {
                                                        let id = bot.id.clone();
                                                        let mut stop_confirm = stop_confirm;
                                                        let mut selected_bot_id = selected_bot_id;
                                                        let mut active_bot_tab = active_bot_tab;
                                                        move |evt: MouseEvent| {
                                                            evt.stop_propagation();
                                                            stop_confirm.set(None);
                                                            on_toggle_bot((id.clone(), false));
                                                            selected_bot_id.set(Some(id.clone()));
                                                            active_bot_tab.set("trade".to_string());
                                                        }
                                                    },
                                                    { t(language, "dashboard.bot.stop_and_sell") }
                                                }
                                                button {
                                                    r#type: "button",
                                                    class: "dex-bot-action-btn",
                                                    onclick: {
                                                        let mut stop_confirm = stop_confirm;
                                                        move |evt: MouseEvent| {
                                                            evt.stop_propagation();
                                                            stop_confirm.set(None);
                                                        }
                                                    },
                                                    { t(language, "common.cancel") }
                                                }
                                            }
                                        }
                                    }
                                    if let Some(err) = bot_errors.read().get(&bot.id).cloned() {
                                        div { role: "alert", style: "flex-basis: 100%; color: #ffb3ba; font-size: 0.78rem; line-height: 1.4;",
                                            { t(language, "dashboard.bot.start_failed") } " " "{err}"
                                        }
                                    }
                                    if bot.simulation_mode {
                                        a {
                                            class: "dex-bot-action-btn",
                                            style: "flex-basis: 100%; justify-content: center; text-decoration: none;",
                                            href: format!(
                                                "/{}/bots/new?asset={}&mode=live",
                                                language.as_path(),
                                                crate::pages::bot_wizard::normalize_asset(&bot.symbol),
                                            ),
                                            onclick: move |evt: MouseEvent| evt.stop_propagation(),
                                            i { class: "fas fa-bolt" }
                                            span { { t(language, "dashboard.bot.promote_live") } }
                                        }
                                    }
                                    // Row 2: one Research entry point. The
                                    // individual tools (report, walk-forward,
                                    // backtest, Monte Carlo) live in the
                                    // bot's Research tab — this button just
                                    // takes you there. Shows a spinner while
                                    // any research is running for this bot.
                                    {
                                        let researching = saved_bot_research_in_flight
                                            .read()
                                            .as_ref()
                                            .map(|(id, _)| id == &bot.id)
                                            .unwrap_or(false);
                                        rsx! {
                                            button {
                                                r#type: "button",
                                                class: "dex-bot-action-btn dex-bot-research",
                                                title: "Open this bot's Research tab: full report, walk-forward validation, backtest and Monte Carlo.",
                                                "aria-label": "Open research tab",
                                                onclick: {
                                                    let bot_id_r = bot.id.clone();
                                                    let mut selected_bot_id = selected_bot_id.clone();
                                                    let mut active_bot_tab = active_bot_tab.clone();
                                                    move |evt: MouseEvent| {
                                                        evt.stop_propagation();
                                                        selected_bot_id.set(Some(bot_id_r.clone()));
                                                        active_bot_tab.set("research".to_string());
                                                    }
                                                },
                                                if researching {
                                                    span { class: "dex-bot-spinner", aria_hidden: "true" }
                                                    span { { t(language, "dashboard.bot.running") } }
                                                } else {
                                                    i { class: "fas fa-flask" }
                                                    span { "Research" }
                                                }
                                            }
                                        }
                                    }
                                }
                                }
                            }
                        }
                    }
                }
            }
        }
    };

    let bot_header = if let Some(bot) = selected_bot.as_ref() {
        let pair_abbr = bot
            .symbol
            .chars()
            .filter(|c| c.is_alphabetic())
            .take(3)
            .collect::<String>();
        let live_price = market_data
            .read()
            .price
            .map(|v| format!("${:.2}", v))
            .unwrap_or_else(|| "--".to_string());
        let change_24h = market_data
            .read()
            .change_24h
            .map(|v| format!("{:+.2}%", v))
            .unwrap_or_else(|| "--".to_string());
        let change_color = market_data
            .read()
            .change_24h
            .map(|v| if v >= 0.0 { "#3fcf9b" } else { "#ff7070" })
            .unwrap_or("#94a3b8");
        let vol_str = market_data
            .read()
            .volume
            .map(compact_dashboard_volume)
            .unwrap_or_else(|| "--".to_string());
        let pnl_val = format!("${:.2}", bot.profit.unwrap_or(0.0));
        let roi_val = bot_estimated_roi(bot);
        let trades_val = bot.total_trades.unwrap_or(0).to_string();
        let mode_label = if bot.simulation_mode {
            t(language, "dashboard.header.simulation")
        } else {
            t(language, "dashboard.header.live")
        };
        let broker_label = venue_display(language, bot.broker.as_deref());
        rsx! {
            div { class: "dex-bot-header",
                div { style: "display: flex; align-items: center; gap: 0.9rem;",
                    div { class: "dex-pair-icon", "{pair_abbr}" }
                    div {
                        div { class: "dex-pair-name", "{bot.symbol}" }
                        div { class: "dex-pair-sub", "{bot.name} · {broker_label} · {mode_label}" }
                    }
                }
                div { class: "dex-price-block",
                    div { class: "dex-live-price", "{live_price}" }
                    div { style: format!("color: {}; font-size: 0.88rem; font-weight: 700; font-family: 'IBM Plex Mono', monospace; margin-top: 0.2rem;", change_color),
                        "{change_24h} (24h)"
                    }
                }
                div { class: "dex-header-chips",
                    div { class: "dex-chip",
                        span { class: "dex-chip-lbl", "P&L" }
                        span { class: "dex-chip-val", "{pnl_val}" }
                    }
                    div { class: "dex-chip",
                        span { class: "dex-chip-lbl", "ROI" }
                        span { class: "dex-chip-val", "{roi_val}" }
                    }
                    div { class: "dex-chip",
                        span { class: "dex-chip-lbl", "Trades" }
                        span { class: "dex-chip-val", "{trades_val}" }
                    }
                    div { class: "dex-chip",
                        span { class: "dex-chip-lbl", "Volume" }
                        span { class: "dex-chip-val", "{vol_str}" }
                    }
                    div { class: "dex-chip",
                        span { class: "dex-chip-lbl", "Win %" }
                        span { class: "dex-chip-val", { bot_win_rate(bot) } }
                    }
                }
            }
        }
    } else {
        rsx! {
            div { class: "dex-bot-header",
                div { class: "dex-empty-state", style: "min-height: 80px; display: grid; gap: 0.6rem; justify-items: center;",
                    div { class: "dex-empty-icon", { t(language, "dashboard.header.select_icon") } }
                    span { { t(language, "dashboard.header.select_prompt") } }
                    Link { class: "btn btn-outline-custom", to: Route::BotWizardRoute { lang: language }, "+ " { t(language, "nav.create_bot") } }
                }
            }
        }
    };

    let performance = selected_bot.as_ref().map(|bot| {
        bot_performance
            .read()
            .as_ref()
            .map(|item| item.performance.clone())
            .unwrap_or_else(|| fallback_bot_performance(bot))
    });

    let active_bots_for_selector: Vec<Bot> = bots
        .read()
        .iter()
        .filter(|bot| bot.is_active)
        .cloned()
        .collect();

    // Copy-trading panel: rendered on EVERY bot tab (not just the
    // chart) so the copy-trade cards never vanish when another tab
    // is selected. Defined here, consumed once below the tab panel.
    // Trading Presets temporarily hidden from the dashboard (mirrors the
    // nav link being commented out); the panel code is retained so it can
    // be re-enabled by restoring the `{_copy_trading_panel}` render below.
    let _copy_trading_panel = rsx! {
                div { class: "dex-indicator-panel", style: "margin-top: 0.9rem; border: 1px solid rgba(0, 178, 252, 0.21); background: linear-gradient(180deg, rgba(0, 178, 252, 0.028) 0%, rgba(15,23,42,0.55) 100%);",
                    div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                        div { style: "display: flex; align-items: center; gap: 0.65rem;",
                            button {
                                r#type: "button",
                                style: "appearance: none; cursor: pointer; background: rgba(0, 178, 252, 0.084); border: 1px solid rgba(0, 178, 252, 0.315); color: #a6e1ff; width: 1.9rem; height: 1.9rem; border-radius: 8px; font-weight: 700; font-size: 1rem; line-height: 1; padding: 0;",
                                title: if *copy_panel_open.read() { t(language, "dashboard.copy.hide") } else { t(language, "dashboard.copy.show") },
                                onclick: {
                                    let mut copy_panel_open = copy_panel_open.clone();
                                    move |_| {
                                        let cur = *copy_panel_open.read();
                                        copy_panel_open.set(!cur);
                                    }
                                },
                                { if *copy_panel_open.read() { "−" } else { "+" } }
                            }
                            div {
                                div { style: "display: flex; align-items: center; gap: 0.5rem;",
                                    span { style: "font-size: 1.2rem;", "👥" }
                                    div { class: "dex-section-title", style: "margin: 0;", { t(language, "dashboard.copy.title") } }
                                    span { style: "padding: 0.15rem 0.55rem; background: rgba(0, 178, 252, 0.126); color: #a6e1ff; border-radius: 999px; font-size: 0.7rem; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase;",
                                        {
                                            // Count comes from the public
                                            // leaders fetch; empty means
                                            // either still loading or the
                                            // endpoint hasn't returned yet.
                                            let count = featured_leaders_data.read().len();
                                            let count_text = if count == 0 {
                                                "—".to_string()
                                            } else {
                                                count.to_string()
                                            };
                                            format!("{} {}", count_text, t(language, "dashboard.copy.active_suffix"))
                                        }
                                    }
                                }
                                div { style: "color: rgba(148,163,184,0.78); font-size: 0.82rem; margin-top: 0.25rem;",
                                    { t(language, "dashboard.copy.subtitle") }
                                }
                            }
                        }
                        a { href: "/trading-presets",
                            style: "padding: 0.55rem 1rem; border-radius: 8px; background: #00b2fc; color: #02110b; font-weight: 700; text-decoration: none; font-size: 0.88rem; white-space: nowrap;",
                            { t(language, "dashboard.copy.browse_all") }
                        }
                    }
                    if *copy_panel_open.read() {
                        // Live vs simulation toggle for the one-click follow. The
                        // copy bot binds to a real connected broker key, so this
                        // makes the choice explicit instead of a hidden default.
                        {
                            // Reuse the animated SIM/LIVE segmented switch
                            // (.dex-mode-switch) used by the per-bot rows so the
                            // follow-mode choice gets the same affordance. The
                            // descriptive line below the switch keeps the
                            // consequence of each mode explicit before Copy.
                            let sim_on = *copy_simulation_mode.read();
                            let switch_class = format!(
                                "dex-mode-switch {}",
                                if sim_on { "is-sim" } else { "is-live" },
                            );
                            rsx! {
                                div { style: "display: flex; flex-direction: column; gap: 0.5rem; margin-top: 0.85rem; padding: 0.6rem 0.85rem; border: 1px solid rgba(148,163,184,0.25); border-radius: 10px;",
                                    button {
                                        r#type: "button",
                                        class: "{switch_class}",
                                        role: "switch",
                                        "aria-checked": if sim_on { "false" } else { "true" },
                                        "aria-label": "Toggle live or simulation copy trading",
                                        title: if sim_on { "Currently SIMULATION (paper). Click to switch follows to LIVE trading." } else { "Currently LIVE. Click to switch follows to SIMULATION (paper) trading." },
                                        onclick: move |_| {
                                            let mut s = copy_simulation_mode;
                                            let cur = *s.read();
                                            s.set(!cur);
                                        },
                                        span { class: "dex-mode-switch__knob" }
                                        span { class: "dex-mode-switch__opt sim",
                                            i { class: "fas fa-flask" }
                                            "Sim"
                                        }
                                        span { class: "dex-mode-switch__opt live",
                                            i { class: "fas fa-bolt" }
                                            "Live"
                                        }
                                    }
                                    div { style: "font-size: 0.82rem; color: rgba(148,163,184,0.85); line-height: 1.45;",
                                        if sim_on {
                                            "Simulation (paper) mode — copies are tracked but no real orders are placed"
                                        } else {
                                            "LIVE mode — copies trade real orders on your connected exchange"
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(status) = copytrade_status.read().clone() {
                            {
                                let is_warning = status.starts_with("⚠");
                                let bg = if is_warning { "rgba(252,165,165,0.10)" } else { "rgba(0, 178, 252, 0.07)" };
                                let border = if is_warning { "rgba(252,165,165,0.45)" } else { "rgba(0, 178, 252, 0.315)" };
                                let color = if is_warning { "#fca5a5" } else { "#a6e1ff" };
                                rsx! {
                                    div { style: "display: flex; align-items: center; gap: 0.6rem; margin-top: 0.85rem; padding: 0.7rem 0.9rem; border: 1px solid {border}; background: {bg}; border-radius: 10px; color: {color}; font-size: 0.88rem; line-height: 1.5;",
                                        span { style: "flex: 1;", "{status}" }
                                        if is_warning {
                                            // Use the language-prefixed path so the route resolves
                                            // directly to BrokerApiGuideRoute instead of hitting
                                            // the BrokerApiGuideAuto redirect (which sometimes
                                            // bounced users to the homepage on cold loads).
                                            a {
                                                href: format!("/{}/broker-api-guide", language.as_path()),
                                                target: "_blank",
                                                rel: "noopener noreferrer",
                                                style: "color: {color}; font-weight: 700; text-decoration: underline; white-space: nowrap;",
                                                { t(language, "dashboard.copy.setup_guide") }
                                            }
                                        } else {
                                            // Always offer a direct route to the full
                                            // ranking page from the success status — testers
                                            // were missing the standalone "Browse full
                                            // ranking" CTA above the cards.
                                            a {
                                                href: format!("/{}/trading-presets", language.as_path()),
                                                style: "color: {color}; font-weight: 700; text-decoration: underline; white-space: nowrap;",
                                                { t(language, "dashboard.copy.open_ranking_link") }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        // Featured leader cards: render based on the API
                        // load status. Loading → skeleton text; Error →
                        // inline error with retry hint; Loaded → one card
                        // per leader (with "Coming soon" badge for entries
                        // still on Phase 0/2 NotYetImplemented stubs and
                        // an error badge for entries whose backtest threw).
                        div { style: "display: grid; gap: 0.85rem; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); margin-top: 0.85rem;",
                            {
                                let status = featured_leaders_load_status.read().clone();
                                match status {
                                    FeaturedLeadersLoadStatus::Loading => rsx! {
                                        div { style: "grid-column: 1 / -1; padding: 1.5rem; text-align: center; color: rgba(148,163,184,0.7); font-size: 0.88rem;",
                                            "Loading featured strategies…"
                                        }
                                    },
                                    FeaturedLeadersLoadStatus::Error(err) => rsx! {
                                        div { style: "grid-column: 1 / -1; padding: 1rem 1.25rem; text-align: center; color: #fca5a5; font-size: 0.88rem; border: 1px solid rgba(252,165,165,0.45); background: rgba(252,165,165,0.10); border-radius: 10px;",
                                            "Couldn't load featured strategies. "
                                            span { style: "opacity: 0.7;", "({err})" }
                                        }
                                    },
                                    FeaturedLeadersLoadStatus::Loaded => {
                                        let leaders: Vec<PublicLeader> = featured_leaders_data.read().clone();
                                        if leaders.is_empty() {
                                            // No public strategies are published. We deliberately
                                            // ship zero rather than list configs that don't survive
                                            // strict out-of-sample (walk-forward) validation — so
                                            // show an honest empty state instead of an error.
                                            rsx! {
                                                div { style: "grid-column: 1 / -1; padding: 1.25rem 1.4rem; text-align: center; color: rgba(148,163,184,0.9); font-size: 0.88rem; line-height: 1.55; border: 1px solid rgba(148,163,184,0.20); background: rgba(15,23,42,0.45); border-radius: 12px;",
                                                    div { style: "color: var(--text-primary); font-weight: 700; font-size: 0.95rem; margin-bottom: 0.35rem;",
                                                        "No strategies published right now"
                                                    }
                                                    div { style: "max-width: 34rem; margin: 0 auto;",
                                                        "We only list copy-trade strategies that pass strict out-of-sample (walk-forward) validation. None currently qualify — we'd rather show nothing than promise returns we can't stand behind. The manual copy tools below still work."
                                                    }
                                                }
                                            }
                                        } else {
                                        rsx! {
                                            for leader in leaders.into_iter() {
                                                {
                                                    // Convert the cumulative 2yr backtest return into
                                                    // a monthly return so the headline matches the
                                                    // dashboard convention.
                                                    let monthly = monthly_return_from_total(leader.backtest_return_pct);
                                                    let return_str = format_monthly_return(monthly);
                                                    let total_return_str = if leader.backtest_return_pct >= 0.0 {
                                                        format!("+{:.1}%", leader.backtest_return_pct)
                                                    } else {
                                                        format!("{:.1}%", leader.backtest_return_pct)
                                                    };
                                                    let dd_str = format_pct_one_decimal(leader.backtest_max_drawdown_pct);
                                                    let win_str = format_pct_no_decimal(leader.backtest_win_rate_pct);
                                                    let sharpe_str = format_sharpe(Some(leader.backtest_sharpe));
                                                    let trade_events = leader.backtest_trade_events;
                                                    let (strategy_summary, strategy_tag) = humanize_strategy_summary(&leader.description, &leader.symbol);
                                                    let tier = leader.risk_tier();
                                                    let risk_color = risk_color_for(tier);
                                                    let risk_label = risk_label_for(tier);
                                                    let card_style = "display: flex; flex-direction: column; gap: 0.55rem; padding: 1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);";
                                                    let bot_id_for_click = leader.bot_id.clone();
                                                    // MC sub-card visible whenever the backend supplied
                                                    // an MC run (mc_iterations > 0). 10k starting balance
                                                    // matches the bot's INITIAL_BALANCE convention.
                                                    let has_mc = leader.mc_iterations > 0;
                                                    let mc_months = (leader.mc_horizon_steps as f64 / 30.4).max(1.0);
                                                    let mc_expected_monthly = if leader.mc_avg_ending > 0.0 {
                                                        ((leader.mc_avg_ending / 10_000.0).powf(1.0 / mc_months) - 1.0) * 100.0
                                                    } else {
                                                        0.0
                                                    };
                                                    rsx! {
                                                        div { style: "{card_style}",
                                                            // Header: name + symbol·broker + risk badge
                                                            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 0.5rem;",
                                                                div {
                                                                    div { style: "color: var(--text-primary); font-weight: 700; font-size: 0.98rem; line-height: 1.2;",
                                                                        "{leader.name}"
                                                                    }
                                                                    div { style: "color: rgba(148,163,184,0.7); font-size: 0.76rem; margin-top: 0.1rem;",
                                                                        "{leader.symbol} \u{00b7} {leader.broker}"
                                                                    }
                                                                }
                                                                span {
                                                                    style: format!("flex-shrink: 0; font-size: 0.7rem; padding: 0.18rem 0.55rem; border-radius: 999px; border: 1px solid {}; color: {}; cursor: help;", risk_color, risk_color),
                                                                    title: TOOLTIP_RISK,
                                                                    "{risk_label} ⓘ"
                                                                }
                                                            }
                                                            // Headline monthly return + tooltip
                                                            div { style: "display: flex; align-items: baseline; gap: 0.45rem;",
                                                                span { style: "color: #a6e1ff; font-size: 1.35rem; font-weight: 700; line-height: 1;",
                                                                    "{return_str}"
                                                                }
                                                                span {
                                                                    style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.85rem;",
                                                                    title: TOOLTIP_RETURN,
                                                                    "ⓘ"
                                                                }
                                                            }
                                                            // Strategy summary (parsed: stat clauses stripped,
                                                            // trailing qualifier rendered as a pill tag).
                                                            if !strategy_summary.is_empty() || strategy_tag.is_some() {
                                                                div { style: "display: flex; flex-direction: column; gap: 0.35rem;",
                                                                    div { style: "color: rgba(148,163,184,0.6); font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.04em; font-weight: 700;",
                                                                        "Strategy"
                                                                    }
                                                                    if !strategy_summary.is_empty() {
                                                                        div { style: "color: rgba(203,213,225,0.92); font-size: 0.82rem; line-height: 1.45;",
                                                                            "{strategy_summary}"
                                                                        }
                                                                    }
                                                                    if let Some(tag) = strategy_tag.as_ref() {
                                                                        div {
                                                                            span { style: "display: inline-block; padding: 0.15rem 0.55rem; border-radius: 999px; background: rgba(59, 130, 246, 0.12); border: 1px solid rgba(59, 130, 246, 0.32); color: #93c5fd; font-size: 0.7rem; font-weight: 600;",
                                                                                "{tag}"
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                            // Backtest panel with totals + trade-event count
                                                            div { style: "padding: 0.55rem 0.6rem; border-radius: 8px; background: rgba(148,163,184,0.06); border: 1px solid rgba(148,163,184,0.15); font-size: 0.78rem;",
                                                                div { style: "display: flex; align-items: center; gap: 0.3rem; color: rgba(148,163,184,0.78); font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.04em; margin-bottom: 0.4rem; font-weight: 700;",
                                                                    "Backtest"
                                                                    span { style: "color: rgba(148,163,184,0.55); font-weight: 400; text-transform: none; letter-spacing: 0;",
                                                                        "2y · 1h"
                                                                    }
                                                                }
                                                                div { style: "display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.4rem;",
                                                                    div { style: "display: flex; flex-direction: column;",
                                                                        div { style: "display: flex; align-items: center; gap: 0.2rem;",
                                                                            span { style: "color: rgba(148,163,184,0.6); font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.04em;",
                                                                                { t(language, "dashboard.copy.max_dd") }
                                                                            }
                                                                            span { style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.7rem;", title: TOOLTIP_DD, "ⓘ" }
                                                                        }
                                                                        span { style: "color: var(--text-primary); font-size: 0.88rem; font-weight: 600;", "{dd_str}" }
                                                                    }
                                                                    div { style: "display: flex; flex-direction: column;",
                                                                        div { style: "display: flex; align-items: center; gap: 0.2rem;",
                                                                            span { style: "color: rgba(148,163,184,0.6); font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.04em;",
                                                                                { t(language, "dashboard.copy.win") }
                                                                            }
                                                                            span { style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.7rem;", title: TOOLTIP_WIN, "ⓘ" }
                                                                        }
                                                                        span { style: "color: var(--text-primary); font-size: 0.88rem; font-weight: 600;", "{win_str}" }
                                                                    }
                                                                    div { style: "display: flex; flex-direction: column;",
                                                                        div { style: "display: flex; align-items: center; gap: 0.2rem;",
                                                                            span { style: "color: rgba(148,163,184,0.6); font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.04em;",
                                                                                { t(language, "dashboard.copy.sharpe") }
                                                                            }
                                                                            span { style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.7rem;", title: TOOLTIP_SHARPE, "ⓘ" }
                                                                        }
                                                                        span { style: "color: var(--text-primary); font-size: 0.88rem; font-weight: 600;", "{sharpe_str}" }
                                                                    }
                                                                }
                                                                div { style: "display: flex; gap: 0.5rem; margin-top: 0.4rem; color: rgba(148,163,184,0.78); font-size: 0.72rem;",
                                                                    span { { t(language, "dash_trades.total") } " " span { style: "color: var(--text-primary); font-weight: 600;", "{total_return_str}" } }
                                                                    if trade_events > 0 {
                                                                        span { style: "color: rgba(148,163,184,0.45);", "·" }
                                                                        span { span { style: "color: var(--text-primary); font-weight: 600;", "{trade_events}" } " " { t(language, "dash_trades.trades") } }
                                                                    }
                                                                }
                                                            }
                                                            // MC sub-card
                                                            if has_mc {
                                                                {
                                                                    let mc_exp = format_monthly_return(mc_expected_monthly);
                                                                    let mc_dd = format_pct_one_decimal(leader.mc_max_drawdown_pct);
                                                                    let mc_pp = format_pct_no_decimal(leader.mc_profit_probability);
                                                                    let mc_p05 = format!("${:.0}", leader.mc_p05);
                                                                    let mc_p50 = format!("${:.0}", leader.mc_median_ending);
                                                                    let mc_p95 = format!("${:.0}", leader.mc_p95);
                                                                    let mc_worst = format!("${:.0}", leader.mc_worst);
                                                                    let mc_best = format!("${:.0}", leader.mc_best);
                                                                    let n_iter = leader.mc_iterations;
                                                                    let has_range = leader.mc_best > 0.0 || leader.mc_worst > 0.0;
                                                                    rsx! {
                                                                        div { style: "padding: 0.55rem 0.6rem; border-radius: 8px; background: rgba(148,163,184,0.08); border: 1px dashed rgba(148,163,184,0.25); font-size: 0.78rem;",
                                                                            div { style: "display: flex; align-items: center; gap: 0.3rem; color: rgba(148,163,184,0.78); font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.04em; margin-bottom: 0.35rem; font-weight: 700;",
                                                                                "Monte Carlo"
                                                                                span { style: "color: rgba(148,163,184,0.55); cursor: help; font-size: 0.75rem;", title: TOOLTIP_MC, "ⓘ" }
                                                                                span { style: "color: rgba(148,163,184,0.55); font-weight: 400; text-transform: none; letter-spacing: 0; margin-left: auto;",
                                                                                    "{n_iter} sims"
                                                                                }
                                                                            }
                                                                            div { style: "display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.3rem; color: var(--text-primary); font-size: 0.78rem;",
                                                                                div { style: "display: flex; flex-direction: column;",
                                                                                    span { style: "color: rgba(148,163,184,0.65); font-size: 0.62rem; text-transform: uppercase;", "Exp / mo" }
                                                                                    span { style: "font-weight: 600;", "{mc_exp}" }
                                                                                }
                                                                                div { style: "display: flex; flex-direction: column;",
                                                                                    span { style: "color: rgba(148,163,184,0.65); font-size: 0.62rem; text-transform: uppercase;", "MC DD" }
                                                                                    span { style: "font-weight: 600;", "{mc_dd}" }
                                                                                }
                                                                                div { style: "display: flex; flex-direction: column;",
                                                                                    span { style: "color: rgba(148,163,184,0.65); font-size: 0.62rem; text-transform: uppercase;", "Profit prob." }
                                                                                    span { style: "font-weight: 600;", "{mc_pp}" }
                                                                                }
                                                                            }
                                                                            div { style: "display: flex; gap: 0.5rem; margin-top: 0.4rem; color: rgba(148,163,184,0.78); font-size: 0.72rem;",
                                                                                span { "p05 " span { style: "color: var(--text-primary); font-weight: 600;", "{mc_p05}" } }
                                                                                span { style: "color: rgba(148,163,184,0.45);", "·" }
                                                                                span { "p50 " span { style: "color: var(--text-primary); font-weight: 600;", "{mc_p50}" } }
                                                                                span { style: "color: rgba(148,163,184,0.45);", "·" }
                                                                                span { "p95 " span { style: "color: var(--text-primary); font-weight: 600;", "{mc_p95}" } }
                                                                            }
                                                                            if has_range {
                                                                                div { style: "color: rgba(148,163,184,0.65); font-size: 0.7rem; margin-top: 0.25rem;",
                                                                                    "Range "
                                                                                    span { style: "color: rgba(252,165,165,0.85); font-weight: 600;", "{mc_worst}" }
                                                                                    " — "
                                                                                    span { style: "color: rgba(158,248,199,0.85); font-weight: 600;", "{mc_best}" }
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                            // Follow CTA — wired to the dashboard's existing
                                                            // follow_public_source flow (POST /api/copy-trading/follow).
                                                            button {
                                                                r#type: "button",
                                                                style: "appearance: none; cursor: pointer; border: none; display: block; width: 100%; text-align: center; margin-top: auto; padding: 0.6rem 0.7rem; border-radius: 8px; background: #00b2fc; color: #02110b; font-weight: 700; font-size: 0.88rem;",
                                                                onclick: {
                                                                    let follow_public_source = follow_public_source.clone();
                                                                    let bot_id_capture = bot_id_for_click.clone();
                                                                    let bot_name_capture = leader.name.clone();
                                                                    move |_| {
                                                                        // Log at click time so DevTools shows which bot
                                                                        // the user actually pressed — if this differs from
                                                                        // what follow_public_source then sends, the closure
                                                                        // capture was stale (a Dioxus re-render issue).
                                                                        #[cfg(target_arch = "wasm32")]
                                                                        web_sys::console::log_1(
                                                                            &format!(
                                                                                "[follow card click] bot_id={bot_id_capture}, name={bot_name_capture}"
                                                                            )
                                                                            .into(),
                                                                        );
                                                                        follow_public_source(bot_id_capture.clone());
                                                                    }
                                                                },
                                                                { t(language, "dashboard.copy.one_click") }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        }
                                    }
                                }
                            }
                        }
                }
            }
    };

    // Active-bot selector strip — rendered below the tab nav on every tab so the
    // user can always see and switch between their running bots regardless of view.
    let active_bots_selector = rsx! {
        div {
            class: "dex-active-bots-strip",
            style: "display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin-bottom: 0.75rem;",
            span {
                style: "color: var(--text-muted); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em; font-weight: 700; margin-right: 0.2rem;",
                { t(language, "dashboard.chart.active_bots") }
            }
            if active_bots_for_selector.is_empty() {
                span { style: "color: rgba(148,163,184,0.65); font-size: 0.82rem;",
                    { t(language, "dashboard.chart.none_active_bots") }
                }
            } else {
                for bot in active_bots_for_selector.iter().cloned() {
                    {
                        let is_sel = selected_bot_id.read().as_deref() == Some(bot.id.as_str());
                        let bot_id_click = bot.id.clone();
                        let label = if bot.name.trim().is_empty() { bot.symbol.clone() } else { bot.name.clone() };
                        let symbol = bot.symbol.clone();
                        let mut sel = selected_bot_id.clone();
                        rsx! {
                            button {
                                r#type: "button",
                                class: if is_sel { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                style: "display: inline-flex; align-items: center; gap: 0.45rem; padding: 0.4rem 0.75rem; font-size: 0.82rem;",
                                onclick: move |_| sel.set(Some(bot_id_click.clone())),
                                span { style: "width: 0.55rem; height: 0.55rem; border-radius: 50%; background: #00b2fc;" }
                                span { "{label}" }
                                span { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem;", "{symbol}" }
                            }
                        }
                    }
                }
            }
        }
    };

    // Account-wide P&L breakdown for the period selected on the cockpit's P&L
    // card. Sits beside the chart, mirroring the reference dashboard's
    // breakdown panel. The win/loss split is a single ratio, so it renders as a
    // meter rather than a two-slice donut (a 2-slice pie is a known
    // anti-pattern — hard to compare and it wastes the space), and every segment
    // is directly labelled so identity never rests on colour alone.
    let breakdown_panel = {
        let act = activity.read().clone();
        let bd_period = *pnl_period.read();
        let ps = act.for_period(bd_period).clone();
        let closed = ps.wins + ps.losses;
        let win_pct = if closed > 0 {
            ps.wins as f64 / closed as f64 * 100.0
        } else {
            0.0
        };
        let loss_pct = if closed > 0 {
            ps.losses as f64 / closed as f64 * 100.0
        } else {
            0.0
        };
        let bd_pnl_str = signed_currency(ps.pnl);
        let pf_str = ps
            .profit_factor
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "--".to_string());
        let meter_label = format!(
            "{} {} / {} {}",
            ps.wins,
            t(language, "dashboard.breakdown.winning"),
            ps.losses,
            t(language, "dashboard.breakdown.losing")
        );
        rsx! {
            aside { class: "dex-breakdown",
                div { class: "dex-breakdown-head",
                    span { class: "dex-breakdown-title", { t(language, "dashboard.breakdown.title") } }
                    span { class: "dex-breakdown-scope",
                        { format!("{} · {}", t(language, "dashboard.breakdown.account"), t(language, bd_period.label_key())) }
                    }
                }
                if closed == 0 {
                    div { class: "dex-breakdown-empty", { t(language, "dashboard.breakdown.no_trades") } }
                } else {
                    div { class: "dex-meter", role: "img", "aria-label": "{meter_label}",
                        div { class: "dex-meter-fill is-win", style: "width: {win_pct:.2}%;" }
                        div { class: "dex-meter-fill is-loss", style: "width: {loss_pct:.2}%;" }
                    }
                    div { class: "dex-breakdown-legend",
                        div { class: "dex-legend-row",
                            span { class: "dex-legend-dot is-win" }
                            span { class: "dex-legend-lbl", { t(language, "dashboard.breakdown.winning") } }
                            span { class: "dex-legend-val", { format!("{} ({:.1}%)", ps.wins, win_pct) } }
                        }
                        div { class: "dex-legend-row",
                            span { class: "dex-legend-dot is-loss" }
                            span { class: "dex-legend-lbl", { t(language, "dashboard.breakdown.losing") } }
                            span { class: "dex-legend-val", { format!("{} ({:.1}%)", ps.losses, loss_pct) } }
                        }
                    }
                    div { class: "dex-breakdown-table",
                        div { class: "dex-bd-row",
                            span { class: "dex-bd-key", { t(language, "dashboard.breakdown.total_pnl") } }
                            span {
                                class: if ps.pnl >= 0.0 { "dex-bd-val is-pos" } else { "dex-bd-val is-neg" },
                                "{bd_pnl_str}"
                            }
                        }
                        div { class: "dex-bd-row",
                            span { class: "dex-bd-key", { t(language, "dashboard.breakdown.avg_win") } }
                            span { class: "dex-bd-val is-pos", { format!("+${:.2}", ps.avg_win) } }
                        }
                        div { class: "dex-bd-row",
                            span { class: "dex-bd-key", { t(language, "dashboard.breakdown.avg_loss") } }
                            span { class: "dex-bd-val is-neg", { format!("-${:.2}", ps.avg_loss) } }
                        }
                        div { class: "dex-bd-row",
                            span { class: "dex-bd-key", { t(language, "dashboard.breakdown.profit_factor") } }
                            span { class: "dex-bd-val", "{pf_str}" }
                        }
                    }
                }
            }
        }
    };

    let bot_tab_panel = if bot_tab_key == "chart" {
        rsx! {
            div { class: "dex-chart-row",
            div { class: "dex-chart-wrap",
                LiveCandleGraph {
                    source: chart_source,
                    height: 420,
                    pro: true,
                    max_candles: 1000,
                    on_bot_snapshot: handle_bot_snapshot,
                    on_interval_change: move |iv: String| {
                        chart_interval.set(iv);
                    },
                }
                div { class: "dex-indicator-strip",
                    div { class: "dex-ind-chip",
                        div { class: "dex-ind-lbl", "RSI (14)" }
                        div { class: "dex-ind-val", { indicators.read().rsi.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                    }
                    div { class: "dex-ind-chip",
                        div { class: "dex-ind-lbl", "MACD" }
                        div { class: "dex-ind-val", { indicators.read().macd.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) } }
                    }
                    div { class: "dex-ind-chip",
                        div { class: "dex-ind-lbl", "EMA" }
                        div { class: "dex-ind-val", { indicators.read().ema.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                    }
                    div { class: "dex-ind-chip",
                        div { class: "dex-ind-lbl", "VWAP" }
                        div { class: "dex-ind-val", { indicators.read().vwap.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                    }
                    div { class: "dex-ind-chip",
                        div { class: "dex-ind-lbl", { t(language, "dashboard.chart.buy_strength") } }
                        div { class: "dex-ind-val", { indicators.read().buy_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                    }
                    div { class: "dex-ind-chip",
                        title: "The bot's current indicator-based read of the market — BUY = signals lean long, SELL = signals lean short / take profit, HOLD = no strong edge right now. It reflects live conditions, not a guaranteed trade.",
                        div { class: "dex-ind-lbl", "Signal (bias)" }
                        div { class: "dex-ind-val",
                            style: {
                                let rec = indicators.read().recommendation.clone().unwrap_or_default();
                                if rec.to_lowercase().contains("buy") { "color: #00b2fc;" }
                                else if rec.to_lowercase().contains("sell") { "color: #ff7070;" }
                                else { "" }
                            },
                            {
                                let rec = indicators.read().recommendation.clone().unwrap_or_default();
                                let low = rec.to_lowercase();
                                if low.trim().is_empty() { "--".to_string() }
                                else if low.contains("buy") { "Buy bias".to_string() }
                                else if low.contains("sell") { "Sell bias".to_string() }
                                else if low.contains("hold") { "Neutral".to_string() }
                                else { rec }
                            }
                        }
                    }
                }
        }
            {breakdown_panel}
            }
        }
    } else if matches!(bot_tab_key.as_str(), "analytics" | "data" | "history") {
        // One "Results" tab: how the bot did, its trades, then its live data.
        // These were three tabs (Analytics, History, Data) answering the same
        // question from three places.
        let analytics_part = {
        let analytics = compute_trade_analytics(&trade_history.read());
        // Every figure on this tab comes from the trade history, so the cards
        // can't disagree with each other or with the list below them.
        let closed = analytics.closed_trades as f64;
        let win_rate = if closed > 0.0 { analytics.win_count as f64 / closed * 100.0 } else { 0.0 };
        let loss_rate = if closed > 0.0 { analytics.loss_count as f64 / closed * 100.0 } else { 0.0 };
        let average_trade = if closed > 0.0 { analytics.total_pnl / closed } else { 0.0 };
        let total = analytics.total_fills;
        let buy_pct = if total > 0 {
            analytics.buy_count as f64 / total as f64 * 100.0
        } else {
            0.0
        };
        let sell_pct = if total > 0 {
            analytics.sell_count as f64 / total as f64 * 100.0
        } else {
            0.0
        };
        let trades_day = trades_per_day(&analytics);
        let days_since_last = days_since(analytics.last_trade_ts.as_deref());
        let bot_age_days = selected_bot
            .as_ref()
            .and_then(|_| {
                bot_performance
                    .read()
                    .as_ref()
                    .map(|b| b.created_at.clone())
            })
            .and_then(|ts| {
                if ts.is_empty() {
                    None
                } else {
                    days_since(Some(&ts))
                }
            });
        rsx! {
            div { class: "dex-chart-wrap",
                div { class: "dex-indicator-panel",
                    div { class: "dex-section-title", { t(language, "dashboard.analytics.title") } }
                    p { style: "color: rgba(148,163,184,0.72); margin: 0 0 1rem; font-size: 0.88rem; line-height: 1.65;",
                        { t(language, "dashboard.analytics.subtitle") }
                    }

                    // === Status ===
                    if let Some(bot) = selected_bot.as_ref() {
                        div { class: "dex-research-card", style: "margin-bottom: 1rem; display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 0.65rem;",
                            { analytics_metric(t(language, "dashboard.analytics.status"), if bot.is_active { t(language, "dashboard.analytics.running").to_string() } else { t(language, "dashboard.analytics.paused").to_string() }, if bot.is_active { "color: #00b2fc;" } else { "color: #ffb86b;" }, t(language, "dashboard.analytics.status_hint")) }
                            { analytics_metric(t(language, "dashboard.analytics.mode"), if bot.simulation_mode { t(language, "dashboard.header.simulation").to_string() } else { t(language, "dashboard.header.live").to_string() }, "", t(language, "dashboard.analytics.mode_hint")) }
                            { analytics_metric(t(language, "dashboard.analytics.symbol"), bot.symbol.clone(), "", t(language, "dashboard.analytics.symbol_hint")) }
                            { analytics_metric(t(language, "dashboard.analytics.broker"), venue_display(language, bot.broker.as_deref()), "", t(language, "dashboard.analytics.broker_hint")) }
                            { analytics_metric(t(language, "dashboard.analytics.bot_age"), bot_age_days.map(|d| format!("{} {}", d, t(language, "dashboard.analytics.days"))).unwrap_or_else(|| "--".to_string()), "", t(language, "dashboard.analytics.bot_age_hint")) }
                            { analytics_metric(t(language, "dashboard.analytics.last_trade"), days_since_last.map(|d| if d == 0 { t(language, "dashboard.analytics.today").to_string() } else { format!("{d}{}", t(language, "dashboard.analytics.days_ago_suffix")) }).unwrap_or_else(|| "--".to_string()), "", t(language, "dashboard.analytics.last_trade_hint")) }
                        }
                    }

                    // === Performance summary ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", { t(language, "dashboard.analytics.performance") } }
                    div { class: "dex-research-metrics", style: "margin-bottom: 1rem;",
                        { analytics_metric("Total trades", analytics.total_fills.to_string(), "", "All recorded trades") }
                        { analytics_metric("Wins", analytics.win_count.to_string(), "color: #3fcf9b;", "Closed trades with positive P&L") }
                        { analytics_metric("Losses", analytics.loss_count.to_string(), "color: #ff7070;", "Closed trades with negative P&L") }
                        { analytics_metric("Entries", analytics.open_positions.to_string(), "", "Opening trades, no realized P&L") }
                        { analytics_metric("Win rate", format!("{:.2}%", win_rate), "", "Wins / closed trades") }
                        { analytics_metric("Loss rate", format!("{:.2}%", loss_rate), "", "Losses / closed trades") }
                    }

                    // === Returns ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", { t(language, "dashboard.analytics.returns") } }
                    div { class: "dex-research-metrics", style: "margin-bottom: 1rem;",
                        { analytics_metric("Total P&L", signed_currency(analytics.total_pnl), if analytics.total_pnl >= 0.0 { "color: #3fcf9b;" } else { "color: #ff7070;" }, "Realized profit net of losses") }
                        { analytics_metric("Average trade", signed_currency(average_trade), if average_trade >= 0.0 { "color: #3fcf9b;" } else { "color: #ff7070;" }, "Mean P&L across all closed trades") }
                        { analytics_metric("Average win", format!("+${:.2}", analytics.avg_win), "color: #3fcf9b;", "Mean of positive trades") }
                        { analytics_metric("Average loss", format!("-${:.2}", analytics.avg_loss), "color: #ff7070;", "Mean of negative trades (absolute)") }
                        { analytics_metric("Best trade", signed_currency(analytics.best_trade), "color: #3fcf9b;", "Largest realized winner") }
                        { analytics_metric("Worst trade", signed_currency(analytics.worst_trade), "color: #ff7070;", "Largest realized loss") }
                        { analytics_metric("Gross profit", format!("+${:.2}", analytics.gross_profit), "color: #3fcf9b;", "Sum of all winning trades") }
                        { analytics_metric("Gross loss", format!("-${:.2}", analytics.gross_loss), "color: #ff7070;", "Sum of all losing trades (absolute)") }
                    }

                    // === Risk & edge ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", { t(language, "dashboard.analytics.risk_edge") } }
                    div { class: "dex-research-metrics", style: "margin-bottom: 1rem;",
                        { analytics_metric("Profit factor", format_profit_factor(analytics.profit_factor), "", "Gross wins / gross losses (>1 is profitable)") }
                        { analytics_metric("Risk/Reward", format_risk_reward(analytics.risk_reward), "", "Average win vs average loss") }
                        { analytics_metric("Expectancy", signed_currency(analytics.expectancy), if analytics.expectancy >= 0.0 { "color: #3fcf9b;" } else { "color: #ff7070;" }, "Expected P&L per future trade") }
                        { analytics_metric("Max drawdown", format!("${:.2}", analytics.max_drawdown), "color: #ff7070;", "Worst peak-to-trough equity drop") }
                        { analytics_metric("Max DD %", format!("{:.2}%", analytics.max_drawdown_pct), "color: #ff7070;", "Drawdown as % of peak equity") }
                        { analytics_metric("Max win streak", analytics.max_win_streak.to_string(), "color: #3fcf9b;", "Longest run of consecutive wins") }
                        { analytics_metric("Max loss streak", analytics.max_loss_streak.to_string(), "color: #ff7070;", "Longest run of consecutive losses") }
                        { analytics_metric("Current streak", format_streak(language, analytics.current_streak), if analytics.current_streak > 0 { "color: #3fcf9b;" } else if analytics.current_streak < 0 { "color: #ff7070;" } else { "" }, "Active win/loss run") }
                    }

                    // === Activity ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", { t(language, "dashboard.analytics.activity") } }
                    div { class: "dex-research-metrics", style: "margin-bottom: 1rem;",
                        { analytics_metric("Total notional", format!("${:.2}", analytics.total_notional), "", "Sum of qty × price across trades") }
                        { analytics_metric("Average size", format!("${:.2}", analytics.avg_notional), "", "Average notional per trade") }
                        { analytics_metric("Buys", format!("{} ({:.0}%)", analytics.buy_count, buy_pct), "color: #00b2fc;", "Count of buy-side trades") }
                        { analytics_metric("Sells", format!("{} ({:.0}%)", analytics.sell_count, sell_pct), "color: #ff7070;", "Count of sell-side trades") }
                        { analytics_metric("Trades/day", trades_day.map(|v| format!("{v:.2}")).unwrap_or_else(|| "--".to_string()), "", "Average trades per active day") }
                        { analytics_metric("First trade", analytics.first_trade_ts.as_deref().map(short_timestamp).unwrap_or_else(|| "--".to_string()), "", "Earliest recorded trade") }
                        { analytics_metric("Last trade", analytics.last_trade_ts.as_deref().map(short_timestamp).unwrap_or_else(|| "--".to_string()), "", "Most recent recorded trade") }
                    }

                    // === Trade history ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", { t(language, "dashboard.analytics.recent_trades") } }
                    div { class: "dex-history-table",
                        div { class: "dex-history-head",
                            span { { t(language, "dash_trades.col.trade") } }
                            span { { t(language, "dash_trades.col.side") } }
                            span { { t(language, "dash_trades.col.qty") } }
                            span { { t(language, "dash_trades.col.price") } }
                            span { { t(language, "dash_trades.col.pnl") } }
                            span { { t(language, "dash_trades.col.time") } }
                        }
                        if trade_history.read().is_empty() {
                            div { class: "dex-empty-state",
                                div { class: "dex-empty-icon", { t(language, "dashboard.analytics.title") } }
                                span { { t(language, "dashboard.analytics.no_trades") } }
                            }
                        } else {
                            for (idx, item) in trade_history.read().iter().take(30).enumerate() {
                                {
                                    let failed = item.is_failed();
                                    let side_color = if failed { "color: #ff7070;" } else if item.order_type.eq_ignore_ascii_case("buy") { "color: #3fcf9b;" } else { "color: #ff7070;" };
                                    let pnl_style = item.profit_loss.map(|value| if value >= 0.0 { "color: #3fcf9b;" } else { "color: #ff7070;" }).unwrap_or("color: rgba(148,163,184,0.55);");
                                    let error_reason = item.error_message.clone().unwrap_or_else(|| "Rejected".to_string());
                                    rsx! {
                                        div { class: "dex-history-row",
                                            span { style: "color: rgba(148,163,184,0.6); font-size: 0.72rem;", "#{idx + 1}" }
                                            span { style: side_color,
                                                if failed { "{item.order_type} ✗" } else { "{item.order_type}" }
                                            }
                                            span { "{compact_number(item.quantity)}" }
                                            span { "${item.price:.4}" }
                                            if failed {
                                                span { style: "color: #ff7070;", title: "{error_reason}", "{error_reason}" }
                                            } else {
                                                span { style: pnl_style, { item.profit_loss.map(signed_money).unwrap_or_else(|| "Open".to_string()) } }
                                            }
                                            span { style: "color: rgba(148,163,184,0.55);", "{short_timestamp(&item.timestamp)}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        };
        let history_part = {
        // ── Aggregate the loaded window + backend performance metrics ────
        // `total_amount` is the notional traded per fill; summing it gives
        // the volume traded over the loaded window. Backend performance
        // aggregates (win rate, best/worst, lifetime P&L) are preferred when
        // present, falling back to window-derived figures otherwise.
        // Exclude FAILED attempts from volume / P&L / trade count — they never filled.
        let window_volume: f64 = trade_history.read().iter().filter(|t| !t.is_failed()).map(|t| t.total_amount).sum();
        let window_pnl: f64 = trade_history.read().iter().filter(|t| !t.is_failed()).filter_map(|t| t.profit_loss).sum();
        let trade_count = trade_history.read().iter().filter(|t| !t.is_failed()).count();
        let error_count = bot_order_events.read().iter().filter(|e| e.is_error()).count();
        let event_count = bot_order_events.read().len();
        let summary = bot_performance.read().as_ref().map(|p| p.performance.clone());

        let total_trades_disp = summary
            .as_ref()
            .map(|s| s.total_trades)
            .filter(|n| *n > 0)
            .map(|n| n.to_string())
            .unwrap_or_else(|| trade_count.to_string());
        let net_pnl = summary.as_ref().map(|s| s.total_profit_loss).unwrap_or(window_pnl);
        let win_rate = summary.as_ref().map(|s| s.win_rate).unwrap_or(0.0);
        let best_trade = summary.as_ref().map(|s| s.best_trade);
        let worst_trade = summary.as_ref().map(|s| s.worst_trade);

        rsx! {
            // ── Performance summary strip ────────────────────────────────
            div { class: "dex-hist-summary",
                div { class: "dex-hist-stat",
                    div { class: "dex-hist-stat-lbl", "Total trades" }
                    div { class: "dex-hist-stat-val", "{total_trades_disp}" }
                }
                div { class: "dex-hist-stat",
                    div { class: "dex-hist-stat-lbl", "Win rate" }
                    div { class: "dex-hist-stat-val", "{win_rate:.1}%" }
                }
                div { class: "dex-hist-stat",
                    div { class: "dex-hist-stat-lbl", "Net P&L" }
                    div {
                        class: if net_pnl >= 0.0 { "dex-hist-stat-val pos" } else { "dex-hist-stat-val neg" },
                        { signed_money(net_pnl) }
                    }
                }
                div { class: "dex-hist-stat",
                    div { class: "dex-hist-stat-lbl", "Volume traded" }
                    div { class: "dex-hist-stat-val", "${compact_dashboard_volume(window_volume)}" }
                }
                div { class: "dex-hist-stat",
                    div { class: "dex-hist-stat-lbl", "Best trade" }
                    div { class: "dex-hist-stat-val pos",
                        { best_trade.map(signed_money).unwrap_or_else(|| "--".to_string()) }
                    }
                }
                div { class: "dex-hist-stat",
                    div { class: "dex-hist-stat-lbl", "Worst trade" }
                    div { class: "dex-hist-stat-val neg",
                        { worst_trade.map(signed_money).unwrap_or_else(|| "--".to_string()) }
                    }
                }
                div { class: "dex-hist-stat",
                    div { class: "dex-hist-stat-lbl", "API errors" }
                    div {
                        class: if error_count > 0 { "dex-hist-stat-val err" } else { "dex-hist-stat-val" },
                        "{error_count}"
                    }
                }
            }

            // ── Trade history table (with traded amount) ─────────────────
            div { class: "dex-hist-section-title",
                span { { t(language, "dash_trades.history_title") } }
                span { class: "dex-hist-count", "{trade_count} " { t(language, "dash_trades.fills") } }
            }
            div { class: "dex-history-table",
                div { class: "dex-history-head",
                    span { { t(language, "dash_trades.col.trade") } }
                    span { { t(language, "dash_trades.col.side") } }
                    span { { t(language, "dash_trades.col.qty") } }
                    span { { t(language, "dash_trades.col.price") } }
                    span { { t(language, "dash_trades.col.amount") } }
                    span { { t(language, "dash_trades.col.pnl") } }
                    span { { t(language, "dash_trades.col.time") } }
                }
                if trade_history.read().is_empty() {
                    div { class: "dex-empty-state",
                        div { class: "dex-empty-icon", "History" }
                        span { { t(language, "dashboard.history.no_trade_history") } }
                    }
                } else {
                    for (idx, item) in trade_history.read().iter().take(50).enumerate() {
                        {
                            let failed = item.is_failed();
                            let side_color = if failed { "color: #ff7070;" } else if item.order_type.eq_ignore_ascii_case("buy") { "color: #00b2fc;" } else { "color: #ff7070;" };
                            // On a FAILED attempt the P&L column carries the broker/risk
                            // rejection reason so the operator can see *why* it didn't fill.
                            let error_reason = item.error_message.clone().unwrap_or_else(|| "Rejected".to_string());
                            rsx! {
                                div { class: "dex-history-row",
                                    span { style: "color: rgba(148,163,184,0.6); font-size: 0.72rem;", "#{idx + 1}" }
                                    span { style: side_color,
                                        if failed { "{item.order_type} ✗ FAILED" } else { "{item.order_type}" }
                                    }
                                    span { "{compact_number(item.quantity)}" }
                                    span { "${item.price:.4}" }
                                    span { "${compact_dashboard_volume(item.total_amount)}" }
                                    if failed {
                                        span { style: "color: #ff7070;", title: "{error_reason}", "{error_reason}" }
                                    } else {
                                        span {
                                            style: item.profit_loss.map(|value| if value >= 0.0 { "color: #3fcf9b;" } else { "color: #ff7070;" }).unwrap_or("color: rgba(148,163,184,0.55);"),
                                            { item.profit_loss.map(signed_money).unwrap_or_else(|| "Open".to_string()) }
                                        }
                                    }
                                    span { style: "color: rgba(148,163,184,0.55);", "{short_timestamp(&item.timestamp)}" }
                                }
                            }
                        }
                    }
                }
            }

            // ── Decision journal / near misses ───────────────────────────
            // Why a paper bot can show zero fills: the engine logs every
            // evaluation (HOLD / SUPPRESSED / REGIME_HOLD / WARMUP / NO_SIGNAL)
            // with the reason it didn't trade. SUPPRESSED rows are the genuine
            // near misses — a signal fired but was gated (too weak, best-signal,
            // or symbol cap). Resting rows are throttled to one per heartbeat.
            div { class: "dex-hist-section-title",
                span { { t(language, "dash_decisions.title") } }
                span { class: "dex-hist-count", "{bot_decisions.read().len()} " { t(language, "dash_decisions.count") } }
            }
            div { style: "color: var(--text-muted); font-size: 0.8rem; line-height: 1.5; margin: 0 0 0.6rem;",
                { t(language, "dash_decisions.subtitle") }
            }
            div { class: "dex-events-panel",
                if bot_decisions.read().is_empty() {
                    div { class: "dex-empty-state",
                        div { class: "dex-empty-icon", "Log" }
                        span { { t(language, "dash_decisions.empty") } }
                    }
                } else {
                    for item in bot_decisions.read().iter().take(60) {
                        {
                            let badge = decision_badge_style(&item.action);
                            let context = decision_context(item);
                            let near_miss = item.action.eq_ignore_ascii_case("SUPPRESSED");
                            rsx! {
                                div { class: if near_miss { "dex-event-row is-error" } else { "dex-event-row" },
                                    span {
                                        style: format!("display: inline-block; padding: 0.15rem 0.55rem; border-radius: 999px; font-size: 0.7rem; font-weight: 700; letter-spacing: 0.02em; {badge}"),
                                        "{item.action}"
                                    }
                                    span { class: "dex-event-ctx", "{context}" }
                                    span {
                                        class: if near_miss { "dex-event-reason err" } else { "dex-event-reason" },
                                        "{item.reason}"
                                    }
                                    span { class: "dex-event-time", "{event_timestamp(&item.timestamp)}" }
                                }
                            }
                        }
                    }
                }
            }

            // ── Technical events & API errors ────────────────────────────
            div { class: "dex-hist-section-title",
                span { "Technical events & API errors" }
                span {
                    class: if error_count > 0 { "dex-hist-count err" } else { "dex-hist-count" },
                    "{error_count} errors / {event_count} events"
                }
            }
            div { class: "dex-events-panel",
                if bot_order_events.read().is_empty() {
                    div { class: "dex-empty-state",
                        div { class: "dex-empty-icon", "OK" }
                        span { "No order events or API errors recorded for this bot." }
                    }
                } else {
                    for ev in bot_order_events.read().iter().take(50) {
                        {
                            let is_err = ev.is_error();
                            let status_lc = ev.status.to_ascii_lowercase();
                            let badge_class = if is_err {
                                "dex-event-badge err"
                            } else if status_lc.contains("fill") || status_lc.contains("complete") || status_lc.contains("success") {
                                "dex-event-badge ok"
                            } else {
                                "dex-event-badge neutral"
                            };
                            let status_disp = if ev.status.is_empty() { "event".to_string() } else { ev.status.clone() };
                            let ctx = match (ev.symbol(), ev.side()) {
                                (Some(sym), Some(side)) => format!("{sym} · {side}"),
                                (Some(sym), None) => sym,
                                _ => {
                                    let oid: String = ev.order_id.chars().take(8).collect();
                                    if oid.is_empty() { "—".to_string() } else { format!("#{oid}") }
                                }
                            };
                            let reason_text = ev
                                .reason
                                .as_deref()
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| "—".to_string());
                            rsx! {
                                div { class: if is_err { "dex-event-row is-error" } else { "dex-event-row" },
                                    span { class: badge_class, "{status_disp}" }
                                    span { class: "dex-event-ctx", "{ctx}" }
                                    span {
                                        class: if is_err { "dex-event-reason err" } else { "dex-event-reason" },
                                        "{reason_text}"
                                    }
                                    span { class: "dex-event-time", "{event_timestamp(&ev.created_at)}" }
                                }
                            }
                        }
                    }
                }
            }
        }
        };
        let data_part = {
        // Strategy live state, full metrics and stored walk-forward runs.
        match selected_bot.as_ref().map(|bot| bot.id.clone()) {
            Some(bot_id) => rsx! {
                crate::components::bot_live_data::BotLiveData { key: "{bot_id}", bot_id: bot_id.clone() }
            },
            None => rsx! {
                div { class: "dex-research-card", style: "margin-top: 16px; color: rgba(148,163,184,0.72); font-size: 0.85rem;",
                    "Create or select a bot to see its live state, metrics and validation history."
                }
            },
        }
        };
        rsx! {
            {analytics_part}
            div { class: "dex-section-title", style: "margin-top: 1.4rem;", { t(language, "dashboard.tab.history") } }
            {history_part}
            div { class: "dex-section-title", style: "margin-top: 1.4rem;", { t(language, "dashboard.results.live_data") } }
            {data_part}
        }
    } else if bot_tab_key == "indicators" {
        let ml_run_predict = {
            to_owned![
                selected_bot_id,
                ml_prediction,
                ml_signal,
                ml_threshold,
                ml_status
            ];
            move |_: MouseEvent| {
                #[cfg(target_arch = "wasm32")]
                {
                    let id = selected_bot_id.read().clone();
                    let Some(id) = id else {
                        ml_status.set(Some(t(language, "dashboard.indicators.select_bot_first").to_string()));
                        return;
                    };
                    let mut ml_prediction = ml_prediction.clone();
                    let mut ml_signal = ml_signal.clone();
                    let mut ml_threshold = ml_threshold.clone();
                    let mut ml_status = ml_status.clone();
                    ml_status.set(Some(t(language, "dashboard.indicators.running_prediction").to_string()));
                    spawn_local(async move {
                        match fetch_ml_prediction(&id).await {
                            Ok(result) => {
                                ml_prediction.set(Some(result.prediction));
                                ml_signal.set(Some(result.signal));
                                ml_threshold.set(Some(result.threshold));
                                ml_status.set(Some(format!(
                                    "ML predicts {} ({}): {:.2}%",
                                    result.direction,
                                    if result.signal > 0 {
                                        "BUY"
                                    } else if result.signal < 0 {
                                        "SELL"
                                    } else {
                                        "HOLD"
                                    },
                                    result.prediction * 100.0
                                )));
                            }
                            Err(err) => ml_status.set(Some(format!("{} {err}", t(language, "dashboard.indicators.predict_failed")))),
                        }
                    });
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    ml_status.set(Some(
                        t(language, "dashboard.indicators.predict_web_only").to_string(),
                    ));
                }
            }
        };
        let ml_run_train = {
            to_owned![selected_bot_id, ml_train_status];
            move |_: MouseEvent| {
                #[cfg(target_arch = "wasm32")]
                {
                    let id = selected_bot_id.read().clone();
                    let Some(id) = id else {
                        ml_train_status.set(Some(t(language, "dashboard.indicators.select_bot_first").to_string()));
                        return;
                    };
                    let mut ml_train_status = ml_train_status.clone();
                    ml_train_status.set(Some(t(language, "dashboard.indicators.training_model").to_string()));
                    spawn_local(async move {
                        match train_ml_model(&id).await {
                            Ok(value) => {
                                let summary = value
                                    .get("message")
                                    .and_then(|m| m.as_str())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| t(language, "dashboard.indicators.model_retrained").to_string());
                                ml_train_status.set(Some(summary));
                            }
                            Err(err) => {
                                ml_train_status.set(Some(format!("{} {err}", t(language, "dashboard.indicators.train_failed"))))
                            }
                        }
                    });
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    ml_train_status.set(Some(
                        t(language, "dashboard.indicators.train_web_only").to_string(),
                    ));
                }
            }
        };
        rsx! {
            div { class: "dex-indicator-panel",
                div {
                    style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; align-items: center; margin-bottom: 0.85rem;",
                    div { class: "dex-section-title", style: "margin: 0;", { t(language, "dashboard.indicators.title") } }
                    div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                        button {
                            r#type: "button",
                            class: "dex-workspace-tab",
                            onclick: ml_run_train,
                            { t(language, "dashboard.indicators.train_model") }
                        }
                        button {
                            r#type: "button",
                            class: "dex-workspace-tab active",
                            onclick: ml_run_predict,
                            { t(language, "dashboard.indicators.run_prediction") }
                        }
                    }
                }
                if let Some(status) = ml_status.read().clone() {
                    div { style: "color: rgba(148,163,184,0.78); font-size: 0.82rem; margin-bottom: 0.65rem;", "{t(language, \"dashboard.indicators.ml_status\")} {status}" }
                }
                if let Some(status) = ml_train_status.read().clone() {
                    div { style: "color: rgba(148,163,184,0.6); font-size: 0.78rem; margin-bottom: 0.65rem;", "{t(language, \"dashboard.indicators.train_status\")} {status}" }
                }
                div { class: "dex-indicators-grid",
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "RSI (14)" }
                        div {
                            class: "dex-big-ind-val",
                            style: {
                                let rsi = indicators.read().rsi.unwrap_or(50.0);
                                if rsi > 70.0 { "color: #ff7070;" }
                                else if rsi < 30.0 { "color: #00b2fc;" }
                                else { "" }
                            },
                            { indicators.read().rsi.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub",
                            {
                                let rsi = indicators.read().rsi.unwrap_or(50.0);
                                if rsi > 70.0 { "Overbought — consider selling" }
                                else if rsi < 30.0 { "Oversold — consider buying" }
                                else { "Neutral zone (30–70)" }
                            }
                        }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "MACD" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().macd.map(|v| format!("{:.5}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub",
                            {
                                let macd = indicators.read().macd.unwrap_or(0.0);
                                if macd > 0.0 { "Bullish momentum" } else if macd < 0.0 { "Bearish momentum" } else { "Neutral" }
                            }
                        }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "EMA (Short)" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().ema.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Exponential Moving Average" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "VWAP" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().vwap.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Volume Weighted Avg Price" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Buy Strength" }
                        div { class: "dex-big-ind-val", style: "color: #00b2fc;",
                            { indicators.read().buy_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Aggregated buy signals" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Sell Strength" }
                        div { class: "dex-big-ind-val", style: "color: #ff7070;",
                            { indicators.read().sell_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Aggregated sell signals" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Signal" }
                        div {
                            class: "dex-big-ind-val",
                            style: {
                                let rec = indicators.read().recommendation.clone().unwrap_or_default();
                                if rec.to_lowercase().contains("buy") { "color: #00b2fc;" }
                                else if rec.to_lowercase().contains("sell") { "color: #ff7070;" }
                                else { "color: #94a3b8;" }
                            },
                            { indicators.read().recommendation.clone().unwrap_or_else(|| t(language, "dashboard.indicators.neutral").to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Bot recommendation" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "ML Signal" }
                        div {
                            class: "dex-big-ind-val",
                            style: {
                                match ml_signal.read().clone() {
                                    Some(1) => "color: #00b2fc;",
                                    Some(-1) => "color: #ff7070;",
                                    _ => "color: #94a3b8;",
                                }
                            },
                            { ml_signal.read().clone().map(|signal| match signal {
                                1 => t(language, "dashboard.indicators.buy").to_string(),
                                -1 => t(language, "dashboard.indicators.sell").to_string(),
                                _ => t(language, "dashboard.indicators.hold").to_string(),
                            }).unwrap_or_else(|| "--".to_string()) }
                        }
                        div {
                            class: "dex-big-ind-sub",
                            { ml_status.read().clone().unwrap_or_else(|| t(language, "dashboard.indicators.run_ml_hint").to_string()) }
                        }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "ML Prediction" }
                        div { class: "dex-big-ind-val",
                            { ml_prediction.read().clone().map(|v| format!("{:.2}%", v * 100.0)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Estimated return from the ML model" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Threshold" }
                        div { class: "dex-big-ind-val",
                            { ml_threshold.read().clone().map(|v| format!("{:.2}%", v * 100.0)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "ML signal threshold" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Training Status" }
                        div { class: "dex-big-ind-val", { ml_train_status.read().clone().unwrap_or_else(|| t(language, "dashboard.indicators.idle").to_string()) } }
                        div { class: "dex-big-ind-sub", { t(language, "dashboard.indicators.train_once_hint") } }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Prediction Status" }
                        div { class: "dex-big-ind-val", { ml_status.read().clone().unwrap_or_else(|| t(language, "dashboard.indicators.idle").to_string()) } }
                        div { class: "dex-big-ind-sub", { t(language, "dashboard.indicators.latest_prediction_result") } }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Signal Line" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().signal.map(|v| format!("{:.5}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "MACD signal companion" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "EMA (Long)" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().ema_long.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Long trend baseline" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Bollinger Upper" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().bollinger_upper.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Upper volatility band" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Bollinger Lower" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().bollinger_lower.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Lower volatility band" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Tenkan-sen" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().tenkan_sen.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Ichimoku conversion line" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Kijun-sen" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().kijun_sen.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Ichimoku base line" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Senkou Span A" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().senkou_span_a.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Ichimoku cloud A" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Senkou Span B" }
                        div { class: "dex-big-ind-val",
                            { indicators.read().senkou_span_b.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Ichimoku cloud B" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Live Price" }
                        div { class: "dex-big-ind-val",
                            { market_data.read().price.map(|v| format!("${:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub",
                            { market_data.read().change_24h.map(|v| format!("{:+.2}% 24h", v)).unwrap_or_else(|| "".to_string()) }
                        }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Volume (24h)" }
                        div { class: "dex-big-ind-val",
                            { market_data.read().volume.map(compact_dashboard_volume).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Traded volume" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Open Trades" }
                        div { class: "dex-big-ind-val",
                            { selected_bot.as_ref().map(|b| bot_open_trades(b).to_string()).unwrap_or_else(|| "--".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Current open positions" }
                    }
                }
            }
        }
    } else if bot_tab_key == "research" {
        let latest_backtest = backtests.read().first().cloned();
        let latest_simulation = simulations.read().first().cloned();
        // ── Result rendering precedence ──────────────────────────────
        // 1. last_saved_research_result (the just-clicked POST response,
        //    includes all realism fields). Dropping the bot-id filter on
        //    purpose — the click handler always sets selected_bot_id to
        //    the clicked bot, so a `Some(...)` here is always "this bot
        //    just got a result". The old filter occasionally returned
        //    None during the moment between `selected_bot_id.set(...)`
        //    and the `selected_bot` derivation re-running, which read as
        //    "the button doesn't react".
        // 2. latest persisted run (BacktestRun / MonteCarloRun, from
        //    `fetch_bot_*`) round-tripped through serde.
        // Hoisted above `rsx!` because rsx doesn't accept free `let`s.
        let fresh = last_saved_research_result.read().clone();
        let in_flight_here = saved_bot_research_in_flight.read().clone();
        let backtest_value = if let Some((_, BotResearchKind::Backtest, v)) = &fresh {
            Some(v.clone())
        } else {
            latest_backtest.as_ref().and_then(|r| serde_json::to_value(r).ok())
        };
        let mc_value = if let Some((_, BotResearchKind::MonteCarlo, v)) = &fresh {
            Some(v.clone())
        } else {
            latest_simulation.as_ref().and_then(|r| serde_json::to_value(r).ok())
        };
        let wf_value = if let Some((_, BotResearchKind::WalkForward, v)) = &fresh {
            Some(v.clone())
        } else {
            None
        };
        let report_value = if let Some((_, BotResearchKind::ResearchReport, v)) = &fresh {
            Some(v.clone())
        } else {
            None
        };
        let backtest_loading = matches!(
            &in_flight_here,
            Some((_, BotResearchKind::Backtest))
        );
        let mc_loading = matches!(
            &in_flight_here,
            Some((_, BotResearchKind::MonteCarlo))
        );
        let wf_loading = matches!(
            &in_flight_here,
            Some((_, BotResearchKind::WalkForward))
        );
        let report_loading = matches!(
            &in_flight_here,
            Some((_, BotResearchKind::ResearchReport))
        );
        rsx! {
            div { class: "dex-indicator-panel",
                div { class: "dex-section-title", { t(language, "dashboard.research.lab_title") } }
                div { class: "dex-research-card", style: "margin-bottom: 0.9rem;",
                    div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; flex-wrap: wrap;" ,
                        div {
                            div { style: "color: #f8fafc; font-weight: 800;", { t(language, "dashboard.research.run_new") } }
                            div { style: "color: rgba(148,163,184,0.66); font-size: 0.8rem; margin-top: 0.22rem;", { t(language, "dashboard.research.mode_help") } }
                        }
                        div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap;",
                            button {
                                r#type: "button",
                                class: if research_mode.read().as_str() == "simple" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                onclick: move |_| research_mode.set("simple".to_string()),
                                { t(language, "dashboard.research.simple") }
                            }
                            button {
                                r#type: "button",
                                class: if research_mode.read().as_str() == "advanced" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                onclick: move |_| research_mode.set("advanced".to_string()),
                                { t(language, "dashboard.research.advanced") }
                            }
                        }
                    }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; margin-top: 0.95rem;" ,
                        div {
                            div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.research_name") } }
                            input { class: "dex-trade-input", value: "{research_run_name.read()}", oninput: move |evt| research_run_name.set(evt.value()) }
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.research_name_help") } }
                        }
                        div {
                            div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.backtest_start") } }
                            input { class: "dex-trade-input", r#type: "date", value: "{research_start_date.read()}", oninput: move |evt| research_start_date.set(evt.value()) }
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.backtest_start_help") } }
                        }
                        div {
                            div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.backtest_end") } }
                            input { class: "dex-trade-input", r#type: "date", value: "{research_end_date.read()}", oninput: move |evt| research_end_date.set(evt.value()) }
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.backtest_end_help") } }
                        }
                    }
                    // The unified data layer (catalogue, IC screen, uploads) lives
                    // in the Data workspace; point there instead of nesting it
                    // inside this form.
                    div { style: "display:flex; align-items:center; gap:0.6rem; flex-wrap:wrap; margin-top:0.9rem; color: rgba(148,163,184,0.72); font-size:0.8rem;",
                        span { "Looking for ext: data columns, the IC signal screen or your uploads?" }
                        button {
                            r#type: "button",
                            class: "dex-workspace-tab",
                            onclick: {
                                let mut data_tab = data_tab;
                                let mut active_workspace = active_workspace;
                                move |_| {
                                    data_tab.set("layer".to_string());
                                    active_workspace.set("data".to_string());
                                    scroll_to_workspace();
                                }
                            },
                            i { class: "fas fa-database", style: "margin-right:0.35rem;" }
                            "Open the data layer"
                        }
                    }
                    if research_mode.read().as_str() == "simple" {
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; margin-top: 0.95rem;" ,
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.symbol") } }
                                input { class: "dex-trade-input", value: "{research_symbol.read()}", oninput: move |evt| research_symbol.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.symbol_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.timeframe") } }
                                input { class: "dex-trade-input", value: "{research_timeframe.read()}", oninput: move |evt| research_timeframe.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.timeframe_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.starting_balance") } }
                                input { class: "dex-trade-input", value: "{research_initial_balance.read()}", oninput: move |evt| research_initial_balance.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.starting_balance_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.historical_candles") } }
                                input { class: "dex-trade-input", value: "{research_max_candles.read()}", oninput: move |evt| research_max_candles.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.historical_candles_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.signal_threshold") } }
                                input { class: "dex-trade-input", value: "{research_threshold.read()}", oninput: move |evt| research_threshold.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.signal_threshold_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.buy_sensitivity") } }
                                input { class: "dex-trade-input", value: "{research_sensitivity_buy.read()}", oninput: move |evt| research_sensitivity_buy.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.buy_sensitivity_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.sell_sensitivity") } }
                                input { class: "dex-trade-input", value: "{research_sensitivity_sell.read()}", oninput: move |evt| research_sensitivity_sell.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.sell_sensitivity_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.broker_fee_bps") } }
                                input { class: "dex-trade-input", value: "{research_fee_bps.read()}", oninput: move |evt| research_fee_bps.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.broker_fee_bps_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.slippage_bps") } }
                                input { class: "dex-trade-input", value: "{research_slippage_bps.read()}", oninput: move |evt| research_slippage_bps.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.slippage_bps_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.monte_carlo_iterations") } }
                                input { class: "dex-trade-input", value: "{research_iterations.read()}", oninput: move |evt| research_iterations.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.monte_carlo_iterations_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.horizon_steps") } }
                                input { class: "dex-trade-input", value: "{research_horizon_steps.read()}", oninput: move |evt| research_horizon_steps.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.horizon_steps_help") } }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.research.trades_per_step") } }
                                input { class: "dex-trade-input", value: "{research_trades_per_step.read()}", oninput: move |evt| research_trades_per_step.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.trades_per_step_help") } }
                            }
                        }
                    } else {
                        div { style: "margin-top: 0.95rem;" ,
                            div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem; margin-bottom: 0.35rem;", { t(language, "dashboard.research.advanced_config") } }
                            textarea {
                                class: "dex-trade-input",
                                style: "min-height: 420px; resize: vertical; font-family: 'IBM Plex Mono', monospace;",
                                value: "{research_advanced_config.read()}",
                                oninput: move |evt| research_advanced_config.set(evt.value()),
                            }
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", { t(language, "dashboard.research.advanced_config_help") } }
                        }
                    }
                    // All research tools, most important first, left to right:
                    // the full report (causal permutation + walk-forward +
                    // statistics), then walk-forward alone, then the
                    // supporting diagnostics.
                    div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; margin-top: 1.1rem; justify-content: center;" ,
                        button {
                            r#type: "button",
                            class: "dex-research-action backtest",
                            title: "The complete evidence file: backtest, causal timing permutation, walk-forward with significance statistics, Monte Carlo tail risk and costs — one APPROVED / REJECTED / NEEDS MORE DATA decision that explains itself. (~1-3 min)",
                            onclick: run_research_report_tab,
                            i { class: "fas fa-clipboard-check" }
                            span { "Research Report" }
                        }
                        button {
                            r#type: "button",
                            class: "dex-research-action montecarlo",
                            title: "The honest test: re-runs the config across 6 separate time slices to check the edge survives unseen data. Catches overfitting a single backtest can't.",
                            onclick: run_research_walk_forward,
                            i { class: "fas fa-check-double" }
                            span { "Walk-Forward" }
                        }
                        button {
                            r#type: "button",
                            class: "dex-research-action backtest",
                            onclick: run_research_backtest,
                            i { class: "fas fa-chart-line" }
                            span { { t(language, "dashboard.research.run_backtest") } }
                        }
                        button {
                            r#type: "button",
                            class: "dex-research-action montecarlo",
                            onclick: run_research_simulation,
                            i { class: "fas fa-dice" }
                            span { { t(language, "dashboard.research.run_monte_carlo") } }
                        }
                    }
                }
                if let Some(status) = research_status.read().clone() {
                    div { style: "color: rgba(148,163,184,0.72); font-size: 0.82rem; margin-bottom: 0.8rem;", "{status}" }
                }
                // Result cards. Forced into a 2-col same-row grid via the
                // dedicated `.dex-research-pair` class (overrides the
                // older `dex-research-grid` mobile breakpoint that would
                // otherwise stack them). A loading skeleton fills the
                // slot for whichever kind is currently in flight so the
                // user sees feedback in this panel — not only in the
                // sidebar — while the POST resolves.
                if backtest_value.is_none() && mc_value.is_none() && !backtest_loading && !mc_loading {
                    div { class: "dex-empty-state",
                        div { class: "dex-empty-icon", { t(language, "dashboard.research.lab_title") } }
                        span { { t(language, "dashboard.research.no_results") } }
                    }
                } else {
                    div { class: "dex-research-pair",
                        // Most important evidence first, left to right: the
                        // full research report, then walk-forward, then the
                        // supporting diagnostics.
                        if report_loading {
                            { research_loading_skeleton("Research Report") }
                        } else if let Some(v) = report_value {
                            { crate::components::bot_form::render_research_report_card(&v) }
                        }
                        if wf_loading {
                            { research_loading_skeleton("Robustness") }
                        } else if let Some(v) = wf_value {
                            { crate::components::bot_form::render_walk_forward_result_card(&v) }
                        }
                        if backtest_loading {
                            { research_loading_skeleton("Backtest") }
                        } else if let Some(v) = backtest_value {
                            { crate::components::bot_form::render_backtest_result_card(&v) }
                        }
                        if mc_loading {
                            { research_loading_skeleton("Monte Carlo") }
                        } else if let Some(v) = mc_value {
                            { crate::components::bot_form::render_monte_carlo_result_card(&v) }
                        }
                    }
                    if !backtests.read().is_empty() {
                        div { class: "dex-research-card", style: "margin-top: 0.9rem;",
                            div { style: "color: #f8fafc; font-weight: 700;", { t(language, "dashboard.research.recent_backtests") } }
                            div { style: "display: grid; gap: 0.55rem; margin-top: 0.8rem;",
                                for run in backtests.read().iter().take(4) {
                                    div { style: "display: flex; justify-content: space-between; gap: 0.75rem; padding: 0.7rem 0.8rem; border-radius: 12px; background: rgba(15, 23, 42, 0.6);",
                                        div {
                                            div { style: "color: #f8fafc; font-size: 0.88rem; font-weight: 700;", {run.backtest_name.clone()} }
                                            div { style: "color: rgba(148,163,184,0.64); font-size: 0.74rem;", {short_timestamp(&run.created_at)} }
                                        }
                                        div { style: "text-align: right;",
                                            div { style: if run.profit_loss >= 0.0 { "color: #3fcf9b; font-weight: 700;" } else { "color: #ff7070; font-weight: 700;" }, {signed_currency(run.profit_loss)} }
                                            div { style: "color: rgba(148,163,184,0.64); font-size: 0.74rem;", {signed_percent(run.return_pct)} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if !simulations.read().is_empty() {
                        div { class: "dex-research-card", style: "margin-top: 0.9rem;",
                            div { style: "color: #f8fafc; font-weight: 700;", "Recent Monte Carlo Runs" }
                            div { style: "display: grid; gap: 0.55rem; margin-top: 0.8rem;",
                                for run in simulations.read().iter().take(4) {
                                    div { style: "display: flex; justify-content: space-between; gap: 0.75rem; padding: 0.7rem 0.8rem; border-radius: 12px; background: rgba(15, 23, 42, 0.6);",
                                        div {
                                            div { style: "color: #f8fafc; font-size: 0.88rem; font-weight: 700;", {run.simulation_name.clone()} }
                                            div { style: "color: rgba(148,163,184,0.64); font-size: 0.74rem;", {format!("{} simulations · {}", run.iterations, short_timestamp(&run.created_at))} }
                                        }
                                        div { style: "text-align: right;",
                                            div { style: "color: #f8fafc; font-weight: 700;", {currency(run.final_balance_avg)} }
                                            div { style: "color: rgba(148,163,184,0.64); font-size: 0.74rem;", {format!("win {}", percent_from_ratio(run.win_rate))} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else if bot_tab_key == "ml" {
        let bot_id_for_ml = selected_bot
            .as_ref()
            .map(|b| b.id.clone())
            .unwrap_or_default();
        let mut ml_status_signal = ml_status_data.clone();
        let mut ml_backtest_signal = ml_backtest_data.clone();
        let mut ml_msg = ml_message.clone();
        let mut ml_busy_signal = ml_busy.clone();

        let refresh_status = {
            let bot_id = bot_id_for_ml.clone();
            let status_sig = ml_status_signal.clone();
            let mut msg = ml_msg.clone();
            move |_| {
                if bot_id.is_empty() {
                    msg.set(Some("Select a bot first.".to_string()));
                    return;
                }
                msg.set(Some("Loading status…".to_string()));
                #[cfg(target_arch = "wasm32")]
                {
                    let url = format!("/api/bots/{}/ml/status", bot_id);
                    let mut status_sig = status_sig.clone();
                    let mut msg = msg.clone();
                    spawn(async move {
                        match grpc_json::<serde_json::Value>("GET", &url, None).await {
                            Ok(value) => {
                                status_sig.set(Some(value));
                                msg.set(None);
                            }
                            Err(err) => msg.set(Some(format!("Status failed: {}", err))),
                        }
                    });
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let _ = status_sig.clone();
                }
            }
        };

        let train_now = {
            let bot_id = bot_id_for_ml.clone();
            let status_sig = ml_status_signal.clone();
            let mut msg = ml_msg.clone();
            let mut busy = ml_busy_signal.clone();
            move |_| {
                if bot_id.is_empty() {
                    msg.set(Some("Select a bot first.".to_string()));
                    return;
                }
                busy.set(true);
                msg.set(Some("Training model…".to_string()));
                #[cfg(target_arch = "wasm32")]
                {
                    let train_url = format!("/api/bots/{}/ml/train", bot_id);
                    let status_url = format!("/api/bots/{}/ml/status", bot_id);
                    let mut status_sig = status_sig.clone();
                    let mut msg = msg.clone();
                    let mut busy = busy.clone();
                    spawn(async move {
                        match grpc_text("POST", &train_url, Some("{}".to_string())).await {
                            Ok(_) => {
                                match grpc_json::<serde_json::Value>("GET", &status_url, None).await {
                                    Ok(value) => {
                                        status_sig.set(Some(value));
                                        msg.set(Some("Training complete.".to_string()));
                                    }
                                    Err(err) => msg.set(Some(format!(
                                        "Trained but status refresh failed: {}",
                                        err
                                    ))),
                                }
                            }
                            Err(err) => msg.set(Some(format!("Training failed: {}", err))),
                        }
                        busy.set(false);
                    });
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let _ = status_sig.clone();
                    busy.set(false);
                }
            }
        };

        let run_backtest = {
            let bot_id = bot_id_for_ml.clone();
            let backtest_sig = ml_backtest_signal.clone();
            let mut msg = ml_msg.clone();
            let mut busy = ml_busy_signal.clone();
            move |_| {
                if bot_id.is_empty() {
                    msg.set(Some("Select a bot first.".to_string()));
                    return;
                }
                busy.set(true);
                msg.set(Some("Running ML train/test backtest…".to_string()));
                #[cfg(target_arch = "wasm32")]
                {
                    let url = format!("/api/bots/{}/ml/backtest", bot_id);
                    let mut backtest_sig = backtest_sig.clone();
                    let mut msg = msg.clone();
                    let mut busy = busy.clone();
                    spawn(async move {
                        let body = serde_json::json!({"train_fraction": 0.7}).to_string();
                        match grpc_json::<serde_json::Value>("POST", &url, Some(body)).await {
                            Ok(value) => {
                                backtest_sig.set(Some(value));
                                msg.set(Some("Backtest complete.".to_string()));
                            }
                            Err(err) => msg.set(Some(format!("Backtest failed: {}", err))),
                        }
                        busy.set(false);
                    });
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let _ = backtest_sig.clone();
                    busy.set(false);
                }
            }
        };

        let status_value = ml_status_signal.read().clone();
        let backtest_value = ml_backtest_signal.read().clone();
        let busy_now = *ml_busy_signal.read();
        let message_now = ml_msg.read().clone();

        rsx! {
            div { class: "dex-indicator-panel",
                div { class: "dex-section-title", { t(language, "dashboard.ml.title") } }
                p { style: "color: rgba(148,163,184,0.7); margin: 0 0 0.85rem; font-size: 0.85rem;",
                    { t(language, "dashboard.ml.intro") }
                }

                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-bottom: 0.85rem;",
                    button {
                        r#type: "button",
                        class: "btn btn-outline-custom",
                        disabled: busy_now,
                        onclick: refresh_status,
                        i { class: "fas fa-sync", style: "margin-right: 0.4rem;" }
                        { t(language, "dashboard.ml.refresh_status") }
                    }
                    button {
                        r#type: "button",
                        class: "btn btn-primary-custom",
                        disabled: busy_now,
                        onclick: train_now,
                        i { class: "fas fa-bolt", style: "margin-right: 0.4rem;" }
                        if busy_now { { t(language, "dashboard.ml.working") } } else { { t(language, "dashboard.ml.train_now") } }
                    }
                    button {
                        r#type: "button",
                        class: "btn btn-outline-custom",
                        disabled: busy_now,
                        onclick: run_backtest,
                        i { class: "fas fa-vial", style: "margin-right: 0.4rem;" }
                        { t(language, "dashboard.ml.train_test_backtest") }
                    }
                }

                if let Some(msg) = message_now {
                    div { class: "dex-trade-status", style: "margin-bottom: 0.7rem;", "{msg}" }
                }

                if let Some(status) = status_value {
                    {
                        let model_type = status.get("model_type").and_then(|v| v.as_str()).unwrap_or("—").to_string();
                        let model_persisted = status.get("model_persisted").and_then(|v| v.as_bool()).unwrap_or(false);
                        let ml_enabled = status.get("ml_enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                        let sample_size = status.get("sample_size").and_then(|v| v.as_u64()).unwrap_or(0);
                        let prediction = status.get("prediction").and_then(|v| v.as_f64());
                        let threshold = status.get("threshold").and_then(|v| v.as_f64());
                        let direction = status.get("direction").and_then(|v| v.as_str()).unwrap_or("—").to_string();
                        let candle_pat = status.get("candle_pattern").and_then(|v| v.as_str()).unwrap_or("—").to_string();
                        let metrics = status.get("train_metrics").cloned();
                        let importance = status
                            .get("feature_importance")
                            .and_then(|v| v.as_array())
                            .cloned()
                            .unwrap_or_default();
                        rsx! {
                            div { class: "dex-research-card", style: "margin-bottom: 0.85rem;",
                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.75rem;",
                                    div {
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.status") } }
                                        div { style: "color: #f8fafc; font-weight: 700;",
                                            if !ml_enabled { { t(language, "dashboard.ml.disabled") } }
                                            else if model_persisted { { t(language, "dashboard.ml.loaded_from_db") } }
                                            else { { t(language, "dashboard.ml.trained_on_fly") } }
                                        }
                                    }
                                    div {
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.model") } }
                                        div { style: "color: #f8fafc; font-weight: 700;", "{model_type}" }
                                    }
                                    div {
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.candles_loaded") } }
                                        div { style: "color: #f8fafc; font-weight: 700;", "{sample_size}" }
                                    }
                                    div {
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.last_candle_pattern") } }
                                        div { style: "color: #f8fafc; font-weight: 700;", "{candle_pat}" }
                                    }
                                    div {
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.live_prediction") } }
                                        div {
                                            style: "color: #f8fafc; font-weight: 700;",
                                            { match prediction { Some(p) => format!("{:+.4}%", p * 100.0), None => "—".to_string() } }
                                        }
                                    }
                                    div {
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.threshold") } }
                                        div { style: "color: #f8fafc; font-weight: 700;",
                                            { match threshold { Some(t) => format!("±{:.3}%", t * 100.0), None => "—".to_string() } }
                                        }
                                    }
                                    div {
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.signal") } }
                                        div { style: "color: #f8fafc; font-weight: 700;", "{direction}" }
                                    }
                                }
                            }

                            if let Some(metrics) = metrics {
                                {
                                    let final_train_loss = metrics.get("final_train_loss").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let final_val_loss = metrics.get("final_val_loss").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let val_mae = metrics.get("val_mae").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let val_r2 = metrics.get("val_r2").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let val_da = metrics.get("val_directional_accuracy").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let train_samples = metrics.get("train_samples").and_then(|v| v.as_u64()).unwrap_or(0);
                                    let val_samples = metrics.get("val_samples").and_then(|v| v.as_u64()).unwrap_or(0);
                                    let folds = metrics
                                        .get("walk_forward_folds")
                                        .and_then(|v| v.as_array())
                                        .cloned()
                                        .unwrap_or_default();
                                    rsx! {
                                        div { class: "dex-research-card", style: "margin-bottom: 0.85rem;",
                                            div { style: "color: #f8fafc; font-weight: 800; margin-bottom: 0.55rem;", { t(language, "dashboard.ml.training_metrics") } }
                                            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 0.6rem;",
                                                div {
                                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.train_loss_mse") } }
                                                    div { style: "color: #f8fafc; font-weight: 700;", "{final_train_loss:.6}" }
                                                }
                                                div {
                                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.val_loss_mse") } }
                                                    div { style: "color: #f8fafc; font-weight: 700;", "{final_val_loss:.6}" }
                                                }
                                                div {
                                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.val_mae") } }
                                                    div { style: "color: #f8fafc; font-weight: 700;", "{val_mae:.6}" }
                                                }
                                                div {
                                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.val_r2") } }
                                                    div { style: "color: #f8fafc; font-weight: 700;", "{val_r2:+.4}" }
                                                }
                                                div {
                                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.val_directional_acc") } }
                                                    div { style: "color: #f8fafc; font-weight: 700;", "{val_da*100.0:.1}%" }
                                                }
                                                div {
                                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", { t(language, "dashboard.ml.train_val_samples") } }
                                                    div { style: "color: #f8fafc; font-weight: 700;", "{train_samples} / {val_samples}" }
                                                }
                                            }
                                            if !folds.is_empty() {
                                                div { style: "margin-top: 0.7rem;",
                                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem; margin-bottom: 0.3rem;", { t(language, "dashboard.ml.walk_forward_folds") } }
                                                    table { style: "width: 100%; font-size: 0.78rem; color: #cbd5e1; border-collapse: collapse;",
                                                        thead {
                                                            tr {
                                                                th { style: "text-align: left; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", "#" }
                                                                th { style: "text-align: left; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", { t(language, "dashboard.ml.wf_train_n") } }
                                                                th { style: "text-align: left; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", { t(language, "dashboard.ml.wf_val_n") } }
                                                                th { style: "text-align: left; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", { t(language, "dashboard.ml.wf_val_loss") } }
                                                                th { style: "text-align: left; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", { t(language, "dashboard.ml.wf_dir_acc") } }
                                                            }
                                                        }
                                                        tbody {
                                                            for fold in folds.iter() {
                                                                tr {
                                                                    td { style: "padding: 0.2rem 0.4rem;", { fold.get("fold").and_then(|v| v.as_u64()).map(|v| v.to_string()).unwrap_or_default() } }
                                                                    td { style: "padding: 0.2rem 0.4rem;", { fold.get("train_samples").and_then(|v| v.as_u64()).map(|v| v.to_string()).unwrap_or_default() } }
                                                                    td { style: "padding: 0.2rem 0.4rem;", { fold.get("val_samples").and_then(|v| v.as_u64()).map(|v| v.to_string()).unwrap_or_default() } }
                                                                    td { style: "padding: 0.2rem 0.4rem;", { fold.get("val_loss").and_then(|v| v.as_f64()).map(|v| format!("{:.6}", v)).unwrap_or_default() } }
                                                                    td { style: "padding: 0.2rem 0.4rem;", { fold.get("val_directional_accuracy").and_then(|v| v.as_f64()).map(|v| format!("{:.1}%", v * 100.0)).unwrap_or_default() } }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            if !importance.is_empty() {
                                {
                                    let max_imp = importance
                                        .iter()
                                        .filter_map(|v| v.get("importance").and_then(|x| x.as_f64()))
                                        .fold(0.0_f64, f64::max)
                                        .max(1e-12);
                                    rsx! {
                                        div { class: "dex-research-card", style: "margin-bottom: 0.85rem;",
                                            div { style: "color: #f8fafc; font-weight: 800; margin-bottom: 0.55rem;", { t(language, "dashboard.ml.feature_importance") } }
                                            for entry in importance.iter().take(8) {
                                                {
                                                    let name = entry.get("feature").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                                    let imp = entry.get("importance").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                                    let pct = (imp / max_imp * 100.0).clamp(0.0, 100.0);
                                                    rsx! {
                                                        div { style: "display: flex; align-items: center; gap: 0.6rem; margin-bottom: 0.3rem;",
                                                            div { style: "min-width: 110px; color: #cbd5e1; font-size: 0.8rem;", "{name}" }
                                                            div { style: "flex: 1; background: rgba(148,163,184,0.18); height: 8px; border-radius: 4px; overflow: hidden;",
                                                                div { style: "height: 100%; width: {pct}%; background: linear-gradient(90deg, #00b2fc, #00b2fc);" }
                                                            }
                                                            div { style: "min-width: 80px; text-align: right; color: rgba(148,163,184,0.75); font-size: 0.75rem; font-family: 'IBM Plex Mono', monospace;", "{imp:.6}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.85rem;",
                        { t(language, "dashboard.ml.refresh_hint") }
                    }
                }

                if let Some(report) = backtest_value {
                    {
                        let baseline = report.get("report").and_then(|r| r.get("baseline")).cloned();
                        let ml_enabled = report.get("report").and_then(|r| r.get("ml_enabled")).cloned();
                        let uplift = report
                            .get("report")
                            .and_then(|r| r.get("uplift_return_pct"))
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0);
                        let train_candles = report
                            .get("report")
                            .and_then(|r| r.get("train_candles"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);
                        let test_candles = report
                            .get("report")
                            .and_then(|r| r.get("test_candles"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);
                        let model_kind = report
                            .get("report")
                            .and_then(|r| r.get("model_kind"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("—")
                            .to_string();
                        let baseline_ret = baseline
                            .as_ref()
                            .and_then(|b| b.get("return_pct").and_then(|v| v.as_f64()))
                            .unwrap_or(0.0);
                        let ml_ret = ml_enabled
                            .as_ref()
                            .and_then(|b| b.get("return_pct").and_then(|v| v.as_f64()))
                            .unwrap_or(0.0);
                        let baseline_trades = baseline
                            .as_ref()
                            .and_then(|b| b.get("total_trades").and_then(|v| v.as_u64()))
                            .unwrap_or(0);
                        let ml_trades = ml_enabled
                            .as_ref()
                            .and_then(|b| b.get("total_trades").and_then(|v| v.as_u64()))
                            .unwrap_or(0);
                        let baseline_dd = baseline
                            .as_ref()
                            .and_then(|b| b.get("max_drawdown").and_then(|v| v.as_f64()))
                            .unwrap_or(0.0);
                        let ml_dd = ml_enabled
                            .as_ref()
                            .and_then(|b| b.get("max_drawdown").and_then(|v| v.as_f64()))
                            .unwrap_or(0.0);
                        rsx! {
                            div { class: "dex-research-card",
                                div { style: "color: #f8fafc; font-weight: 800; margin-bottom: 0.55rem;", { t(language, "dashboard.ml.train_test_ml_backtest") } }
                                div { style: "color: rgba(148,163,184,0.65); font-size: 0.78rem; margin-bottom: 0.55rem;",
                                    "Model {model_kind} · trained on {train_candles} candles, scored on {test_candles}."
                                }
                                table { style: "width: 100%; font-size: 0.85rem; color: #cbd5e1; border-collapse: collapse;",
                                    thead {
                                        tr {
                                            th { style: "text-align: left; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", "" }
                                            th { style: "text-align: right; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", { t(language, "dashboard.ml.return_pct") } }
                                            th { style: "text-align: right; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", { t(language, "dashboard.ml.trades") } }
                                            th { style: "text-align: right; padding: 0.25rem 0.4rem; color: rgba(148,163,184,0.6);", { t(language, "dashboard.ml.max_dd") } }
                                        }
                                    }
                                    tbody {
                                        tr {
                                            td { style: "padding: 0.25rem 0.4rem;", { t(language, "dashboard.ml.baseline_no_ml") } }
                                            td { style: "padding: 0.25rem 0.4rem; text-align: right; font-family: 'IBM Plex Mono', monospace;", "{baseline_ret:+.2}" }
                                            td { style: "padding: 0.25rem 0.4rem; text-align: right; font-family: 'IBM Plex Mono', monospace;", "{baseline_trades}" }
                                            td { style: "padding: 0.25rem 0.4rem; text-align: right; font-family: 'IBM Plex Mono', monospace;", "{baseline_dd:.2}" }
                                        }
                                        tr {
                                            td { style: "padding: 0.25rem 0.4rem;", { t(language, "dashboard.ml.with_ml") } }
                                            td { style: "padding: 0.25rem 0.4rem; text-align: right; font-family: 'IBM Plex Mono', monospace;", "{ml_ret:+.2}" }
                                            td { style: "padding: 0.25rem 0.4rem; text-align: right; font-family: 'IBM Plex Mono', monospace;", "{ml_trades}" }
                                            td { style: "padding: 0.25rem 0.4rem; text-align: right; font-family: 'IBM Plex Mono', monospace;", "{ml_dd:.2}" }
                                        }
                                    }
                                }
                                div { style: "margin-top: 0.6rem; color: #f8fafc; font-weight: 700;",
                                    { t(language, "dashboard.ml.uplift") } span {
                                        style: if uplift >= 0.0 { "color: #3fcf9b;" } else { "color: #ff7070;" },
                                        "{uplift:+.2}%"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else if bot_tab_key == "config" {
        let loading = *bot_config_loading.read();
        let cfg = bot_config_view.read().clone();
        rsx! {
            div { class: "dex-indicator-panel",
                div { class: "dex-section-title", { t(language, "dashboard.config.title") } }
                p { style: "color: rgba(148,163,184,0.7); margin: 0 0 0.9rem; font-size: 0.85rem; line-height: 1.5;",
                    { t(language, "dashboard.config.intro") } }
                if loading {
                    p { style: "color: rgba(148,163,184,0.6); font-size: 0.85rem;", { t(language, "dashboard.config.loading") } }
                } else if let Some(config) = cfg {
                    {
                        let rows: Vec<(String, String)> = config
                            .as_object()
                            .map(|m| {
                                m.iter()
                                    .filter_map(|(k, v)| {
                                        let display = match v {
                                            serde_json::Value::Null => return None,
                                            serde_json::Value::String(s) if s.trim().is_empty() => {
                                                return None
                                            }
                                            serde_json::Value::String(s) => s.clone(),
                                            serde_json::Value::Array(a) if a.is_empty() => return None,
                                            other => other.to_string(),
                                        };
                                        Some((k.clone(), display))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let pretty = serde_json::to_string_pretty(&config)
                            .unwrap_or_else(|_| config.to_string());
                        rsx! {
                            div { style: "border: 1px solid rgba(148,163,184,0.14); border-radius: 8px; overflow: hidden;",
                                for (key, val) in rows.iter() {
                                    div { style: "display: flex; justify-content: space-between; gap: 1.2rem; padding: 0.5rem 0.8rem; border-bottom: 1px solid rgba(148,163,184,0.1);",
                                        div { style: "color: rgba(148,163,184,0.85); font-size: 0.82rem; font-family: 'IBM Plex Mono', monospace;", "{key}" }
                                        div { style: "color: var(--text-secondary); font-size: 0.82rem; font-family: 'IBM Plex Mono', monospace; text-align: right; word-break: break-word; max-width: 60%;", "{val}" }
                                    }
                                }
                            }
                            details { style: "margin-top: 1rem;",
                                summary { style: "cursor: pointer; color: var(--text-secondary); font-size: 0.85rem; font-weight: 600;",
                                    { t(language, "dashboard.config.raw_json") } }
                                pre { style: "margin-top: 0.6rem; padding: 0.85rem; border-radius: 8px; background: rgba(15,23,42,0.55); border: 1px solid rgba(148,163,184,0.14); font-family: 'IBM Plex Mono', monospace; font-size: 0.78rem; line-height: 1.5; color: rgba(203,213,225,0.92); overflow: auto; max-height: 420px; white-space: pre-wrap; word-break: break-word;",
                                    "{pretty}" }
                            }
                        }
                    }
                } else {
                    p { style: "color: rgba(148,163,184,0.6); font-size: 0.85rem;",
                        { t(language, "dashboard.config.unavailable") } }
                }
            }
        }
    } else {
        rsx! {
            div { class: "dex-trade-panel",
                div { class: "dex-trade-card buy",
                    div { class: "dex-trade-title buy", { t(language, "dashboard.trade.buy") } }
                    div { style: "margin-bottom: 0.5rem; color: rgba(148,163,184,0.6); font-size: 0.8rem;",
                        { t(language, "dashboard.trade.quantity_to_buy") }
                    }
                    input {
                        class: "dex-trade-input",
                        r#type: "number",
                        placeholder: "0.001",
                        value: "{buy_amount.read()}",
                        oninput: move |evt| buy_amount.set(evt.value()),
                    }
                    div { style: "margin-bottom: 0.5rem;",
                        if let Some(bot) = selected_bot.as_ref() {
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.76rem; margin-bottom: 0.4rem;",
                                "{t(language, \"dashboard.trade.bot_label\")} {bot.name} · {bot.symbol}"
                            }
                        }
                        if let Some(price) = market_data.read().price {
                            div { style: "color: #00b2fc; font-size: 0.8rem; font-family: 'IBM Plex Mono', monospace;",
                                "{t(language, \"dashboard.trade.market_price\")} ${price:.4}"
                            }
                        }
                    }
                    button { r#type: "button", class: "dex-trade-btn buy", disabled: *buy_busy.read(), onclick: execute_buy,
                        if *buy_busy.read() {
                            span { class: "dex-bot-spinner" }
                            { t(language, "dashboard.trade.placing") }
                        } else {
                            { t(language, "dashboard.trade.place_buy_order") }
                        }
                    }
                    if let Some(status) = buy_status.read().clone() {
                        div { class: "dex-trade-status", "{status}" }
                    }
                }
                div { class: "dex-trade-card sell",
                    div { class: "dex-trade-title sell", { t(language, "dashboard.trade.sell") } }
                    div { style: "margin-bottom: 0.5rem; color: rgba(148,163,184,0.6); font-size: 0.8rem;",
                        { t(language, "dashboard.trade.quantity_to_sell") }
                    }
                    input {
                        class: "dex-trade-input",
                        r#type: "number",
                        placeholder: "0.001",
                        value: "{sell_amount.read()}",
                        oninput: move |evt| sell_amount.set(evt.value()),
                    }
                    div { style: "margin-bottom: 0.5rem;",
                        if let Some(bot) = selected_bot.as_ref() {
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.76rem; margin-bottom: 0.4rem;",
                                "{t(language, \"dashboard.trade.bot_label\")} {bot.name} · {bot.symbol}"
                            }
                        }
                        if let Some(price) = market_data.read().price {
                            div { style: "color: #ff7070; font-size: 0.8rem; font-family: 'IBM Plex Mono', monospace;",
                                "{t(language, \"dashboard.trade.market_price\")} ${price:.4}"
                            }
                        }
                    }
                    button { r#type: "button", class: "dex-trade-btn sell", disabled: *sell_busy.read(), onclick: execute_sell,
                        if *sell_busy.read() {
                            span { class: "dex-bot-spinner" }
                            { t(language, "dashboard.trade.placing") }
                        } else {
                            { t(language, "dashboard.trade.place_sell_order") }
                        }
                    }
                    if let Some(status) = sell_status.read().clone() {
                        div { class: "dex-trade-status", "{status}" }
                    }
                }
            }
        }
    };

    let allowance_panel = if *show_allowance.read() {
        rsx! {
            div { class: "dex-indicator-panel",
                div { class: "dex-section-title", { t(language, "dashboard.allowance.title") } }
                p { style: "color: rgba(148,163,184,0.7); margin: 0 0 0.75rem; font-size: 0.88rem;",
                    { t(language, "dashboard.allowance.body") }
                }
                AllowanceApprovalCard { lang: language, referrer: None }
            }
        }
    } else {
        rsx! {}
    };

    let create_bot_modal = if *show_create_bot.read() {
        rsx! {
            div { class: "dex-upsell-overlay",
                onclick: close_create,
                div { class: "dex-upsell-modal",
                    onclick: move |evt| evt.stop_propagation(),
                    button { class: "dex-close-btn", r#type: "button", onclick: close_create, { t(language, "common.close") } }
                    h3 { class: "dex-upsell-title", { t(language, "dashboard.modal.create_trading_bot") } }
                    p { style: "color: rgba(148,163,184,0.7); margin: 0 0 1rem; font-size: 0.9rem;",
                        { t(language, "dashboard.modal.create_trading_bot_help") }
                    }
                    RiskDisclosureBanner { lang: language, compact: true }
                    BotForm {
                        on_created: on_created,
                        on_research: bot_form_research.clone(),
                        // From inside the modal, "Register API keys" closes the modal
                        // and routes the user to the Brokers workspace tab with the
                        // chosen broker pre-selected so they only have to paste keys.
                        on_register_credential: {
                            let mut active_workspace = active_workspace;
                            let mut show_create_bot = show_create_bot;
                            let mut credential_broker = credential_broker;
                            move |broker_slug: String| {
                                if !broker_slug.trim().is_empty() {
                                    credential_broker.set(broker_slug);
                                }
                                show_create_bot.set(false);
                                active_workspace.set("brokers".to_string());
                            }
                        },
                        credentials: credential_options.clone(),
                        brokers: displayed_broker_options.clone(),
                    }
                }
            }
        }
    } else {
        rsx! {}
    };

    let publish_marketplace_modal = if publish_bot_target.read().is_some() {
        let config_ready = publish_bot_config.read().is_some();
        let busy = *publish_bot_busy.read();
        let close_publish = {
            let mut publish_bot_target = publish_bot_target;
            move |_: MouseEvent| publish_bot_target.set(None)
        };
        rsx! {
            div { class: "dex-upsell-overlay",
                onclick: close_publish,
                div { class: "dex-upsell-modal",
                    onclick: move |evt| evt.stop_propagation(),
                    button { class: "dex-close-btn", r#type: "button", onclick: close_publish, { t(language, "common.close") } }
                    h3 { class: "dex-upsell-title", { t(language, "dashboard.publish.modal_title") } }
                    p { style: "color: rgba(148,163,184,0.7); margin: 0 0 1rem; font-size: 0.9rem;",
                        { t(language, "dashboard.publish.modal_help") }
                    }
                    label { style: "display:block; color: rgba(148,163,184,0.85); font-size: 0.8rem; margin-bottom: 0.25rem;", { t(language, "dashboard.publish.field_title") } }
                    input {
                        style: "width: 100%; margin-bottom: 0.75rem; padding: 0.55rem 0.7rem; border-radius: 8px; border: 1px solid rgba(148,163,184,0.25); background: rgba(15,23,42,0.6); color: #e2e8f0;",
                        r#type: "text",
                        value: "{publish_bot_title}",
                        oninput: move |e| publish_bot_title.set(e.value()),
                    }
                    label { style: "display:block; color: rgba(148,163,184,0.85); font-size: 0.8rem; margin-bottom: 0.25rem;", { t(language, "dashboard.publish.field_desc") } }
                    textarea {
                        style: "width: 100%; margin-bottom: 0.75rem; padding: 0.55rem 0.7rem; border-radius: 8px; border: 1px solid rgba(148,163,184,0.25); background: rgba(15,23,42,0.6); color: #e2e8f0;",
                        rows: "3",
                        value: "{publish_bot_desc}",
                        oninput: move |e| publish_bot_desc.set(e.value()),
                    }
                    div { style: "display:grid; grid-template-columns: 1fr 1fr; gap: 0.75rem; margin-bottom: 0.9rem;",
                        select {
                            style: "padding: 0.55rem 0.7rem; border-radius: 8px; border: 1px solid rgba(148,163,184,0.25); background: rgba(15,23,42,0.6); color: #e2e8f0;",
                            value: "{publish_bot_type}",
                            onchange: move |e| publish_bot_type.set(e.value()),
                            option { value: "grid", "Grid" }
                            option { value: "dca", "DCA" }
                            option { value: "scalping", "Scalping" }
                            option { value: "swing", "Swing" }
                            option { value: "momentum", "Momentum" }
                            option { value: "mean_reversion", "Mean Reversion" }
                            option { value: "breakout", "Breakout" }
                            option { value: "arbitrage", "Arbitrage" }
                        }
                        select {
                            style: "padding: 0.55rem 0.7rem; border-radius: 8px; border: 1px solid rgba(148,163,184,0.25); background: rgba(15,23,42,0.6); color: #e2e8f0;",
                            value: "{publish_bot_risk}",
                            onchange: move |e| publish_bot_risk.set(e.value()),
                            option { value: "low", "Low risk" }
                            option { value: "medium", "Medium risk" }
                            option { value: "high", "High risk" }
                            option { value: "extreme", "Extreme" }
                        }
                    }
                    p { style: "color: rgba(148,163,184,0.6); margin: 0 0 1rem; font-size: 0.8rem;",
                        { t(language, "dashboard.publish.free_note") }
                    }
                    div { style: "display:flex; gap: 0.6rem; justify-content: flex-end;",
                        button {
                            class: "dex-cta dex-cta--ghost",
                            r#type: "button",
                            onclick: close_publish,
                            { t(language, "common.close") }
                        }
                        button {
                            class: "dex-cta dex-cta--primary",
                            r#type: "button",
                            disabled: busy || !config_ready,
                            onclick: submit_publish_to_marketplace,
                            { if !config_ready {
                                t(language, "dashboard.publish.loading_config")
                            } else if busy {
                                t(language, "dashboard.publish.publishing")
                            } else {
                                t(language, "dashboard.bot.publish_marketplace")
                            } }
                        }
                    }
                }
            }
        }
    } else {
        rsx! {}
    };

    #[cfg(target_arch = "wasm32")]
    {
        // Show the "Session checking…" placeholder only when we have nothing
        // else to render. If bootstrap_user_hint() seeded a username, the
        // shell renders immediately and the canonical fetch refreshes
        // bots/brokers/etc. in place — no flash.
        if !*auth_checked.read() && username.read().trim().is_empty() {
            return rsx! {
                div { class: "dashboard-page",
                    // The `main` landmark is owned by AppShell (app.rs), which renders it once
                    // around the router Outlet and uses it as the skip-link target. A second
                    // `main` here would nest the element (invalid HTML) and give the document
                    // two `main` landmarks. This keeps the layout, drops the duplicate role.
                    div { class: "main-content", style: "min-height: 100vh; padding-top: 7rem; display: grid; place-items: center;",
                        div { class: "container", style: "text-align: center;",
                            div { style: "color: var(--text-light); font-weight: 700; font-size: 1.1rem;", { t(language, "dashboard.session.checking") } }
                            div { style: "color: var(--text-muted); margin-top: 0.5rem;", { t(language, "dashboard.session.requires_login") } }
                        }
                    }
                }
            };
        }

        if *auth_checked.read() && username.read().trim().is_empty() {
            return rsx! {
                div { class: "dashboard-page",
                    // The `main` landmark is owned by AppShell (app.rs), which renders it once
                    // around the router Outlet and uses it as the skip-link target. A second
                    // `main` here would nest the element (invalid HTML) and give the document
                    // two `main` landmarks. This keeps the layout, drops the duplicate role.
                    div { class: "main-content", style: "min-height: 100vh; padding-top: 7rem; display: grid; place-items: center;",
                        div { class: "container", style: "text-align: center;",
                            div { style: "color: var(--text-light); font-weight: 700; font-size: 1.1rem;", { t(language, "dashboard.redirecting") } }
                            div { style: "color: var(--text-muted); margin-top: 0.5rem;", { t(language, "dashboard.redirecting_helper") } }
                        }
                    }
                }
            };
        }
    }

    rsx! {
        div { class: "dashboard-page",
            div { class: "dex-shell", style: "padding-top: 5rem;",
                style { {DASHBOARD_CSS} }

                {
                    let stats_snapshot = stats.read().clone();
                    let user_name = username.read().clone();
                    let signed_in = !user_name.is_empty();
                    let tier_label = tier_name(language, *user_tier.read());
                    let is_admin = *is_admin_user.read();
                    let active_bots = stats_snapshot.active_bots;
                    // Realized P&L for the selected window (Today / 7D / 30D / All)
                    // from the account-wide activity summary, replacing the old
                    // lifetime-only figure.
                    let activity_snapshot = activity.read().clone();
                    let period = *pnl_period.read();
                    let period_stats = activity_snapshot.for_period(period).clone();
                    let pnl = period_stats.pnl;
                    let period_trades = period_stats.trades;
                    // Real 30-day series behind the stat-card sparklines. Cards
                    // with no honest history (bot counts, open positions) get no
                    // sparkline rather than a fabricated one.
                    let cum_series = activity_snapshot.cum_series();
                    let trades_series = activity_snapshot.trades_series();
                    let cum_rising = cum_series
                        .last()
                        .zip(cum_series.first())
                        .map(|(last, first)| last >= first)
                        .unwrap_or(true);
                    let pnl_class = if pnl > 0.0 {
                        "dex-kpi-value is-positive"
                    } else if pnl < 0.0 {
                        "dex-kpi-value is-negative"
                    } else {
                        "dex-kpi-value"
                    };
                    let pnl_str = if pnl >= 0.0 {
                        format!("+${:.2}", pnl)
                    } else {
                        format!("-${:.2}", pnl.abs())
                    };
                    // Trend pill styling for the KPI strip (derived from the
                    // metrics we actually have — direction only, not a % delta).
                    let (pnl_trend_class, pnl_trend_icon) = if pnl > 0.0 {
                        ("dex-kpi-trend up", "fas fa-arrow-trend-up")
                    } else if pnl < 0.0 {
                        ("dex-kpi-trend down", "fas fa-arrow-trend-down")
                    } else {
                        ("dex-kpi-trend", "fas fa-minus")
                    };
                    // Open positions & exposure card.
                    let open_positions = activity_snapshot.open_positions;
                    let exposure_str = format!("${:.2}", activity_snapshot.exposure_usd);
                    let (pos_trend_class, pos_trend_icon) = if open_positions > 0 {
                        ("dex-kpi-trend up", "fas fa-layer-group")
                    } else {
                        ("dex-kpi-trend", "fas fa-minus")
                    };
                    let mut set_period = pnl_period.clone();
                    let (bots_trend_class, bots_trend_icon) = if active_bots > 0 {
                        ("dex-kpi-trend up", "fas fa-arrow-trend-up")
                    } else {
                        ("dex-kpi-trend", "fas fa-minus")
                    };
                    // Win rate follows the same window as the rest of the strip.
                    // With no closed trades in the window the rate is undefined,
                    // so show "--" rather than a 0.0% that reads as "you lost
                    // every trade".
                    let win_has_data = period_stats.trades > 0;
                    let win_rate_val = period_stats.win_rate;
                    let win_rate_str = if win_has_data {
                        format!("{win_rate_val:.1}%")
                    } else {
                        "--".to_string()
                    };
                    let (win_trend_class, win_trend_icon) = if !win_has_data {
                        ("dex-kpi-trend", "fas fa-minus")
                    } else if win_rate_val >= 50.0 {
                        ("dex-kpi-trend up", "fas fa-arrow-trend-up")
                    } else {
                        ("dex-kpi-trend down", "fas fa-arrow-trend-down")
                    };
                    let win_trend_text = if !win_has_data {
                        t(language, "dashboard.cockpit.no_closed")
                    } else if win_rate_val >= 50.0 {
                        t(language, "dashboard.cockpit.edge")
                    } else {
                        t(language, "dashboard.cockpit.below_median")
                    };
                    let live_class = if signed_in && active_bots > 0 {
                        "dex-cockpit-live"
                    } else {
                        "dex-cockpit-live is-idle"
                    };
                    let live_label = if signed_in && active_bots > 0 {
                        t(language, "dashboard.cockpit.live")
                    } else {
                        t(language, "dashboard.cockpit.idle")
                    };
                    let earnings_href = format!("/{}/affiliate/earnings", language.as_path());
                    let affiliate_href = format!("/{}/affiliate", language.as_path());
                    let mut open_create = show_create_bot.clone();
                    let mut go_brokers = active_workspace.clone();
                    rsx! {
                        div { class: "dex-cockpit",
                            div { class: "dex-cockpit-row",
                                div { class: "dex-cockpit-greeting",
                                    if signed_in {
                                        span { class: "dex-cockpit-hello", "{t(language, \"dashboard.cockpit.hi\")} {user_name}" }
                                        span { class: "dex-cockpit-divider" }
                                        span {
                                            class: if is_admin { "dex-cockpit-tier is-admin" } else { "dex-cockpit-tier" },
                                            if is_admin { "{t(language, \"dashboard.cockpit.admin\")} · " } "{tier_label}"
                                        }
                                        span { class: "dex-cockpit-divider" }
                                        span { class: "{live_class}", "{live_label}" }
                                    } else {
                                        span { class: "dex-cockpit-hello", { t(language, "dashboard.cockpit.welcome") } }
                                        span { class: "dex-cockpit-divider" }
                                        span { class: "dex-cockpit-live is-idle", { t(language, "dashboard.cockpit.signed_out") } }
                                    }
                                    span { class: "dex-cockpit-divider" }
                                    crate::components::sentiment_panel::SentimentChip {
                                        on_open: {
                                            let mut data_tab = data_tab;
                                            let mut active_workspace = active_workspace;
                                            move |_| {
                                                data_tab.set("sentiment".to_string());
                                                active_workspace.set("data".to_string());
                                                scroll_to_workspace();
                                            }
                                        },
                                    }
                                }
                                div { class: "dex-cockpit-actions",
                                    if signed_in {
                                        NotificationBell { lang: language }
                                        button {
                                            r#type: "button",
                                            class: "dex-cta",
                                            onclick: move |_| go_brokers.set("brokers".to_string()),
                                            i { class: "fas fa-link" }
                                            { t(language, "dashboard.workspace.brokers") }
                                        }
                                        a {
                                            class: "dex-cta",
                                            href: "{affiliate_href}",
                                            i { class: "fas fa-share-alt" }
                                            { t(language, "dashboard.cockpit.refer") }
                                        }
                                        a {
                                            class: "dex-cta dex-cta--ghost",
                                            href: "{earnings_href}",
                                            i { class: "fas fa-coins" }
                                            { t(language, "dashboard.cockpit.earnings") }
                                        }
                                        button {
                                            r#type: "button",
                                            class: "dex-cta dex-cta--ghost",
                                            onclick: logout,
                                            i { class: "fas fa-sign-out-alt" }
                                            { t(language, "nav.logout") }
                                        }
                                    }
                                }
                            }

                            if !*stats_loaded.read() {
                                div { class: "dex-cockpit-kpis",
                                    for _ in 0..5 {
                                        div { class: "dex-kpi dex-kpi--loading",
                                            span { class: "dex-kpi-skel dex-kpi-skel--label" }
                                            span { class: "dex-kpi-skel dex-kpi-skel--value" }
                                            span { class: "dex-kpi-skel dex-kpi-skel--trend" }
                                        }
                                    }
                                }
                            } else {
                            // Period filter for the whole strip. It governs the
                            // realized-P&L card, the trades card and the
                            // breakdown panel beside the chart, so it lives in a
                            // toolbar above the cards rather than inside one of
                            // them (where four buttons + a label would overflow
                            // a ~200px card at six columns).
                            div { class: "dex-cockpit-toolbar",
                                div { class: "dex-kpi-period", role: "tablist",
                                    for p in PnlPeriod::ALL {
                                        {
                                            let mut sp = set_period.clone();
                                            rsx! {
                                                button {
                                                    r#type: "button",
                                                    role: "tab",
                                                    "aria-selected": period == p,
                                                    class: if period == p { "dex-period-btn active" } else { "dex-period-btn" },
                                                    onclick: move |_| sp.set(p),
                                                    { t(language, p.label_key()) }
                                                }
                                            }
                                        }
                                    }
                                }
                                span { class: "dex-toolbar-note", { t(language, "dashboard.cockpit.period_scope") } }
                            }

                            div { class: "dex-cockpit-kpis",
                                div { class: "dex-kpi",
                                    span { class: "dex-kpi-label", { t(language, "dashboard.cockpit.bots_active") } }
                                    span { class: "dex-kpi-value", "{active_bots}/{stats_snapshot.total_bots}" }
                                    span { class: "{bots_trend_class}",
                                        i { class: "{bots_trend_icon}" }
                                        { if active_bots > 0 { t(language, "dashboard.cockpit.running") } else { t(language, "dashboard.cockpit.all_idle") } }
                                    }
                                }
                                div { class: "dex-kpi",
                                    span { class: "dex-kpi-label", { t(language, "dashboard.cockpit.realized_pnl") } }
                                    span { class: "{pnl_class}", "{pnl_str}" }
                                    span { class: "{pnl_trend_class}",
                                        i { class: "{pnl_trend_icon}" }
                                        { format!("{} · {}", t(language, period.meta_key()), period_trades) }
                                    }
                                    { stat_sparkline(&cum_series, cum_rising, "Cumulative realized P&L, last 30 days") }
                                }
                                div { class: "dex-kpi",
                                    span { class: "dex-kpi-label", { t(language, "dashboard.cockpit.trades") } }
                                    span { class: "dex-kpi-value", "{period_trades}" }
                                    span { class: "dex-kpi-trend",
                                        i { class: "fas fa-right-left" }
                                        { t(language, period.meta_key()) }
                                    }
                                    { stat_sparkline(&trades_series, true, "Trades per day, last 30 days") }
                                }
                                div { class: "dex-kpi",
                                    span { class: "dex-kpi-label", { t(language, "dashboard.cockpit.open_positions") } }
                                    span { class: "dex-kpi-value", "{open_positions}" }
                                    span { class: "{pos_trend_class}",
                                        i { class: "{pos_trend_icon}" }
                                        {
                                            if open_positions > 0 {
                                                format!("{} {}", t(language, "dashboard.cockpit.exposure"), exposure_str)
                                            } else {
                                                t(language, "dashboard.cockpit.flat").to_string()
                                            }
                                        }
                                    }
                                }
                                div { class: "dex-kpi",
                                    span { class: "dex-kpi-label", { t(language, "dashboard.stat.win_rate") } }
                                    span { class: "dex-kpi-value", "{win_rate_str}" }
                                    span { class: "{win_trend_class}",
                                        i { class: "{win_trend_icon}" }
                                        "{win_trend_text}"
                                    }
                                }
                                div { class: "dex-kpi",
                                    span { class: "dex-kpi-label", { t(language, "dashboard.stat.total_bots") } }
                                    span { class: "dex-kpi-value", "{stats_snapshot.total_bots}" }
                                    span { class: "dex-kpi-trend",
                                        i { class: "fas fa-layer-group" }
                                        { t(language, "dashboard.cockpit.configured") }
                                    }
                                }
                            }
                            }
                        }
                    }
                }

                // The site banner highlights one immediate update; this compact card keeps the
                // latest few announcements reachable from the signed-in dashboard. It renders
                // nothing when there is no news.
                // `signed_in` is scoped to the cockpit block above; same derivation.
                { whats_new_slot(language, !username.read().is_empty()) }

                // Fleet against holding its pairs: the compact bot terminal
                // (summary, return + safety columns, monthly heatmap). Rows
                // open the full terminal on the analytics page.
                if !username.read().is_empty() && !bots.read().is_empty() {
                    div { style: "margin: 0 0 1.25rem;",
                        crate::components::terminal::bot::BotTerminal {
                            lang: language,
                            variant: crate::components::terminal::bot::Variant::Compact,
                        }
                    }
                }
                // Best arbitrage opportunities right now (renders nothing when
                // the arbitrage module is locked or unreachable).
                if crate::app::ARBITRAGE_UI_ENABLED && !username.read().is_empty() {
                    div { style: "margin: 0 0 1.25rem;",
                        crate::components::terminal::arb::ArbTerminal {
                            lang: language,
                            variant: crate::components::terminal::bot::Variant::Compact,
                        }
                    }
                }

                if let Some(msg) = create_notice.read().clone() {
                    div { class: "dex-alert", "{msg}" }
                }

                div { class: "dex-layout",
                    {bot_sidebar}

                    div { class: "dex-main-panel",
                        {bot_header}

                        div { class: "dex-tab-nav",
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "chart" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("chart".to_string()),
                                { t(language, "dashboard.tab.chart") }
                            }
                            button {
                                r#type: "button",
                                class: if matches!(bot_tab_key.as_str(), "analytics" | "data" | "history") { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("analytics".to_string()),
                                { t(language, "dashboard.tab.results") }
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "indicators" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("indicators".to_string()),
                                { t(language, "dashboard.tab.indicators") }
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "research" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("research".to_string()),
                                { t(language, "dashboard.tab.research") }
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "ml" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("ml".to_string()),
                                "ML"
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "trade" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("trade".to_string()),
                                { t(language, "dashboard.tab.trade") }
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "config" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("config".to_string()),
                                "Config"
                            }
                        }

                        {active_bots_selector}
                        {bot_tab_panel}
                        // Trading Presets panel temporarily hidden (route + code retained).
                        // {_copy_trading_panel}
                        {allowance_panel}
                    }
                }

                div { class: "dex-workspace", id: "dex-workspace",
                    div { class: "dex-section-title", { t(language, "dashboard.workspace.title") } }
                    // Two levels instead of one strip of ten: four groups named for
                    // what the user is doing, then that group's tabs. The workspace
                    // keys (and so every deep link and panel) are unchanged; only
                    // where a tab is listed moved. Hidden workspaces (Strategies,
                    // Options) keep their panel code and have no tab.
                    {
                        // (workspace key, label, icon).
                        let mut manage: Vec<(&'static str, String, &'static str)> =
                            vec![("operations", t(language, "dashboard.workspace.operations").to_string(), "fa-shield-alt")];
                        if *is_admin_user.read() {
                            manage.push(("admin", t(language, "dashboard.workspace.admin").to_string(), "fa-user-shield"));
                        }
                        let groups: Vec<(&'static str, &'static str, &'static str, Vec<(&'static str, String, &'static str)>)> = vec![
                            ("trade", "dashboard.group.trade", "fa-robot", vec![
                                ("build", t(language, "dashboard.workspace.builder").to_string(), "fa-cog"),
                                ("automation", t(language, "dashboard.workspace.automation").to_string(), "fa-robot"),
                                ("arbitrage", t(language, "nav.arbitrage").to_string(), "fa-sliders-h"),
                                ("marketplace", t(language, "dashboard.workspace.marketplace").to_string(), "fa-th"),
                            ]),
                            ("markets", "dashboard.group.markets", "fa-chart-line", vec![
                                ("markets", "Markets".to_string(), "fa-chart-line"),
                                ("scanners", t(language, "arbitrage.tab.scanners").to_string(), "fa-sliders-h"),
                                ("data", "Data".to_string(), "fa-database"),
                                ("latency", t(language, "arbitrage.tab.latency").to_string(), "fa-bolt"),
                            ]),
                            ("account", "dashboard.group.account", "fa-briefcase", vec![
                                ("portfolio", t(language, "nav.portfolio").to_string(), "fa-pie-chart"),
                                ("brokers", t(language, "dashboard.workspace.brokers").to_string(), "fa-key"),
                                ("blockchain", "Blockchain".to_string(), "fa-cube"),
                            ]),
                            ("manage", "dashboard.group.manage", "fa-shield-alt", manage),
                        ];
                        let active_group = workspace_group(workspace_key.as_ref());
                        let group_tabs = groups
                            .iter()
                            .find(|(key, ..)| *key == active_group)
                            .map(|(_, _, _, tabs)| tabs.clone())
                            .unwrap_or_default();
                        rsx! {
                            div { class: "dex-workspace-tabs", role: "tablist", "aria-label": t(language, "dashboard.workspace.title"),
                                for (key, label, icon, tabs) in groups.iter() {
                                    button {
                                        key: "{key}",
                                        r#type: "button",
                                        role: "tab",
                                        "aria-selected": active_group == *key,
                                        class: if active_group == *key { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                        style: "font-weight: 700;",
                                        onclick: {
                                            let group = *key;
                                            // Entering a group lands on its first tab; clicking the
                                            // group you are already in changes nothing.
                                            let first = tabs.first().map(|(k, ..)| *k).unwrap_or("build");
                                            move |_| {
                                                if workspace_group(active_workspace.peek().as_str()) != group {
                                                    active_workspace.set(first.to_string());
                                                }
                                            }
                                        },
                                        i { class: "fas {icon}", style: "margin-right: 0.45rem; opacity: 0.85;", "aria-hidden": "true" }
                                        { t(language, label) }
                                    }
                                }
                            }
                            div {
                                class: "dex-workspace-tabs",
                                role: "tablist",
                                "aria-label": t(language, groups.iter().find(|(key, ..)| *key == active_group).map(|(_, label, ..)| *label).unwrap_or("dashboard.workspace.title")),
                                style: "margin-top: 0.5rem; padding-top: 0.55rem; border-top: 1px solid rgba(148,163,184,0.12);",
                                for (key, label, icon) in group_tabs.into_iter() {
                                    button {
                                        key: "{key}",
                                        r#type: "button",
                                        role: "tab",
                                        "aria-selected": workspace_key == key,
                                        class: if workspace_key == key { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                        style: "font-size: 0.84rem;",
                                        onclick: move |_| active_workspace.set(key.to_string()),
                                        i { class: "fas {icon}", style: "margin-right: 0.45rem; opacity: 0.85;", "aria-hidden": "true" }
                                        "{label}"
                                    }
                                }
                            }
                        }
                    }

                    {workspace_panel}
                }

                {create_bot_modal}
                {publish_marketplace_modal}
            }
        }
    }
}

/// Which of the dashboard's four tab groups a workspace belongs to. Workspaces
/// with no tab of their own (Strategies, Options) and unknown keys sit under
/// "trade", where the bot builder is.
fn workspace_group(workspace: &str) -> &'static str {
    match workspace {
        "markets" | "data" | "scanners" | "latency" => "markets",
        "portfolio" | "brokers" | "blockchain" => "account",
        "operations" | "admin" => "manage",
        _ => "trade",
    }
}

// ----- Featured-leaders API client + helpers -------------------------------
// Fetches GET /api/marketplace/featured-leaders, served by the Frontend
// backend with a Valkey cache, populated by the bot's recompute worker.

#[derive(Clone, Debug, serde::Deserialize)]
struct FeaturedLeadersResponse {
    pub snapshot_computed_at: Option<String>,
    pub leaders: Vec<FeaturedLeaderEntry>,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct FeaturedLeaderEntry {
    pub id: String,
    pub name: String,
    pub symbol_label: String,
    pub style: String,
    pub risk_tier: String,
    pub status: String,
    pub error_message: Option<String>,
    pub metrics: Option<FeaturedLeaderMetrics>,
    /// Monte Carlo projection summary, if the bot worker ran MC for
    /// this strategy. Independent of `metrics` — a "Coming soon" row can
    /// still have MC populated if MC was run on a parameter sweep.
    #[serde(default)]
    pub monte_carlo: Option<FeaturedLeaderMonteCarlo>,
    #[allow(dead_code)]
    pub computed_at: Option<String>,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct FeaturedLeaderMetrics {
    pub monthly_return_pct: f64,
    pub max_drawdown_pct: f64,
    pub win_rate_pct: f64,
    pub sharpe_ratio: Option<f64>,
    #[allow(dead_code)]
    pub total_trades: i32,
    #[allow(dead_code)]
    pub backtest_window_start: Option<String>,
    #[allow(dead_code)]
    pub backtest_window_end: Option<String>,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct FeaturedLeaderMonteCarlo {
    #[allow(dead_code)]
    pub iterations: i32,
    pub expected_monthly_return_pct: f64,
    pub max_drawdown_pct: f64,
    pub win_rate_pct: f64,
    #[allow(dead_code)]
    pub sharpe_ratio: Option<f64>,
    pub final_balance_p05: f64,
    pub final_balance_p50: f64,
    pub final_balance_p95: f64,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_featured_leaders() -> Result<FeaturedLeadersResponse, String> {
    grpc_json("GET", "/api/marketplace/featured-leaders", None).await
}

#[derive(Clone, Debug, PartialEq)]
enum FeaturedLeadersLoadStatus {
    Loading,
    Loaded,
    Error(String),
}

/// Real-data leader pulled from `/api/public/copy-trading/sources` —
/// the curated, validated copy-trading bots that have meaningful
/// backtest returns. Replaces the worker-computed featured_leaders
/// (which were producing -2% to +1% noise) as the dashboard's
/// "featured strategies" showcase.
#[derive(Clone, Debug, Default, serde::Deserialize, PartialEq)]
struct PublicLeader {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    broker: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    simulation_mode: bool,
    #[serde(default)]
    total_trades: i32,
    // win_rate and profit come back as JSON strings from the backend's
    // rust_decimal serializer ("0", "62.5"), not numbers — accept either
    // so we don't fail the whole response with "invalid type: string '0',
    // expected f64".
    #[serde(default, deserialize_with = "deserialize_decimal_to_f64")]
    win_rate: f64,
    #[serde(default, deserialize_with = "deserialize_decimal_to_f64")]
    profit: f64,
    // Validated backtest (2y · 1h).
    #[serde(default)]
    backtest_return_pct: f64,
    #[serde(default)]
    backtest_max_drawdown_pct: f64,
    #[serde(default)]
    backtest_sharpe: f64,
    #[serde(default)]
    backtest_win_rate_pct: f64,
    #[serde(default)]
    backtest_trade_events: i32,
    // Monte Carlo projection.
    #[serde(default)]
    mc_iterations: i32,
    #[serde(default)]
    mc_horizon_steps: i32,
    #[serde(default)]
    mc_profit_probability: f64,
    #[serde(default)]
    mc_p05: f64,
    #[serde(default)]
    mc_median_ending: f64,
    #[serde(default)]
    mc_avg_ending: f64,
    #[serde(default)]
    mc_p95: f64,
    #[serde(default)]
    mc_max_drawdown_pct: f64,
    #[serde(default)]
    mc_worst: f64,
    #[serde(default)]
    mc_best: f64,
}

impl PublicLeader {
    /// "low" / "medium" / "high" — bucketed by backtest max drawdown so
    /// the colored badge in the card matches what the dashboard already
    /// uses for risk_color_for / risk_label_for.
    fn risk_tier(&self) -> &'static str {
        if self.backtest_max_drawdown_pct < 25.0 {
            "low"
        } else if self.backtest_max_drawdown_pct < 50.0 {
            "medium"
        } else {
            "high"
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_public_leaders() -> Result<Vec<PublicLeader>, String> {
    // Fetch raw bytes rather than going through grpc_json so that an empty
    // body — which the serving layer can hand back when zero public copy
    // strategies are published — degrades to an empty list instead of a
    // "expected value at line 1 column 1" JSON parse error. Whitespace-only
    // bodies are treated the same. A real `[]` still parses normally.
    let bytes = grpc_bytes("GET", "/api/public/trading-presets/sources").await?;
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(Vec::new());
    }
    match serde_json::from_slice::<Vec<PublicLeader>>(&bytes) {
        Ok(items) => Ok(items),
        Err(err) => {
            // A 2xx response that isn't a JSON array — e.g. the SPA HTML
            // fallback or an upstream error page when the request doesn't
            // reach the bot route — must NOT crash this non-critical section
            // with a raw parse error ("expected value at line 1 column 1").
            // The desired state here is simply "no strategies", so degrade to
            // the honest empty state and log the cause for diagnosis.
            #[cfg(target_arch = "wasm32")]
            {
                let preview = String::from_utf8_lossy(&bytes[..bytes.len().min(120)]);
                web_sys::console::warn_1(
                    &format!(
                        "fetch_public_leaders: non-JSON response ({} bytes) — showing empty state. err={err}; first bytes={preview:?}",
                        bytes.len()
                    )
                    .into(),
                );
            }
            Ok(Vec::new())
        }
    }
}

/// rust_decimal serializes via Display (string) by default; the backend
/// returns win_rate / profit as JSON strings rather than numbers.
/// Accept null, number, or string so the dashboard fetch doesn't fail
/// with "invalid type: string '0', expected f64". Mirrors the helper
/// already used by /copy-trading.
/// The "What's new" card links to Route::NewsRoute, which the mobile app doesn't have — the
/// dashboard itself builds for every target, so the card needs a per-target slot.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn whats_new_slot(language: Language, signed_in: bool) -> Element {
    if signed_in {
        rsx! { WhatsNewCard { lang: language } }
    } else {
        rsx!()
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn whats_new_slot(_language: Language, _signed_in: bool) -> Element {
    rsx!()
}

fn deserialize_decimal_to_f64<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Null => 0.0,
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::String(s) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    })
}

/// Geometric monthly return from a cumulative percentage return over an
/// assumed 24-month backtest window (the "2y · 1h" the backend reports).
fn monthly_return_from_total(total_pct: f64) -> f64 {
    if total_pct <= -100.0 {
        return -100.0;
    }
    ((1.0 + total_pct / 100.0).powf(1.0 / 24.0) - 1.0) * 100.0
}

/// 12 placeholder entries that mirror the registry's leaders by name and
/// risk tier, all marked `not_yet_implemented` so the dashboard renders
/// "Coming soon" for metrics. Used when the API returns an empty leaders
/// array (e.g. on first cold-start before the bot worker has written its
/// first snapshot) so users still see the full showcase grid instead of
/// an empty section.
fn fallback_leader_entries() -> Vec<FeaturedLeaderEntry> {
    fn entry(
        id: &str,
        name: &str,
        symbol_label: &str,
        style: &str,
        risk_tier: &str,
    ) -> FeaturedLeaderEntry {
        FeaturedLeaderEntry {
            id: id.to_string(),
            name: name.to_string(),
            symbol_label: symbol_label.to_string(),
            style: style.to_string(),
            risk_tier: risk_tier.to_string(),
            status: "not_yet_implemented".to_string(),
            error_message: None,
            metrics: None,
            monte_carlo: None,
            computed_at: None,
        }
    }
    vec![
        entry("btc_funding_arb", "BTC Funding Arbitrage", "BTCUSDT perp", "Delta-neutral funding capture", "low"),
        entry("btc_trend_follower", "BTC Trend Follower", "BTCUSDT spot", "1h EMA crossover with ATR stop", "medium"),
        entry("eth_multi_pair_swing", "ETH Multi-pair Swing", "ETH + majors", "Mid-term swing on ETH and top alts", "medium"),
        entry("sol_scalper", "SOL Scalper", "SOLUSDT", "5m breakout scalp with tight exits", "high"),
        entry("conservative_dca", "Conservative DCA", "BTC + ETH", "Weekly DCA with trend filter", "low"),
        entry("altcoin_momentum", "Altcoin Momentum", "Top 20 alts", "Weekly rotation into top performers", "high"),
        entry("btc_mean_reversion", "BTC Mean Reversion", "BTCUSDT", "RSI-2 mean reversion with size scaling", "medium"),
        entry("eth_grid", "ETH Grid Bot", "ETHUSDT", "Range-bound grid with adaptive bands", "low"),
        entry("perp_funding_hunter", "Perp Funding Hunter", "Multi-perp", "Cross-exchange funding spread arbitrage", "low"),
        entry("leverage_trend_pro", "Leverage Trend Pro", "BTC/ETH perp 3x", "3x leveraged trend with circuit breakers", "high"),
        entry("news_driven_swing", "News-Driven Swing", "BTC + sentiment", "Sentiment + price action swing trades", "medium"),
        entry("stablecoin_yield", "Stablecoin Yield", "USDC/USDT", "On-chain liquidity provision + funding", "low"),
    ]
}

fn risk_color_for(tier: &str) -> &'static str {
    match tier {
        "low" => "#a6e1ff",
        "medium" => "#fde68a",
        _ => "#fca5a5",
    }
}

fn risk_label_for(tier: &str) -> &'static str {
    match tier {
        "low" => "Low risk",
        "medium" => "Medium risk",
        _ => "High risk",
    }
}

fn format_monthly_return(pct: f64) -> String {
    if pct >= 0.0 {
        format!("+{pct:.1}% / mo")
    } else {
        format!("{pct:.1}% / mo")
    }
}

fn format_pct_one_decimal(pct: f64) -> String {
    format!("{pct:.1}%")
}

fn format_pct_no_decimal(pct: f64) -> String {
    format!("{pct:.0}%")
}

fn format_sharpe(s: Option<f64>) -> String {
    match s {
        Some(v) => format!("{v:.1}"),
        None => "—".to_string(),
    }
}

/// Reduce a trading pair to its base coin for human copy: "SOLUSDT" -> "SOL",
/// "BTCUSDT perp" -> "BTC". Falls back to a generic phrase when empty.
fn humanize_coin(symbol: &str) -> String {
    let token = symbol
        .split_whitespace()
        .next()
        .unwrap_or(symbol)
        .to_uppercase();
    for quote in ["USDT", "USDC", "BUSD", "TUSD", "USD", "PERP"] {
        if let Some(base) = token.strip_suffix(quote) {
            if base.len() >= 2 {
                return base.to_string();
            }
        }
    }
    if token.is_empty() {
        "this market".to_string()
    } else {
        token
    }
}

/// Turn a dense, jargon-heavy backend description ("Adaptive on SOLUSDT,
/// selected by out-of-sample walk-forward … 500k-trial GPU sweep …") into a
/// single plain-English sentence anyone can read. The hard numbers are shown
/// separately in the backtest panel, so the sentence only conveys *what the
/// bot does*. Returns the sentence plus an optional risk-preset pill tag.
fn humanize_strategy_summary(description: &str, symbol: &str) -> (String, Option<String>) {
    let lower = description.to_lowercase();
    let coin = humanize_coin(symbol);
    let sentence = if lower.contains("mean reversion") || lower.contains("mean-reversion") {
        format!("Automatically trades {coin}, buying dips and selling rebounds.")
    } else if lower.contains("trend follow") || lower.contains("trend-follow") {
        format!("Automatically trades {coin}, riding sustained price trends.")
    } else if lower.contains("adaptive") {
        format!("Automatically trades {coin}, adapting to changing market conditions.")
    } else {
        format!("Automatically trades {coin} with a tuned automated strategy.")
    };
    (sentence, extract_preset_tag(description))
}

/// Pull a short "… preset" qualifier out of the description so it can render as
/// a pill next to the plain sentence (e.g. "Best-DD preset", "lowest-edge
/// preset in the catalog"). Returns None when the description names no preset.
fn extract_preset_tag(description: &str) -> Option<String> {
    for raw in description.split(". ") {
        let clause = raw.trim().trim_end_matches('.').trim();
        if clause.to_lowercase().contains("preset") {
            // Prefer the part after an em-dash ("… 60% profit probability —
            // lowest-edge preset") so we drop the stat that precedes it.
            let candidate = clause.rsplit(" — ").next().unwrap_or(clause).trim();
            let chosen = if candidate.to_lowercase().contains("preset") {
                candidate
            } else {
                clause
            };
            return Some(chosen.to_string());
        }
    }
    None
}

// Hover-tooltip help text for the metric labels. English-only for now;
// the existing copy-trading section uses literal strings extensively too,
// so deferring i18n until we have translations to ship for these.
const TOOLTIP_RETURN: &str = "Average monthly return based on the backtest window — geometric annualization of total return.";
const TOOLTIP_DD: &str = "Max drawdown: the worst peak-to-trough loss the strategy showed during the backtest. Lower = smoother equity curve.";
const TOOLTIP_WIN: &str = "Percent of trades that closed profitable. High win rate ≠ profitable — mean-reversion strategies often win often but lose big when wrong.";
const TOOLTIP_SHARPE: &str = "Return per unit of risk (annualized). >1 decent, >2 strong, >3 exceptional. \"—\" means too few trades to compute.";
const TOOLTIP_RISK: &str = "Color-coded volatility bucket: green = low, yellow = medium, red = high.";
const TOOLTIP_MC: &str = "Monte Carlo projection: hundreds of simulated paths over the same window, calibrated from historical volatility. p05/p50/p95 = pessimistic / median / optimistic final-balance percentiles. Complements the single-path backtest above with a forward-looking distribution.";

#[allow(dead_code)]
struct FeaturedLeader {
    name: &'static str,
    symbol: &'static str,
    style: &'static str,
    return_str: &'static str,
    dd_str: &'static str,
    win_str: &'static str,
    sharpe_str: &'static str,
    risk_label: &'static str,
    risk_color: &'static str,
}

#[allow(dead_code)]
fn featured_copy_leaders() -> Vec<FeaturedLeader> {
    vec![
        FeaturedLeader {
            name: "BTC Funding Arbitrage",
            symbol: "BTCUSDT perp",
            style: "Delta-neutral funding capture",
            return_str: "+2.8% / mo",
            dd_str: "3.0%",
            win_str: "81%",
            sharpe_str: "2.6",
            risk_label: "Low risk",
            risk_color: "#a6e1ff",
        },
        FeaturedLeader {
            name: "BTC Trend Follower",
            symbol: "BTCUSDT spot",
            style: "1h EMA crossover with ATR stop",
            return_str: "+6.5% / mo",
            dd_str: "11%",
            win_str: "51%",
            sharpe_str: "1.7",
            risk_label: "Medium risk",
            risk_color: "#fde68a",
        },
        FeaturedLeader {
            name: "ETH Multi-pair Swing",
            symbol: "ETH + majors",
            style: "Mid-term swing on ETH and top alts",
            return_str: "+9.8% / mo",
            dd_str: "14%",
            win_str: "54%",
            sharpe_str: "1.5",
            risk_label: "Medium risk",
            risk_color: "#fde68a",
        },
        FeaturedLeader {
            name: "SOL Scalper",
            symbol: "SOLUSDT",
            style: "5m breakout scalp with tight exits",
            return_str: "+15.1% / mo",
            dd_str: "22%",
            win_str: "47%",
            sharpe_str: "1.2",
            risk_label: "High risk",
            risk_color: "#fca5a5",
        },
        FeaturedLeader {
            name: "Conservative DCA",
            symbol: "BTC + ETH",
            style: "Weekly DCA with trend filter",
            return_str: "+3.4% / mo",
            dd_str: "5.0%",
            win_str: "68%",
            sharpe_str: "2.1",
            risk_label: "Low risk",
            risk_color: "#a6e1ff",
        },
        FeaturedLeader {
            name: "Altcoin Momentum",
            symbol: "Top 20 alts",
            style: "Weekly rotation into top performers",
            return_str: "+12.4% / mo",
            dd_str: "18%",
            win_str: "49%",
            sharpe_str: "1.4",
            risk_label: "High risk",
            risk_color: "#fca5a5",
        },
        FeaturedLeader {
            name: "BTC Mean Reversion",
            symbol: "BTCUSDT",
            style: "RSI-2 mean reversion with size scaling",
            return_str: "+5.2% / mo",
            dd_str: "8.0%",
            win_str: "73%",
            sharpe_str: "1.9",
            risk_label: "Medium risk",
            risk_color: "#fde68a",
        },
        FeaturedLeader {
            name: "ETH Grid Bot",
            symbol: "ETHUSDT",
            style: "Range-bound grid with adaptive bands",
            return_str: "+4.1% / mo",
            dd_str: "6.5%",
            win_str: "78%",
            sharpe_str: "2.0",
            risk_label: "Low risk",
            risk_color: "#a6e1ff",
        },
        FeaturedLeader {
            name: "Perp Funding Hunter",
            symbol: "Multi-perp",
            style: "Cross-exchange funding spread arbitrage",
            return_str: "+3.7% / mo",
            dd_str: "2.5%",
            win_str: "84%",
            sharpe_str: "2.8",
            risk_label: "Low risk",
            risk_color: "#a6e1ff",
        },
        FeaturedLeader {
            name: "Leverage Trend Pro",
            symbol: "BTC/ETH perp 3x",
            style: "3x leveraged trend with circuit breakers",
            return_str: "+18.5% / mo",
            dd_str: "28%",
            win_str: "52%",
            sharpe_str: "1.3",
            risk_label: "High risk",
            risk_color: "#fca5a5",
        },
        FeaturedLeader {
            name: "News-Driven Swing",
            symbol: "BTC + sentiment",
            style: "Sentiment + price action swing trades",
            return_str: "+7.2% / mo",
            dd_str: "12%",
            win_str: "55%",
            sharpe_str: "1.6",
            risk_label: "Medium risk",
            risk_color: "#fde68a",
        },
        FeaturedLeader {
            name: "Stablecoin Yield",
            symbol: "USDC/USDT",
            style: "On-chain liquidity provision + funding",
            return_str: "+1.6% / mo",
            dd_str: "0.8%",
            win_str: "92%",
            sharpe_str: "3.4",
            risk_label: "Low risk",
            risk_color: "#a6e1ff",
        },
    ]
}

fn default_selected_bot_id(bots: &[Bot]) -> Option<String> {
    preferred_dashboard_bot(bots, true)
        .or_else(|| preferred_dashboard_bot(bots, false))
        .map(|bot| bot.id.clone())
}

fn preferred_dashboard_bot(bots: &[Bot], active_only: bool) -> Option<&Bot> {
    bots.iter()
        .filter(|bot| !active_only || bot.is_active)
        .max_by_key(|bot| dashboard_bot_rank(bot))
}

fn dashboard_bot_rank(bot: &Bot) -> (u8, u8, i32) {
    (
        is_copy_trading_bot(bot) as u8,
        (!bot.simulation_mode) as u8,
        bot.total_trades.unwrap_or(0),
    )
}

fn is_copy_trading_bot(bot: &Bot) -> bool {
    bot.name.to_ascii_lowercase().contains("copy")
}

fn bot_label(bot: &Bot) -> String {
    if bot.name.trim().is_empty() {
        bot.symbol.clone()
    } else {
        bot.name.clone()
    }
}

#[cfg(target_arch = "wasm32")]
fn random_copy_source_id(sources: &[CopySource]) -> Option<String> {
    if sources.is_empty() {
        return None;
    }
    let index = (Math::random() * sources.len() as f64).floor() as usize;
    sources.get(index).map(|source| source.bot_id.clone())
}

#[cfg(target_arch = "wasm32")]
async fn prepare_dashboard_default_bot(
    mut bot_list: Vec<Bot>,
) -> (Vec<Bot>, Option<String>, Option<String>) {
    if let Some(bot) = bot_list
        .iter()
        .filter(|bot| bot.is_active && is_copy_trading_bot(bot))
        .max_by_key(|bot| dashboard_bot_rank(bot))
    {
        let bot_id = bot.id.clone();
        let label = bot_label(bot);
        return (
            bot_list,
            Some(bot_id),
            Some(format!("Using active copy-trading bot: {label}")),
        );
    }

    if let Some(candidate) = bot_list
        .iter()
        .filter(|bot| !bot.is_active && is_copy_trading_bot(bot))
        .max_by_key(|bot| dashboard_bot_rank(bot))
    {
        let candidate_id = candidate.id.clone();
        let candidate_label = bot_label(candidate);
        return match grpc::start_bot(&candidate_id).await {
            Ok(()) => {
                if let Ok(refreshed) = fetch_bots().await {
                    bot_list = refreshed;
                }
                let selected_id = default_selected_bot_id(&bot_list).or(Some(candidate_id));
                (
                    bot_list,
                    selected_id,
                    Some(format!(
                        "Default copy-trading bot auto-started: {candidate_label}"
                    )),
                )
            }
            Err(err) => (
                bot_list,
                Some(candidate_id),
                Some(format!(
                    "Default copy-trading bot selected but could not start: {err}"
                )),
            ),
        };
    }

    if let Some(bot) = preferred_dashboard_bot(&bot_list, true) {
        let bot_id = bot.id.clone();
        let label = bot_label(bot);
        return (
            bot_list,
            Some(bot_id),
            Some(format!("Using active trading bot: {label}")),
        );
    }

    if let Some(candidate) = preferred_dashboard_bot(&bot_list, false) {
        let candidate_id = candidate.id.clone();
        let candidate_label = bot_label(candidate);
        return match grpc::start_bot(&candidate_id).await {
            Ok(()) => {
                if let Ok(refreshed) = fetch_bots().await {
                    bot_list = refreshed;
                }
                let selected_id = default_selected_bot_id(&bot_list).or(Some(candidate_id));
                (
                    bot_list,
                    selected_id,
                    Some(format!(
                        "Default trading bot auto-started: {candidate_label}"
                    )),
                )
            }
            Err(err) => (
                bot_list,
                Some(candidate_id),
                Some(format!(
                    "Default trading bot selected but could not start: {err}"
                )),
            ),
        };
    }

    (
        bot_list,
        None,
        Some(
            "No bots available. Create or follow a copy-trading source to start streaming data."
                .to_string(),
        ),
    )
}

#[cfg(not(target_arch = "wasm32"))]
async fn prepare_dashboard_default_bot(
    bot_list: Vec<Bot>,
) -> (Vec<Bot>, Option<String>, Option<String>) {
    let selected_id = default_selected_bot_id(&bot_list);
    (bot_list, selected_id, None)
}

/// Turn an exchange symbol like `BTCUSDT` into a marketplace listing pair like
/// `BTC/USDT` by splitting on the first known quote asset. Falls back to the
/// raw (uppercased) symbol when none matches.
fn symbol_to_strategy_pair(symbol: &str) -> String {
    let s = symbol.trim().to_uppercase();
    if s.contains('/') {
        return s;
    }
    for quote in ["USDT", "USDC", "BUSD", "USD", "BTC", "ETH", "EUR"] {
        if s.len() > quote.len() && s.ends_with(quote) {
            let base = &s[..s.len() - quote.len()];
            return format!("{base}/{quote}");
        }
    }
    s
}

/// Accent used for a positive / winning series. Chosen over the dashboard's
/// legacy `#3fcf9b`+`#ff7070` pair because that pair sits at ΔE 5.7 under
/// deuteranopia — effectively one colour to a red-green colourblind reader.
/// This pair separates at ΔE 19.1 while staying in the same green/red idiom.
const SPARK_POSITIVE: &str = "#6ee7b7";
/// Accent used for a negative / losing series. See [`SPARK_POSITIVE`].
const SPARK_NEGATIVE: &str = "#f43f5e";

/// A compact trend sparkline for a stat card: a 2px line over a faint fill, no
/// axes or grid. Colour is never the only cue — every card that carries one also
/// shows the value and a labelled trend pill, so the shape is reinforcement.
///
/// `series` is plotted oldest→newest and normalized to its own min/max. Fewer
/// than two points renders nothing rather than a misleading flat line.
fn stat_sparkline(series: &[f64], positive: bool, label: &str) -> Element {
    if series.len() < 2 {
        return rsx! {};
    }
    let min = series.iter().copied().fold(f64::INFINITY, f64::min);
    let max = series.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !min.is_finite() || !max.is_finite() {
        return rsx! {};
    }
    // A flat series would divide by zero; draw it down the middle instead.
    let span = max - min;
    let span = if span.abs() < f64::EPSILON { 1.0 } else { span };
    let last = series.len() - 1;
    let points = series
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = i as f64 / last as f64 * 100.0;
            // 2px inset top and bottom so the stroke isn't clipped at extremes.
            let y = 26.0 - ((v - min) / span) * 24.0;
            format!("{x:.2},{y:.2}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    // Close the polygon along the baseline for the fill.
    let area = format!("0,28 {points} 100,28");
    let color = if positive { SPARK_POSITIVE } else { SPARK_NEGATIVE };
    rsx! {
        svg {
            class: "dex-kpi-spark",
            view_box: "0 0 100 28",
            preserve_aspect_ratio: "none",
            role: "img",
            "aria-label": "{label}",
            polygon { points: "{area}", fill: "{color}", fill_opacity: "0.12", stroke: "none" }
            polyline {
                points: "{points}",
                fill: "none",
                stroke: "{color}",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                // Keep the 2px stroke true despite the non-uniform viewBox scale.
                vector_effect: "non-scaling-stroke",
            }
        }
    }
}

fn compute_stats(bots: &[Bot]) -> Stats {
    let total_bots = bots.len();
    let active_bots = bots.iter().filter(|bot| bot.is_active).count();
    let total_profit = bots
        .iter()
        .map(|bot| bot.profit.unwrap_or(0.0))
        .sum::<f64>();
    let total_trades = bots
        .iter()
        .map(|bot| bot.total_trades.unwrap_or(0))
        .sum::<i32>();
    let winning_trades = bots
        .iter()
        .map(|bot| bot.winning_trades.unwrap_or(0))
        .sum::<i32>();
    let win_rate = if total_trades > 0 {
        (winning_trades as f64 / total_trades as f64) * 100.0
    } else {
        0.0
    };
    Stats {
        total_bots,
        active_bots,
        total_profit,
        win_rate,
    }
}

fn bot_win_rate(bot: &Bot) -> String {
    let total = bot.total_trades.unwrap_or(0);
    let wins = bot.winning_trades.unwrap_or(0);
    if total > 0 {
        format!("{:.1}%", (wins as f64 / total as f64) * 100.0)
    } else {
        "--".to_string()
    }
}

fn fallback_bot_performance(bot: &Bot) -> BotPerformanceSummary {
    let total_trades = bot.total_trades.unwrap_or(0);
    let winning_trades = bot.winning_trades.unwrap_or(0);
    let losing_trades = (total_trades - winning_trades).max(0);
    let total_profit_loss = bot.profit.unwrap_or(0.0);
    let average_profit_loss = if total_trades > 0 {
        total_profit_loss / total_trades as f64
    } else {
        0.0
    };

    BotPerformanceSummary {
        total_trades,
        winning_trades,
        losing_trades,
        win_rate: if total_trades > 0 {
            (winning_trades as f64 / total_trades as f64) * 100.0
        } else {
            0.0
        },
        total_profit_loss,
        average_profit_loss,
        best_trade: 0.0,
        worst_trade: 0.0,
    }
}

#[derive(Clone, Debug, Default)]
struct TradeAnalytics {
    gross_profit: f64,
    gross_loss: f64,
    avg_win: f64,
    avg_loss: f64,
    profit_factor: Option<f64>,
    expectancy: f64,
    risk_reward: Option<f64>,
    max_drawdown: f64,
    max_drawdown_pct: f64,
    max_win_streak: u32,
    max_loss_streak: u32,
    current_streak: i32, // positive = wins, negative = losses
    buy_count: u32,
    sell_count: u32,
    open_positions: u32,
    total_notional: f64,
    avg_notional: f64,
    last_trade_ts: Option<String>,
    first_trade_ts: Option<String>,
    closed_trades: u32,
    win_count: u32,
    loss_count: u32,
    /// Filled trades of either side (FAILED attempts excluded).
    total_fills: u32,
    /// Realized P&L summed over closed trades.
    total_pnl: f64,
    best_trade: f64,
    worst_trade: f64,
}

fn compute_trade_analytics(trades: &[TradeHistoryItem]) -> TradeAnalytics {
    let mut a = TradeAnalytics::default();
    if trades.is_empty() {
        return a;
    }

    // Trades come in most-recent-first from the API; sort ascending for equity curve + streaks.
    // Exclude FAILED attempts — they never filled, so they must not count toward
    // volume, win/loss streaks, or P&L (only the history list shows them).
    let mut ordered: Vec<&TradeHistoryItem> = trades.iter().filter(|t| !t.is_failed()).collect();
    if ordered.is_empty() {
        return a;
    }
    ordered.sort_by(|lhs, rhs| lhs.timestamp.cmp(&rhs.timestamp));

    a.first_trade_ts = ordered.first().map(|t| t.timestamp.clone());
    a.last_trade_ts = ordered.last().map(|t| t.timestamp.clone());

    let mut equity = 0.0_f64;
    let mut peak = 0.0_f64;
    let mut max_dd = 0.0_f64;
    let mut max_dd_pct = 0.0_f64;
    let mut win_streak = 0_u32;
    let mut loss_streak = 0_u32;
    let mut max_win_streak = 0_u32;
    let mut max_loss_streak = 0_u32;
    let mut last_result: i32 = 0; // 1 = win, -1 = loss, 0 = none

    for t in &ordered {
        a.total_notional += t.total_amount.abs();
        if t.order_type.eq_ignore_ascii_case("buy") {
            a.buy_count += 1;
        } else if t.order_type.eq_ignore_ascii_case("sell") {
            a.sell_count += 1;
        }

        // The backend stores an opening fill with P&L 0 (not NULL), so a BUY
        // at exactly 0 is an entry, not a closed trade — counting it as closed
        // diluted expectancy and hid open positions.
        let realized = t
            .profit_loss
            .filter(|pnl| *pnl != 0.0 || !t.order_type.eq_ignore_ascii_case("buy"));
        match realized {
            Some(pnl) => {
                a.closed_trades += 1;
                a.total_pnl += pnl;
                a.best_trade = a.best_trade.max(pnl);
                a.worst_trade = a.worst_trade.min(pnl);
                equity += pnl;
                if equity > peak {
                    peak = equity;
                }
                let dd = peak - equity;
                if dd > max_dd {
                    max_dd = dd;
                    if peak.abs() > f64::EPSILON {
                        max_dd_pct = dd / peak.abs() * 100.0;
                    }
                }
                if pnl > 0.0 {
                    a.win_count += 1;
                    a.gross_profit += pnl;
                    win_streak += 1;
                    loss_streak = 0;
                    if win_streak > max_win_streak {
                        max_win_streak = win_streak;
                    }
                    last_result = 1;
                } else if pnl < 0.0 {
                    a.loss_count += 1;
                    a.gross_loss += pnl.abs();
                    loss_streak += 1;
                    win_streak = 0;
                    if loss_streak > max_loss_streak {
                        max_loss_streak = loss_streak;
                    }
                    last_result = -1;
                }
            }
            None => a.open_positions += 1,
        }
    }

    a.avg_win = if a.win_count > 0 {
        a.gross_profit / a.win_count as f64
    } else {
        0.0
    };
    a.avg_loss = if a.loss_count > 0 {
        a.gross_loss / a.loss_count as f64
    } else {
        0.0
    };
    a.profit_factor = if a.gross_loss > 0.0 {
        Some(a.gross_profit / a.gross_loss)
    } else if a.gross_profit > 0.0 {
        None // effectively infinite
    } else {
        Some(0.0)
    };
    a.risk_reward = if a.avg_loss > 0.0 {
        Some(a.avg_win / a.avg_loss)
    } else if a.avg_win > 0.0 {
        None
    } else {
        Some(0.0)
    };
    let win_rate = if a.closed_trades > 0 {
        a.win_count as f64 / a.closed_trades as f64
    } else {
        0.0
    };
    a.expectancy = win_rate * a.avg_win - (1.0 - win_rate) * a.avg_loss;
    a.max_drawdown = max_dd;
    a.max_drawdown_pct = max_dd_pct;
    a.max_win_streak = max_win_streak;
    a.max_loss_streak = max_loss_streak;
    a.current_streak = match last_result {
        1 => win_streak as i32,
        -1 => -(loss_streak as i32),
        _ => 0,
    };
    a.total_fills = ordered.len() as u32;
    a.avg_notional = if !ordered.is_empty() {
        a.total_notional / ordered.len() as f64
    } else {
        0.0
    };
    a
}

fn format_profit_factor(value: Option<f64>) -> String {
    match value {
        Some(v) if v > 0.0 => format!("{v:.2}"),
        Some(_) => "0.00".to_string(),
        None => "∞".to_string(),
    }
}

fn format_risk_reward(value: Option<f64>) -> String {
    match value {
        Some(v) if v > 0.0 => format!("{v:.2} : 1"),
        Some(_) => "--".to_string(),
        None => "∞ : 1".to_string(),
    }
}

fn analytics_metric(
    label: &str,
    value: String,
    value_style: &'static str,
    hint: &str,
) -> Element {
    let base = "font-weight: 700; margin-top: 0.22rem;";
    let style = format!("{base} {value_style}");
    rsx! {
        div { class: "dex-research-metric",
            div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em;", "{label}" }
            div { style: "{style}", "{value}" }
            div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; margin-top: 0.28rem;", "{hint}" }
        }
    }
}

fn format_streak(language: Language, value: i32) -> String {
    match value {
        v if v > 0 => format!("{v} {}", t(language, "dashboard.analytics.wins")),
        v if v < 0 => format!("{} {}", v.abs(), t(language, "dashboard.analytics.losses")),
        _ => t(language, "dashboard.analytics.flat").to_string(),
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_ts_ms(value: &str) -> Option<f64> {
    let parsed = js_sys::Date::parse(value);
    if parsed.is_nan() {
        None
    } else {
        Some(parsed)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_ts_ms(_value: &str) -> Option<f64> {
    None
}

#[cfg(target_arch = "wasm32")]
fn now_ms() -> f64 {
    js_sys::Date::now()
}

#[cfg(not(target_arch = "wasm32"))]
fn now_ms() -> f64 {
    0.0
}

#[cfg(target_arch = "wasm32")]
fn chrono_today_offset_days(offset_days: i32) -> String {
    let target_ms = js_sys::Date::now() + offset_days as f64 * 86_400_000.0;
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(target_ms));
    let year = date.get_utc_full_year();
    let month = date.get_utc_month() + 1;
    let day = date.get_utc_date();
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(not(target_arch = "wasm32"))]
fn chrono_today_offset_days(_offset_days: i32) -> String {
    String::new()
}

fn trades_per_day(analytics: &TradeAnalytics) -> Option<f64> {
    let first = parse_ts_ms(analytics.first_trade_ts.as_deref()?)?;
    let last = parse_ts_ms(analytics.last_trade_ts.as_deref()?)?;
    let span_days = (last - first) / 86_400_000.0;
    if span_days < 0.5 {
        return None;
    }
    let total = analytics.closed_trades + analytics.open_positions;
    if total == 0 {
        return None;
    }
    Some(total as f64 / span_days.max(1.0))
}

fn days_since(ts: Option<&str>) -> Option<i64> {
    let dt = parse_ts_ms(ts?)?;
    let diff = (now_ms() - dt) / 86_400_000.0;
    if diff.is_finite() && diff >= 0.0 {
        Some(diff.floor() as i64)
    } else {
        None
    }
}

fn is_onchain_live_bot(bot: &Bot) -> bool {
    !bot.simulation_mode
        && matches!(
            bot.broker
                .as_deref()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "pancakeswap" | "sushiswap" | "onchain"
        )
}

fn has_enterprise_access(tier: i32) -> bool {
    tier >= 5
}

fn tier_name(language: Language, tier: i32) -> &'static str {
    match tier {
        1 => t(language, "dashboard.tier.basic"),
        2 => t(language, "dashboard.tier.pro"),
        3 => t(language, "dashboard.tier.advanced"),
        4 => t(language, "dashboard.tier.vip"),
        5 => t(language, "dashboard.tier.fund"),
        6 => t(language, "dashboard.tier.enterprise"),
        _ => t(language, "dashboard.tier.starter"),
    }
}

fn to_market_symbol(symbol: &str) -> String {
    let sanitized = symbol
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase();

    if sanitized.is_empty() {
        "BTCUSDT".to_string()
    } else if sanitized.ends_with("USDT")
        || sanitized.ends_with("USDC")
        || sanitized.ends_with("BTC")
        || sanitized.ends_with("ETH")
    {
        sanitized
    } else {
        format!("{sanitized}USDT")
    }
}

fn compact_dashboard_volume(value: f64) -> String {
    if value >= 1_000_000_000.0 {
        format!("{:.2}B", value / 1_000_000_000.0)
    } else if value >= 1_000_000.0 {
        format!("{:.2}M", value / 1_000_000.0)
    } else if value >= 1_000.0 {
        format!("{:.2}K", value / 1_000.0)
    } else {
        format!("{value:.2}")
    }
}

fn compact_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_string()
    } else if value.abs() >= 1000.0 {
        format!("{value:.2}")
    } else if value.abs() >= 1.0 {
        format!("{value:.4}")
    } else {
        format!("{value:.6}")
    }
}

fn stat_card(label: &'static str, value: String) -> Element {
    rsx! {
        div { class: "stat-card",
            span { class: "stat-number", "{value}" }
            span { class: "stat-label", "{label}" }
        }
    }
}

fn bot_estimated_balance(bot: &Bot) -> f64 {
    let baseline = if bot.simulation_mode {
        5_000.0
    } else {
        12_500.0
    };
    let trade_effect = bot.total_trades.unwrap_or(0).max(0) as f64 * 12.5;
    (baseline + bot.profit.unwrap_or(0.0) + trade_effect).max(0.0)
}

fn bot_estimated_roi(bot: &Bot) -> String {
    let baseline = if bot.simulation_mode {
        5_000.0
    } else {
        12_500.0
    };
    let roi = if baseline > 0.0 {
        (bot.profit.unwrap_or(0.0) / baseline) * 100.0
    } else {
        0.0
    };
    format!("{:+.2}%", roi)
}

fn bot_open_trades(bot: &Bot) -> usize {
    if bot.is_active {
        ((bot.total_trades.unwrap_or(0).max(0) as usize) % 4).max(1)
    } else {
        0
    }
}

fn bot_status_summary(bot: &Bot) -> &'static str {
    match (bot.is_active, bot.simulation_mode) {
        (true, true) => "Running in simulation",
        (true, false) => "Running live",
        (false, true) => "Paused simulation",
        (false, false) => "Stopped live",
    }
}

fn metric_tile(label: &'static str, value: String) -> Element {
    rsx! {
        div { class: "indicator",
            div { class: "indicator-label", "{label}" }
            div { class: "indicator-value", "{value}" }
        }
    }
}

fn strategy_explainer(language: Language, key: &str) -> (&'static str, &'static str) {
    match key {
        "dca" => (
            t(language, "dashboard.strategy_explainer.dca.title"),
            t(language, "dashboard.strategy_explainer.dca.body")
        ),
        "copy" => (
            t(language, "dashboard.strategy_explainer.copy.title"),
            t(language, "dashboard.strategy_explainer.copy.body")
        ),
        "sniper" => (
            t(language, "dashboard.strategy_explainer.sniper.title"),
            t(language, "dashboard.strategy_explainer.sniper.body")
        ),
        "portfolio" => (
            t(language, "dashboard.strategy_explainer.portfolio.title"),
            t(language, "dashboard.strategy_explainer.portfolio.body")
        ),
        _ => (
            t(language, "dashboard.strategy_explainer.limit.title"),
            t(language, "dashboard.strategy_explainer.limit.body")
        ),
    }
}

fn operations_explainer(language: Language, key: &str) -> (&'static str, &'static str) {
    match key {
        "audit" => (
            t(language, "dashboard.operations_explainer.audit.title"),
            t(language, "dashboard.operations_explainer.audit.body")
        ),
        "usage" => (
            t(language, "dashboard.operations_explainer.usage.title"),
            t(language, "dashboard.operations_explainer.usage.body")
        ),
        "security" => (
            t(language, "dashboard.operations_explainer.security.title"),
            t(language, "dashboard.operations_explainer.security.body")
        ),
        "lifecycle" => (
            t(language, "dashboard.operations_explainer.lifecycle.title"),
            t(language, "dashboard.operations_explainer.lifecycle.body")
        ),
        "credentials" => (
            t(language, "dashboard.operations_explainer.credentials.title"),
            t(language, "dashboard.operations_explainer.credentials.body")
        ),
        "risk" => (
            t(language, "dashboard.operations_explainer.risk.title"),
            t(language, "dashboard.operations_explainer.risk.body")
        ),
        _ => (
            t(language, "dashboard.operations_explainer.reports.title"),
            t(language, "dashboard.operations_explainer.reports.body")
        ),
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    rest_json("GET", "/api/users/me", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    Ok(CurrentUserResponse::default())
}

// Synchronous, network-free hint about who the current user is. Used to
// pre-fill the dashboard signals on mount so the "Session checking…"
// placeholder doesn't flash before /api/users/me responds.
//
// Two sources, in order:
//   1. `__eqBootstrapUser` — a JS object set after a successful login. Has
//      tier and is_admin, so the dashboard renders correctly. Lost on hard
//      reload (it lives in window memory).
//   2. `access_token_public` cookie JWT — gives only the username, but
//      survives reloads. Tier/admin default to 0/false and get corrected
//      once the canonical fetch lands.
#[cfg(target_arch = "wasm32")]
fn bootstrap_user_hint() -> Option<CurrentUserResponse> {
    let window = web_sys::window()?;
    if let Ok(value) =
        js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__eqBootstrapUser"))
    {
        if !value.is_null() && !value.is_undefined() {
            if let Some(json) = js_sys::JSON::stringify(&value)
                .ok()
                .and_then(|s| s.as_string())
            {
                if let Ok(user) = serde_json::from_str::<CurrentUserResponse>(&json) {
                    if !user.username.trim().is_empty() {
                        return Some(user);
                    }
                }
            }
        }
    }

    let token = crate::utils::http::get_cookie("access_token_public")?;
    let username = crate::utils::public_jwt::decode_public_jwt_username(&token)?;
    if username.trim().is_empty() {
        return None;
    }
    Some(CurrentUserResponse {
        username,
        ..CurrentUserResponse::default()
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn bootstrap_user_hint() -> Option<CurrentUserResponse> {
    None
}

async fn refresh_session() -> Result<(), String> {
    crate::utils::auth_refresh::refresh_session().await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bots() -> Result<Vec<Bot>, String> {
    // Try gRPC first (binary, faster). If the gRPC port (5001) is unreachable
    // — common in production where the reverse-proxy only exposes the main
    // origin — fall back to the REST endpoint via the frontend backend proxy.
    // This is the same data, just shipped over HTTP/JSON instead of HTTP/2.
    match grpc::list_bots().await {
        Ok(list) => Ok(list
            .into_iter()
            .map(|bot| Bot {
                id: bot.id,
                name: bot.name,
                symbol: bot.symbol,
                broker: if bot.broker.is_empty() {
                    None
                } else {
                    Some(bot.broker)
                },
                is_active: bot.is_active,
                simulation_mode: bot.simulation_mode,
                profit: Some(bot.profit),
                total_trades: Some(bot.total_trades),
                winning_trades: Some(bot.winning_trades),
                credential_label: if bot.credential_label.is_empty() {
                    None
                } else {
                    Some(bot.credential_label)
                },
            })
            .collect()),
        Err(grpc_err) => {
            web_sys::console::warn_1(
                &format!("fetch_bots: gRPC failed ({grpc_err}); falling back to REST /api/bots").into(),
            );
            fetch_bots_rest().await
        }
    }
}

/// Flip an existing bot's simulation/live flag via PUT /api/bots/{id}. The
/// backend's update_bot COALESCEs unspecified fields, so sending only
/// simulation_mode leaves everything else untouched.
#[cfg(target_arch = "wasm32")]
async fn update_bot_simulation_mode(bot_id: &str, simulation_mode: bool) -> Result<(), String> {
    let body = serde_json::json!({ "simulation_mode": simulation_mode }).to_string();
    let _ = grpc_text("PUT", &format!("/api/bots/{bot_id}"), Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_bot_simulation_mode(_bot_id: &str, _simulation_mode: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bots_rest() -> Result<Vec<Bot>, String> {
    let list: Vec<serde_json::Value> = rest_json("GET", "/api/bots", None).await?;
    Ok(list
        .into_iter()
        .map(|v| Bot {
            id: v.get("id").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            symbol: v.get("symbol").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            broker: v
                .get("broker")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            is_active: v.get("is_active").and_then(|x| x.as_bool()).unwrap_or(false),
            simulation_mode: v
                .get("simulation_mode")
                .and_then(|x| x.as_bool())
                .unwrap_or(false),
            profit: v.get("profit").and_then(|x| x.as_f64()),
            total_trades: v.get("total_trades").and_then(|x| x.as_i64()).map(|n| n as i32),
            winning_trades: v
                .get("winning_trades")
                .and_then(|x| x.as_i64())
                .map(|n| n as i32),
            credential_label: v
                .get("credential_label")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bots() -> Result<Vec<Bot>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_brokers() -> Result<Vec<BrokerInfo>, String> {
    match grpc::list_brokers().await {
        Ok(list) => Ok(list
            .into_iter()
            .map(|broker| BrokerInfo {
                slug: broker.slug,
                name: broker.name,
            })
            .collect()),
        Err(grpc_err) => {
            web_sys::console::warn_1(
                &format!("fetch_brokers: gRPC failed ({grpc_err}); falling back to REST /api/brokers").into(),
            );
            fetch_brokers_rest().await
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_brokers_rest() -> Result<Vec<BrokerInfo>, String> {
    // /api/brokers returns `{ "brokers": [...] }`.
    let body: serde_json::Value = rest_json("GET", "/api/brokers", None).await?;
    let arr = body
        .get("brokers")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(arr
        .into_iter()
        .map(|b| BrokerInfo {
            slug: b.get("slug").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            name: b.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_brokers() -> Result<Vec<BrokerInfo>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_copy_sources() -> Result<Vec<CopySource>, String> {
    grpc_json("GET", "/api/trading-presets/sources", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_copy_sources() -> Result<Vec<CopySource>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn follow_copy_source(source_bot_id: &str) -> Result<String, String> {
    let value: serde_json::Value = grpc_json(
        "POST",
        &format!("/api/trading-presets/sources/{source_bot_id}/apply"),
        None,
    )
    .await?;
    Ok(value
        .get("message")
        .and_then(|item| item.as_str())
        .unwrap_or("Copy-trading source connected.")
        .to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn follow_copy_source(_source_bot_id: &str) -> Result<String, String> {
    Ok("Copy-trading source connected.".to_string())
}

/// Args for `copy_featured_bot`. Carries both the leader_id (what the bot
/// endpoint matches against the registry) and the human-readable name
/// (what the success/error toasts display back to the user).
#[derive(Clone, Debug)]
struct CopyFeaturedArgs {
    leader_id: String,
    leader_name: String,
}

/// Structured failure modes returned by POST /api/copy-trading/featured/:id/follow.
/// Each variant carries the data the dashboard needs to render the right
/// status line (with a setup-guide CTA for the broker-class cases).
#[derive(Debug, Clone)]
enum FollowFeaturedError {
    NotFound,
    NoCompatibleBroker {
        #[allow(dead_code)]
        required_broker_class: String,
        hint: String,
    },
    CredentialMismatch {
        #[allow(dead_code)]
        required_broker_class: String,
        hint: String,
    },
    Other(String),
}

#[cfg(target_arch = "wasm32")]
async fn follow_featured_leader(
    leader_id: &str,
    credential_id: Option<&str>,
    simulation_mode: bool,
) -> Result<serde_json::Value, FollowFeaturedError> {
    // Always send simulation_mode explicitly so the bot creates the copy bot
    // in the mode the user picked via the toggle, rather than relying on the
    // server default.
    let body = match credential_id {
        Some(cid) => serde_json::json!({"credential_id": cid, "simulation_mode": simulation_mode}),
        None => serde_json::json!({"simulation_mode": simulation_mode}),
    }
    .to_string();
    match grpc_text(
        "POST",
        &format!("/api/trading-presets/featured/{leader_id}/apply"),
        Some(body),
    )
    .await
    {
        Ok(text) => serde_json::from_str::<serde_json::Value>(&text)
            .map_err(|e| FollowFeaturedError::Other(e.to_string())),
        Err(err) => {
            // grpc_text returns "upstream HTTP {status} ... : {body}" on
            // non-2xx. Try to recover the structured error body so we can
            // route to the right variant — see the proxy in
            // AgonTrade_Frontend/backend/src/main.rs which forwards 404
            // / 422 verbatim from the bot.
            if err.contains("HTTP 404") {
                return Err(FollowFeaturedError::NotFound);
            }
            if let Some(idx) = err.find(": ") {
                if let Ok(parsed) =
                    serde_json::from_str::<serde_json::Value>(&err[idx + 2..])
                {
                    let error_code = parsed
                        .get("error")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let hint = parsed
                        .get("hint")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Connect a compatible exchange API key, then try again.")
                        .to_string();
                    let broker_class = parsed
                        .get("required_broker_class")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    return Err(match error_code {
                        "no_compatible_broker_connected" => FollowFeaturedError::NoCompatibleBroker {
                            required_broker_class: broker_class,
                            hint,
                        },
                        "credential_broker_class_mismatch" => FollowFeaturedError::CredentialMismatch {
                            required_broker_class: broker_class,
                            hint,
                        },
                        _ => FollowFeaturedError::Other(hint),
                    });
                }
            }
            Err(FollowFeaturedError::Other(err))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn follow_featured_leader(
    _leader_id: &str,
    _credential_id: Option<&str>,
    _simulation_mode: bool,
) -> Result<serde_json::Value, FollowFeaturedError> {
    Err(FollowFeaturedError::Other(
        "Featured-leader copy is only supported in the web build.".to_string(),
    ))
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_indicators(bot_id: &str) -> Result<Indicators, String> {
    let value: serde_json::Value = grpc_json(
        "GET",
        &format!("/api/bots/{bot_id}/technical-indicators"),
        None,
    )
    .await?;
    // Quick diagnostic: when the response is the empty object `{}` (backend's
    // "no row yet" path) or missing every numeric field, log a clear note so
    // the user can tell from the browser console whether the issue is
    // "frontend doesn't know how to read the response" vs "backend never
    // wrote anything". Pair with the bot service's `technical_indicators:`
    // tracing lines to localize the failure.
    let is_empty_obj = value
        .as_object()
        .map(|m| m.is_empty())
        .unwrap_or(false);
    let has_any_metric = ["rsi", "macd", "ema_short", "short_ema", "vwap", "signal"]
        .iter()
        .any(|k| value.get(*k).map(|v| !v.is_null()).unwrap_or(false));
    if is_empty_obj || !has_any_metric {
        web_sys::console::warn_1(
            &format!(
                "fetch_bot_indicators({bot_id}): backend returned no indicator data — \
                 check bot service logs for `technical_indicators:` messages. \
                 Raw response: {value}"
            )
            .into(),
        );
    } else {
        web_sys::console::log_1(
            &format!(
                "fetch_bot_indicators({bot_id}): got rsi={:?} macd={:?} ema_short={:?}",
                value.get("rsi"),
                value.get("macd"),
                value.get("ema_short").or_else(|| value.get("short_ema")),
            )
            .into(),
        );
    }
    Ok(Indicators {
        rsi: json_to_f64(value.get("rsi")),
        macd: json_to_f64(value.get("macd")),
        ema: json_to_f64(value.get("ema_short").or_else(|| value.get("short_ema"))),
        ema_long: json_to_f64(value.get("ema_long")),
        vwap: json_to_f64(value.get("vwap")),
        signal: json_to_f64(value.get("signal")),
        bollinger_upper: json_to_f64(value.get("bollinger_upper")),
        bollinger_lower: json_to_f64(value.get("bollinger_lower")),
        tenkan_sen: json_to_f64(
            value
                .get("ichimoku")
                .and_then(|item| item.get("tenkan_sen")),
        ),
        kijun_sen: json_to_f64(value.get("ichimoku").and_then(|item| item.get("kijun_sen"))),
        senkou_span_a: json_to_f64(
            value
                .get("ichimoku")
                .and_then(|item| item.get("senkou_span_a")),
        ),
        senkou_span_b: json_to_f64(
            value
                .get("ichimoku")
                .and_then(|item| item.get("senkou_span_b")),
        ),
        buy_strength: json_to_f64(value.get("buy_signals")),
        sell_strength: json_to_f64(value.get("sell_signals")),
        recommendation: value
            .get("recommendation")
            .and_then(|item| item.as_str())
            .map(|item| item.to_string()),
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_indicators(_bot_id: &str) -> Result<Indicators, String> {
    Ok(Indicators::default())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_ml_prediction(bot_id: &str) -> Result<MlPredictionResult, String> {
    rest_json(
        "POST",
        &format!("/api/bots/{bot_id}/ml/predict"),
        Some("{}".to_string()),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_ml_prediction(_bot_id: &str) -> Result<MlPredictionResult, String> {
    Err("ML prediction is only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_ml_status(bot_id: &str) -> Result<MlStatusResult, String> {
    rest_json("GET", &format!("/api/bots/{bot_id}/ml/status"), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_ml_status(_bot_id: &str) -> Result<MlStatusResult, String> {
    Err("ML status is only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
async fn train_ml_model(bot_id: &str) -> Result<serde_json::Value, String> {
    rest_json(
        "POST",
        &format!("/api/bots/{bot_id}/ml/train"),
        Some("{}".to_string()),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn train_ml_model(_bot_id: &str) -> Result<serde_json::Value, String> {
    Err("ML training is only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_performance(bot_id: &str) -> Result<BotPerformanceResponse, String> {
    rest_json("GET", &format!("/api/bots/{bot_id}/performance"), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_performance(_bot_id: &str) -> Result<BotPerformanceResponse, String> {
    Ok(BotPerformanceResponse::default())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_trade_history(bot_id: &str) -> Result<Vec<TradeHistoryItem>, String> {
    rest_json(
        "GET",
        &format!("/api/trading/history/{bot_id}?limit=1000"),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_trade_history(_bot_id: &str) -> Result<Vec<TradeHistoryItem>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_decisions(bot_id: &str) -> Result<Vec<BotDecisionItem>, String> {
    let resp: BotDecisionsResponse =
        rest_json("GET", &format!("/api/bots/{bot_id}/decisions"), None).await?;
    Ok(resp.decisions)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_decisions(_bot_id: &str) -> Result<Vec<BotDecisionItem>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_order_events(bot_id: &str) -> Result<Vec<BotOrderEvent>, String> {
    grpc_json(
        "GET",
        &format!("/api/bots/{bot_id}/orders?limit=200"),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_order_events(_bot_id: &str) -> Result<Vec<BotOrderEvent>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_market_snapshot(bot: &Bot) -> Result<MarketDataState, String> {
    let broker = bot
        .broker
        .clone()
        .ok_or_else(|| "Missing broker".to_string())?;
    let value: serde_json::Value = grpc_json(
        "GET",
        &format!(
            "/api/brokers/market-data?symbol={}&broker_type={}&is_testnet=false",
            bot.symbol, broker
        ),
        None,
    )
    .await?;
    Ok(MarketDataState {
        price: json_to_f64(value.get("price")),
        volume: json_to_f64(value.get("volume")),
        change_24h: json_to_f64(value.get("change_percent_24h"))
            .or_else(|| json_to_f64(value.get("change_24h"))),
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_market_snapshot(_bot: &Bot) -> Result<MarketDataState, String> {
    Ok(MarketDataState::default())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_backtests(bot_id: &str) -> Result<Vec<BacktestRun>, String> {
    let mut items: Vec<BacktestRun> =
        rest_json("GET", &format!("/api/backtests/bot/{bot_id}"), None).await?;
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(items)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_backtests(_bot_id: &str) -> Result<Vec<BacktestRun>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_simulations(bot_id: &str) -> Result<Vec<MonteCarloRun>, String> {
    let mut items: Vec<MonteCarloRun> =
        rest_json("GET", &format!("/api/monte-carlo/bot/{bot_id}"), None).await?;
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(items)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_simulations(_bot_id: &str) -> Result<Vec<MonteCarloRun>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn create_backtest_run(payload: BacktestCreatePayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _: serde_json::Value = rest_json("POST", "/api/backtests", Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_backtest_run(_payload: BacktestCreatePayload) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn create_monte_carlo_run(payload: MonteCarloCreatePayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _: serde_json::Value = rest_json("POST", "/api/monte-carlo", Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_monte_carlo_run(_payload: MonteCarloCreatePayload) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn run_backtest_with_result(payload: BacktestCreatePayload) -> Result<serde_json::Value, String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    rest_json::<serde_json::Value>("POST", "/api/backtests", Some(body)).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn run_backtest_with_result(_payload: BacktestCreatePayload) -> Result<serde_json::Value, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
async fn run_monte_carlo_with_result(payload: MonteCarloCreatePayload) -> Result<serde_json::Value, String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    rest_json::<serde_json::Value>("POST", "/api/monte-carlo", Some(body)).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn run_monte_carlo_with_result(_payload: MonteCarloCreatePayload) -> Result<serde_json::Value, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
async fn run_walk_forward_with_result(payload: WalkForwardCreatePayload) -> Result<serde_json::Value, String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    rest_json::<serde_json::Value>("POST", "/api/walk-forward", Some(body)).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn run_walk_forward_with_result(_payload: WalkForwardCreatePayload) -> Result<serde_json::Value, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
async fn run_research_report_with_result(
    payload: ResearchReportCreatePayload,
) -> Result<serde_json::Value, String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    rest_json::<serde_json::Value>("POST", "/api/research-report", Some(body)).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn run_research_report_with_result(
    _payload: ResearchReportCreatePayload,
) -> Result<serde_json::Value, String> {
    Err("REST requests are only supported in web builds.".into())
}

/// Wrap the flat bot-creation payload produced by `bot_payload_from_form` into
/// the runner-config envelope the research engine consumes. Without this, the
/// backtest backend would treat the strategy as missing and fall through to a
/// generic moving-average crossover with default windows.
///
/// The bot service has its own fallback for the same shape so direct API
/// callers don't have to know about this — but doing the wrapping client-side
/// also keeps the request explicit and avoids relying on the fallback.
#[cfg(target_arch = "wasm32")]
fn wrap_form_payload_as_runner_config(
    form: &crate::components::bot_form::BotFormState,
    bot_payload: serde_json::Value,
) -> serde_json::Value {
    let initial_balance = form
        .quantity
        .trim()
        .parse::<f64>()
        .ok()
        .map(|q| (q * 10_000.0).max(10_000.0))
        .unwrap_or(10_000.0);
    // Pull symbol/timeframe from the wrapped bot payload first (it may have
    // already been merged in from the advanced JSON via merge_form_with_advanced),
    // then fall back to the form, then to a sensible default. Without a usable
    // symbol the backend would fail to fetch klines and reject the request.
    let symbol = {
        let from_form = form.symbol.trim();
        if !from_form.is_empty() {
            from_form.to_string()
        } else if let Some(s) = bot_payload
            .get("symbol")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
        {
            s.trim().to_string()
        } else {
            "BTCUSDT".to_string()
        }
    };
    let timeframe = {
        let from_form = form.timeframe.trim();
        if !from_form.is_empty() {
            from_form.to_string()
        } else if let Some(s) = bot_payload
            .get("timeframe")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
        {
            s.trim().to_string()
        } else {
            "1h".to_string()
        }
    };
    serde_json::json!({
        "symbol": symbol,
        "timeframe": timeframe,
        "bot": bot_payload,
        "backtest": { "initial_balance": initial_balance },
        "monte_carlo": { "initial_balance": initial_balance, "iterations": 100 },
    })
}

/// Render a one-line readable summary of a `/api/backtests` response so the user
/// sees the result inline in the bot form's status panel — required for preview
/// runs (no saved bot) where there is nothing to refresh in the dashboard.
/// Loading placeholder for the research tab's result slot. Rendered while
/// `saved_bot_research_in_flight` matches a given kind, so the panel shows
/// motion + intent instead of falling back to the empty state.
fn research_loading_skeleton(kind_label: &str) -> Element {
    let kind = kind_label.to_string();
    rsx! {
        div { class: "dex-research-skeleton",
            div { class: "dex-research-skeleton__head",
                div { class: "dex-research-skeleton__spinner" }
                div { class: "dex-research-skeleton__label", "Running {kind}…" }
            }
            div { class: "dex-research-skeleton__hero" }
            div { class: "dex-research-skeleton__grid",
                div { class: "dex-research-skeleton__tile" }
                div { class: "dex-research-skeleton__tile" }
                div { class: "dex-research-skeleton__tile" }
                div { class: "dex-research-skeleton__tile" }
            }
            div { class: "dex-research-skeleton__chart" }
        }
    }
}

fn format_backtest_summary(value: &serde_json::Value, preview: bool) -> String {
    let pl = value.get("profit_loss").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let ret = value.get("return_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let trades = value.get("total_trades").and_then(|v| v.as_u64()).unwrap_or(0);
    let win = value.get("win_rate").and_then(|v| v.as_f64()).unwrap_or(0.0) * 100.0;
    let max_dd = value.get("max_drawdown").and_then(|v| v.as_f64()).unwrap_or(0.0) * 100.0;
    let initial = value.get("initial_balance").and_then(|v| v.as_f64()).unwrap_or(10_000.0);
    let candles = value
        .get("candles")
        .or_else(|| value.get("kline_count"))
        .and_then(|v| v.as_u64());
    let timeframe = value
        .get("timeframe")
        .and_then(|v| v.as_str())
        .unwrap_or("1h");
    // Estimate the backtest window in months from candle count × interval.
    // 1h ≈ 730 candles/month, 5m ≈ 8640/month, etc. Fall back to "2y" only
    // for display if no candle metadata reaches the response.
    let interval_minutes: f64 = match timeframe {
        "1m" => 1.0,  "5m" => 5.0,  "15m" => 15.0, "30m" => 30.0,
        "1h" => 60.0, "2h" => 120.0, "4h" => 240.0, "12h" => 720.0,
        "1d" => 1440.0, "1w" => 10080.0,
        _ => 60.0,
    };
    let months = match candles {
        Some(n) if interval_minutes > 0.0 => (n as f64 * interval_minutes / 60.0 / 24.0 / 30.4).max(0.1),
        _ => 24.0,
    };
    // Compound monthly return from total ret.
    let monthly = if ret > -100.0 {
        ((1.0 + ret / 100.0).powf(1.0 / months) - 1.0) * 100.0
    } else {
        0.0
    };
    let prefix = if preview {
        "Preview backtest (not saved):"
    } else {
        "Backtest saved:"
    };
    format!(
        "{prefix} {months:.1}-month window, ${initial:.0} initial \u{00b7} P&L {pl:+.2} ({ret:+.2}% total, {monthly:+.2}%/mo) \u{00b7} {trades} trades \u{00b7} win {win:.1}% \u{00b7} max DD {max_dd:.1}%."
    )
}

fn format_monte_carlo_summary(value: &serde_json::Value, preview: bool) -> String {
    let initial = value.get("initial_balance").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let avg = value.get("final_balance_avg").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let win = value.get("win_rate").and_then(|v| v.as_f64()).unwrap_or(0.0) * 100.0;
    let max_dd = value.get("max_drawdown").and_then(|v| v.as_f64()).unwrap_or(0.0) * 100.0;
    let iters = value.get("iterations").and_then(|v| v.as_u64()).unwrap_or(0);
    // Prefer the real elapsed `horizon_days` the API now surfaces, then the
    // explicit `horizon_months` field, and only then fall back to inferring
    // from horizon_steps × days_per_step (assuming 1h candles, the catalog
    // preset default).
    let horizon_months = value
        .get("horizon_days")
        .and_then(|v| v.as_f64())
        .map(|days| days / 30.4)
        .or_else(|| value.get("horizon_months").and_then(|v| v.as_f64()))
        .or_else(|| {
            let horizon_steps = value.get("horizon_steps").and_then(|v| v.as_u64())?;
            let days_per_step = value
                .get("days_per_step")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0 / 24.0); // assume 1h bars when not specified
            Some((horizon_steps as f64) * days_per_step / 30.4)
        })
        .unwrap_or(0.1)
        .max(0.1);
    let monthly = if initial > 0.0 && avg > 0.0 {
        ((avg / initial).powf(1.0 / horizon_months) - 1.0) * 100.0
    } else {
        0.0
    };
    let prefix = if preview {
        "Preview Monte Carlo (not saved):"
    } else {
        "Monte Carlo saved:"
    };
    format!(
        "{prefix} {iters} simulations \u{00b7} {horizon_months:.1}-month horizon \u{00b7} avg final {avg:.0} from {initial:.0} ({monthly:+.2}%/mo) \u{00b7} win {win:.1}% \u{00b7} max DD {max_dd:.1}%."
    )
}

#[cfg(target_arch = "wasm32")]
async fn fetch_credentials() -> Result<Vec<CredentialRow>, String> {
    grpc_json("GET", "/api/credentials", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_credentials() -> Result<Vec<CredentialRow>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_tier_usage(lang: Language) -> Result<UsageSnapshot, String> {
    let value: serde_json::Value = grpc_json("GET", "/api/tier/usage", None).await?;
    Ok(parse_usage_snapshot(lang, &value))
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_tier_usage(_lang: Language) -> Result<UsageSnapshot, String> {
    Ok(UsageSnapshot::default())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_account_activity() -> Result<AccountActivity, String> {
    grpc_json("GET", "/api/account/activity", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_account_activity() -> Result<AccountActivity, String> {
    Ok(AccountActivity::default())
}

#[cfg(target_arch = "wasm32")]
async fn open_billing_portal() -> Result<(), String> {
    let value: serde_json::Value = grpc_json(
        "POST",
        "/api/payment/customer-portal",
        Some("{}".to_string()),
    )
    .await?;
    if let Some(url) = value.get("url").and_then(|item| item.as_str()) {
        let window = web_sys::window().ok_or("No window")?;
        window
            .location()
            .set_href(url)
            .map_err(|_| "Failed to open billing portal".to_string())?;
        return Ok(());
    }
    Err("Missing billing portal url".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn open_billing_portal() -> Result<(), String> {
    Err("Billing portal is only supported in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn update_two_factor_enabled(enabled: bool) -> Result<CurrentUserResponse, String> {
    let body = serde_json::json!({ "two_factor_enabled": enabled });
    grpc_json("PUT", "/api/users/me", Some(body.to_string())).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_two_factor_enabled(_enabled: bool) -> Result<CurrentUserResponse, String> {
    Err("Two-factor settings are only supported in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn create_credential(payload: CredentialCreatePayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _ = grpc_text("POST", "/api/credentials", Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_credential(_payload: CredentialCreatePayload) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn rotate_credential(
    credential_id: &str,
    payload: CredentialRotatePayload,
) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _ = grpc_text(
        "POST",
        &format!("/api/credentials/{credential_id}/rotate"),
        Some(body),
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn rotate_credential(
    _credential_id: &str,
    _payload: CredentialRotatePayload,
) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn revoke_credential(credential_id: &str) -> Result<(), String> {
    let _ = grpc_text("DELETE", &format!("/api/credentials/{credential_id}"), None).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn revoke_credential(_credential_id: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn reveal_credential(credential_id: &str) -> Result<RevealedCredential, String> {
    grpc_json(
        "GET",
        &format!("/api/credentials/{credential_id}/reveal"),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn reveal_credential(_credential_id: &str) -> Result<RevealedCredential, String> {
    Err("Credential reveal is only supported in the web build.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn upsert_risk_limits(payload: RiskLimitPayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _ = grpc_text("POST", "/api/risk/limits", Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn upsert_risk_limits(_payload: RiskLimitPayload) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_risk_limits(
    scope_type: &str,
    scope_id: &str,
    org_id: &str,
) -> Result<RiskLimitResponse, String> {
    let url = if org_id.trim().is_empty() {
        format!("/api/risk/limits?scope_type={scope_type}&scope_id={scope_id}")
    } else {
        format!("/api/risk/limits?scope_type={scope_type}&scope_id={scope_id}&org_id={org_id}")
    };
    grpc_json("GET", &url, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_risk_limits(
    _scope_type: &str,
    _scope_id: &str,
    _org_id: &str,
) -> Result<RiskLimitResponse, String> {
    Ok(RiskLimitResponse::default())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_audit_events() -> Result<Vec<AuditEvent>, String> {
    grpc_json("GET", "/api/audit/events", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_audit_events() -> Result<Vec<AuditEvent>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_order_lifecycle(order_id: &str) -> Result<Vec<OrderEvent>, String> {
    grpc_json("GET", &format!("/api/orders/{order_id}/lifecycle"), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_order_lifecycle(_order_id: &str) -> Result<Vec<OrderEvent>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_report_json(bot_id: &str) -> Result<String, String> {
    let value: serde_json::Value =
        grpc_json("GET", &format!("/api/reports/trades?bot_id={bot_id}"), None).await?;
    serde_json::to_string_pretty(&value).map_err(|err| err.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_report_json(_bot_id: &str) -> Result<String, String> {
    Ok(String::new())
}

#[cfg(target_arch = "wasm32")]
async fn download_report_csv(bot_id: &str) -> Result<(), String> {
    let bytes = grpc_bytes("GET", &format!("/api/reports/trades.csv?bot_id={bot_id}")).await?;
    let array = js_sys::Uint8Array::from(bytes.as_slice());
    let blob = web_sys::Blob::new_with_u8_array_sequence(&js_sys::Array::of1(&array.into()))
        .map_err(|err| format!("{err:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|err| format!("{err:?}"))?;
    let window = web_sys::window().ok_or("No window")?;
    let document = window.document().ok_or("No document")?;
    let element = document
        .create_element("a")
        .map_err(|_| "Failed to create anchor")?;
    let anchor: web_sys::HtmlAnchorElement = element.dyn_into().map_err(|_| "Bad anchor")?;
    anchor.set_href(&url);
    anchor.set_download("trades.csv");
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn download_report_csv(_bot_id: &str) -> Result<(), String> {
    Ok(())
}

fn deserialize_f64_from_any<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Number(number) => Ok(number.as_f64().unwrap_or_default()),
        serde_json::Value::String(text) => Ok(text.parse::<f64>().unwrap_or_default()),
        serde_json::Value::Null => Ok(0.0),
        _ => Ok(0.0),
    }
}

fn deserialize_optional_f64_from_any<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Number(number) => Ok(number.as_f64()),
        serde_json::Value::String(text) => Ok(text.parse::<f64>().ok()),
        serde_json::Value::Null => Ok(None),
        _ => Ok(None),
    }
}

#[cfg(target_arch = "wasm32")]
fn json_to_f64(value: Option<&serde_json::Value>) -> Option<f64> {
    match value {
        Some(serde_json::Value::Number(number)) => number.as_f64(),
        Some(serde_json::Value::String(text)) => text.parse::<f64>().ok(),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
fn load_recent_invoices() -> Vec<RecentInvoice> {
    let Some(window) = web_sys::window() else {
        return Vec::new();
    };
    let Some(storage) = window.local_storage().ok().flatten() else {
        return Vec::new();
    };
    let length = storage.length().ok().unwrap_or(0);
    let mut invoices = Vec::new();
    for idx in 0..length {
        let Some(key) = storage.key(idx).ok().flatten() else {
            continue;
        };
        if !key.starts_with("crypto_invoice_") {
            continue;
        }
        let Some(raw) = storage.get_item(&key).ok().flatten() else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        invoices.push(RecentInvoice {
            invoice_id: key.trim_start_matches("crypto_invoice_").to_string(),
            chain: value
                .get("chain")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
            token_symbol: value
                .get("token_symbol")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
            amount_display: value
                .get("amount_display")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
            recipient: value
                .get("recipient")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
            expires_at: value
                .get("expires_at")
                .and_then(|item| item.as_str())
                .unwrap_or("--")
                .to_string(),
        });
    }
    invoices.sort_by(|a, b| b.expires_at.cmp(&a.expires_at));
    invoices
}

#[cfg(not(target_arch = "wasm32"))]
fn load_recent_invoices() -> Vec<RecentInvoice> {
    Vec::new()
}

fn optional_string(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// True if the broker slug refers to an on-chain DEX/perp where there are no
/// API keys to share — auth happens by signing transactions from a wallet.
/// Mirrors the matcher in `bot_form::broker_requires_credentials`.
fn is_onchain_broker_slug(slug: &str) -> bool {
    matches!(
        slug.trim().to_ascii_lowercase().as_str(),
        "pancakeswap" | "sushiswap" | "onchain" | "gmx_v2"
    )
}

/// EVM chains the platform can route bots through. Polygon comes first
/// because that's the chain we recommend to first-time bot wallets in the
/// broker setup guide (low gas, established liquidity).
fn supported_chains() -> &'static [(&'static str, &'static str)] {
    &[
        ("polygon", "Polygon"),
        ("ethereum", "Ethereum"),
        ("bsc", "BNB Smart Chain"),
        ("arbitrum", "Arbitrum"),
        ("optimism", "Optimism"),
        ("base", "Base"),
    ]
}

/// Per-chain block-explorer info plus the trading contract address, when we
/// have one published. Keeps the `display_name`, the explorer base URL, and
/// (where known) the spender address the user is approving — so the UI can
/// link straight to the verified contract on Polygonscan / Etherscan / etc.
struct ChainExplorerInfo {
    display_name: &'static str,
    explorer_base: &'static str,
    /// The on-chain contract that the AllowanceApprovalCard asks the user to
    /// approve. `None` for chains where the address isn't pinned at the
    /// frontend layer (the wallet-side flow surfaces it before signing).
    spender_address: Option<&'static str>,
}

fn chain_explorer_info(chain: &str) -> ChainExplorerInfo {
    match chain.trim().to_ascii_lowercase().as_str() {
        "polygon" => ChainExplorerInfo {
            display_name: "Polygonscan",
            explorer_base: "https://polygonscan.com",
            spender_address: None,
        },
        "ethereum" => ChainExplorerInfo {
            display_name: "Etherscan",
            explorer_base: "https://etherscan.io",
            spender_address: None,
        },
        "bsc" => ChainExplorerInfo {
            display_name: "BscScan",
            explorer_base: "https://bscscan.com",
            spender_address: None,
        },
        "arbitrum" => ChainExplorerInfo {
            display_name: "Arbiscan",
            explorer_base: "https://arbiscan.io",
            spender_address: None,
        },
        "optimism" => ChainExplorerInfo {
            display_name: "Optimistic Etherscan",
            explorer_base: "https://optimistic.etherscan.io",
            spender_address: None,
        },
        "base" => ChainExplorerInfo {
            display_name: "Basescan",
            explorer_base: "https://basescan.org",
            spender_address: None,
        },
        _ => ChainExplorerInfo {
            display_name: "the network's block explorer",
            explorer_base: "",
            spender_address: None,
        },
    }
}

fn optional_f64(input: &str) -> Option<f64> {
    input.trim().parse::<f64>().ok()
}

// Convert a bot's symbol (which may use formats like "BTC/USDT" or "btc-usdt")
// into a Binance-style symbol ("BTCUSDT") suitable for the historical klines fetch.
fn normalize_chart_symbol(symbol: &str) -> String {
    let upper = symbol.to_ascii_uppercase();
    let stripped: String = upper
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if stripped.is_empty() {
        "BTCUSDT".to_string()
    } else {
        stripped
    }
}

fn optional_i32(input: &str) -> Option<i32> {
    input.trim().parse::<i32>().ok()
}

fn optional_usize(input: &str) -> Option<usize> {
    input.trim().parse::<usize>().ok()
}

fn parse_csv_list(input: &str) -> Option<Vec<String>> {
    let items = input
        .split(',')
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect::<Vec<_>>();
    if items.is_empty() {
        None
    } else {
        Some(items)
    }
}

fn format_optional_f64(value: Option<f64>) -> String {
    value.map(|item| item.to_string()).unwrap_or_default()
}

fn format_optional_i32(value: Option<i32>) -> String {
    value.map(|item| item.to_string()).unwrap_or_default()
}

fn currency(value: f64) -> String {
    format!("${value:.2}")
}

fn optional_currency(value: Option<f64>) -> String {
    value.map(currency).unwrap_or_else(|| "--".to_string())
}

fn signed_currency(value: f64) -> String {
    format!(
        "{sign}${abs:.2}",
        sign = if value >= 0.0 { "+" } else { "-" },
        abs = value.abs()
    )
}

fn signed_percent(value: f64) -> String {
    format!(
        "{sign}{abs:.2}%",
        sign = if value >= 0.0 { "+" } else { "-" },
        abs = value.abs()
    )
}

fn signed_money(value: f64) -> String {
    format!(
        "{sign}${abs:.2}",
        sign = if value >= 0.0 { "+" } else { "-" },
        abs = value.abs()
    )
}

fn percent_from_ratio(value: f64) -> String {
    format!("{:.2}%", value * 100.0)
}

fn optional_decimal(value: Option<f64>) -> String {
    value
        .map(|item| format!("{item:.4}"))
        .unwrap_or_else(|| "--".to_string())
}

fn short_timestamp(value: &str) -> String {
    value.split('T').next().unwrap_or(value).to_string()
}

/// Pill color for a decision-journal action code. Mirrors the analytics
/// "Bot Activity" badges so the two surfaces read the same. SUPPRESSED is
/// tinted purple to flag a genuine near miss (a signal that fired but was
/// gated) distinctly from a routine HOLD.
fn decision_badge_style(action: &str) -> &'static str {
    match action {
        "TRADE" | "ENTER" => "background: rgba(0, 178, 252, 0.105); color: #00b2fc;",
        "EXIT" => "background: rgba(255,112,112,0.15); color: #ff7070;",
        "REBALANCE" => "background: rgba(96,165,250,0.16); color: #60a5fa;",
        "WARMUP" => "background: rgba(250,204,21,0.14); color: #facc15;",
        "SUPPRESSED" => "background: rgba(168,85,247,0.16); color: #c084fc;",
        "ERROR" => "background: rgba(255,112,112,0.22); color: #ff8a8a;",
        _ => "background: rgba(148,163,184,0.14); color: rgba(203,213,225,0.9);",
    }
}

/// Trim a decimal string to at most 4 fractional digits, dropping trailing
/// zeros, for compact indicator display. Non-numeric input passes through.
fn trim_decimal_str(value: &str) -> String {
    match value.parse::<f64>() {
        Ok(parsed) => {
            let formatted = format!("{parsed:.4}");
            let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
            if trimmed.is_empty() { "0".to_string() } else { trimmed.to_string() }
        }
        Err(_) => value.to_string(),
    }
}

/// Compact "what the bot saw" context string for a decision row
/// (recommendation · price · RSI · MA · confidence), skipping empty fields.
fn decision_context(item: &BotDecisionItem) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(rec) = item.recommendation.as_ref().filter(|s| !s.is_empty()) {
        parts.push(rec.to_uppercase());
    }
    if let Some(p) = item.price.as_ref().filter(|s| !s.is_empty()) {
        parts.push(format!("${}", trim_decimal_str(p)));
    }
    if let Some(r) = item.rsi.as_ref().filter(|s| !s.is_empty()) {
        parts.push(format!("RSI {}", trim_decimal_str(r)));
    }
    if let Some(m) = item.trend_ma.as_ref().filter(|s| !s.is_empty()) {
        parts.push(format!("MA {}", trim_decimal_str(m)));
    }
    if let Some(c) = item.confidence.as_ref().filter(|s| !s.is_empty()) {
        parts.push(format!("conf {}", trim_decimal_str(c)));
    }
    if parts.is_empty() { "--".to_string() } else { parts.join(" · ") }
}

/// Compact "YYYY-MM-DD HH:MM" rendering for event timestamps. Falls back to
/// the date (or the raw string) when the value isn't an ISO-8601 datetime.
fn event_timestamp(value: &str) -> String {
    let mut parts = value.splitn(2, 'T');
    let date = parts.next().unwrap_or(value);
    match parts.next() {
        Some(rest) => {
            // Trim seconds / fractional seconds / timezone suffix → keep HH:MM.
            let time: String = rest.chars().take(5).collect();
            format!("{date} {time}")
        }
        None => date.to_string(),
    }
}

fn histogram_range(bucket: &HistogramBucket) -> String {
    format!(
        "{}-{}",
        compact_hist_value(bucket.start),
        compact_hist_value(bucket.end)
    )
}

fn compact_hist_value(value: f64) -> String {
    if value >= 1000.0 {
        format!("{:.1}k", value / 1000.0)
    } else {
        format!("{value:.0}")
    }
}

fn advanced_research_template(symbol: Option<&str>, timeframe: Option<&str>) -> String {
    let mut value: serde_json::Value =
        serde_json::from_str(RESEARCH_ADVANCED_TEMPLATE).unwrap_or_else(|_| serde_json::json!({}));
    if let Some(symbol) = symbol {
        value["symbol"] = serde_json::Value::String(symbol.to_string());
    }
    if let Some(timeframe) = timeframe {
        value["timeframe"] = serde_json::Value::String(timeframe.to_string());
        value["bot"]["indicator_config"]["ml_config"]["data_timeframe"] =
            serde_json::Value::String(timeframe.to_string());
    }
    serde_json::to_string_pretty(&value).unwrap_or_else(|_| RESEARCH_ADVANCED_TEMPLATE.to_string())
}

#[allow(clippy::too_many_arguments)]
fn beginner_research_config(
    symbol: &str,
    timeframe: &str,
    max_candles: Option<usize>,
    initial_balance: f64,
    threshold: f64,
    sensitivity_buy: f64,
    sensitivity_sell: f64,
    broker_fee_bps: f64,
    slippage_bps: f64,
    iterations: usize,
    horizon_steps: usize,
    trades_per_step: f64,
) -> serde_json::Value {
    let mut value: serde_json::Value =
        serde_json::from_str(RESEARCH_ADVANCED_TEMPLATE).unwrap_or_else(|_| serde_json::json!({}));
    value["symbol"] = serde_json::Value::String(symbol.to_string());
    value["timeframe"] = serde_json::Value::String(timeframe.to_string());
    value["max_candles"] = max_candles
        .and_then(|item| serde_json::Number::from_f64(item as f64))
        .map(serde_json::Value::Number)
        .unwrap_or(serde_json::Value::Null);
    value["bot"]["threshold"] = serde_json::json!(threshold);
    value["bot"]["sensitivity_buy"] = serde_json::json!(sensitivity_buy);
    value["bot"]["sensitivity_sell"] = serde_json::json!(sensitivity_sell);
    value["backtest"]["initial_balance"] = serde_json::json!(initial_balance);
    value["backtest"]["broker_fee_bps"] = serde_json::json!(broker_fee_bps);
    value["backtest"]["slippage_bps"] = serde_json::json!(slippage_bps);
    value["monte_carlo"]["initial_balance"] = serde_json::json!(initial_balance);
    value["monte_carlo"]["iterations"] = serde_json::json!(iterations);
    value["monte_carlo"]["horizon_steps"] = serde_json::json!(horizon_steps);
    value["monte_carlo"]["broker_fee_bps"] = serde_json::json!(broker_fee_bps);
    value["monte_carlo"]["slippage_bps"] = serde_json::json!(slippage_bps);
    value["monte_carlo"]["trades_per_step"] = serde_json::json!(trades_per_step);
    value["bot"]["indicator_config"]["ml_config"]["data_timeframe"] =
        serde_json::Value::String(timeframe.to_string());
    value
}

pub mod legacy {
    #[derive(Clone, Debug, PartialEq)]
    pub struct TradingBotData {
        pub id: String,
        pub name: String,
        pub symbol: String,
        pub is_active: bool,
        pub profit: f64,
        pub total_trades: i32,
        pub win_rate: f64,
    }
}

fn available_indicators() -> Vec<IndicatorDescriptor> {
    vec![
        IndicatorDescriptor {
            name: "SMA",
            category: "Trend",
            description: "Simple Moving Average",
        },
        IndicatorDescriptor {
            name: "EMA",
            category: "Trend",
            description: "Exponential Moving Average",
        },
        IndicatorDescriptor {
            name: "MACD",
            category: "Trend",
            description: "Momentum and crossover strength",
        },
        IndicatorDescriptor {
            name: "RSI",
            category: "Momentum",
            description: "Relative Strength Index",
        },
        IndicatorDescriptor {
            name: "VWAP",
            category: "Volume",
            description: "Volume Weighted Average Price",
        },
        IndicatorDescriptor {
            name: "ATR",
            category: "Volatility",
            description: "Average True Range",
        },
        IndicatorDescriptor {
            name: "Bollinger Bands",
            category: "Volatility",
            description: "SMA plus standard deviation bands",
        },
        IndicatorDescriptor {
            name: "Support/Resistance",
            category: "Structure",
            description: "Auto-detected levels",
        },
    ]
}

#[derive(Clone)]
struct MarketplacePack {
    name: &'static str,
    summary: &'static str,
    metrics: &'static str,
    badge: &'static str,
    unlocked: bool,
}

fn marketplace_packs(tier: i32) -> Vec<MarketplacePack> {
    let full_access = tier >= 5;
    vec![
        MarketplacePack {
            name: "Trend capture pack",
            summary: "EMA crossover, volatility guardrails, and breakout confirmation tuned for directional systems.",
            metrics: if tier >= 2 { "Includes ROI bands, drawdown envelope, walk-forward summary, and live readiness score." } else { "Visible metrics: headline ROI and win rate. Advanced optimization stats stay locked." },
            badge: if tier >= 2 { "Available" } else { "Locked metrics" },
            unlocked: tier >= 2,
        },
        MarketplacePack {
            name: "Mean reversion pack",
            summary: "RSI reversal thresholds, VWAP bounce logic, and tighter re-entry controls for range conditions.",
            metrics: if tier >= 3 { "Includes recovery factor, holding-time distribution, and pair-level sensitivity profile." } else { "Visible metrics: overview only. Premium diagnostics unlock from Advanced tier." },
            badge: if tier >= 3 { "Available" } else { "Advanced tier" },
            unlocked: tier >= 3,
        },
        MarketplacePack {
            name: "Fund desk pack",
            summary: "Multi-broker position sizing, execution pacing, and institutional risk fences for managed capital.",
            metrics: "Includes full parameter telemetry, capital efficiency, liquidity stress, and operational drift scoring.",
            badge: if full_access { "Full access" } else { "Fund / Enterprise" },
            unlocked: full_access,
        },
        MarketplacePack {
            name: "Enterprise deployment pack",
            summary: "Research-grade templates, compliance-facing reporting fields, and custom governance checkpoints.",
            metrics: "Includes all marketplace metrics and deployment guidance with no paywall for top-tier accounts.",
            badge: if full_access { "Full access" } else { "Fund / Enterprise" },
            unlocked: full_access,
        },
    ]
}

#[cfg(target_arch = "wasm32")]
async fn fetch_admin_overview(active_bots: usize) -> Result<AdminOverview, String> {
    let users: Vec<AdminUserRow> = rest_json("GET", "/api/vault-9f3c7b/users", None).await?;
    let months: Vec<BusinessMetricMonth> =
        rest_json("GET", "/api/vault-9f3c7b/business-metrics", None)
            .await
            .unwrap_or_default();
    let latest = months.into_iter().next().unwrap_or_default();
    let total_users = users.len();
    let active_users = users.iter().filter(|user| user.is_active).count();
    let trial_conversion = if latest.trials_started > 0 {
        (latest.trials_converted as f64 / latest.trials_started as f64) * 100.0
    } else {
        0.0
    };

    Ok(AdminOverview {
        total_users,
        active_users,
        active_bots,
        revenue_net: latest.revenue_net,
        mrr: latest.mrr,
        arr: latest.arr,
        active_subscriptions: latest.active_subscriptions,
        trial_conversion,
        churn_rate: latest.churn_rate,
        gross_margin: latest.gross_margin,
        month: latest.month,
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_admin_overview(_active_bots: usize) -> Result<AdminOverview, String> {
    Ok(AdminOverview::default())
}

/// Connections tab layout. Scoped by the `cx-` prefix; colours follow the
/// dashboard's existing brand blue and slate text.
const CONNECTIONS_CSS: &str = r#"
.cx { display: grid; gap: 1.6rem; }
.cx section { min-width: 0; }
.cx-head { display: flex; justify-content: space-between; align-items: flex-end; gap: 1rem; flex-wrap: wrap; padding-bottom: 1.1rem; border-bottom: 1px solid rgba(148,163,184,0.12); }
.cx-head h2 { margin: 0; font-size: 1.3rem; color: var(--text-light); letter-spacing: -0.01em; }
.cx-head p { margin: 0.35rem 0 0; color: rgba(148,163,184,0.85); font-size: 0.9rem; line-height: 1.55; max-width: 62ch; }
.cx-stats { display: flex; gap: 0.5rem; flex-wrap: wrap; }
.cx-stat { display: inline-flex; align-items: baseline; gap: 0.4rem; padding: 0.4rem 0.8rem; border-radius: 999px; border: 1px solid rgba(148,163,184,0.2); background: rgba(255,255,255,0.02); font-size: 0.8rem; color: rgba(148,163,184,0.9); }
.cx-stat strong { color: var(--text-light); font-size: 1rem; font-variant-numeric: tabular-nums; }
.cx-stat.on { border-color: rgba(0,178,252,0.35); background: rgba(0,178,252,0.06); }
.cx-stat.on strong { color: var(--accent-brand, #00b2fc); }
.cx-section-title { margin: 0 0 0.75rem; font-size: 0.74rem; font-weight: 700; letter-spacing: 0.09em; text-transform: uppercase; color: rgba(148,163,184,0.85); }
.cx-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(310px, 100%), 1fr)); gap: 0.75rem; }
.cx-card { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 0.6rem 0.8rem; align-items: center; padding: 0.9rem 1rem; border-radius: 14px; border: 1px solid rgba(148,163,184,0.14); background: linear-gradient(180deg, rgba(255,255,255,0.035), rgba(255,255,255,0.01)); transition: border-color 0.15s ease; }
.cx-card:hover { border-color: rgba(0,178,252,0.35); }
.cx-card.off { opacity: 0.6; }
.cx-avatar { width: 40px; height: 40px; border-radius: 12px; display: grid; place-items: center; font-weight: 800; font-size: 1rem; color: #dff4ff; background: rgba(0,178,252,0.14); border: 1px solid rgba(0,178,252,0.3); }
.cx-card.off .cx-avatar { color: rgba(148,163,184,0.9); background: rgba(148,163,184,0.1); border-color: rgba(148,163,184,0.25); }
.cx-name { color: var(--text-light); font-weight: 650; font-size: 0.95rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.cx-meta { color: rgba(148,163,184,0.72); font-size: 0.78rem; margin-top: 0.15rem; display: flex; gap: 0.35rem; align-items: center; flex-wrap: wrap; }
.cx-pill { padding: 0.15rem 0.55rem; border-radius: 999px; font-size: 0.7rem; font-weight: 700; white-space: nowrap; }
.cx-pill.ok { color: var(--accent-brand, #00b2fc); background: rgba(0,178,252,0.09); border: 1px solid rgba(0,178,252,0.25); }
.cx-pill.off { color: #fecaca; background: rgba(64,12,12,0.55); border: 1px solid rgba(248,113,113,0.45); }
.cx-actions { grid-column: 1 / -1; display: flex; gap: 0.4rem; justify-content: flex-end; padding-top: 0.6rem; border-top: 1px solid rgba(148,163,184,0.08); }
.cx-btn { appearance: none; display: inline-flex; align-items: center; gap: 0.4rem; min-height: 32px; padding: 0.3rem 0.8rem; border-radius: 8px; border: 1px solid rgba(148,163,184,0.22); background: transparent; color: var(--text-light); font: inherit; font-size: 0.8rem; font-weight: 600; cursor: pointer; transition: border-color 0.15s ease, background 0.15s ease; }
.cx-btn:hover { border-color: rgba(0,178,252,0.5); background: rgba(0,178,252,0.06); }
.cx-btn.danger { color: #ff8a8a; border-color: rgba(255,100,100,0.28); }
.cx-btn.danger:hover { border-color: rgba(255,100,100,0.5); background: rgba(255,71,87,0.08); }
.cx-btn i { font-size: 0.75rem; }
.cx-empty { display: grid; justify-items: center; text-align: center; gap: 0.35rem; padding: 1.75rem 1rem; border: 1px dashed rgba(148,163,184,0.28); border-radius: 14px; color: rgba(148,163,184,0.82); font-size: 0.88rem; }
.cx-empty i { font-size: 1.4rem; color: rgba(0,178,252,0.75); margin-bottom: 0.2rem; }
.cx-empty strong { color: var(--text-light); font-size: 0.95rem; }
.cx-methods { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr)); gap: 0.75rem; margin-bottom: 1rem; }
.cx-method { appearance: none; text-align: left; display: grid; grid-template-columns: auto 1fr; gap: 0.3rem 0.85rem; align-items: start; padding: 1rem 1.1rem; border-radius: 14px; border: 1px solid rgba(148,163,184,0.2); background: rgba(10,14,22,0.6); color: var(--text-light); font: inherit; cursor: pointer; transition: border-color 0.15s ease, background 0.15s ease; }
.cx-method:hover { border-color: rgba(0,178,252,0.45); }
.cx-method[aria-checked="true"] { border-color: var(--accent-brand, #00b2fc); background: rgba(0,178,252,0.07); box-shadow: inset 0 0 0 1px var(--accent-brand, #00b2fc); }
.cx-method:focus-visible, .cx-btn:focus-visible { outline: 2px solid var(--accent-brand, #00b2fc); outline-offset: 2px; }
.cx-method .ic { grid-row: span 2; width: 40px; height: 40px; border-radius: 10px; display: grid; place-items: center; background: rgba(0,178,252,0.12); color: var(--accent-brand, #00b2fc); }
.cx-method .t { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; font-weight: 700; font-size: 0.95rem; }
.cx-method .b { color: rgba(148,163,184,0.85); font-size: 0.85rem; line-height: 1.5; }
@media (max-width: 520px) {
  .cx-card { grid-template-columns: auto minmax(0, 1fr); }
  .cx-card > .cx-pill { grid-column: 2; justify-self: start; }
  .cx-actions { justify-content: stretch; }
  .cx-actions .cx-btn { flex: 1; justify-content: center; min-height: 44px; }
}
@media (prefers-reduced-motion: reduce) { .cx-card, .cx-btn, .cx-method { transition: none; } }
"#;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn broker_setup_guide_link(language: Language) -> Element {
    rsx! {
        Link {
            to: Route::BrokerApiGuideRoute { lang: language },
            new_tab: true,
            style: "color: #a6e1ff; text-decoration: none; font-weight: 600;",
            { t(language, "dashboard.brokers.setup_guide") }
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn broker_setup_guide_link(_language: Language) -> Element { rsx!() }

/// Bring the workspace section into view after a cockpit shortcut switches it.
fn scroll_to_workspace() {
    #[cfg(target_arch = "wasm32")]
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("dex-workspace"))
    {
        el.scroll_into_view_with_bool(true);
    }
}
