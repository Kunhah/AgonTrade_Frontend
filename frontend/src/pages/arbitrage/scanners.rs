//! Scanners tab: the three market screens that feed the bot form, gathered in
//! one place instead of stacked above the bot editor.
//!
//! * Stablecoin deviation - recurring 0.25%+ daily movement on lesser-known
//!   stable pairs, seeded into a paper grid bot.
//! * Volatile routes - net-positive buy-here/sell-there spot routes after fees
//!   and a slippage buffer.
//! * Perp convergence - delta-neutral perp/perp spreads measured against each
//!   pair's own usual offset. Signals only; it places no orders.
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
fn search_terms(raw: &str) -> Vec<String> {
    raw.trim()
        .to_uppercase()
        .replace('|', " OR ")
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
fn venue_status(v: &Value, unavailable_title: &str, partial_title: &str) -> Element {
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
                        if d.is_empty() || d == "—" { "unavailable".to_string() } else { d }
                    };
                    rsx! { p { class: "arb-opp-sub", "{name}: {detail}" } }
                }
            }
        }
    }
}

#[component]
pub(super) fn ScannersTab(lang: Language) -> Element {
    let mut screen = use_signal(|| Screen::Stablecoin);
    rsx! {
        h2 { class: "arb-section-h", "Scanners" }
        p { class: "arb-sub", "Market screens that find candidates for a bot. Each one ranks what the market looks like right now or historically; none of them trades. “Use in paper” loads a candidate into the Bots editor for review." }
        div { class: "arb-filters",
            button {
                class: if screen() == Screen::Stablecoin { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::Stablecoin),
                "Stablecoin deviation"
            }
            button {
                class: if screen() == Screen::Volatile { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::Volatile),
                "Volatile routes"
            }
            button {
                class: if screen() == Screen::Perp { "arb-filter active" } else { "arb-filter" },
                onclick: move |_| screen.set(Screen::Perp),
                "Perp convergence"
            }
        }
        match screen() {
            Screen::Stablecoin => rsx!( StablecoinScanner { lang } ),
            Screen::Volatile => rsx!( VolatileScanner {} ),
            Screen::Perp => rsx!( PerpSpreadScanner {} ),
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
                    h3 { "Stablecoin deviation strategy · recurring stablecoin deviations" }
                    p { class: "arb-opp-sub", "Finds lesser-known pairs with at least one year of recurring 0.25%+ daily movement. It does not require the coin to be cheap at this exact moment." }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| stablecoin_screen.restart(),
                    if loading { "Screening…" } else { "Refresh" }
                }
            }

            // Requested one-venue paper grids.
            div { class: "arb-card", style: "margin: 0.8rem 0;",
                strong { "Requested paper tests" }
                p { class: "arb-opp-sub", "Load one market directly into a single-venue paper grid. These are user-supplied volatility tests, not scanner-approved recommendations; freshness, L2 walls, fees and the exit target are still enforced." }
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
                            "{symbol} · {venue} → load"
                        }
                    }
                }
            }

            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { "Search pair / venue" }
                    input { value: "{scanner_search}", placeholder: "PYUSD or Bybit", oninput: move |e| scanner_search.set(e.value()) }
                }
                div { class: "arb-field",
                    label { "Minimum history days" }
                    input { r#type: "number", min: "1", value: "{scanner_min_history}", oninput: move |e| scanner_min_history.set(e.value()) }
                }
                div { class: "arb-field",
                    label { "Minimum daily range (bps)" }
                    input { r#type: "number", min: "0", value: "{scanner_min_range}", oninput: move |e| scanner_min_range.set(e.value()) }
                }
                div { class: "arb-field",
                    label { "Maximum open peg-breach days" }
                    input { r#type: "number", min: "0", value: "{scanner_max_breach}", oninput: move |e| scanner_max_breach.set(e.value()) }
                }
                div { class: "arb-field",
                    label { "Minimum supports" }
                    input { r#type: "number", min: "2", max: "4", value: "{scanner_min_supports}", oninput: move |e| scanner_min_supports.set(e.value()) }
                }
            }
            if let Some(v) = screen_value.as_ref() {
                {
                    let line = format!(
                        "Status: {} · {} catalog assets · {} stable markets · {} shown",
                        str_field(v, "status"),
                        str_field(v, "catalog_assets"),
                        str_field(v, "stablecoin_markets_considered"),
                        shown_candidates.len()
                    );
                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                }
                { venue_status(v, "Scanner has no exchange data. This is a connectivity/deployment failure, not a filter result.", "Some venues were unavailable, so this is a smaller-than-normal market universe.") }
            }
            if loading {
                div { class: "arb-empty", "Loading stablecoin scanner…" }
            } else if screen_value.is_none() {
                div { class: "arb-empty", { t(lang, "arbitrage.unreachable") } }
            } else if shown_candidates.is_empty() {
                div { class: "arb-empty", "No qualified pair matches these filters. Rejected rows remain visible below with their reasons." }
            } else {
                div { class: "arb-note",
                    strong { "How to run the method: " }
                    "choose a historically qualified pair below and click “Use stablecoin deviation strategy in paper,” review its detected support levels and connected venues in the Bots editor, then save. The bot divides capital across 2–4 live order-book walls, posts a bid one tick ahead of a buy wall, and after a fill posts the exit immediately before a sell wall. It stops qualifying coins that remain outside 0.99–1.01 for more than five daily closes."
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
                                if s.is_empty() { "none".to_string() } else { s }
                            };
                            let accts_for_seed = accts.clone();
                            rsx! {
                                div { class: "arb-card",
                                    div { class: "arb-opp-head",
                                        h3 { "#{rank} {pair}" }
                                        span { class: "arb-pill", "{venue}" }
                                    }
                                    p { class: "arb-opp-sub", "{matching_venues} matching venues · current discount {current_discount} bps" }
                                    p { class: "arb-opp-sub", "{history} days · historical average range {range} bps/day" }
                                    p { class: "arb-opp-sub", "{net_range} bps/day left after the {round_trip_cost} bps round trip ({maker_fee} maker + {taker_fee} taker)" }
                                    p { class: "arb-opp-sub", "Supports (last {support_window} days): {support_text}" }
                                    if !risk_text.is_empty() {
                                        p { class: "arb-opp-sub warn", "Warnings: {risk_text}" }
                                    }
                                    button {
                                        class: "arb-btn",
                                        r#type: "button",
                                        onclick: move |_| seed_stablecoin_candidate(ctx, &candidate, &accts_for_seed),
                                        "Use stablecoin deviation strategy in paper"
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(rejected) = screen_value.as_ref().map(|value| array_at(value, "rejected_preview")) {
                details { style: "margin-top: 0.8rem;",
                    summary { "Rejected preview ({rejected.len()})" }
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
            p { class: "arb-opp-sub", "These controls rank historical watchlist candidates; they do not manufacture an entry. Current thin depth, low volume, single-venue coverage and broad depeg are shown as warnings and are rechecked before every paper or live order." }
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
fn VolatileScanner() -> Element {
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
                    h3 { "Volatile cross-exchange scanner · immediate spot routes" }
                    p { class: "arb-opp-sub", "Finds net-positive routes to buy on one venue and sell on another after configured fees and a slippage buffer." }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| screen.restart(),
                    if loading { "Screening…" } else { "Refresh" }
                }
            }
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { "Search pair / venue" }
                    input { value: "{search}", placeholder: "BTC or Binance", oninput: move |e| search.set(e.value()) }
                }
                div { class: "arb-field",
                    label { "Minimum net edge (bps)" }
                    input { r#type: "number", min: "0", step: "1", value: "{min_edge}", oninput: move |e| min_edge.set(e.value()) }
                }
            }
            if loading {
                div { class: "arb-empty", "Screening routes…" }
            } else if let Some(v) = value.as_ref() {
                {
                    let line = format!(
                        "Status: {} · {} volatile markets · {} positive routes · {} shown",
                        str_field(v, "status"),
                        str_field(v, "volatile_markets_considered"),
                        str_field(v, "positive_routes_considered"),
                        visible.len()
                    );
                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                }
                { venue_status(v, "Scanner has no exchange data.", "Some venues were unavailable, so this is a smaller-than-normal market universe.") }
                if visible.is_empty() {
                    div { class: "arb-empty", "No positive route matches these filters. Rejected rows remain visible below with their reasons." }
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
                                            span { class: "arb-opp-edge pos", "{net} bps net" }
                                        }
                                        p { class: "arb-opp-sub", "Buy {buy_venue} at {buy_ask} → sell {sell_venue} at {sell_bid}" }
                                        p { class: "arb-opp-sub", "{net} bps net from {gross} bps gross" }
                                        p { class: "arb-opp-sub", "Fees: {buy_fee} + {sell_fee} bps · slippage buffer {slip} bps" }
                                        p { class: "arb-opp-sub", "Top depth: ${buy_depth} buy · ${sell_depth} sell" }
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
                                            "Use route in paper"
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
                            summary { "Rejected preview ({rejected.len()})" }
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
                div { class: "arb-empty", "The volatile scanner could not be reached. The arbitrage service may be down or still starting." }
            }
            p { class: "arb-opp-sub", "Routes are a moment-in-time screen, not a promise of execution. The bot rechecks both order books, depth, fees and net edge immediately before placing an order." }
        }
    }
}

#[component]
fn PerpSpreadScanner() -> Element {
    let mut screen = use_resource(|| async move {
        fetch("/api/arbitrage/api/v1/perp-spread-screen").await
    });
    let loading = screen.read().is_none();
    let value = screen.read().as_ref().and_then(|r| r.as_ref()).cloned();

    rsx! {
        div { class: "arb-card",
            div { class: "arb-opp-head",
                div {
                    h3 { "Perp convergence scanner · delta-neutral, held to close" }
                    p { class: "arb-opp-sub", "Long the cheaper perp venue, short the richer one, hold until the pair returns to its usual offset. Edge is the deviation from that offset - not the raw gap, most of which never converges." }
                }
                button {
                    class: "arb-btn ghost",
                    disabled: loading,
                    onclick: move |_| screen.restart(),
                    if loading { "Scanning…" } else { "Refresh" }
                }
            }
            if loading {
                div { class: "arb-empty", "Scanning perps…" }
            } else if let Some(v) = value.as_ref() {
                {
                    let collisions = f(v, "ticker_collisions");
                    let mut line = format!(
                        "Status: {} · {} contracts on both venues · {} with a trusted baseline · widest raw gap {:.1} bps",
                        str_field(v, "status"),
                        str_field(v, "pairs_compared"),
                        str_field(v, "pairs_warm"),
                        f(v, "widest_raw_spread_bps")
                    );
                    if collisions > 0.0 {
                        line.push_str(&format!(" · {collisions} ticker collision(s) excluded"));
                    }
                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                }
                { venue_status(v, "Scanner has no perp venue data.", "One perp venue was unavailable, so only part of the universe was compared.") }
                if f(v, "pairs_warm") == 0.0 {
                    div { class: "arb-note", "Baselines are still building. Each pair needs its normal offset observed over time before a deviation means anything, so nothing qualifies during the first several minutes of a fresh scanner." }
                }
                {
                    let candidates = array_at(v, "candidates");
                    rsx! {
                        if candidates.is_empty() {
                            div { class: "arb-empty", "No convergence candidate clears fees, funding and the baseline right now. Rejected rows below show which gate each one failed." }
                        } else {
                            div { class: "arb-grid",
                                for row in candidates.iter() {
                                    {
                                        let depth = if bool_field(row, "depth_verified") { "depth confirmed on both legs" } else { "depth not probed" };
                                        let funding = f(row, "funding_carry_bps");
                                        let head = format!("#{} {}", str_field(row, "rank"), str_field(row, "symbol"));
                                        let net = format!("{:.1} bps net", f(row, "net_edge_bps"));
                                        let legs = format!(
                                            "Long {} at {} · short {} at {}",
                                            str_field(row, "long_venue"), format_price(f(row, "long_ask")),
                                            str_field(row, "short_venue"), format_price(f(row, "short_bid"))
                                        );
                                        let gap = format!(
                                            "Raw gap {:.1} bps, of which {:.1} can converge (baseline {:.1} bps)",
                                            f(row, "entry_spread_bps"), f(row, "deviation_bps"), f(row, "baseline_spread_bps")
                                        );
                                        let costs = format!(
                                            "Fees {:.1} bps round trip · funding {}{:.1} bps over the hold",
                                            f(row, "roundtrip_fee_bps"), if funding >= 0.0 { "+" } else { "" }, funding
                                        );
                                        let obs = format!("{} baseline observations · {depth}", str_field(row, "observations"));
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
                            summary { "Rejected preview ({rejected.len()})" }
                            for row in rejected.iter() {
                                {
                                    let reason = {
                                        let r = str_field(row, "reject_reason");
                                        if r.is_empty() || r == "—" { "unspecified".to_string() } else { r }
                                    };
                                    let line = format!(
                                        "{} · long {} / short {} · raw {:.1} bps: {reason}",
                                        str_field(row, "symbol"), str_field(row, "long_venue"),
                                        str_field(row, "short_venue"), f(row, "entry_spread_bps")
                                    );
                                    rsx! { p { class: "arb-opp-sub", "{line}" } }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "arb-empty", "The perp scanner could not be reached. The arbitrage service may be down or still starting." }
            }
            p { class: "arb-opp-sub", "Signals only - this strategy places no orders. Both legs are perpetuals, so the position carries funding and needs margin on each venue; the gap is realised at convergence, never instantly." }
        }
    }
}
