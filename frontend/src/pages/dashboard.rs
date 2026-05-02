#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};

#[cfg(target_arch = "wasm32")]
use dioxus_router::use_navigator;
#[cfg(target_arch = "wasm32")]
use js_sys::Math;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use web_sys::console;

#[cfg(target_arch = "wasm32")]
use crate::app::Route;
#[cfg(target_arch = "wasm32")]
use crate::components::allowance_approval::looks_like_allowance_error;
use crate::components::allowance_approval::AllowanceApprovalCard;
use crate::components::bot_form::{
    BotForm, BotResearchKind, BotResearchRequest, StoredCredentialOption, SupportedBrokerOption,
};
use crate::components::live_candle_graph::{BotRealtimeSnapshot, DataSource, LiveCandleGraph};
use crate::components::market_data::MarketDataWidget;
use crate::components::org_panel::OrgPanel;
use crate::components::strategy_forms::{
    CopyTradingFormCard, DCAFormCard, LimitOrderFormCard, PortfolioFormCard, SniperFormCard,
};
#[cfg(target_arch = "wasm32")]
use crate::grpc;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, dashboard_seo};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_bytes, grpc_json, grpc_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

pub use legacy::TradingBotData;

const RESEARCH_ADVANCED_TEMPLATE: &str = include_str!("./historical_test_config.full.json");

