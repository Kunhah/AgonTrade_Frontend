//! Scanners tab: the three market screens that feed the bot form, gathered in
//! one place instead of stacked above the bot editor.
//!
//! * Stablecoin deviation - recurring 0.25%+ daily movement on lesser-known
//!   stable pairs, seeded into a paper grid bot.
//! * Volatile routes - net-positive buy-here/sell-there spot routes after fees
//!   and a slippage buffer.
//! * Perp convergence - delta-neutral perp/perp spreads measured against each
//!   pair's own usual offset. Signals only; it places no orders.
//! * P2P - fiat <-> USDT ad books across seven venues (see `p2p.rs`).
//!   Signals only; P2P settles by bank transfer.
//! * Funding - perp/perp and spot/perp funding routes across fifteen perp
//!   venues, checked against last week's payments (see `funding.rs`).
//! * Triangular and DEX <-> CEX - see `dex_routes.rs`.
//!
//! Every "use in paper" button hands the candidate to the Bots tab editor via
//! the page context and switches to it, so the operator reviews the seeded
//! form before anything is saved.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Stablecoin,
    Volatile,
    Perp,
    P2p,
    Funding,
    Triangular,
    DexCex,
}

/// Single-venue paper grids the operator asked to test directly. User-supplied
/// volatility tests, not scanner-approved recommendations.
const SUGGESTED_GRID_PAPER_TESTS: &[(&str, &str)] = &[
    ("DAI/USDT", "Bybit"),
    ("PYUSD/USDT", "Bybit"),
    ("USDF/USDT", "MEXC"),
    ("USDTB/USDT", "Bybit"),
    ("TUSD/USDT", "Bybit"),
    ("FUSD/USDT", "MEXC"),
];

/// Scanner venue name (`binance`, `bybit`) -> bot exchange type.
fn scanner_venue_type(venue: &str) -> &'static str {
    match venue.to_ascii_lowercase().as_str() {
        "binance" => "BinanceSpot",
        "bybit" => "Bybit",
        "mexc" => "MEXC",
        "okx" => "OKX",
        "kucoin" => "KuCoin",
        "kraken" => "Kraken",
        "coinex" => "CoinEx",
        _ => "",
    }
}

