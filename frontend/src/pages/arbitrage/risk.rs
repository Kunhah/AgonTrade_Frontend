//! Live risk state for the focused bot: every configured limit and how much
//! of it is used, exposure by venue and symbol (held inventory included),
//! routes the bot has paused after a loss, and today's refusals.
//!
//! Reads `risk[profile_id]` from the `/state` snapshot, which the bot
//! republishes every couple of seconds and lets expire when it stops, so an
//! absent entry means "not running", never "no risk".

use super::*;

/// i18n key for a risk-controller rejection reason (`RiskRejection::as_str`).
pub(super) fn reason_key(reason: &str) -> &'static str {
    match reason {
        "kill_switch" => "arbitrage.risk.reason.kill_switch",
        "trade_notional_limit" => "arbitrage.risk.reason.trade_notional_limit",
        "daily_loss_limit" => "arbitrage.risk.reason.daily_loss_limit",
        "symbol_notional_cap" => "arbitrage.risk.reason.symbol_notional_cap",
        "total_notional_cap" => "arbitrage.risk.reason.total_notional_cap",
        "venue_notional_cap" => "arbitrage.risk.reason.venue_notional_cap",
        "loss_streak_halt" => "arbitrage.risk.reason.loss_streak_halt",
        "intraday_drawdown_halt" => "arbitrage.risk.reason.intraday_drawdown_halt",
        "route_cooldown" => "arbitrage.risk.reason.route_cooldown",
        _ => "arbitrage.risk.reason.other",
    }
}

/// i18n key for a limit row (`LimitUsage::key`).
fn limit_key(key: &str) -> &'static str {
    match key {
        "daily_loss_limit" => "arbitrage.risk.limit.daily_loss_limit",
        "intraday_drawdown" => "arbitrage.risk.limit.intraday_drawdown",
        "total_notional" => "arbitrage.risk.limit.total_notional",
        "symbol_notional" => "arbitrage.risk.limit.symbol_notional",
        "venue_notional" => "arbitrage.risk.limit.venue_notional",
        "loss_streak" => "arbitrage.risk.limit.loss_streak",
        _ => "arbitrage.risk.limit.other",
    }
}

fn duration_text(secs: f64) -> String {
    let secs = secs.max(0.0).round() as i64;
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

fn usd(v: f64) -> String {
    let sign = if v < 0.0 { "-" } else { "" };
    format!("{sign}${:.2}", v.abs())
}

fn signed_usd(v: f64) -> String {
    if v > 0.0 { format!("+${v:.2}") } else { usd(v) }
}

/// The focused bot's risk snapshot, if it is running and publishing one.
pub(super) fn risk_for<'a>(state: &'a Value, profile_id: &str) -> Option<&'a Value> {
    let map = state.get("risk")?.as_object()?;
    if profile_id.is_empty() {
        // No bot in focus: show the only one, if there is exactly one.
        return (map.len() == 1).then(|| map.values().next()).flatten();
    }
    map.get(profile_id)
}