const DASHBOARD_CSS: &str = r#"
                    .dex-shell {
                        max-width: 1600px;
                        margin: 0 auto;
                        padding: 0 clamp(0.55rem, 2.6vw, 1.15rem) 4.25rem;
                        background:
                            radial-gradient(circle at top right, rgba(0, 200, 150, 0.08), transparent 32%),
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
                        background: linear-gradient(90deg, transparent, rgba(0, 200, 150, 0.35), transparent);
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
                            radial-gradient(circle at top right, rgba(0, 200, 150, 0.09), transparent 40%);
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
                        border: 1px solid rgba(0, 200, 150, 0.22);
                        background:
                            linear-gradient(135deg, rgba(0, 200, 150, 0.18), rgba(0, 200, 150, 0.06)),
                            linear-gradient(180deg, rgba(255,255,255,0.04), rgba(255,255,255,0.02));
                        color: #00c896;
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
                        color: #00c896;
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
                        border-color: rgba(0, 200, 150, 0.22);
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
                            radial-gradient(circle at top right, rgba(0, 200, 150, 0.1), transparent 45%);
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
                        border-left: 3px solid rgba(0, 200, 150, 0.45);
                        border-radius: 18px;
                        position: relative;
                        overflow: hidden;
                        transition: border-color 200ms ease, box-shadow 200ms ease, transform 150ms ease;
                    }

                    .dex-stat:hover {
                        border-color: rgba(0, 200, 150, 0.35);
                        border-left-color: rgba(0, 200, 150, 0.8);
                        box-shadow: 0 4px 20px rgba(0, 200, 150, 0.08), 0 0 0 1px rgba(0,200,150,0.08);
                        transform: translateY(-1px);
                    }

                    .dex-stat::after {
                        content: '';
                        position: absolute;
                        inset: 0;
                        background: linear-gradient(135deg, rgba(0,200,150,0.04) 0%, transparent 60%);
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
                        color: #00c896;
                        background: rgba(0, 200, 150, 0.1);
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
                        top: 5.5rem;
                        max-height: calc(100vh - 8rem);
                        overflow-y: auto;
                        scrollbar-width: thin;
                        scrollbar-color: rgba(0,200,150,0.3) transparent;
                    }

                    .dex-create-btn {
                        display: flex;
                        align-items: center;
                        justify-content: flex-start;
                        gap: 0.8rem;
                        width: 100%;
                        padding: 1rem 1.05rem;
                        background:
                            linear-gradient(135deg, rgba(0, 200, 150, 0.22), rgba(0, 200, 150, 0.08)),
                            linear-gradient(180deg, rgba(255,255,255,0.04), rgba(255,255,255,0.02));
                        border: 1px solid rgba(0, 200, 150, 0.28);
                        border-radius: 22px;
                        color: #f8fafc;
                        font-weight: 700;
                        font-size: 0.88rem;
                        cursor: pointer;
                        transition: opacity 150ms ease, transform 100ms ease, box-shadow 150ms ease, border-color 150ms ease;
                        text-align: left;
                        box-shadow: inset 0 0 0 1px rgba(0, 200, 150, 0.08), 0 12px 28px rgba(0,0,0,0.2);
                    }

                    .dex-create-btn:hover {
                        transform: translateY(-1px);
                        border-color: rgba(0, 200, 150, 0.42);
                        box-shadow: inset 0 0 0 1px rgba(0, 200, 150, 0.12), 0 16px 34px rgba(0,0,0,0.24);
                    }

                    .dex-create-plus {
                        width: 42px;
                        height: 42px;
                        border-radius: 14px;
                        border: 1px solid rgba(0, 200, 150, 0.26);
                        background: rgba(255,255,255,0.06);
                        color: #00c896;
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
                        border-color: rgba(0, 200, 150, 0.25);
                        border-left-color: rgba(0, 200, 150, 0.5);
                        background: rgba(0, 200, 150, 0.04);
                        transform: translateX(2px);
                    }

                    .dex-bot-card.is-selected {
                        border-color: rgba(0, 200, 150, 0.4);
                        border-left-color: #00c896;
                        background: rgba(0, 200, 150, 0.07);
                        box-shadow: 0 2px 16px rgba(0, 200, 150, 0.1), inset 0 0 0 1px rgba(0,200,150,0.12);
                    }

                    .dex-bot-card.is-active-bot {
                        border-left-color: rgba(0, 200, 150, 0.7);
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
                        background: #00c896;
                        box-shadow: 0 0 6px #00c896;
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

                    .dex-bot-toggle {
                        width: 100%;
                        padding: 0.5rem 0.8rem;
                        border-radius: 16px;
                        border: none;
                        font-size: 0.76rem;
                        font-weight: 700;
                        cursor: pointer;
                        transition: opacity 120ms ease;
                    }

                    .dex-bot-toggle.start {
                        background: rgba(0, 200, 150, 0.15);
                        color: #00c896;
                        border: 1px solid rgba(0, 200, 150, 0.3);
                    }

                    .dex-bot-toggle.stop {
                        background: rgba(255, 80, 80, 0.12);
                        color: #ff7070;
                        border: 1px solid rgba(255, 80, 80, 0.25);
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
                        background: linear-gradient(135deg, #00c896, #006b50);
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
                        text-shadow: 0 0 20px rgba(0, 200, 150, 0.2);
                    }

                    .dex-live-price.positive { color: #00c896; }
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
                        background: linear-gradient(135deg, rgba(0, 200, 150, 0.16), rgba(0, 200, 150, 0.08));
                        color: #00c896;
                        border-color: rgba(0, 200, 150, 0.3);
                        box-shadow: 0 1px 8px rgba(0, 200, 150, 0.12);
                    }

                    .dex-chart-wrap {
                        background: transparent;
                        border: 0;
                        border-radius: 0;
                        overflow: hidden;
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
                        border-color: rgba(0, 200, 150, 0.2);
                        background: rgba(0, 200, 150, 0.04);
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

                    .dex-ind-val.bullish { color: #00c896; }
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
                        border-color: rgba(0, 200, 150, 0.2);
                        background: rgba(0, 200, 150, 0.04);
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

                    .dex-big-ind-val.bullish { color: #00c896; }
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
                        grid-template-columns: 1.5fr 0.8fr 1fr 1fr 1fr;
                        gap: 0.5rem;
                        padding: 0.7rem 1rem;
                        background: rgba(255,255,255,0.03);
                        border-bottom: 1px solid rgba(255,255,255,0.06);
                        min-width: 42rem;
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
                        grid-template-columns: 1.5fr 0.8fr 1fr 1fr 1fr;
                        gap: 0.5rem;
                        padding: 0.65rem 1rem;
                        border-bottom: 1px solid rgba(255,255,255,0.04);
                        transition: background 120ms ease;
                        min-width: 42rem;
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

                    .dex-history-row span.profit-pos { color: #00c896; }
                    .dex-history-row span.profit-neg { color: #ff7070; }
                    .dex-history-row span.side-buy { color: #00c896; font-weight: 700; }
                    .dex-history-row span.side-sell { color: #ff7070; font-weight: 700; }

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
                        border-color: rgba(0, 200, 150, 0.18);
                    }

                    .dex-trade-card.sell {
                        border-color: rgba(255, 90, 90, 0.18);
                    }

                    .dex-trade-title {
                        font-weight: 700;
                        font-size: 1rem;
                        margin-bottom: 1rem;
                    }

                    .dex-trade-title.buy { color: #00c896; }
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
                        border-color: rgba(0, 200, 150, 0.4);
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
                        background: linear-gradient(135deg, #00c896, #00a07a);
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
                        background: linear-gradient(90deg, rgba(0, 200, 150, 0.45), rgba(77, 208, 225, 0.9));
                    }

                    .dex-workspace {
                        background:
                            radial-gradient(circle at top right, rgba(0, 200, 150, 0.05), transparent 28%),
                            linear-gradient(180deg, rgba(8, 14, 26, 0.97), rgba(5, 10, 20, 0.99));
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 22px;
                        padding: clamp(0.9rem, 3vw, 1.35rem);
                        box-shadow: 0 14px 36px rgba(0,0,0,0.24);
                    }

                    .dex-workspace-tabs {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.45rem;
                        margin-bottom: 1.1rem;
                        padding-bottom: 1rem;
                        border-bottom: 1px solid rgba(255,255,255,0.05);
                        min-width: 0;
                    }

                    .dex-workspace-tab {
                        min-width: 144px;
                        padding: 0.78rem 1.4rem;
                        border-radius: 18px;
                        border: 1px solid rgba(255,255,255,0.07);
                        background: rgba(255,255,255,0.03);
                        color: rgba(148, 163, 184, 0.65);
                        font-weight: 700;
                        font-size: 0.84rem;
                        cursor: pointer;
                        transition: border-color 140ms ease, background 140ms ease, color 140ms ease, box-shadow 140ms ease;
                        letter-spacing: 0.01em;
                        text-align: center;
                        text-decoration: none;
                    }

                    .dex-workspace-tab:hover {
                        border-color: rgba(0, 200, 150, 0.2);
                        background: rgba(255,255,255,0.05);
                        color: #e2e8f0;
                    }

                    .dex-workspace-tab.active {
                        border-color: rgba(0, 200, 150, 0.38);
                        background: linear-gradient(135deg, rgba(0, 200, 150, 0.12), rgba(0, 200, 150, 0.06));
                        color: #00c896;
                        box-shadow: 0 1px 10px rgba(0, 200, 150, 0.1);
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
                        border-color: rgba(0, 200, 150, 0.35);
                        background: rgba(0, 200, 150, 0.08);
                        color: #00c896;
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
                        border-color: rgba(0, 200, 150, 0.45);
                        box-shadow: 0 0 0 3px rgba(0, 200, 150, 0.08);
                        background: rgba(0, 200, 150, 0.03);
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
                        border: 1px solid rgba(0,200,150,0.2);
                        border-radius: 22px;
                        box-shadow: 0 32px 80px rgba(0,0,0,0.5), 0 0 0 1px rgba(0,200,150,0.08);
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
                        background: rgba(0, 200, 150, 0.12);
                        color: #00c896;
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
                        background: rgba(0, 200, 150, 0.07);
                        border: 1px solid rgba(0, 200, 150, 0.2);
                        border-left: 3px solid #00c896;
                        color: #86f1c7;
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

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct HistogramBucket {
    #[serde(default)]
    start: f64,
    #[serde(default)]
    end: f64,
    #[serde(default)]
    count: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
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

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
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
    bot_id: String,
    backtest_name: String,
    initial_balance: f64,
    start_date: String,
    end_date: String,
    parameters: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct MonteCarloCreatePayload {
    bot_id: String,
    simulation_name: String,
    iterations: u32,
    initial_balance: f64,
    parameters: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct CredentialRow {
    credential_id: String,
    broker: String,
    label: String,
    is_active: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct UsageMetric {
    label: &'static str,
    used: i64,
    limit: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct UsageSnapshot {
    tier_label: String,
    resets_at: Option<String>,
    items: Vec<UsageMetric>,
}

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

    let username = use_signal(String::new);
    let user_email = use_signal(String::new);
    let user_tier = use_signal(|| 0);
    let is_admin_user = use_signal(|| false);
    let user_email_verified = use_signal(|| false);
    let user_two_factor_enabled = use_signal(|| false);
    let auth_checked = use_signal(|| cfg!(not(target_arch = "wasm32")));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = &auth_checked;

    let bots = use_signal(Vec::<Bot>::new);
    let brokers = use_signal(Vec::<BrokerInfo>::new);
    let credentials = use_signal(Vec::<CredentialRow>::new);
    let stats = use_signal(Stats::default);
    let indicators = use_signal(Indicators::default);
    let market_data = use_signal(MarketDataState::default);
    let trade_history = use_signal(Vec::<TradeHistoryItem>::new);
    let copy_sources = use_signal(Vec::<CopySource>::new);
    let selected_copy_source_id = use_signal(|| Option::<String>::None);
    let backtests = use_signal(Vec::<BacktestRun>::new);
    let simulations = use_signal(Vec::<MonteCarloRun>::new);
    let admin_overview = use_signal(AdminOverview::default);

    let selected_bot_id = use_signal(|| Option::<String>::None);
    let loading = use_signal(|| false);
    let show_create_bot = use_signal(|| false);
    let show_allowance = use_signal(|| false);
    let mut active_workspace = use_signal(|| "build".to_string());
    let mut chart_interval = use_signal(|| "5m".to_string());

    let create_notice = use_signal(|| Option::<String>::None);
    let metrics_status = use_signal(|| Option::<String>::None);
    let credential_status = use_signal(|| Option::<String>::None);
    let risk_status = use_signal(|| Option::<String>::None);
    let audit_status = use_signal(|| Option::<String>::None);
    let lifecycle_status = use_signal(|| Option::<String>::None);
    let report_status = use_signal(|| Option::<String>::None);
    let admin_status = use_signal(|| Option::<String>::None);
    let research_status = use_signal(|| Option::<String>::None);
    let copytrade_status = use_signal(|| Option::<String>::None);
    let usage_status = use_signal(|| Option::<String>::None);
    let billing_status = use_signal(|| Option::<String>::None);

    let audit_events = use_signal(Vec::<AuditEvent>::new);
    let lifecycle_events = use_signal(Vec::<OrderEvent>::new);
    let report_json = use_signal(|| Option::<String>::None);
    let usage_snapshot = use_signal(UsageSnapshot::default);
    let recent_invoices = use_signal(Vec::<RecentInvoice>::new);
    let mut active_strategy = use_signal(|| "limit".to_string());
    let mut active_operations = use_signal(|| "reports".to_string());
    let bot_performance = use_signal(|| Option::<BotPerformanceResponse>::None);
    let mut active_bot_tab = use_signal(|| "chart".to_string());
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
                    if let Ok(snapshot) = fetch_tier_usage().await {
                        usage_snapshot.set(snapshot);
                        usage_status.set(Some("Usage snapshot loaded.".to_string()));
                    }
                    recent_invoices.set(load_recent_invoices());

                    stats.set(compute_stats(&bot_list));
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
                                Some("Public copy-trading sources loaded.".to_string())
                            }),
                        );
                    } else if default_bot_status.is_some() {
                        copytrade_status.set(default_bot_status);
                    }
                    credential_status.set(Some("Credentials loaded.".to_string()));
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
                    admin_status.set(Some("Loading admin oversight metrics...".to_string()));
                    match fetch_admin_overview(active_bots).await {
                        Ok(next) => {
                            admin_overview.set(next);
                            admin_status.set(Some("Admin metrics live.".to_string()));
                        }
                        Err(err) => admin_status.set(Some(err)),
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

                metrics_status.set(Some(format!("Watching {}", bot.name)));
                research_status.set(Some(format!("Loading research for {}", bot.name)));
                show_allowance.set(is_onchain_live_bot(&bot));

                spawn_local(async move {
                    if let Ok(next) = fetch_bot_indicators(&bot.id).await {
                        indicators.set(next);
                    }
                    if let Ok(next) = fetch_bot_market_snapshot(&bot).await {
                        market_data.set(next);
                    }
                    if let Ok(next) = fetch_trade_history(&bot.id).await {
                        trade_history.set(next);
                    } else {
                        trade_history.set(Vec::new());
                    }
                    match fetch_bot_performance(&bot.id).await {
                        Ok(next) => bot_performance.set(Some(next)),
                        Err(_) => bot_performance.set(None),
                    }
                    match fetch_ml_status(&bot.id).await {
                        Ok(next) => {
                            ml_prediction.set(next.prediction);
                            ml_threshold.set(next.threshold);
                            ml_signal.set(next.signal);
                            ml_status.set(Some(if next.ml_enabled {
                                next.direction
                                    .clone()
                                    .map(|direction| format!("{direction} signal ready"))
                                    .unwrap_or_else(|| "ML model ready".to_string())
                            } else {
                                "ML disabled for this bot".to_string()
                            }));
                            ml_feedback.set(Some(next));
                        }
                        Err(err) => {
                            ml_status.set(Some(format!("ML status unavailable: {err}")));
                            ml_feedback.set(None);
                        }
                    }
                    match fetch_bot_backtests(&bot.id).await {
                        Ok(next) => backtests.set(next),
                        Err(_) => backtests.set(Vec::new()),
                    }
                    match fetch_bot_simulations(&bot.id).await {
                        Ok(next) => simulations.set(next),
                        Err(_) => simulations.set(Vec::new()),
                    }
                    research_status.set(Some("Research data loaded.".to_string()));
                });
            }
        });
    }

    let selected_bot = selected_bot_id
        .read()
        .clone()
        .and_then(|id| bots.read().iter().find(|bot| bot.id == id).cloned())
        .or_else(|| bots.read().first().cloned());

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
    let (strategy_title, strategy_copy) = strategy_explainer(&strategy_key);
    let (operations_title, operations_copy) = operations_explainer(&operation_key);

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
        to_owned![copytrade_status, copy_sources];
        move |source_bot_id: String| {
            #[cfg(target_arch = "wasm32")]
            {
                let mut status = copytrade_status.clone();
                let mut sources = copy_sources.clone();
                spawn_local(async move {
                    match follow_copy_source(&source_bot_id).await {
                        Ok(message) => {
                            status.set(Some(message));
                            if let Ok(next) = fetch_copy_sources().await {
                                sources.set(next);
                            }
                        }
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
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
                    research_status.set(Some("Select a bot before running research.".to_string()));
                    return;
                };

                let parameters = if research_mode.read().as_str() == "advanced" {
                    match serde_json::from_str::<serde_json::Value>(
                        research_advanced_config.read().as_str(),
                    ) {
                        Ok(value) => value,
                        Err(err) => {
                            research_status
                                .set(Some(format!("Advanced config JSON is invalid: {err}")));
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
                    bot_id: bot.id.clone(),
                    backtest_name: name,
                    initial_balance,
                    start_date: research_start_date.read().trim().to_string(),
                    end_date: research_end_date.read().trim().to_string(),
                    parameters,
                };

                research_status.set(Some("Running historical backtest...".to_string()));
                match create_backtest_run(payload).await {
                    Ok(_) => {
                        backtests.set(fetch_bot_backtests(&bot.id).await.unwrap_or_default());
                        simulations.set(fetch_bot_simulations(&bot.id).await.unwrap_or_default());
                        research_status.set(Some("Backtest completed.".to_string()));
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
                    research_status.set(Some("Select a bot before running research.".to_string()));
                    return;
                };

                let parameters = if research_mode.read().as_str() == "advanced" {
                    match serde_json::from_str::<serde_json::Value>(
                        research_advanced_config.read().as_str(),
                    ) {
                        Ok(value) => value,
                        Err(err) => {
                            research_status
                                .set(Some(format!("Advanced config JSON is invalid: {err}")));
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
                    bot_id: bot.id.clone(),
                    simulation_name: name,
                    iterations,
                    initial_balance,
                    parameters,
                };

                research_status.set(Some("Running Monte Carlo simulation...".to_string()));
                match create_monte_carlo_run(payload).await {
                    Ok(_) => {
                        backtests.set(fetch_bot_backtests(&bot.id).await.unwrap_or_default());
                        simulations.set(fetch_bot_simulations(&bot.id).await.unwrap_or_default());
                        research_status.set(Some("Monte Carlo simulation completed.".to_string()));
                    }
                    Err(err) => research_status.set(Some(err)),
                }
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
                spawn_local(async move {
                    let Some(bot) = selected_bot.as_ref() else {
                        research_status.set(Some(
                            "Select a bot in the sidebar before running research from the form."
                                .to_string(),
                        ));
                        return;
                    };
                    let parameters = if let Some(advanced) = req.advanced_payload.as_ref() {
                        match serde_json::from_str::<serde_json::Value>(advanced) {
                            Ok(value) => value,
                            Err(err) => {
                                research_status
                                    .set(Some(format!("Advanced payload JSON is invalid: {err}")));
                                return;
                            }
                        }
                    } else {
                        match crate::components::bot_form::bot_payload_from_form(&req.form) {
                            Ok(value) => value,
                            Err(err) => {
                                research_status.set(Some(format!(
                                    "Form parameters could not be serialized: {err}"
                                )));
                                return;
                            }
                        }
                    };
                    let initial_balance = parameters
                        .get("initial_balance")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(10_000.0);
                    match req.kind {
                        BotResearchKind::Backtest => {
                            let start = chrono_today_offset_days(-90);
                            let end = chrono_today_offset_days(0);
                            let payload = BacktestCreatePayload {
                                bot_id: bot.id.clone(),
                                backtest_name: format!("{} backtest (form)", bot.name),
                                initial_balance,
                                start_date: start,
                                end_date: end,
                                parameters,
                            };
                            research_status
                                .set(Some("Running backtest with form parameters...".to_string()));
                            match create_backtest_run(payload).await {
                                Ok(_) => {
                                    backtests.set(
                                        fetch_bot_backtests(&bot.id).await.unwrap_or_default(),
                                    );
                                    simulations.set(
                                        fetch_bot_simulations(&bot.id).await.unwrap_or_default(),
                                    );
                                    research_status.set(Some("Backtest completed.".to_string()));
                                }
                                Err(err) => research_status.set(Some(err)),
                            }
                        }
                        BotResearchKind::MonteCarlo => {
                            let payload = MonteCarloCreatePayload {
                                bot_id: bot.id.clone(),
                                simulation_name: format!("{} simulation (form)", bot.name),
                                iterations: 100,
                                initial_balance,
                                parameters,
                            };
                            research_status.set(Some(
                                "Running Monte Carlo with form parameters...".to_string(),
                            ));
                            match create_monte_carlo_run(payload).await {
                                Ok(_) => {
                                    backtests.set(
                                        fetch_bot_backtests(&bot.id).await.unwrap_or_default(),
                                    );
                                    simulations.set(
                                        fetch_bot_simulations(&bot.id).await.unwrap_or_default(),
                                    );
                                    research_status
                                        .set(Some("Monte Carlo simulation completed.".to_string()));
                                }
                                Err(err) => research_status.set(Some(err)),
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
        to_owned![bots, stats, selected_bot_id, show_allowance, loading];
        move |(bot_id, start): (String, bool)| {
            #[cfg(target_arch = "wasm32")]
            {
                console::log_1(&format!("Toggle bot {} to {}", bot_id, start).into());
                spawn_local(async move {
                    loading.set(true);
                    let result = if start {
                        grpc::start_bot(&bot_id).await
                    } else {
                        grpc::stop_bot(&bot_id).await
                    };
                    if let Err(err) = result {
                        if start && looks_like_allowance_error(&err) {
                            show_allowance.set(true);
                        }
                    }
                    let bot_list = fetch_bots().await.unwrap_or_default();
                    selected_bot_id.set(Some(bot_id));
                    stats.set(compute_stats(&bot_list));
                    bots.set(bot_list);
                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (&bot_id, start);
            }
        }
    };

    let refresh_credentials = {
        to_owned![credentials, credential_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                credential_status.set(Some("Loading credentials...".to_string()));
                match fetch_credentials().await {
                    Ok(items) => {
                        credentials.set(items);
                        credential_status.set(Some("Credentials loaded.".to_string()));
                    }
                    Err(err) => credential_status.set(Some(err)),
                }
            });
        }
    };

    let create_credential_action = {
        to_owned![
            credential_broker,
            credential_label,
            credential_api_key,
            credential_secret_key,
            credential_passphrase,
            credential_status,
            credentials
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let payload = CredentialCreatePayload {
                    broker: credential_broker.read().trim().to_string(),
                    label: credential_label.read().trim().to_string(),
                    api_key: credential_api_key.read().trim().to_string(),
                    secret_key: credential_secret_key.read().trim().to_string(),
                    passphrase: optional_string(credential_passphrase.read().as_str()),
                };
                credential_status.set(Some("Creating credential...".to_string()));
                match create_credential(payload).await {
                    Ok(_) => match fetch_credentials().await {
                        Ok(items) => {
                            credentials.set(items);
                            credential_broker.set(String::new());
                            credential_label.set(String::new());
                            credential_api_key.set(String::new());
                            credential_secret_key.set(String::new());
                            credential_passphrase.set(String::new());
                            credential_status.set(Some("Credential created.".to_string()));
                        }
                        Err(err) => credential_status.set(Some(err)),
                    },
                    Err(err) => credential_status.set(Some(err)),
                }
            });
        }
    };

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
                    credential_status.set(Some("Credential ID is required.".to_string()));
                    return;
                }
                let payload = CredentialRotatePayload {
                    api_key: rotate_api_key.read().trim().to_string(),
                    secret_key: rotate_secret_key.read().trim().to_string(),
                    passphrase: optional_string(rotate_passphrase.read().as_str()),
                };
                credential_status.set(Some("Rotating credential...".to_string()));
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
                    .and_then(|window| window.confirm_with_message("Revoke this credential?").ok())
                    .unwrap_or(false);
                if !confirmed {
                    credential_status.set(Some("Credential revoke cancelled.".to_string()));
                    return;
                }
                spawn_local(async move {
                    credential_status.set(Some("Revoking credential...".to_string()));
                    match revoke_credential(&credential_id).await {
                        Ok(_) => match fetch_credentials().await {
                            Ok(items) => {
                                credentials.set(items);
                                credential_status.set(Some("Credential revoked.".to_string()));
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
                risk_status.set(Some("Saving risk limits...".to_string()));
                match upsert_risk_limits(payload).await {
                    Ok(_) => risk_status.set(Some("Risk limits saved.".to_string())),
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
                risk_status.set(Some("Loading risk limits...".to_string()));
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
                        risk_status.set(Some("Risk limits loaded.".to_string()));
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
                audit_status.set(Some("Loading audit events...".to_string()));
                match fetch_audit_events().await {
                    Ok(items) => {
                        audit_events.set(items);
                        audit_status.set(Some("Audit events loaded.".to_string()));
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
                usage_status.set(Some("Loading usage snapshot...".to_string()));
                match fetch_tier_usage().await {
                    Ok(snapshot) => {
                        usage_snapshot.set(snapshot);
                        usage_status.set(Some("Usage snapshot loaded.".to_string()));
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
                billing_status.set(Some("Opening billing portal...".to_string()));
                match open_billing_portal().await {
                    Ok(_) => billing_status.set(Some("Billing portal opened.".to_string())),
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
                    lifecycle_status.set(Some("Order ID is required.".to_string()));
                    return;
                }
                lifecycle_status.set(Some("Loading order lifecycle...".to_string()));
                match fetch_order_lifecycle(&order_id).await {
                    Ok(items) => {
                        lifecycle_events.set(items);
                        lifecycle_status.set(Some("Order lifecycle loaded.".to_string()));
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
                    report_status.set(Some("Bot ID is required.".to_string()));
                    return;
                }
                report_status.set(Some("Loading report...".to_string()));
                match fetch_report_json(&bot_id).await {
                    Ok(json) => {
                        report_json.set(Some(json));
                        report_status.set(Some("Report loaded.".to_string()));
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
                    report_status.set(Some("Bot ID is required.".to_string()));
                    return;
                }
                report_status.set(Some("Downloading CSV...".to_string()));
                match download_report_csv(&bot_id).await {
                    Ok(_) => report_status.set(Some("CSV download started.".to_string())),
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
                let navigator = navigator.clone();
                spawn_local(async move {
                    crate::components::auth_panel::logout_current_session().await;
                    let _ = navigator;
                    crate::components::auth_panel::redirect_to_home(language);
                });
            }
        }
    };

    let execute_buy = {
        to_owned![buy_amount, buy_status, selected_bot_id];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            console::log_1(&"Execute buy clicked".into());
            let bot_id = selected_bot_id.read().clone().unwrap_or_default();
            let amount = buy_amount.read().trim().to_string();
            if bot_id.is_empty() {
                buy_status.set(Some("No bot selected.".to_string()));
                return;
            }
            if amount.is_empty() {
                buy_status.set(Some("Enter an amount to buy.".to_string()));
                return;
            }
            buy_status.set(Some(format!("Buy order submitted: {} units", amount)));
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let body = format!(
                    r#"{{"bot_id":"{}","side":"buy","quantity":"{}"}}"#,
                    bot_id, amount
                );
                match grpc_text("POST", "/api/bots/manual-order", Some(body)).await {
                    Ok(_) => buy_status.set(Some(format!("Buy order placed: {} units.", amount))),
                    Err(err) => buy_status.set(Some(format!("Buy error: {}", err))),
                }
            });
        }
    };

    let execute_sell = {
        to_owned![sell_amount, sell_status, selected_bot_id];
        move |_| {
            let bot_id = selected_bot_id.read().clone().unwrap_or_default();
            let amount = sell_amount.read().trim().to_string();
            if bot_id.is_empty() {
                sell_status.set(Some("No bot selected.".to_string()));
                return;
            }
            if amount.is_empty() {
                sell_status.set(Some("Enter an amount to sell.".to_string()));
                return;
            }
            sell_status.set(Some(format!("Sell order submitted: {} units", amount)));
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let body = format!(
                    r#"{{"bot_id":"{}","side":"sell","quantity":"{}"}}"#,
                    bot_id, amount
                );
                match grpc_text("POST", "/api/bots/manual-order", Some(body)).await {
                    Ok(_) => sell_status.set(Some(format!("Sell order placed: {} units.", amount))),
                    Err(err) => sell_status.set(Some(format!("Sell error: {}", err))),
                }
            });
        }
    };

    let bot_tab_key = active_bot_tab.read().clone();
    let workspace_panel = if workspace_key == "build" {
        rsx! {
            div {
                div { class: "dex-section-title", style: "margin-bottom: 0.65rem;", "Build a new trading bot" }
                BotForm {
                    on_created: on_created,
                    on_research: bot_form_research.clone(),
                    credentials: credential_options.clone(),
                    brokers: broker_options.clone(),
                }
            }
        }
    } else if workspace_key == "automation" {
        rsx! {
            div {
                div { class: "dex-subtab-bar",
                    button {
                        r#type: "button",
                        class: if strategy_key == "limit" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("limit".to_string()),
                        "Limit"
                    }
                    button {
                        r#type: "button",
                        class: if strategy_key == "dca" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("dca".to_string()),
                        "DCA"
                    }
                    button {
                        r#type: "button",
                        class: if strategy_key == "copy" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("copy".to_string()),
                        "Copy Trade"
                    }
                    button {
                        r#type: "button",
                        class: if strategy_key == "sniper" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("sniper".to_string()),
                        "Sniper"
                    }
                    button {
                        r#type: "button",
                        class: if strategy_key == "portfolio" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_strategy.set("portfolio".to_string()),
                        "Portfolio"
                    }
                }
                {
                    match strategy_key.as_str() {
                        "limit" => LimitOrderFormCard(),
                        "dca" => DCAFormCard(),
                        "copy" => CopyTradingFormCard(),
                        "sniper" => SniperFormCard(),
                        _ => PortfolioFormCard(),
                    }
                }
            }
        }
    } else if workspace_key == "operations" {
        rsx! {
            div {
                div { class: "dex-subtab-bar",
                    button {
                        r#type: "button",
                        class: if operation_key == "reports" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("reports".to_string()),
                        "Reports"
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "audit" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("audit".to_string()),
                        "Audit"
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "usage" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("usage".to_string()),
                        "Usage"
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "security" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("security".to_string()),
                        "Security"
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "lifecycle" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("lifecycle".to_string()),
                        "Lifecycle"
                    }
                    button {
                        r#type: "button",
                        class: if operation_key == "credentials" { "dex-subtab active" } else { "dex-subtab" },
                        onclick: move |_| active_operations.set("credentials".to_string()),
                        "Credentials"
                    }
                    if is_enterprise_user {
                        button {
                            r#type: "button",
                            class: if operation_key == "risk" { "dex-subtab active" } else { "dex-subtab" },
                            onclick: move |_| active_operations.set("risk".to_string()),
                            "Risk"
                        }
                    }
                }
                if operation_key == "audit" {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", "Audit Events" }
                        button { r#type: "button", class: "dex-workspace-tab", onclick: refresh_audit_action, "Refresh" }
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
                            div { class: "dex-section-title", "Plan Usage" }
                            button { r#type: "button", class: "dex-workspace-tab", onclick: refresh_usage_action, "Refresh" }
                        }
                        if let Some(status) = usage_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-top: 0.4rem;", "{status}" }
                        }
                        if !usage_snapshot.read().tier_label.is_empty() {
                            div { style: "margin-top: 0.55rem; color: #f8fafc; font-weight: 700;", "Tier: {usage_snapshot.read().tier_label}" }
                        }
                        div { class: "dex-form-grid", style: "margin-top: 0.75rem;" ,
                            for item in usage_snapshot.read().items.iter() {
                                div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02);" ,
                                    div { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em;", "{item.label}" }
                                    div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.25rem;", "{item.used} / {item.limit}" }
                                }
                            }
                        }
                    }
                } else if operation_key == "security" {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", "Security And Billing" }
                        if let Some(status) = billing_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-top: 0.35rem;", "{status}" }
                        }
                        div { class: "dex-form-grid", style: "margin-top: 0.75rem;" ,
                            div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02);" ,
                                div { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em;", "Email" }
                                div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.25rem;", "{user_email.read()}" }
                            }
                            div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02);" ,
                                div { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em;", "Email verification" }
                                div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.25rem;", if *user_email_verified.read() { "Verified" } else { "Pending" } }
                            }
                            div { style: "padding: 0.8rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02);" ,
                                div { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em;", "2FA" }
                                div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.25rem;", if *user_two_factor_enabled.read() { "Enabled" } else { "Disabled" } }
                            }
                        }
                        div { style: "display: flex; gap: 0.6rem; margin-top: 0.8rem; flex-wrap: wrap;" ,
                            a {
                                class: "dex-workspace-tab",
                                href: format!("/{}/profile", language.as_path()),
                                "Manage MFA In Profile"
                            }
                            button { r#type: "button", class: "dex-workspace-tab active", onclick: open_billing_portal_action, disabled: *billing_portal_loading.read(), { if *billing_portal_loading.read() { "Opening billing..." } else { "Open Billing Portal" } } }
                        }
                        div { style: "margin-top: 1rem; display: grid; gap: 0.65rem;" ,
                            for invoice in recent_invoices.read().iter() {
                                a {
                                    href: format!("/{}/payment/crypto/{}", language.as_path(), invoice.invoice_id),
                                    style: "display: block; padding: 0.75rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.02); text-decoration: none;",
                                    div { style: "color: #f8fafc; font-weight: 700;", "{invoice.token_symbol} on {invoice.chain}" }
                                    div { style: "color: rgba(148,163,184,0.7); margin-top: 0.25rem;", "{invoice.amount_display}" }
                                    div { style: "color: rgba(148,163,184,0.55); margin-top: 0.2rem; font-size: 0.8rem;", "{invoice.invoice_id} | expires {invoice.expires_at}" }
                                }
                            }
                            if recent_invoices.read().is_empty() {
                                div { style: "color: rgba(148,163,184,0.6); font-size: 0.82rem;", "No recent local crypto invoices found in this browser yet." }
                            }
                        }
                    }
                } else if operation_key == "lifecycle" {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", "Order Lifecycle" }
                        input { class: "dex-form-control", r#type: "text", placeholder: "Order ID", value: "{lifecycle_order_id.read()}", oninput: move |evt| lifecycle_order_id.set(evt.value()) }
                        div { style: "margin-top: 0.5rem;",
                            button { r#type: "button", class: "dex-workspace-tab", onclick: load_lifecycle_action, "Load" }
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
                } else if operation_key == "credentials" {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", "Credential Vault" }
                        if let Some(status) = credential_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.4rem;", "{status}" }
                        }
                        div { class: "dex-form-grid",
                            input { class: "dex-form-control", r#type: "text", placeholder: "Broker", value: "{credential_broker.read()}", oninput: move |evt| credential_broker.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "Label", value: "{credential_label.read()}", oninput: move |evt| credential_label.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "password", placeholder: "API Key", value: "{credential_api_key.read()}", oninput: move |evt| credential_api_key.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "password", placeholder: "Secret Key", value: "{credential_secret_key.read()}", oninput: move |evt| credential_secret_key.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "Passphrase (optional)", value: "{credential_passphrase.read()}", oninput: move |evt| credential_passphrase.set(evt.value()) }
                        }
                        div { style: "display: flex; gap: 0.5rem; margin-top: 0.6rem; flex-wrap: wrap;",
                            button { r#type: "button", class: "dex-workspace-tab active", onclick: create_credential_action, "Create Credential" }
                            button { r#type: "button", class: "dex-workspace-tab", onclick: move |_| refresh_credentials(()), "Refresh" }
                            button { r#type: "button", class: "dex-workspace-tab", onclick: rotate_credential_action, "Rotate Selected" }
                        }
                        div { class: "dex-form-grid", style: "margin-top: 0.7rem;" ,
                            input { class: "dex-form-control", r#type: "text", placeholder: "Credential ID to rotate", value: "{rotate_credential_id.read()}", oninput: move |evt| rotate_credential_id.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "password", placeholder: "New API Key", value: "{rotate_api_key.read()}", oninput: move |evt| rotate_api_key.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "password", placeholder: "New Secret Key", value: "{rotate_secret_key.read()}", oninput: move |evt| rotate_secret_key.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "New Passphrase (optional)", value: "{rotate_passphrase.read()}", oninput: move |evt| rotate_passphrase.set(evt.value()) }
                        }
                        for item in credentials.read().iter() {
                            div { style: "padding: 0.4rem 0; border-bottom: 1px solid rgba(255,255,255,0.04); font-size: 0.82rem; color: #e2e8f0;",
                                "{item.label} · {item.broker} · {item.credential_id}"
                                if item.is_active {
                                    button {
                                        r#type: "button",
                                        class: "dex-workspace-tab",
                                        style: "color: #ff7070; border-color: rgba(255,100,100,0.25); margin-left: 0.5rem; padding: 0.2rem 0.5rem; font-size: 0.72rem;",
                                        onclick: {
                                            let cid = item.credential_id.clone();
                                            move |_| revoke_credential_action(cid.clone())
                                        },
                                        "Revoke"
                                    }
                                }
                            }
                        }
                    }
                } else if operation_key == "risk" && is_enterprise_user {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", "Risk Controls" }
                        if let Some(status) = risk_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.4rem;", "{status}" }
                        }
                        div { class: "dex-form-grid",
                            input { class: "dex-form-control", r#type: "text", placeholder: "Scope type", value: "{risk_scope_type.read()}", oninput: move |evt| risk_scope_type.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "Scope ID", value: "{risk_scope_id.read()}", oninput: move |evt| risk_scope_id.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "Max position size", value: "{risk_max_position_size.read()}", oninput: move |evt| risk_max_position_size.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "Max daily loss", value: "{risk_max_daily_loss.read()}", oninput: move |evt| risk_max_daily_loss.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "Max leverage", value: "{risk_max_leverage.read()}", oninput: move |evt| risk_max_leverage.set(evt.value()) }
                            input { class: "dex-form-control", r#type: "text", placeholder: "Max open orders", value: "{risk_max_open_orders.read()}", oninput: move |evt| risk_max_open_orders.set(evt.value()) }
                        }
                        label { style: "display: flex; gap: 0.4rem; margin-top: 0.5rem; color: rgba(148,163,184,0.7); font-size: 0.83rem; align-items: center;",
                            input { r#type: "checkbox", checked: *risk_kill_switch.read(), onclick: move |_| { let n = !*risk_kill_switch.peek(); risk_kill_switch.set(n); } }
                            "Kill switch"
                        }
                        label { style: "display: flex; gap: 0.4rem; margin-top: 0.35rem; color: rgba(148,163,184,0.7); font-size: 0.83rem; align-items: center;",
                            input { r#type: "checkbox", checked: *risk_paused.read(), onclick: move |_| { let n = !*risk_paused.peek(); risk_paused.set(n); } }
                            "Pause trading"
                        }
                        div { style: "display: flex; gap: 0.5rem; margin-top: 0.6rem; flex-wrap: wrap;",
                            button { r#type: "button", class: "dex-workspace-tab", onclick: load_risk_limits_action, "Load Limits" }
                            button { r#type: "button", class: "dex-workspace-tab active", onclick: save_risk_limits_action, "Save Limits" }
                        }
                    }
                } else {
                    div { class: "dex-indicator-panel",
                        div { class: "dex-section-title", "Bot Reports" }
                        if let Some(status) = report_status.read().clone() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.4rem;", "{status}" }
                        }
                        input { class: "dex-form-control", r#type: "text", placeholder: "Bot ID", value: "{report_bot_id.read()}", oninput: move |evt| report_bot_id.set(evt.value()) }
                        div { style: "display: flex; gap: 0.5rem; margin-top: 0.6rem; flex-wrap: wrap;",
                            button { r#type: "button", class: "dex-workspace-tab", onclick: fetch_report_action, "Preview" }
                            button { r#type: "button", class: "dex-workspace-tab active", onclick: download_report_action, "Download CSV" }
                        }
                        if let Some(json) = report_json.read().clone() {
                            textarea { class: "dex-form-control", rows: "8", readonly: true, value: "{json}", style: "margin-top: 0.5rem; font-family: 'IBM Plex Mono', monospace; font-size: 0.78rem;" }
                        }
                    }
                }
            }
        }
    } else if workspace_key == "marketplace" {
        rsx! {
            div {
                div { class: "dex-section-title", "Strategy Marketplace" }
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
                                    style: if pack.unlocked { "color: #00c896;" } else { "color: rgba(148,163,184,0.4);" },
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
            button { r#type: "button", class: "dex-create-btn", onclick: open_create,
                span { class: "dex-create-plus", "+" }
                span { class: "dex-create-copy",
                    span { class: "dex-create-title", "Create Bot" }
                    span { class: "dex-create-subtitle", "Launch New Strategy" }
                }
            }
            if *loading.read() {
                div { style: "color: rgba(148,163,184,0.6); font-size: 0.83rem; text-align: center; padding: 0.5rem;", "Loading..." }
            } else if bots.read().is_empty() {
                div { style: "color: rgba(148,163,184,0.5); font-size: 0.82rem; text-align: center; padding: 1rem 0;",
                    "No bots yet. Create one above."
                }
            } else {
                for bot in bots.read().iter().cloned() {
                    {
                        let is_sel = selected_bot_id.read().as_deref() == Some(bot.id.as_str());
                        let bot_id_click = bot.id.clone();
                        let rsi_str = indicators.read().rsi
                            .filter(|_| is_sel)
                            .map(|v| format!("{:.1}", v))
                            .unwrap_or_else(|| "--".to_string());
                        let macd_str = indicators.read().macd
                            .filter(|_| is_sel)
                            .map(|v| format!("{:.4}", v))
                            .unwrap_or_else(|| "--".to_string());
                        let ema_str = indicators.read().ema
                            .filter(|_| is_sel)
                            .map(|v| format!("{:.2}", v))
                            .unwrap_or_else(|| "--".to_string());
                        let signal_str = indicators.read().recommendation
                            .clone()
                            .filter(|_| is_sel)
                            .unwrap_or_else(|| "--".to_string());
                        let pnl_str = format!("${:.2}", bot.profit.unwrap_or(0.0));
                        let win_str = bot_win_rate(&bot);
                        let broker_str = bot.broker.clone().unwrap_or_else(|| "—".to_string());
                        rsx! {
                            div {
                                class: if is_sel { "dex-bot-card is-selected" } else if bot.is_active { "dex-bot-card is-active-bot" } else { "dex-bot-card" },
                                onclick: {
                                    let mut sel = selected_bot_id.clone();
                                    let mut tab = active_bot_tab.clone();
                                    move |_| {
                                        sel.set(Some(bot_id_click.clone()));
                                        tab.set("chart".to_string());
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
                                    class: if bot.is_active { "dex-bot-toggle stop" } else { "dex-bot-toggle start" },
                                    onclick: {
                                        let bot_id_toggle = bot.id.clone();
                                        let is_active = bot.is_active;
                                        move |evt| {
                                            evt.stop_propagation();
                                            on_toggle_bot((bot_id_toggle.clone(), !is_active));
                                        }
                                    },
                                    { if bot.is_active { "Stop Bot" } else { "Start Bot" } }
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
            .map(|v| if v >= 0.0 { "#00c896" } else { "#ff7070" })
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
            "Simulation"
        } else {
            "Live"
        };
        let broker_label = bot.broker.clone().unwrap_or_else(|| "—".to_string());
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
                div { class: "dex-empty-state", style: "min-height: 80px;",
                    div { class: "dex-empty-icon", "Select" }
                    span { "Select a trading bot from the left panel to begin" }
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

    let bot_tab_panel = if bot_tab_key == "chart" {
        rsx! {
            div { class: "dex-chart-wrap",
                div {
                    style: "display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin-bottom: 0.75rem;",
                    span {
                        style: "color: var(--text-muted); font-size: 0.74rem; text-transform: uppercase; letter-spacing: 0.05em; font-weight: 700; margin-right: 0.2rem;",
                        "Active bots"
                    }
                    if active_bots_for_selector.is_empty() {
                        span { style: "color: rgba(148,163,184,0.65); font-size: 0.82rem;",
                            "No active bots — start one from the left sidebar to see its candles."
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
                                        span { style: "width: 0.55rem; height: 0.55rem; border-radius: 50%; background: #00c896;" }
                                        span { "{label}" }
                                        span { style: "color: rgba(148,163,184,0.72); font-size: 0.74rem;", "{symbol}" }
                                    }
                                }
                            }
                        }
                    }
                }
                LiveCandleGraph {
                    source: chart_source,
                    height: 520,
                    pro: true,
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
                        div { class: "dex-ind-lbl", "Buy Str." }
                        div { class: "dex-ind-val", { indicators.read().buy_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                    }
                    div { class: "dex-ind-chip",
                        div { class: "dex-ind-lbl", "Signal" }
                        div { class: "dex-ind-val",
                            style: {
                                let rec = indicators.read().recommendation.clone().unwrap_or_default();
                                if rec.to_lowercase().contains("buy") { "color: #00c896;" }
                                else if rec.to_lowercase().contains("sell") { "color: #ff7070;" }
                                else { "" }
                            },
                            { indicators.read().recommendation.clone().unwrap_or_else(|| "--".to_string()) }
                        }
                    }
                }
                div { class: "dex-indicator-panel", style: "margin-top: 0.9rem; border: 1px solid rgba(0,182,133,0.30); background: linear-gradient(180deg, rgba(0,182,133,0.04) 0%, rgba(15,23,42,0.55) 100%);",
                    div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 0.6rem;",
                        div {
                            div { style: "display: flex; align-items: center; gap: 0.5rem;",
                                span { style: "font-size: 1.2rem;", "👥" }
                                div { class: "dex-section-title", style: "margin: 0;", "Copy a Trader" }
                            }
                            div { style: "color: rgba(148,163,184,0.78); font-size: 0.82rem; margin-top: 0.25rem;",
                                "Mirror a proven trader's positions into your account in one click."
                            }
                        }
                        a { href: "/copy-trading",
                            style: "padding: 0.55rem 1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; text-decoration: none; font-size: 0.88rem; white-space: nowrap;",
                            "Browse all leaders →"
                        }
                    }
                    if let Some(status) = copytrade_status.read().clone() {
                        div { style: "color: rgba(148,163,184,0.78); font-size: 0.78rem; margin-bottom: 0.6rem;", "{status}" }
                    }
                    div { class: "dex-indicators-grid",
                        for leader in featured_copy_leaders().iter() {
                            div { class: "dex-big-ind",
                                div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.5rem;",
                                    div { class: "dex-big-ind-lbl", "{leader.handle}" }
                                    span { style: format!("font-size: 0.7rem; padding: 0.12rem 0.5rem; border-radius: 999px; border: 1px solid {}; color: {};", leader.risk_color, leader.risk_color),
                                        "{leader.risk_label}"
                                    }
                                }
                                div { class: "dex-big-ind-val", style: "color: #9ef8c7;", "{leader.return_str}" }
                                div { class: "dex-big-ind-sub", "{leader.style}" }
                                div { style: "display: flex; gap: 0.4rem; flex-wrap: wrap; margin-top: 0.6rem;" ,
                                    span { class: "dex-chip", style: "padding: 0.35rem 0.5rem;", "Max DD {leader.dd_str}" }
                                    span { class: "dex-chip", style: "padding: 0.35rem 0.5rem;", "Win {leader.win_str}" }
                                    span { class: "dex-chip", style: "padding: 0.35rem 0.5rem;", "Sharpe {leader.sharpe_str}" }
                                }
                                a { href: "/copy-trading",
                                    style: "display: block; text-align: center; margin-top: 0.75rem; padding: 0.5rem 0.7rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; text-decoration: none; font-size: 0.85rem;",
                                    "Copy with one click"
                                }
                            }
                        }
                    }
                    if !copy_sources.read().is_empty() {
                        div { style: "margin-top: 0.85rem; padding-top: 0.85rem; border-top: 1px solid rgba(148,163,184,0.18);",
                            div { style: "color: rgba(148,163,184,0.7); font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.04em; margin-bottom: 0.5rem;",
                                "Live public sources"
                            }
                            div { class: "dex-indicators-grid",
                                for source in copy_sources.read().iter() {
                                    {
                                        let source_id = source.bot_id.clone();
                                        let button_copy = follow_public_source.clone();
                                        rsx! {
                                            div { class: "dex-big-ind",
                                                div { class: "dex-big-ind-lbl", "{source.name}" }
                                                div { class: "dex-big-ind-val", "{source.symbol}" }
                                                div { class: "dex-big-ind-sub", "{source.description}" }
                                                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-top: 0.75rem;" ,
                                                    span { class: "dex-chip", style: "padding: 0.4rem 0.55rem;", "Win {source.win_rate:.1}%" }
                                                    span { class: "dex-chip", style: "padding: 0.4rem 0.55rem;", "Trades {source.total_trades}" }
                                                    span { class: "dex-chip", style: "padding: 0.4rem 0.55rem;", "P&L ${source.profit:.2}" }
                                            }
                                            button {
                                                class: "dex-workspace-tab active",
                                                style: "margin-top: 0.85rem;",
                                                onclick: move |_| button_copy(source_id.clone()),
                                                "Copy With One Click"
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
    } else if bot_tab_key == "analytics" {
        let analytics = compute_trade_analytics(&trade_history.read());
        let summary = performance.clone().unwrap_or_default();
        let loss_rate = if summary.total_trades > 0 {
            100.0 - summary.win_rate
        } else {
            0.0
        };
        let total = analytics.closed_trades + analytics.open_positions;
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
                    div { class: "dex-section-title", "Analytics" }
                    p { style: "color: rgba(148,163,184,0.72); margin: 0 0 1rem; font-size: 0.88rem; line-height: 1.65;",
                        "Everything you need to judge this bot's past execution at a glance. Numbers below are computed from the bot's recorded trade history and performance data."
                    }

                    // === Status ===
                    if let Some(bot) = selected_bot.as_ref() {
                        div { class: "dex-research-card", style: "margin-bottom: 1rem; display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 0.65rem;",
                            { analytics_metric("Status", if bot.is_active { "Running".to_string() } else { "Paused".to_string() }, if bot.is_active { "color: #00c896;" } else { "color: #ffb86b;" }, "Current execution state") }
                            { analytics_metric("Mode", if bot.simulation_mode { "Simulation".to_string() } else { "Live".to_string() }, "", "Trading environment") }
                            { analytics_metric("Symbol", bot.symbol.clone(), "", "Instrument traded") }
                            { analytics_metric("Broker", bot.broker.clone().unwrap_or_else(|| "—".to_string()), "", "Execution venue") }
                            { analytics_metric("Bot age", bot_age_days.map(|d| format!("{d} days")).unwrap_or_else(|| "--".to_string()), "", "Days since bot was created") }
                            { analytics_metric("Last trade", days_since_last.map(|d| if d == 0 { "Today".to_string() } else { format!("{d}d ago") }).unwrap_or_else(|| "--".to_string()), "", "Time since most recent trade") }
                        }
                    }

                    // === Performance summary ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", "Performance" }
                    div { class: "dex-research-metrics", style: "margin-bottom: 1rem;",
                        { analytics_metric("Total trades", summary.total_trades.to_string(), "", "All recorded trades") }
                        { analytics_metric("Wins", analytics.win_count.to_string(), "color: #00c896;", "Closed trades with positive P&L") }
                        { analytics_metric("Losses", analytics.loss_count.to_string(), "color: #ff7070;", "Closed trades with negative P&L") }
                        { analytics_metric("Open positions", analytics.open_positions.to_string(), "", "Trades without realized P&L yet") }
                        { analytics_metric("Win rate", format!("{:.2}%", summary.win_rate), "", "Wins / closed trades") }
                        { analytics_metric("Loss rate", format!("{:.2}%", loss_rate), "", "Losses / closed trades") }
                    }

                    // === Returns ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", "Returns" }
                    div { class: "dex-research-metrics", style: "margin-bottom: 1rem;",
                        { analytics_metric("Total P&L", signed_currency(summary.total_profit_loss), if summary.total_profit_loss >= 0.0 { "color: #00c896;" } else { "color: #ff7070;" }, "Realized profit net of losses") }
                        { analytics_metric("Average trade", signed_currency(summary.average_profit_loss), if summary.average_profit_loss >= 0.0 { "color: #00c896;" } else { "color: #ff7070;" }, "Mean P&L across all closed trades") }
                        { analytics_metric("Average win", format!("+${:.2}", analytics.avg_win), "color: #00c896;", "Mean of positive trades") }
                        { analytics_metric("Average loss", format!("-${:.2}", analytics.avg_loss), "color: #ff7070;", "Mean of negative trades (absolute)") }
                        { analytics_metric("Best trade", signed_currency(summary.best_trade), "color: #00c896;", "Largest realized winner") }
                        { analytics_metric("Worst trade", signed_currency(summary.worst_trade), "color: #ff7070;", "Largest realized loss") }
                        { analytics_metric("Gross profit", format!("+${:.2}", analytics.gross_profit), "color: #00c896;", "Sum of all winning trades") }
                        { analytics_metric("Gross loss", format!("-${:.2}", analytics.gross_loss), "color: #ff7070;", "Sum of all losing trades (absolute)") }
                    }

                    // === Risk & edge ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", "Risk & edge" }
                    div { class: "dex-research-metrics", style: "margin-bottom: 1rem;",
                        { analytics_metric("Profit factor", format_profit_factor(analytics.profit_factor), "", "Gross wins / gross losses (>1 is profitable)") }
                        { analytics_metric("Risk/Reward", format_risk_reward(analytics.risk_reward), "", "Average win vs average loss") }
                        { analytics_metric("Expectancy", signed_currency(analytics.expectancy), if analytics.expectancy >= 0.0 { "color: #00c896;" } else { "color: #ff7070;" }, "Expected P&L per future trade") }
                        { analytics_metric("Max drawdown", format!("${:.2}", analytics.max_drawdown), "color: #ff7070;", "Worst peak-to-trough equity drop") }
                        { analytics_metric("Max DD %", format!("{:.2}%", analytics.max_drawdown_pct), "color: #ff7070;", "Drawdown as % of peak equity") }
                        { analytics_metric("Max win streak", analytics.max_win_streak.to_string(), "color: #00c896;", "Longest run of consecutive wins") }
                        { analytics_metric("Max loss streak", analytics.max_loss_streak.to_string(), "color: #ff7070;", "Longest run of consecutive losses") }
                        { analytics_metric("Current streak", format_streak(analytics.current_streak), if analytics.current_streak > 0 { "color: #00c896;" } else if analytics.current_streak < 0 { "color: #ff7070;" } else { "" }, "Active win/loss run") }
                    }

                    // === Activity ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", "Activity" }
                    div { class: "dex-research-metrics", style: "margin-bottom: 1rem;",
                        { analytics_metric("Total notional", format!("${:.2}", analytics.total_notional), "", "Sum of qty × price across trades") }
                        { analytics_metric("Average size", format!("${:.2}", analytics.avg_notional), "", "Average notional per trade") }
                        { analytics_metric("Buys", format!("{} ({:.0}%)", analytics.buy_count, buy_pct), "color: #00c896;", "Count of buy-side trades") }
                        { analytics_metric("Sells", format!("{} ({:.0}%)", analytics.sell_count, sell_pct), "color: #ff7070;", "Count of sell-side trades") }
                        { analytics_metric("Trades/day", trades_day.map(|v| format!("{v:.2}")).unwrap_or_else(|| "--".to_string()), "", "Average trades per active day") }
                        { analytics_metric("First trade", analytics.first_trade_ts.as_deref().map(short_timestamp).unwrap_or_else(|| "--".to_string()), "", "Earliest recorded trade") }
                        { analytics_metric("Last trade", analytics.last_trade_ts.as_deref().map(short_timestamp).unwrap_or_else(|| "--".to_string()), "", "Most recent recorded trade") }
                    }

                    // === Trade history ===
                    div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", "Recent trades" }
                    div { class: "dex-history-table",
                        div { class: "dex-history-head",
                            span { "Trade" }
                            span { "Side" }
                            span { "Qty" }
                            span { "Price" }
                            span { "P&L" }
                            span { "Time" }
                        }
                        if trade_history.read().is_empty() {
                            div { class: "dex-empty-state",
                                div { class: "dex-empty-icon", "Analytics" }
                                span { "No recorded trades yet for this bot." }
                            }
                        } else {
                            for (idx, item) in trade_history.read().iter().take(30).enumerate() {
                                {
                                    let side_color = if item.order_type.eq_ignore_ascii_case("buy") { "color: #00c896;" } else { "color: #ff7070;" };
                                    let pnl_style = item.profit_loss.map(|value| if value >= 0.0 { "color: #00c896;" } else { "color: #ff7070;" }).unwrap_or("color: rgba(148,163,184,0.55);");
                                    rsx! {
                                        div { class: "dex-history-row",
                                            span { style: "color: rgba(148,163,184,0.6); font-size: 0.72rem;", "#{idx + 1}" }
                                            span { style: side_color, "{item.order_type}" }
                                            span { "{compact_number(item.quantity)}" }
                                            span { "${item.price:.4}" }
                                            span { style: pnl_style, { item.profit_loss.map(signed_money).unwrap_or_else(|| "Open".to_string()) } }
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
                        ml_status.set(Some("Select a bot first.".to_string()));
                        return;
                    };
                    let mut ml_prediction = ml_prediction.clone();
                    let mut ml_signal = ml_signal.clone();
                    let mut ml_threshold = ml_threshold.clone();
                    let mut ml_status = ml_status.clone();
                    ml_status.set(Some("Running ML prediction...".to_string()));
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
                            Err(err) => ml_status.set(Some(format!("ML predict failed: {err}"))),
                        }
                    });
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    ml_status.set(Some(
                        "ML predict is only supported in the web build.".to_string(),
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
                        ml_train_status.set(Some("Select a bot first.".to_string()));
                        return;
                    };
                    let mut ml_train_status = ml_train_status.clone();
                    ml_train_status.set(Some("Training ML model...".to_string()));
                    spawn_local(async move {
                        match train_ml_model(&id).await {
                            Ok(value) => {
                                let summary = value
                                    .get("message")
                                    .and_then(|m| m.as_str())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| "ML model retrained.".to_string());
                                ml_train_status.set(Some(summary));
                            }
                            Err(err) => {
                                ml_train_status.set(Some(format!("ML train failed: {err}")))
                            }
                        }
                    });
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    ml_train_status.set(Some(
                        "ML train is only supported in the web build.".to_string(),
                    ));
                }
            }
        };
        rsx! {
            div { class: "dex-indicator-panel",
                div {
                    style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap; align-items: center; margin-bottom: 0.85rem;",
                    div { class: "dex-section-title", style: "margin: 0;", "Technical Indicators — Selected Bot" }
                    div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                        button {
                            r#type: "button",
                            class: "dex-workspace-tab",
                            onclick: ml_run_train,
                            "Train ML Model"
                        }
                        button {
                            r#type: "button",
                            class: "dex-workspace-tab active",
                            onclick: ml_run_predict,
                            "Run ML Prediction"
                        }
                    }
                }
                if let Some(status) = ml_status.read().clone() {
                    div { style: "color: rgba(148,163,184,0.78); font-size: 0.82rem; margin-bottom: 0.65rem;", "ML status: {status}" }
                }
                if let Some(status) = ml_train_status.read().clone() {
                    div { style: "color: rgba(148,163,184,0.6); font-size: 0.78rem; margin-bottom: 0.65rem;", "Train: {status}" }
                }
                div { class: "dex-indicators-grid",
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "RSI (14)" }
                        div {
                            class: "dex-big-ind-val",
                            style: {
                                let rsi = indicators.read().rsi.unwrap_or(50.0);
                                if rsi > 70.0 { "color: #ff7070;" }
                                else if rsi < 30.0 { "color: #00c896;" }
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
                        div { class: "dex-big-ind-val", style: "color: #00c896;",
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
                                if rec.to_lowercase().contains("buy") { "color: #00c896;" }
                                else if rec.to_lowercase().contains("sell") { "color: #ff7070;" }
                                else { "color: #94a3b8;" }
                            },
                            { indicators.read().recommendation.clone().unwrap_or_else(|| "Neutral".to_string()) }
                        }
                        div { class: "dex-big-ind-sub", "Bot recommendation" }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "ML Signal" }
                        div {
                            class: "dex-big-ind-val",
                            style: {
                                match ml_signal.read().clone() {
                                    Some(1) => "color: #00c896;",
                                    Some(-1) => "color: #ff7070;",
                                    _ => "color: #94a3b8;",
                                }
                            },
                            { ml_signal.read().clone().map(|signal| match signal {
                                1 => "BUY".to_string(),
                                -1 => "SELL".to_string(),
                                _ => "HOLD".to_string(),
                            }).unwrap_or_else(|| "--".to_string()) }
                        }
                        div {
                            class: "dex-big-ind-sub",
                            { ml_status.read().clone().unwrap_or_else(|| "Run ML to get the next direction.".to_string()) }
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
                        div { class: "dex-big-ind-val", { ml_train_status.read().clone().unwrap_or_else(|| "Idle".to_string()) } }
                        div { class: "dex-big-ind-sub", "Train once after indicator settings or data changes." }
                    }
                    div { class: "dex-big-ind",
                        div { class: "dex-big-ind-lbl", "Prediction Status" }
                        div { class: "dex-big-ind-val", { ml_status.read().clone().unwrap_or_else(|| "Idle".to_string()) } }
                        div { class: "dex-big-ind-sub", "Latest ML prediction result" }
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
    } else if bot_tab_key == "history" {
        rsx! {
            div { class: "dex-history-table",
                div { class: "dex-history-head",
                    span { "Trade" }
                    span { "Side" }
                    span { "Qty" }
                    span { "Price" }
                    span { "P&L" }
                    span { "Time" }
                }
                if trade_history.read().is_empty() {
                    div { class: "dex-empty-state",
                        div { class: "dex-empty-icon", "History" }
                        span { "No trade history yet. Start the bot to begin trading." }
                    }
                } else {
                    for (idx, item) in trade_history.read().iter().take(12).enumerate() {
                        {
                            let side_color = if item.order_type.eq_ignore_ascii_case("buy") { "color: #00c896;" } else { "color: #ff7070;" };
                            rsx! {
                                div { class: "dex-history-row",
                                    span { style: "color: rgba(148,163,184,0.6); font-size: 0.72rem;", "#{idx + 1}" }
                                    span { style: side_color, "{item.order_type}" }
                                    span { "{compact_number(item.quantity)}" }
                                    span { "${item.price:.4}" }
                                    span {
                                        style: item.profit_loss.map(|value| if value >= 0.0 { "color: #00c896;" } else { "color: #ff7070;" }).unwrap_or("color: rgba(148,163,184,0.55);"),
                                        { item.profit_loss.map(signed_money).unwrap_or_else(|| "Open".to_string()) }
                                    }
                                    span { style: "color: rgba(148,163,184,0.55);", "{short_timestamp(&item.timestamp)}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else if bot_tab_key == "research" {
        let latest_backtest = backtests.read().first().cloned();
        let latest_simulation = simulations.read().first().cloned();
        let histogram_max = latest_simulation
            .as_ref()
            .and_then(|run| {
                run.outcome_histogram
                    .iter()
                    .map(|bucket| bucket.count)
                    .max()
            })
            .unwrap_or(1)
            .max(1);
        rsx! {
            div { class: "dex-indicator-panel",
                div { class: "dex-section-title", "Research Lab" }
                div { class: "dex-research-card", style: "margin-bottom: 0.9rem;",
                    div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; flex-wrap: wrap;" ,
                        div {
                            div { style: "color: #f8fafc; font-weight: 800;", "Run New Research" }
                            div { style: "color: rgba(148,163,184,0.66); font-size: 0.8rem; margin-top: 0.22rem;", "Choose `Simple` for a guided form or `Advanced` for the full config from `historical_test_config.full.json`." }
                        }
                        div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap;",
                            button {
                                r#type: "button",
                                class: if research_mode.read().as_str() == "simple" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                onclick: move |_| research_mode.set("simple".to_string()),
                                "Simple"
                            }
                            button {
                                r#type: "button",
                                class: if research_mode.read().as_str() == "advanced" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                onclick: move |_| research_mode.set("advanced".to_string()),
                                "Advanced"
                            }
                        }
                    }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; margin-top: 0.95rem;" ,
                        div {
                            div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Research Name" }
                            input { class: "dex-trade-input", value: "{research_run_name.read()}", oninput: move |evt| research_run_name.set(evt.value()) }
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Label shown in research history." }
                        }
                        div {
                            div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Backtest Start" }
                            input { class: "dex-trade-input", r#type: "date", value: "{research_start_date.read()}", oninput: move |evt| research_start_date.set(evt.value()) }
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "First day included in the historical replay." }
                        }
                        div {
                            div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Backtest End" }
                            input { class: "dex-trade-input", r#type: "date", value: "{research_end_date.read()}", oninput: move |evt| research_end_date.set(evt.value()) }
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Last day included in the historical replay." }
                        }
                    }
                    if research_mode.read().as_str() == "simple" {
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; margin-top: 0.95rem;" ,
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Symbol" }
                                input { class: "dex-trade-input", value: "{research_symbol.read()}", oninput: move |evt| research_symbol.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Asset pair to replay or calibrate, like BTCUSDT." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Timeframe" }
                                input { class: "dex-trade-input", value: "{research_timeframe.read()}", oninput: move |evt| research_timeframe.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Candle size used by the strategy, such as 5m or 1h." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Starting Balance" }
                                input { class: "dex-trade-input", value: "{research_initial_balance.read()}", oninput: move |evt| research_initial_balance.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Capital used by both backtest and Monte Carlo." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Historical Candles" }
                                input { class: "dex-trade-input", value: "{research_max_candles.read()}", oninput: move |evt| research_max_candles.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "How much historical data to pull. More candles means slower but broader tests." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Signal Threshold" }
                                input { class: "dex-trade-input", value: "{research_threshold.read()}", oninput: move |evt| research_threshold.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Higher values make the bot more selective before trading." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Buy Sensitivity" }
                                input { class: "dex-trade-input", value: "{research_sensitivity_buy.read()}", oninput: move |evt| research_sensitivity_buy.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "How strongly bullish signals are amplified." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Sell Sensitivity" }
                                input { class: "dex-trade-input", value: "{research_sensitivity_sell.read()}", oninput: move |evt| research_sensitivity_sell.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "How strongly bearish signals are amplified." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Broker Fee (bps)" }
                                input { class: "dex-trade-input", value: "{research_fee_bps.read()}", oninput: move |evt| research_fee_bps.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Trading fee in basis points. `10` means `0.10%`." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Slippage (bps)" }
                                input { class: "dex-trade-input", value: "{research_slippage_bps.read()}", oninput: move |evt| research_slippage_bps.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Extra execution cost to simulate real fills." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Monte Carlo Iterations" }
                                input { class: "dex-trade-input", value: "{research_iterations.read()}", oninput: move |evt| research_iterations.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "How many alternate futures to simulate. More is smoother but slower." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Horizon Steps" }
                                input { class: "dex-trade-input", value: "{research_horizon_steps.read()}", oninput: move |evt| research_horizon_steps.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "How long each simulation runs after calibration." }
                            }
                            div {
                                div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem;", "Trades per Step" }
                                input { class: "dex-trade-input", value: "{research_trades_per_step.read()}", oninput: move |evt| research_trades_per_step.set(evt.value()) }
                                div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "Average trading frequency assumed inside each Monte Carlo step." }
                            }
                        }
                    } else {
                        div { style: "margin-top: 0.95rem;" ,
                            div { style: "color: rgba(148,163,184,0.62); font-size: 0.74rem; margin-bottom: 0.35rem;", "Advanced Config" }
                            textarea {
                                class: "dex-trade-input",
                                style: "min-height: 420px; resize: vertical; font-family: 'IBM Plex Mono', monospace;",
                                value: "{research_advanced_config.read()}",
                                oninput: move |evt| research_advanced_config.set(evt.value()),
                            }
                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin-top: 0.22rem;", "This exposes the full runner template, including all bot, indicator, ML, backtest, and Monte Carlo fields from the historical config." }
                        }
                    }
                    div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap; margin-top: 0.95rem;" ,
                        button { r#type: "button", class: "dex-trade-btn buy", onclick: run_research_backtest, "Run Backtest" }
                        button { r#type: "button", class: "dex-trade-btn", style: "background: linear-gradient(135deg, #4dd0e1, #00acc1); color: #04161b;", onclick: run_research_simulation, "Run Monte Carlo" }
                    }
                }
                if let Some(status) = research_status.read().clone() {
                    div { style: "color: rgba(148,163,184,0.72); font-size: 0.82rem; margin-bottom: 0.8rem;", "{status}" }
                }
                if latest_backtest.is_none() && latest_simulation.is_none() {
                    div { class: "dex-empty-state",
                        div { class: "dex-empty-icon", "Research" }
                        span { "No backtest or Monte Carlo results found for this bot yet." }
                    }
                } else {
                    div { class: "dex-research-grid",
                        if let Some(run) = latest_backtest {
                            div { class: "dex-research-card",
                                div { style: "display: flex; justify-content: space-between; gap: 0.75rem; align-items: start;" ,
                                    div {
                                        div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Latest Backtest" }
                                        div { style: "color: rgba(148,163,184,0.66); font-size: 0.78rem; margin-top: 0.22rem;", {run.backtest_name.clone()} }
                                    }
                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.76rem;", {short_timestamp(&run.created_at)} }
                                }
                                div { style: if run.profit_loss >= 0.0 { "color: #00c896; font-size: 1.5rem; font-weight: 800; margin-top: 0.85rem;" } else { "color: #ff7070; font-size: 1.5rem; font-weight: 800; margin-top: 0.85rem;" },
                                    {signed_currency(run.profit_loss)}
                                }
                                div { style: "color: rgba(148,163,184,0.74); font-size: 0.82rem; margin-top: 0.35rem;", {run.summary.clone()} }
                                div { class: "dex-research-metrics",
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Ending Balance" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {currency(run.final_balance)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Where the strategy finished after replaying the selected period." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Return" }
                                        div { style: if run.return_pct >= 0.0 { "color: #00c896; font-weight: 700; margin-top: 0.22rem;" } else { "color: #ff7070; font-weight: 700; margin-top: 0.22rem;" }, {signed_percent(run.return_pct)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Net performance relative to the starting balance." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Win Rate" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {percent_from_ratio(run.win_rate)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Share of completed trades that closed profitably." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Max Drawdown" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {percent_from_ratio(run.max_drawdown)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Largest peak-to-trough drop seen during the test." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Sharpe Ratio" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {optional_decimal(run.sharpe_ratio)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Higher means better return per unit of volatility." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Trade Count" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {format!("{} events / {} completed", run.total_trades, run.round_trips)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Trading activity generated by the strategy over the test window." }
                                    }
                                }
                            }
                        }
                        if let Some(run) = latest_simulation {
                            div { class: "dex-research-card",
                                div { style: "display: flex; justify-content: space-between; gap: 0.75rem; align-items: start;" ,
                                    div {
                                        div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Latest Monte Carlo" }
                                        div { style: "color: rgba(148,163,184,0.66); font-size: 0.78rem; margin-top: 0.22rem;", {run.simulation_name.clone()} }
                                    }
                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.76rem;", {short_timestamp(&run.created_at)} }
                                }
                                div { style: "color: #f8fafc; font-size: 1.5rem; font-weight: 800; margin-top: 0.85rem;", {currency(run.final_balance_avg)} }
                                div { style: "color: rgba(148,163,184,0.74); font-size: 0.82rem; margin-top: 0.35rem;", {run.summary.clone()} }
                                div { class: "dex-research-metrics",
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Median Outcome" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {optional_currency(run.final_balance_p50)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "The middle simulation result, less distorted by extreme runs." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "5% to 95% Range" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {format!("{} to {}", optional_currency(run.final_balance_p05), optional_currency(run.final_balance_p95))} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Typical spread of outcomes after removing the most extreme tails." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Profit Probability" }
                                        div { style: "color: #00c896; font-weight: 700; margin-top: 0.22rem;", {percent_from_ratio(run.win_rate)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Share of simulations that ended above the starting balance." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Loss Probability" }
                                        div { style: "color: #ff7070; font-weight: 700; margin-top: 0.22rem;", {percent_from_ratio(run.loss_rate)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Share of simulations that ended below the starting balance." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Calibrated Mu / Sigma" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {format!("{} / {}", optional_decimal(run.calibrated_mu), optional_decimal(run.calibrated_sigma))} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Average return step and volatility inferred from historical data." }
                                    }
                                    div { class: "dex-research-metric",
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem; text-transform: uppercase;", "Worst Drawdown" }
                                        div { style: "color: #f8fafc; font-weight: 700; margin-top: 0.22rem;", {percent_from_ratio(run.max_drawdown)} }
                                        div { style: "color: rgba(148,163,184,0.62); font-size: 0.75rem; margin-top: 0.28rem;", "Deepest decline observed across the simulated paths." }
                                    }
                                }
                                if !run.outcome_histogram.is_empty() {
                                    div { style: "color: #f8fafc; font-weight: 700; margin-top: 1rem;", "Outcome Distribution" }
                                    div { style: "color: rgba(148,163,184,0.62); font-size: 0.76rem; margin-top: 0.22rem;", "Each bar shows how many simulations ended in that balance range." }
                                    div { class: "dex-research-bars",
                                        for bucket in run.outcome_histogram.iter() {
                                            div { class: "dex-research-bar",
                                                div { style: "color: rgba(148,163,184,0.78); font-size: 0.72rem; font-family: 'IBM Plex Mono', monospace;", {histogram_range(bucket)} }
                                                div { style: "background: rgba(148,163,184,0.14); border-radius: 999px; overflow: hidden;",
                                                    div {
                                                        class: "dex-research-fill",
                                                        style: format!("width: {:.2}%;", (bucket.count as f64 / histogram_max as f64) * 100.0),
                                                    }
                                                }
                                                div { style: "color: #f8fafc; font-size: 0.74rem; text-align: right;", "{bucket.count}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if !backtests.read().is_empty() {
                        div { class: "dex-research-card", style: "margin-top: 0.9rem;",
                            div { style: "color: #f8fafc; font-weight: 700;", "Recent Backtests" }
                            div { style: "display: grid; gap: 0.55rem; margin-top: 0.8rem;",
                                for run in backtests.read().iter().take(4) {
                                    div { style: "display: flex; justify-content: space-between; gap: 0.75rem; padding: 0.7rem 0.8rem; border-radius: 12px; background: rgba(15, 23, 42, 0.6);",
                                        div {
                                            div { style: "color: #f8fafc; font-size: 0.88rem; font-weight: 700;", {run.backtest_name.clone()} }
                                            div { style: "color: rgba(148,163,184,0.64); font-size: 0.74rem;", {short_timestamp(&run.created_at)} }
                                        }
                                        div { style: "text-align: right;",
                                            div { style: if run.profit_loss >= 0.0 { "color: #00c896; font-weight: 700;" } else { "color: #ff7070; font-weight: 700;" }, {signed_currency(run.profit_loss)} }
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
    } else {
        rsx! {
            div { class: "dex-trade-panel",
                div { class: "dex-trade-card buy",
                    div { class: "dex-trade-title buy", "Buy" }
                    div { style: "margin-bottom: 0.5rem; color: rgba(148,163,184,0.6); font-size: 0.8rem;",
                        "Quantity to buy:"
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
                                "Bot: {bot.name} · {bot.symbol}"
                            }
                        }
                        if let Some(price) = market_data.read().price {
                            div { style: "color: #00c896; font-size: 0.8rem; font-family: 'IBM Plex Mono', monospace;",
                                "Market price: ${price:.4}"
                            }
                        }
                    }
                    button { r#type: "button", class: "dex-trade-btn buy", onclick: execute_buy, "Place Buy Order" }
                    if let Some(status) = buy_status.read().clone() {
                        div { class: "dex-trade-status", "{status}" }
                    }
                }
                div { class: "dex-trade-card sell",
                    div { class: "dex-trade-title sell", "Sell" }
                    div { style: "margin-bottom: 0.5rem; color: rgba(148,163,184,0.6); font-size: 0.8rem;",
                        "Quantity to sell:"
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
                                "Bot: {bot.name} · {bot.symbol}"
                            }
                        }
                        if let Some(price) = market_data.read().price {
                            div { style: "color: #ff7070; font-size: 0.8rem; font-family: 'IBM Plex Mono', monospace;",
                                "Market price: ${price:.4}"
                            }
                        }
                    }
                    button { r#type: "button", class: "dex-trade-btn sell", onclick: execute_sell, "Place Sell Order" }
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
                div { class: "dex-section-title", "On-chain Allowance Required" }
                p { style: "color: rgba(148,163,184,0.7); margin: 0 0 0.75rem; font-size: 0.88rem;",
                    "Approve token allowance before running a live on-chain bot."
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
                    button { class: "dex-close-btn", r#type: "button", onclick: close_create, "Close" }
                    h3 { class: "dex-upsell-title", "Create Trading Bot" }
                    p { style: "color: rgba(148,163,184,0.7); margin: 0 0 1rem; font-size: 0.9rem;",
                        "Configure a new automated trading bot. For live on-chain bots, choose PancakeSwap or SushiSwap and disable simulation mode."
                    }
                    BotForm {
                        on_created: on_created,
                        on_research: bot_form_research.clone(),
                        credentials: credential_options.clone(),
                        brokers: broker_options.clone(),
                    }
                }
            }
        }
    } else {
        rsx! {}
    };

    #[cfg(target_arch = "wasm32")]
    {
        if !*auth_checked.read() {
            return rsx! {
                div { class: "dashboard-page",
                    main { class: "main-content", style: "min-height: 100vh; padding-top: 7rem; display: grid; place-items: center;",
                        div { class: "container", style: "text-align: center;",
                            div { style: "color: var(--text-light); font-weight: 700; font-size: 1.1rem;", "Checking your session..." }
                            div { style: "color: var(--text-muted); margin-top: 0.5rem;", "Dashboard access requires an active login." }
                        }
                    }
                }
            };
        }

        if username.read().trim().is_empty() {
            return rsx! {
                div { class: "dashboard-page",
                    main { class: "main-content", style: "min-height: 100vh; padding-top: 7rem; display: grid; place-items: center;",
                        div { class: "container", style: "text-align: center;",
                            div { style: "color: var(--text-light); font-weight: 700; font-size: 1.1rem;", "Redirecting to login..." }
                            div { style: "color: var(--text-muted); margin-top: 0.5rem;", "Sign in to open your dashboard." }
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

                div { class: "dex-topbar",
                    div { class: "dex-topbar-left",
                        div { class: "dex-topbar-identity",
                            div { class: "dex-topbar-mark", "EQ" }
                            div { class: "dex-topbar-stack",
                                div { class: "dex-logo-badge",
                                    span { class: "dex-logo-kicker", "Operator Desk" }
                                    span { class: "dex-logo-name", "EpochalQuant" }
                                }
                            }
                        }
                        div { class: "dex-topbar-stack",
                            if !username.read().is_empty() {
                                div { class: "dex-user-info",
                                    span { class: "dex-username", "{username.read()}" }
                                    span { class: "dex-tier",
                                        "{tier_name(*user_tier.read())}",
                                        if *is_admin_user.read() { " · Admin" }
                                    }
                                }
                            }
                            p { class: "dex-topbar-copy",
                                "Manage live automation, inspect market posture, and move from strategy edits to execution without losing context."
                            }
                            div { class: "dex-topbar-meta",
                                if !username.read().is_empty() {
                                    span { class: "dex-badge-success", "Live" }
                                }
                                div { class: "dex-topbar-nav",
                                    a { class: "dex-topbar-link", href: format!("/{}/affiliate", language.as_path()),
                                        span { "01" }
                                        span { "Affiliate" }
                                    }
                                }
                                if !username.read().is_empty() {
                                    button { r#type: "button", class: "dex-topbar-link is-quiet", onclick: logout,
                                        span { "00" }
                                        span { { t(language, "nav.logout") } }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "dex-topbar-panel",
                        div {
                            div { class: "dex-topbar-panel-kicker", "Session Brief" }
                            div { class: "dex-topbar-panel-title", "Trading workspace is primed for fast operator passes" }
                            p { class: "dex-topbar-panel-copy",
                                "Use the left rail to switch bots, then move through chart, indicators, history, research, and trade without leaving the desk."
                            }
                        }
                        div { class: "dex-topbar-panel-grid",
                            div { class: "dex-topbar-metric",
                                div { class: "dex-topbar-metric-value", "{stats.read().active_bots}/{stats.read().total_bots}" }
                                div { class: "dex-topbar-metric-label", "Bots Online" }
                            }
                            div { class: "dex-topbar-metric",
                                div { class: "dex-topbar-metric-value", { format!("{:.1}%", stats.read().win_rate) } }
                                div { class: "dex-topbar-metric-label", "Hit Rate" }
                            }
                        }
                    }
                }

                if let Some(msg) = create_notice.read().clone() {
                    div { class: "dex-alert", "{msg}" }
                }

                div { class: "dex-stats-bar",
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", "{stats.read().total_bots}" }
                        span { class: "dex-stat-lbl", "Total Bots" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", "{stats.read().active_bots}" }
                        span { class: "dex-stat-lbl", "Active" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", { format!("${:.2}", stats.read().total_profit) } }
                        span { class: "dex-stat-lbl", "Total P&L" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", { format!("{:.1}%", stats.read().win_rate) } }
                        span { class: "dex-stat-lbl", "Win Rate" }
                    }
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
                                "Chart"
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "analytics" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("analytics".to_string()),
                                "Analytics"
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "indicators" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("indicators".to_string()),
                                "Indicators"
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "history" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("history".to_string()),
                                "History"
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "research" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("research".to_string()),
                                "Research"
                            }
                            button {
                                r#type: "button",
                                class: if bot_tab_key == "trade" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("trade".to_string()),
                                "Trade"
                            }
                        }

                        {bot_tab_panel}
                        {allowance_panel}
                    }
                }

                div { class: "dex-workspace",
                    div { class: "dex-section-title", "Workspace" }
                    div { class: "dex-workspace-tabs",
                        button {
                            r#type: "button",
                            class: if workspace_key == "build" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| active_workspace.set("build".to_string()),
                            "Builder"
                        }
                        button {
                            r#type: "button",
                            class: if workspace_key == "automation" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| active_workspace.set("automation".to_string()),
                            "Automation"
                        }
                        button {
                            r#type: "button",
                            class: if workspace_key == "operations" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| active_workspace.set("operations".to_string()),
                            "Operations"
                        }
                        button {
                            r#type: "button",
                            class: if workspace_key == "marketplace" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| active_workspace.set("marketplace".to_string()),
                            "Marketplace"
                        }
                        if *is_admin_user.read() {
                            button {
                                r#type: "button",
                                class: if workspace_key == "admin" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                onclick: move |_| active_workspace.set("admin".to_string()),
                                "Admin"
                            }
                        }
                    }

                    {workspace_panel}
                }

                {create_bot_modal}
            }
        }
    }
}

struct FeaturedLeader {
    handle: &'static str,
    style: &'static str,
    return_str: &'static str,
    dd_str: &'static str,
    win_str: &'static str,
    sharpe_str: &'static str,
    risk_label: &'static str,
    risk_color: &'static str,
}

fn featured_copy_leaders() -> Vec<FeaturedLeader> {
    vec![
        FeaturedLeader {
            handle: "@delta_neutral",
            style: "Funding-rate arbitrage",
            return_str: "+2.8% / mo",
            dd_str: "3.0%",
            win_str: "81%",
            sharpe_str: "2.6",
            risk_label: "Low risk",
            risk_color: "#9ef8c7",
        },
        FeaturedLeader {
            handle: "@trend_machine",
            style: "BTC/ETH trend follow",
            return_str: "+6.5% / mo",
            dd_str: "11%",
            win_str: "51%",
            sharpe_str: "1.7",
            risk_label: "Medium risk",
            risk_color: "#fde68a",
        },
        FeaturedLeader {
            handle: "@momentum_lab",
            style: "Multi-pair swing",
            return_str: "+9.8% / mo",
            dd_str: "14%",
            win_str: "54%",
            sharpe_str: "1.5",
            risk_label: "Medium risk",
            risk_color: "#fde68a",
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
}

fn compute_trade_analytics(trades: &[TradeHistoryItem]) -> TradeAnalytics {
    let mut a = TradeAnalytics::default();
    if trades.is_empty() {
        return a;
    }

    // Trades come in most-recent-first from the API; sort ascending for equity curve + streaks.
    let mut ordered: Vec<&TradeHistoryItem> = trades.iter().collect();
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

        match t.profit_loss {
            Some(pnl) => {
                a.closed_trades += 1;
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
    label: &'static str,
    value: String,
    value_style: &'static str,
    hint: &'static str,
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

fn format_streak(value: i32) -> String {
    match value {
        v if v > 0 => format!("{v} wins"),
        v if v < 0 => format!("{} losses", v.abs()),
        _ => "Flat".to_string(),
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

fn tier_name(tier: i32) -> &'static str {
    match tier {
        1 => "Basic",
        2 => "Pro",
        3 => "Advanced",
        4 => "VIP",
        5 => "Fund",
        6 => "Enterprise",
        _ => "Starter",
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

fn strategy_explainer(key: &str) -> (&'static str, &'static str) {
    match key {
        "dca" => (
            "Dollar-cost averaging",
            "Split a position into scheduled recurring buys or sells. Use this when you want smoother entries instead of one large execution."
        ),
        "copy" => (
            "Copy trading",
            "Mirror another wallet or trader with caps and filters. Use this when you want exposure to another strategy while keeping limits on size and token selection."
        ),
        "sniper" => (
            "Sniper bot",
            "Target newly listed or fast-moving on-chain opportunities with slippage, retry, and auto-exit controls. Use this only for high-risk, fast execution setups."
        ),
        "portfolio" => (
            "Portfolio automation",
            "Coordinate positions across multiple sources or holdings. Use this to manage allocation-level automation instead of one pair at a time."
        ),
        _ => (
            "Limit order automation",
            "Create rule-based entries or exits that trigger at a target price, percentage move, or market-cap threshold. Best for controlled execution around known levels."
        ),
    }
}

fn operations_explainer(key: &str) -> (&'static str, &'static str) {
    match key {
        "audit" => (
            "Audit trail",
            "Review recent operational events and bot actions. Use this when you need visibility into what happened and when."
        ),
        "usage" => (
            "Plan usage",
            "Track how close the workspace is to the daily and tier-based limits for bots, API calls, backtests, and automation features."
        ),
        "security" => (
            "Security and billing",
            "Check 2FA, email verification, billing access, and recent crypto invoice links from one place."
        ),
        "lifecycle" => (
            "Order lifecycle",
            "Inspect the event timeline for one order from submission through fills, failure, or cancellation."
        ),
        "credentials" => (
            "Credential vault",
            "Create, rotate, and revoke exchange credentials. Keep this separate from bot logic so users can manage live access without reworking strategies."
        ),
        "risk" => (
            "Risk controls",
            "Set per-scope limits for size, notional, leverage, margin behavior, and emergency stops."
        ),
        _ => (
            "Report export",
            "Preview bot trade data and download CSV output. Use this for review, reconciliation, and client-facing reporting."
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

#[cfg(target_arch = "wasm32")]
async fn refresh_session() -> Result<(), String> {
    let _ = rest_text("POST", "/api/auth/refresh", None).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn refresh_session() -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bots() -> Result<Vec<Bot>, String> {
    let list = grpc::list_bots().await?;
    Ok(list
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
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bots() -> Result<Vec<Bot>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_brokers() -> Result<Vec<BrokerInfo>, String> {
    let list = grpc::list_brokers().await?;
    Ok(list
        .into_iter()
        .map(|broker| BrokerInfo {
            slug: broker.slug,
            name: broker.name,
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_brokers() -> Result<Vec<BrokerInfo>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_copy_sources() -> Result<Vec<CopySource>, String> {
    grpc_json("GET", "/api/copy-trading/sources", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_copy_sources() -> Result<Vec<CopySource>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn follow_copy_source(source_bot_id: &str) -> Result<String, String> {
    let value: serde_json::Value = grpc_json(
        "POST",
        &format!("/api/copy-trading/sources/{source_bot_id}/follow"),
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

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_indicators(bot_id: &str) -> Result<Indicators, String> {
    let value: serde_json::Value = grpc_json(
        "GET",
        &format!("/api/bots/{bot_id}/technical-indicators"),
        None,
    )
    .await?;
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
        &format!("/api/trading/history/{bot_id}?limit=12"),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_trade_history(_bot_id: &str) -> Result<Vec<TradeHistoryItem>, String> {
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
async fn fetch_credentials() -> Result<Vec<CredentialRow>, String> {
    grpc_json("GET", "/api/credentials", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_credentials() -> Result<Vec<CredentialRow>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_tier_usage() -> Result<UsageSnapshot, String> {
    let value: serde_json::Value = grpc_json("GET", "/api/tier/usage", None).await?;
    Ok(parse_usage_snapshot(&value))
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_tier_usage() -> Result<UsageSnapshot, String> {
    Ok(UsageSnapshot::default())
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
fn json_to_i64(value: &serde_json::Value) -> Option<i64> {
    match value {
        serde_json::Value::Number(number) => number.as_i64(),
        serde_json::Value::String(text) => text.parse::<i64>().ok(),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_usage_snapshot(value: &serde_json::Value) -> UsageSnapshot {
    let mut items = Vec::new();
    if let Some(usage) = value.get("usage").and_then(|item| item.as_object()) {
        for (key, label) in [
            ("active_bots", "Active bots"),
            ("api_calls_today", "API calls"),
            ("backtests_today", "Backtests"),
            ("copy_trading_wallets", "Copy wallets"),
            ("limit_orders", "Limit orders"),
            ("dca_strategies", "DCA strategies"),
            ("sniper_configs", "Sniper configs"),
            ("trading_calls", "Trade calls"),
        ] {
            if let Some(entry) = usage.get(key) {
                items.push(UsageMetric {
                    label,
                    used: entry.get("used").and_then(json_to_i64).unwrap_or_default(),
                    limit: entry.get("limit").and_then(json_to_i64).unwrap_or_default(),
                });
            }
        }
    }
    UsageSnapshot {
        tier_label: value
            .get("tier")
            .and_then(|item| item.as_str())
            .unwrap_or_default()
            .to_string(),
        resets_at: value
            .get("resets_at")
            .and_then(|item| item.as_str())
            .map(|item| item.to_string()),
        items,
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