/// A search box treated as a small OR search, so its advertised example
/// ("PYUSD or Bybit") matches either term instead of that literal phrase.
/// The placeholder is translated, so the pt-br/es "or" (" OU ", " O ") splits too.
fn search_terms(raw: &str) -> Vec<String> {
    raw.trim()
        .to_uppercase()
        .replace('|', " OR ")
        .replace(" OU ", " OR ")
        .replace(" O ", " OR ")
        .split(" OR ")
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

fn f(v: &Value, key: &str) -> f64 {
    num_opt(v, key).unwrap_or(0.0)
}

/// Hand a field set to the Bots editor and switch to it.
fn send_to_bots(mut ctx: ArbCtx, fields: Value) {
    ctx.editing.set(String::new());
    ctx.draft.set(None);
    ctx.pending_fields.set(Some(fields));
    ctx.tab.set(ArbTab::Bots);
}

/// Status + venue-failure banner shared by the three scanners.
fn venue_status(lang: Language, v: &Value, unavailable_title: &str, partial_title: &str) -> Element {
    let status = str_field(v, "status");
    if status != "unavailable" && status != "partial" {
        return rsx!();
    }
    let unavailable = status == "unavailable";
    let venues: Vec<Value> = array_at(v, "venues")
        .into_iter()
        .filter(|venue| unavailable || !bool_field(venue, "ok"))
        .collect();
    rsx! {
        div { class: if unavailable { "arb-note err" } else { "arb-note warn" },
            strong { if unavailable { "{unavailable_title}" } else { "{partial_title}" } }
            for venue in venues {
                {
                    let name = str_field(&venue, "venue");
                    let detail = {
                        let d = str_field(&venue, "detail");
                        if d.is_empty() || d == "—" { t(lang, "arbitrage.scan.unavailable").to_string() } else { d }
                    };
                    rsx! { p { class: "arb-opp-sub", "{name}: {detail}" } }
                }
            }
        }
    }
}

#[component]
pub(super) fn ScannersTab(lang: Language) -> Element {
    // `?screen=funding` (the Solana Perps market list links here) opens
    // straight on the funding screen.
    let mut screen = use_signal(|| {
        let asked = OPEN_FUNDING_SCREEN.swap(false, std::sync::atomic::Ordering::Relaxed);
        match crate::utils::navigation::decoded_query_param("screen").as_deref() {
            Some("funding") => Screen::Funding,
            _ if asked => Screen::Funding,
            _ => Screen::Stablecoin,
        }
    });
    rsx! {
        div { class: "arb-filters", style: "margin-top: 0;",
            button {
                class: if screen() == Screen::Stablecoin { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::Stablecoin),
                { t(lang, "arbitrage.scan.tab.stablecoin") }
            }
            button {
                class: if screen() == Screen::Volatile { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::Volatile),
                { t(lang, "arbitrage.scan.tab.volatile") }
            }
            button {
                class: if screen() == Screen::Perp { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::Perp),
                { t(lang, "arbitrage.scan.tab.perp") }
            }
            button {
                class: if screen() == Screen::P2p { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::P2p),
                { t(lang, "arbitrage.scan.tab.p2p") }
            }
            button {
                class: if screen() == Screen::Funding { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::Funding),
                { t(lang, "arbitrage.scan.tab.funding") }
            }
            button {
                class: if screen() == Screen::Triangular { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::Triangular),
                { t(lang, "arbitrage.scan.tab.triangular") }
            }
            button {
                class: if screen() == Screen::DexCex { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::DexCex),
                { t(lang, "arbitrage.scan.tab.dexcex") }
            }
        }
        match screen() {
            Screen::Stablecoin => rsx!( StablecoinScanner { lang } ),
            Screen::Volatile => rsx!( VolatileScanner { lang } ),
            Screen::Perp => rsx!( PerpSpreadScanner { lang } ),
            Screen::P2p => rsx!( super::p2p::P2pScanner { lang } ),
            Screen::Funding => rsx!( super::funding::FundingScanner { lang } ),
            Screen::Triangular => rsx!( super::dex_routes::TriangularScanner { lang } ),
            Screen::DexCex => rsx!( super::dex_routes::DexCexScanner { lang } ),
        }
    }
}

#[component]
fn StablecoinScanner(lang: Language) -> Element {
    let ctx = use_context::<ArbCtx>();
    let mut stablecoin_screen = use_resource(|| async move {
        fetch("/api/arbitrage/api/v1/stablecoin-screen").await
    });
    let mut scanner_search = use_signal(String::new);
    let mut scanner_min_history = use_signal(|| "365".to_string());
    let mut scanner_min_range = use_signal(|| "25".to_string());
    let mut scanner_max_breach = use_signal(|| "5".to_string());
    let mut scanner_min_supports = use_signal(|| "2".to_string());

    let accts: Vec<Value> = ctx
        .accounts
        .read()
        .as_ref()
        .and_then(|o| o.as_ref())
        .map(top_array)
        .unwrap_or_default();
    let loading = stablecoin_screen.read().is_none();
    let screen_value = stablecoin_screen
        .read()
        .as_ref()
        .and_then(|result| result.as_ref())
        .cloned();
    let screen_candidates = screen_value
        .as_ref()
        .map(|value| array_at(value, "candidates"))
        .unwrap_or_default();
    let terms = search_terms(&scanner_search());
    let min_history = scanner_min_history().parse::<usize>().unwrap_or(365);
    let min_range = scanner_min_range().parse::<f64>().unwrap_or(25.0);
    let max_breach = scanner_max_breach().parse::<usize>().unwrap_or(5);
    let min_supports = scanner_min_supports().parse::<usize>().unwrap_or(2);
    let shown_candidates = screen_candidates
        .into_iter()
        .filter(|candidate| {
            let label = format!(
                "{}/{} {}",
                str_field(candidate, "base"),
                str_field(candidate, "quote"),
                str_field(candidate, "venue")
            )
            .to_ascii_uppercase();
            let Some(assessment) = candidate.get("grid_assessment").filter(|a| !a.is_null()) else {
                return false;
            };
            let supports = assessment
                .get("support_levels")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            (terms.is_empty() || terms.iter().any(|t| label.contains(t)))
                && f(assessment, "history_days") as usize >= min_history
                && f(assessment, "average_daily_range_bps") >= min_range
                // Historical breaches stay visible as risk context; the
                // strategy only pauses while a breach is still open, which is
                // what the server gate checks too.
                && f(assessment, "consecutive_below_peg_days") as usize <= max_breach
                && f(assessment, "consecutive_above_peg_days") as usize <= max_breach
                && supports >= min_supports
        })
        .collect::<Vec<_>>();

    rsx! {
        div { class: "arb-card", style: "margin-bottom: 1rem;",
            div { class: "arb-opp-head",
                div {
                    h3 { { t(lang, "arbitrage.scan.stable.title") } }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.scan.stable.sub") } }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| stablecoin_screen.restart(),
                    { t(lang, if loading { "arbitrage.scan.screening" } else { "arbitrage.scan.refresh" }) }
                }
            }

            // Requested one-venue paper grids.
            div { class: "arb-card", style: "margin: 0.8rem 0;",
                strong { { t(lang, "arbitrage.scan.requested") } }
                p { class: "arb-opp-sub", { t(lang, "arbitrage.scan.requested_sub") } }
                div { class: "arb-presets",
                    for (symbol, venue) in SUGGESTED_GRID_PAPER_TESTS.iter().copied() {
                        button {
                            class: "arb-preset",
                            r#type: "button",
                            onclick: move |_| {
                                let venue_type = if venue == "Bybit" { "Bybit" } else { "MEXC" };
                                let mut taker = serde_json::Map::new();
                                taker.insert(venue_type.into(), Value::from(default_taker_fee_bps(venue_type).to_string()));
                                let mut maker = serde_json::Map::new();
                                maker.insert(venue_type.into(), Value::from(default_maker_fee_bps(venue_type).to_string()));
                                // A one-venue paper grid cannot independently verify a
                                // broad depeg, so the single-venue consensus is left
                                // visible in the form rather than silently adding peers.
                                send_to_bots(ctx, serde_json::json!({
                                    "name": format!("Grid paper {symbol}"),
                                    "paperTrading": true,
                                    "symbols": symbol,
                                    "executionStyle": "taker",
                                    "stablecoinRepegEnabled": true,
                                    "delayedExitEnabled": false,
                                    "autoResellHeldBreakeven": true,
                                    "holdOnFailedSell": true,
                                    "requireBreakevenEdge": true,
                                    "stablecoinMinConsensusVenues": "1",
                                    "stablecoinMaxConsensusDeviationBps": "100",
                                    "stablecoinGridLevels": "3",
                                    "stablecoinWallMultiple": "3",
                                    "stablecoinMinWallNotional": "1000",
                                    "stablecoinGridOrderTtlSecs": "300",
                                    "delayedMinEntryDiscountBps": "25",
                                    "delayedMaxEntryDiscountBps": "200",
                                    "delayedPersistenceTicks": "3",
                                    "delayedMaxLocalSpreadBps": "100",
                                    "maxHeldPositions": "3",
                                    "holdStopLossBps": "75",
                                    "maxHoldSecs": "432000",
                                    "selectedExchanges": [venue_type],
                                    "feeOverridesBps": taker,
                                    "makerFeeOverridesBps": maker,
                                }));
                            },
                            { tf(lang, "arbitrage.scan.load", &[("symbol", symbol.to_string()), ("venue", venue.to_string())]) }
                        }
                    }
                }
            }

            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.scan.search") } }
                    input { value: "{scanner_search}", placeholder: format!("PYUSD {} Bybit", t(lang, "arbitrage.scan.or")), oninput: move |e| scanner_search.set(e.value()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.scan.min_history") } }
                    input { r#type: "number", min: "1", value: "{scanner_min_history}", oninput: move |e| scanner_min_history.set(e.value()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.scan.min_range") } }
                    input { r#type: "number", min: "0", value: "{scanner_min_range}", oninput: move |e| scanner_min_range.set(e.value()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.scan.max_breach") } }
                    input { r#type: "number", min: "0", value: "{scanner_max_breach}", oninput: move |e| scanner_max_breach.set(e.value()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.scan.min_supports") } }
                    input { r#type: "number", min: "2", max: "4", value: "{scanner_min_supports}", oninput: move |e| scanner_min_supports.set(e.value()) }
                }
            }
            if let Some(v) = screen_value.as_ref() {
                {
                    let line = tf(lang, "arbitrage.scan.stable.status", &[
                        ("status", str_field(v, "status")),
                        ("assets", str_field(v, "catalog_assets")),
                        ("markets", str_field(v, "stablecoin_markets_considered")),
                        ("shown", shown_candidates.len().to_string()),
                    ]);
                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                }
                { venue_status(lang, v, t(lang, "arbitrage.scan.no_data_detail"), t(lang, "arbitrage.scan.partial")) }
            }
            if loading {
                div { class: "arb-empty", { t(lang, "arbitrage.scan.stable.loading") } }
            } else if screen_value.is_none() {
                div { class: "arb-empty", { t(lang, "arbitrage.unreachable") } }
            } else if shown_candidates.is_empty() {
                div { class: "arb-empty", { t(lang, "arbitrage.scan.stable.none") } }
            } else {
                div { class: "arb-note",
                    strong { { t(lang, "arbitrage.scan.stable.howto_h") } }
                    { t(lang, "arbitrage.scan.stable.howto") }
                }
                div { class: "arb-grid", style: "margin-top: 0.8rem;",
                    for candidate in shown_candidates.iter().cloned() {
                        {
                            let base = str_field(&candidate, "base");
                            let quote = str_field(&candidate, "quote");
                            let venue = str_field(&candidate, "venue");
                            let rank = str_field(&candidate, "rank");
                            let pair = format!("{base}/{quote}");
                            let assessment = candidate.get("grid_assessment").cloned().unwrap_or(Value::Null);
                            let history = str_field(&assessment, "history_days");
                            let range = format!("{:.1}", f(&assessment, "average_daily_range_bps"));
                            let net_range = format!("{:.1}", f(&assessment, "net_daily_range_bps"));
                            let support_window = str_field(&assessment, "support_window_days");
                            let round_trip_cost = format!("{:.1}", f(&candidate, "round_trip_cost_bps"));
                            let maker_fee = format!("{:.1}", f(&candidate, "maker_fee_bps"));
                            let taker_fee = format!("{:.1}", f(&candidate, "taker_fee_bps_each_side"));
                            let current_discount = format!("{:.1}", f(&candidate, "gross_discount_bps"));
                            let matching_venues = str_field(&candidate, "venues_observed");
                            let risk_text = candidate.get("risk_flags").and_then(Value::as_array)
                                .map(|rows| rows.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" · "))
                                .unwrap_or_default();
                            let supports = array_at(&assessment, "support_levels");
                            let support_text = {
                                let s = supports.iter().map(|support| {
                                    format!("{:.4} ({}×)", f(support, "price"), str_field(support, "touches"))
                                }).collect::<Vec<_>>().join(", ");
                                if s.is_empty() { t(lang, "arbitrage.scan.none_word").to_string() } else { s }
                            };
                            let accts_for_seed = accts.clone();
                            rsx! {
                                div { class: "arb-card",
                                    div { class: "arb-opp-head",
                                        h3 { "#{rank} {pair}" }
                                        span { class: "arb-pill", "{venue}" }
                                    }
                                    p { class: "arb-opp-sub", { tf(lang, "arbitrage.scan.stable.venues", &[("venues", matching_venues), ("discount", current_discount)]) } }
                                    p { class: "arb-opp-sub", { tf(lang, "arbitrage.scan.stable.history", &[("days", history), ("range", range)]) } }
                                    p { class: "arb-opp-sub",
                                        { tf(lang, "arbitrage.scan.stable.net", &[("net", net_range), ("cost", round_trip_cost), ("maker", maker_fee), ("taker", taker_fee)]) }
                                    }
                                    p { class: "arb-opp-sub", { tf(lang, "arbitrage.scan.stable.supports", &[("days", support_window), ("list", support_text)]) } }
                                    if !risk_text.is_empty() {
                                        p { class: "arb-opp-sub warn", { tf(lang, "arbitrage.scan.warnings", &[("list", risk_text)]) } }
                                    }
                                    button {
                                        class: "arb-btn",
                                        r#type: "button",
                                        onclick: move |_| seed_stablecoin_candidate(ctx, &candidate, &accts_for_seed),
                                        { t(lang, "arbitrage.scan.stable.use") }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(rejected) = screen_value.as_ref().map(|value| array_at(value, "rejected_preview")) {
                details { style: "margin-top: 0.8rem;",
                    summary { { tf(lang, "arbitrage.scan.rejected", &[("n", rejected.len().to_string())]) } }
                    for candidate in rejected.iter() {
                        {
                            let rejected_pair = format!("{}/{}", str_field(candidate, "base"), str_field(candidate, "quote"));
                            let rejected_venue = str_field(candidate, "venue");
                            let rejected_reasons = candidate.get("rejection_reasons")
                                .and_then(Value::as_array)
                                .map(|rows| rows.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
                                .unwrap_or_default();
                            rsx! {
                                p { class: "arb-opp-sub", "{rejected_pair} · {rejected_venue}: {rejected_reasons}" }
                            }
                        }
                    }
                }
            }
            p { class: "arb-opp-sub", { t(lang, "arbitrage.scan.stable.footer") } }
        }
    }
}

/// Seed a paper grid profile from a stablecoin-scanner candidate and open it in
/// the Bots editor. The whole profile is built here (not stacked) because a
/// grid's venue set and wall/discount bounds come from the candidate itself.
fn seed_stablecoin_candidate(mut ctx: ArbCtx, candidate: &Value, accts: &[Value]) {
    let base = str_field(candidate, "base");
    let quote = str_field(candidate, "quote");
    let venue = str_field(candidate, "venue");
    let pair = format!("{base}/{quote}");
    let assessment = candidate.get("grid_assessment").cloned().unwrap_or(Value::Null);
    let supports = array_at(&assessment, "support_levels");
    let mut support_discounts = supports
        .iter()
        .filter_map(|support| num_opt(support, "price"))
        .map(|price| ((1.0 - price) * 10_000.0).max(0.0))
        .filter(|discount| *discount > 0.0)
        .collect::<Vec<_>>();
    support_discounts.sort_by(|left, right| left.total_cmp(right));
    let min_discount = support_discounts.first().copied().unwrap_or(25.0).round().clamp(10.0, 500.0);
    let max_discount = support_discounts
        .last()
        .copied()
        .unwrap_or((min_discount * 4.0).max(100.0))
        .round()
        .clamp(min_discount, 500.0);
    let volume = num_opt(candidate, "volume_24h_quote").unwrap_or(0.0);
    let spread = num_opt(candidate, "spread_bps").unwrap_or(0.0);
    let wall_floor = (volume * 0.005).round().clamp(100.0, 10_000.0);
    let max_spread = (spread * 1.5).ceil().clamp(25.0, 100.0);
    let grid_levels = supports.len().clamp(2, 4);
    // Carry the pair's resolved fees into the profile. Zero-fee stablecoin
    // promotions are per-market, never venue-wide, so a bot seeded with a flat
    // venue default prices this pair up to 20 bps more expensively than it
    // trades - more than the whole edge of a peg dip, which leaves the entry
    // gate permanently unsatisfiable and the bot silent.
    let detected_type = scanner_venue_type(&venue);
    let exchanges = accts
        .iter()
        .filter(|account| {
            matches!(
                canonical_exchange_type(&str_field(account, "exchange_type")).as_str(),
                "BinanceSpot" | "Bybit" | "MEXC" | "OKX" | "KuCoin" | "Kraken" | "CoinEx"
            )
        })
        .map(|account| {
            let ex_type = canonical_exchange_type(&str_field(account, "exchange_type"));
            let is_detected = ex_type == detected_type;
            serde_json::json!({
                "account_id": str_field(account, "account_id"),
                "taker_fee_bps": if is_detected {
                    num_opt(candidate, "taker_fee_bps_each_side").unwrap_or(default_taker_fee_bps(&ex_type))
                } else { default_taker_fee_bps(&ex_type) },
                "maker_fee_bps": if is_detected {
                    num_opt(candidate, "maker_fee_bps").unwrap_or(default_maker_fee_bps(&ex_type))
                } else { default_maker_fee_bps(&ex_type) },
                "poll_every_ms": 250,
                "symbols": []
            })
        })
        .collect::<Vec<_>>();
    // The peg-health gate counts venues quoting *in this bot's own book*, so
    // asking for more venues than the profile streams rejects every tick.
    let consensus_venues = num_opt(candidate, "venues_observed")
        .unwrap_or(1.0)
        .min(exchanges.len().max(1) as f64)
        .clamp(1.0, 3.0) as u64;
    let seed = serde_json::json!({
        "name": format!("Grid paper {pair}"),
        "description": format!("Scanner candidate from {venue}"),
        "is_active": true,
        "metadata": { "paper_trading": true, "mode": "simulation" },
        "symbols": [{
            "symbol": pair,
            "min_edge_bps": 12,
            "trade_notional_usd": 50,
            "max_quote_age_ms": 500,
            "price_scale": 4,
            "quantity_scale": 4,
            "slippage_tolerance_bps": 5,
            "trade_size": 0
        }],
        "exchanges": exchanges,
        "execution": {
            "execution_style": "taker",
            "max_concurrent_executions": 3,
            "stablecoin_repeg_enabled": true,
            "delayed_exit_enabled": false,
            "auto_resell_held_breakeven": true,
            "hold_on_failed_sell": true,
            "require_breakeven_edge": true,
            "stablecoin_min_consensus_venues": consensus_venues,
            "stablecoin_max_consensus_deviation_bps": 100,
            "stablecoin_grid_levels": grid_levels,
            "stablecoin_wall_multiple": 3,
            "stablecoin_min_wall_notional": wall_floor,
            "stablecoin_grid_order_ttl_secs": 3600,
            "stablecoin_maker_exit": true,
            "stablecoin_maker_exit_max_age_secs": 86400,
            "stablecoin_max_local_spread_bps": 60,
            "delayed_min_entry_discount_bps": min_discount,
            "delayed_max_entry_discount_bps": max_discount,
            "delayed_persistence_ticks": 3,
            "delayed_max_local_spread_bps": max_spread,
            "max_held_positions": 3,
            "hold_stop_loss_bps": 75,
            "max_hold_secs": 432000,
            "breakeven_safety_bps": 3
        },
        "scoring": { "min_success_rate": 0.4, "min_expected_edge_bps": 12, "miss_penalty_bps": 25, "warmup_attempts": 5 }
    });
    ctx.editing.set(String::new());
    ctx.draft.set(Some(seed));
    ctx.draft_version += 1;
    ctx.tab.set(ArbTab::Bots);
}

#[component]
fn VolatileScanner(lang: Language) -> Element {
    let ctx = use_context::<ArbCtx>();
    let mut screen = use_resource(|| async move {
        fetch("/api/arbitrage/api/v1/volatile-screen").await
    });
    let mut search = use_signal(String::new);
    let mut min_edge = use_signal(|| "15".to_string());

    let loading = screen.read().is_none();
    let value = screen.read().as_ref().and_then(|r| r.as_ref()).cloned();
    let terms = search_terms(&search());
    let min_edge_bps = min_edge().trim().parse::<f64>().unwrap_or(0.0);
    let visible: Vec<Value> = value
        .as_ref()
        .map(|v| array_at(v, "candidates"))
        .unwrap_or_default()
        .into_iter()
        .filter(|c| {
            let label = format!(
                "{}/{} {} {}",
                str_field(c, "base"),
                str_field(c, "quote"),
                str_field(c, "buy_venue"),
                str_field(c, "sell_venue")
            )
            .to_uppercase();
            (terms.is_empty() || terms.iter().any(|t| label.contains(t))) && f(c, "net_edge_bps") >= min_edge_bps
        })
        .collect();

    rsx! {
        div { class: "arb-card",
            div { class: "arb-opp-head",
                div {
                    h3 { { t(lang, "arbitrage.scan.vol.title") } }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.scan.vol.sub") } }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| screen.restart(),
                    { t(lang, if loading { "arbitrage.scan.screening" } else { "arbitrage.scan.refresh" }) }
                }
            }
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.scan.search") } }
                    input { value: "{search}", placeholder: format!("BTC {} Binance", t(lang, "arbitrage.scan.or")), oninput: move |e| search.set(e.value()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.scan.min_net_edge") } }
                    input { r#type: "number", min: "0", step: "1", value: "{min_edge}", oninput: move |e| min_edge.set(e.value()) }
                }
            }
            if loading {
                div { class: "arb-empty", { t(lang, "arbitrage.scan.vol.loading") } }
            } else if let Some(v) = value.as_ref() {
                {
                    let line = tf(lang, "arbitrage.scan.vol.status", &[
                        ("status", str_field(v, "status")),
                        ("markets", str_field(v, "volatile_markets_considered")),
                        ("routes", str_field(v, "positive_routes_considered")),
                        ("shown", visible.len().to_string()),
                    ]);
                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                }
                { venue_status(lang, v, t(lang, "arbitrage.scan.no_data"), t(lang, "arbitrage.scan.partial")) }
                if visible.is_empty() {
                    div { class: "arb-empty", { t(lang, "arbitrage.scan.vol.none") } }
                } else {
                    div { class: "arb-grid",
                        for c in visible.iter().cloned() {
                            {
                                let pair = format!("{}/{}", str_field(&c, "base"), str_field(&c, "quote"));
                                let rank = str_field(&c, "rank");
                                let buy_venue = str_field(&c, "buy_venue");
                                let sell_venue = str_field(&c, "sell_venue");
                                let buy_ask = format_price(f(&c, "buy_ask"));
                                let sell_bid = format_price(f(&c, "sell_bid"));
                                let net = format!("{:.1}", f(&c, "net_edge_bps"));
                                let gross = format!("{:.1}", f(&c, "gross_edge_bps"));
                                let buy_fee = format!("{:.1}", f(&c, "buy_fee_bps"));
                                let sell_fee = format!("{:.1}", f(&c, "sell_fee_bps"));
                                let slip = format!("{:.1}", f(&c, "slippage_buffer_bps"));
                                let buy_depth = format!("{:.0}", f(&c, "buy_top_notional"));
                                let sell_depth = format!("{:.0}", f(&c, "sell_top_notional"));
                                let risk_text = c.get("risk_flags").and_then(Value::as_array)
                                    .map(|rows| rows.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" · "))
                                    .unwrap_or_default();
                                let seed_pair = pair.clone();
                                let seed_buy = buy_venue.clone();
                                let seed_sell = sell_venue.clone();
                                let (buy_fee_n, sell_fee_n) = (f(&c, "buy_fee_bps"), f(&c, "sell_fee_bps"));
                                rsx! {
                                    div { class: "arb-card",
                                        div { class: "arb-opp-head",
                                            h3 { "#{rank} {pair}" }
                                            span { class: "arb-opp-edge pos", { tf(lang, "arbitrage.scan.bps_net", &[("n", net.clone())]) } }
                                        }
                                        p { class: "arb-opp-sub",
                                            { tf(lang, "arbitrage.scan.vol.route", &[("buy", buy_venue.clone()), ("ask", buy_ask), ("sell", sell_venue.clone()), ("bid", sell_bid)]) }
                                        }
                                        p { class: "arb-opp-sub", { tf(lang, "arbitrage.scan.vol.net_gross", &[("net", net), ("gross", gross)]) } }
                                        p { class: "arb-opp-sub", { tf(lang, "arbitrage.scan.vol.fees", &[("buy", buy_fee), ("sell", sell_fee), ("slip", slip)]) } }
                                        p { class: "arb-opp-sub", { tf(lang, "arbitrage.scan.vol.depth", &[("buy", buy_depth), ("sell", sell_depth)]) } }
                                        if !risk_text.is_empty() {
                                            p { class: "arb-opp-sub warn", "{risk_text}" }
                                        }
                                        button {
                                            class: "arb-btn",
                                            r#type: "button",
                                            onclick: move |_| {
                                                let buy_type = scanner_venue_type(&seed_buy);
                                                let sell_type = scanner_venue_type(&seed_sell);
                                                let mut fees = serde_json::Map::new();
                                                if !buy_type.is_empty() {
                                                    fees.insert(buy_type.into(), Value::from(buy_fee_n.to_string()));
                                                }
                                                if !sell_type.is_empty() {
                                                    fees.insert(sell_type.into(), Value::from(sell_fee_n.to_string()));
                                                }
                                                let venues: Vec<&str> = [buy_type, sell_type].into_iter().filter(|v| !v.is_empty()).collect();
                                                send_to_bots(ctx, serde_json::json!({
                                                    "name": format!("Volatile paper {seed_pair}"),
                                                    "paperTrading": true,
                                                    "symbols": seed_pair,
                                                    "executionStyle": "taker",
                                                    "stablecoinRepegEnabled": false,
                                                    "delayedExitEnabled": false,
                                                    "holdOnFailedSell": true,
                                                    "autoResellHeldBreakeven": true,
                                                    "requireBreakevenEdge": true,
                                                    "feeOverridesBps": fees,
                                                    "selectedExchanges": venues,
                                                }));
                                            },
                                            { t(lang, "arbitrage.scan.vol.use") }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                {
                    let rejected = array_at(v, "rejected_preview");
                    rsx! {
                        details { style: "margin-top: 0.8rem;",
                            summary { { tf(lang, "arbitrage.scan.rejected", &[("n", rejected.len().to_string())]) } }
                            for c in rejected.iter() {
                                {
                                    let line = format!(
                                        "{}/{} · {} → {}",
                                        str_field(c, "base"), str_field(c, "quote"),
                                        str_field(c, "buy_venue"), str_field(c, "sell_venue")
                                    );
                                    let reasons = c.get("rejection_reasons").and_then(Value::as_array)
                                        .map(|rows| rows.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
                                        .unwrap_or_default();
                                    rsx! { p { class: "arb-opp-sub", "{line}: {reasons}" } }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "arb-empty", { t(lang, "arbitrage.scan.vol.unreachable") } }
            }
            p { class: "arb-opp-sub", { t(lang, "arbitrage.scan.vol.footer") } }
        }
    }
}

#[component]
fn PerpSpreadScanner(lang: Language) -> Element {
    let mut screen = use_resource(|| async move {
        fetch("/api/arbitrage/api/v1/perp-spread-screen").await
    });
    let loading = screen.read().is_none();
    let value = screen.read().as_ref().and_then(|r| r.as_ref()).cloned();

    rsx! {
        div { class: "arb-card",
            div { class: "arb-opp-head",
                div {
                    h3 { { t(lang, "arbitrage.scan.perp.title") } }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.scan.perp.sub") } }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| screen.restart(),
                    { t(lang, if loading { "arbitrage.scan.scanning" } else { "arbitrage.scan.refresh" }) }
                }
            }
            if loading {
                div { class: "arb-empty", { t(lang, "arbitrage.scan.perp.loading") } }
            } else if let Some(v) = value.as_ref() {
                {
                    let collisions = f(v, "ticker_collisions");
                    let mut line = tf(lang, "arbitrage.scan.perp.status", &[
                        ("status", str_field(v, "status")),
                        ("pairs", str_field(v, "pairs_compared")),
                        ("warm", str_field(v, "pairs_warm")),
                        ("gap", format!("{:.1}", f(v, "widest_raw_spread_bps"))),
                    ]);
                    if collisions > 0.0 {
                        line.push_str(&tf(lang, "arbitrage.scan.perp.collisions", &[("n", collisions.to_string())]));
                    }
                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                }
                { venue_status(lang, v, t(lang, "arbitrage.scan.perp.no_data"), t(lang, "arbitrage.scan.perp.partial")) }
                if f(v, "pairs_warm") == 0.0 {
                    div { class: "arb-note", { t(lang, "arbitrage.scan.perp.warming") } }
                }
                {
                    let candidates = array_at(v, "candidates");
                    rsx! {
                        if candidates.is_empty() {
                            div { class: "arb-empty", { t(lang, "arbitrage.scan.perp.none") } }
                        } else {
                            div { class: "arb-grid",
                                for row in candidates.iter() {
                                    {
                                        let depth = t(lang, if bool_field(row, "depth_verified") { "arbitrage.scan.perp.depth_ok" } else { "arbitrage.scan.perp.depth_no" });
                                        let funding = f(row, "funding_carry_bps");
                                        let head = format!("#{} {}", str_field(row, "rank"), str_field(row, "symbol"));
                                        let net = tf(lang, "arbitrage.scan.bps_net", &[("n", format!("{:.1}", f(row, "net_edge_bps")))]);
                                        let legs = tf(lang, "arbitrage.scan.perp.legs", &[
                                            ("long", str_field(row, "long_venue")),
                                            ("ask", format_price(f(row, "long_ask"))),
                                            ("short", str_field(row, "short_venue")),
                                            ("bid", format_price(f(row, "short_bid"))),
                                        ]);
                                        let gap = tf(lang, "arbitrage.scan.perp.gap", &[
                                            ("raw", format!("{:.1}", f(row, "entry_spread_bps"))),
                                            ("dev", format!("{:.1}", f(row, "deviation_bps"))),
                                            ("base", format!("{:.1}", f(row, "baseline_spread_bps"))),
                                        ]);
                                        let costs = tf(lang, "arbitrage.scan.perp.costs", &[
                                            ("fees", format!("{:.1}", f(row, "roundtrip_fee_bps"))),
                                            ("funding", format!("{}{funding:.1}", if funding >= 0.0 { "+" } else { "" })),
                                        ]);
                                        let obs = tf(lang, "arbitrage.scan.perp.obs", &[("n", str_field(row, "observations")), ("depth", depth.to_string())]);
                                        rsx! {
                                            div { class: "arb-card",
                                                div { class: "arb-opp-head",
                                                    h3 { "{head}" }
                                                    span { class: "arb-opp-edge pos", "{net}" }
                                                }
                                                p { class: "arb-opp-sub", "{legs}" }
                                                p { class: "arb-opp-sub", "{gap}" }
                                                p { class: "arb-opp-sub", "{costs}" }
                                                p { class: "arb-opp-sub", "{obs}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                {
                    let summary = array_at(v, "rejection_summary");
                    rsx! {
                        if !summary.is_empty() {
                            div { class: "arb-presets",
                                for entry in summary.iter() {
                                    {
                                        let chip = format!("{} · {}", str_field(entry, "reason"), str_field(entry, "count"));
                                        rsx! { span { class: "arb-pill", "{chip}" } }
                                    }
                                }
                            }
                        }
                    }
                }
                {
                    let rejected = array_at(v, "rejected_preview");
                    rsx! {
                        details { style: "margin-top: 0.8rem;",
                            summary { { tf(lang, "arbitrage.scan.rejected", &[("n", rejected.len().to_string())]) } }
                            for row in rejected.iter() {
                                {
                                    let reason = {
                                        let r = str_field(row, "reject_reason");
                                        if r.is_empty() || r == "—" { t(lang, "arbitrage.scan.unspecified").to_string() } else { r }
                                    };
                                    let line = tf(lang, "arbitrage.scan.perp.rejected_line", &[
                                        ("symbol", str_field(row, "symbol")),
                                        ("long", str_field(row, "long_venue")),
                                        ("short", str_field(row, "short_venue")),
                                        ("raw", format!("{:.1}", f(row, "entry_spread_bps"))),
                                        ("reason", reason),
                                    ]);
                                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "arb-empty", { t(lang, "arbitrage.scan.perp.unreachable") } }
            }
            p { class: "arb-opp-sub", { t(lang, "arbitrage.scan.perp.footer") } }
        }
    }
}