#[component]
pub(super) fn RiskPanel(lang: Language, state: Value) -> Element {
    let ctx = use_context::<ArbCtx>();
    let profile_id = (ctx.selected)();
    let Some(risk) = risk_for(&state, &profile_id).cloned() else {
        if !(ctx.advanced)() {
            return rsx!();
        }
        return rsx! {
            h3 { class: "arb-section-h", { t(lang, "arbitrage.risk.title") } }
            p { class: "arb-sub", { t(lang, "arbitrage.risk.unreported") } }
        };
    };

    let pnl = num_opt(&risk, "realized_pnl_today_usd").unwrap_or(0.0);
    let peak = num_opt(&risk, "peak_pnl_today_usd").unwrap_or(0.0);
    let drawdown = num_opt(&risk, "drawdown_from_peak_usd").unwrap_or(0.0);
    let trades = num_opt(&risk, "trades_today").unwrap_or(0.0);
    let wins = num_opt(&risk, "wins_today").unwrap_or(0.0);
    let losses = num_opt(&risk, "losses_today").unwrap_or(0.0);
    let streak = num_opt(&risk, "consecutive_losses").unwrap_or(0.0);
    let in_flight = num_opt(&risk, "in_flight_notional_usd").unwrap_or(0.0);
    let held = num_opt(&risk, "held_notional_usd").unwrap_or(0.0);
    let limits = array_at(&risk, "limits");
    let by_venue = array_at(&risk, "exposure_by_venue");
    let by_symbol = array_at(&risk, "exposure_by_symbol");
    let cooling = array_at(&risk, "cooling_routes");
    let rejections: Vec<(String, f64)> = array_at(&risk, "rejections_today")
        .iter()
        .filter_map(|pair| {
            let pair = pair.as_array()?;
            Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.as_f64()?))
        })
        .collect();
    let halt = risk.get("halt").filter(|h| !h.is_null()).cloned();
    let gross = in_flight + held;
    // Simple mode keeps only the one risk fact a beginner must see: trading
    // has been paused by a limit.
    let advanced = (ctx.advanced)();

    rsx! {
        if advanced {
            h3 { class: "arb-section-h", { t(lang, "arbitrage.risk.title") } }
        }
        if let Some(halt) = halt {
            {
                let reason = str_field(&halt, "reason");
                let resumes = num_opt(&halt, "resumes_in_secs")
                    .map(|s| tf(lang, "arbitrage.risk.resumes_in", &[("t", duration_text(s))]))
                    .unwrap_or_else(|| t(lang, "arbitrage.risk.resumes_manual").to_string());
                rsx! {
                    div { class: "arb-note err", role: "alert",
                        b { { t(lang, "arbitrage.risk.halted") } }
                        " "
                        { t(lang, reason_key(&reason)) }
                        " · "
                        { resumes }
                    }
                }
            }
        }
        if advanced {
            div { class: "arb-stat-grid",
                {
                    workspace::tile(
                        t(lang, "arbitrage.risk.pnl_today"),
                        signed_usd(pnl),
                        if pnl > 0.0 { "pos" } else if pnl < 0.0 { "neg" } else { "" },
                        &tf(lang, "arbitrage.risk.pnl_today_hint", &[("peak", signed_usd(peak))]),
                    )
                }
                {
                    workspace::tile(
                        t(lang, "arbitrage.risk.drawdown"),
                        usd(drawdown),
                        if drawdown > 0.0 { "warn" } else { "" },
                        t(lang, "arbitrage.risk.drawdown_hint"),
                    )
                }
                {
                    workspace::tile(
                        t(lang, "arbitrage.risk.trades_today"),
                        format!("{trades:.0}"),
                        "",
                        &tf(lang, "arbitrage.risk.trades_today_hint", &[("w", format!("{wins:.0}")), ("l", format!("{losses:.0}"))]),
                    )
                }
                {
                    workspace::tile(
                        t(lang, "arbitrage.risk.streak"),
                        format!("{streak:.0}"),
                        if streak >= 3.0 { "warn" } else { "" },
                        t(lang, "arbitrage.risk.streak_hint"),
                    )
                }
                {
                    workspace::tile(
                        t(lang, "arbitrage.risk.gross"),
                        usd(gross),
                        "",
                        &tf(lang, "arbitrage.risk.gross_hint", &[("f", usd(in_flight)), ("h", usd(held))]),
                    )
                }
            }

            if limits.is_empty() {
                p { class: "arb-sub", { t(lang, "arbitrage.risk.no_limits") } }
            } else {
                div { class: "arb-table-wrap",
                    table { class: "arb-table",
                        thead {
                            tr {
                                th { { t(lang, "arbitrage.risk.col.limit") } }
                                th { { t(lang, "arbitrage.risk.col.used") } }
                                th { { t(lang, "arbitrage.risk.col.cap") } }
                                th { style: "min-width: 8rem;", { t(lang, "arbitrage.risk.col.utilization") } }
                                th { { t(lang, "arbitrage.risk.col.where") } }
                            }
                        }
                        tbody {
                            for limit in limits.iter().cloned() {
                                {
                                    let is_usd = str_field(&limit, "unit") == "usd";
                                    let fmt = |v: f64| if is_usd { usd(v) } else { format!("{v:.0}") };
                                    let used = num_opt(&limit, "used").unwrap_or(0.0);
                                    let cap = num_opt(&limit, "limit").unwrap_or(0.0);
                                    let util = num_opt(&limit, "utilization_pct");
                                    let tone = match util {
                                        Some(u) if u >= 100.0 => "bad",
                                        Some(u) if u >= 75.0 => "warn",
                                        _ => "good",
                                    };
                                    let detail = limit.get("detail").and_then(|d| d.as_str()).unwrap_or("").to_string();
                                    rsx! {
                                        tr { class: if tone == "bad" { "bad" } else { "" },
                                            td { { t(lang, limit_key(&str_field(&limit, "key"))) } }
                                            td { { fmt(used) } }
                                            td { if cap > 0.0 { { fmt(cap) } } else { { t(lang, "arbitrage.risk.not_set") } } }
                                            td {
                                                if let Some(u) = util {
                                                    div { class: "arb-bar", title: "{u:.1}%",
                                                        div { class: "fill {tone}", style: "width: {u.min(100.0):.1}%;" }
                                                    }
                                                    span { class: "arb-mono-sub", "{u:.1}%" }
                                                } else {
                                                    "—"
                                                }
                                            }
                                            td { if detail.is_empty() { "—" } else { "{detail}" } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if !by_venue.is_empty() || !by_symbol.is_empty() {
                div { class: "arb-grid",
                    { exposure_table(lang, t(lang, "arbitrage.risk.by_venue"), &by_venue, gross) }
                    { exposure_table(lang, t(lang, "arbitrage.risk.by_symbol"), &by_symbol, gross) }
                }
            }

            if !cooling.is_empty() {
                h4 { class: "arb-section-h", { tf(lang, "arbitrage.risk.cooling", &[("n", cooling.len().to_string())]) } }
                div { class: "arb-table-wrap",
                    table { class: "arb-table",
                        thead {
                            tr {
                                th { { t(lang, "arbitrage.risk.col.route") } }
                                th { { t(lang, "arbitrage.risk.col.resumes") } }
                            }
                        }
                        tbody {
                            for route in cooling.iter().cloned() {
                                tr {
                                    td { "{str_field(&route, \"symbol\")} · {str_field(&route, \"buy_exchange\")} → {str_field(&route, \"sell_exchange\")}" }
                                    td { { duration_text(num_opt(&route, "remaining_secs").unwrap_or(0.0)) } }
                                }
                            }
                        }
                    }
                }
            }

            if !rejections.is_empty() {
                p { class: "arb-sub", { t(lang, "arbitrage.risk.rejections") } }
                div { class: "arb-chips",
                    for (reason, count) in rejections {
                        span { class: "arb-badge", "{t(lang, reason_key(&reason))} × {count:.0}" }
                    }
                }
            }
        }
    }
}

fn exposure_table(lang: Language, title: &str, rows: &[Value], gross: f64) -> Element {
    rsx! {
        div { class: "arb-card",
            h3 { "{title}" }
            if rows.is_empty() {
                p { class: "arb-sub", "—" }
            } else {
                table { class: "arb-table",
                    thead {
                        tr {
                            th { { t(lang, "arbitrage.risk.col.name") } }
                            th { { t(lang, "arbitrage.risk.col.notional") } }
                            th { { t(lang, "arbitrage.risk.col.share") } }
                        }
                    }
                    tbody {
                        for row in rows.iter().take(8).cloned() {
                            {
                                let notional = num_opt(&row, "notional_usd").unwrap_or(0.0);
                                // Venue rows count both legs, so shares can sum past 100%.
                                let share = if gross > 0.0 { notional / gross * 100.0 } else { 0.0 };
                                rsx! {
                                    tr {
                                        td { { str_field(&row, "key") } }
                                        td { { usd(notional) } }
                                        td { "{share:.0}%" }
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_backend_rejection_has_its_own_label() {
        for reason in [
            "kill_switch",
            "trade_notional_limit",
            "daily_loss_limit",
            "symbol_notional_cap",
            "total_notional_cap",
            "venue_notional_cap",
            "loss_streak_halt",
            "intraday_drawdown_halt",
            "route_cooldown",
        ] {
            assert_ne!(reason_key(reason), "arbitrage.risk.reason.other", "{reason}");
        }
    }

    #[test]
    fn the_focused_bot_reads_its_own_snapshot() {
        let state = json!({ "risk": { "a": { "trades_today": 1 }, "b": { "trades_today": 2 } } });
        assert_eq!(risk_for(&state, "b").and_then(|r| r["trades_today"].as_i64()), Some(2));
        assert!(risk_for(&state, "c").is_none(), "a stopped bot must not borrow another's");
        assert!(risk_for(&state, "").is_none(), "ambiguous with two bots and none in focus");
    }

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration_text(42.0), "42s");
        assert_eq!(duration_text(125.0), "2m 05s");
        assert_eq!(duration_text(3720.0), "1h 02m");
    }
}
