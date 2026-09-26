//! The selected-bot workspace shared across tabs, ported from the source
//! dashboard: one bot is "in focus" and the Overview status, Bots workspace
//! summary, Live Feed and History all read that bot's slice of the service
//! (`/state?profile_id=`, `/trades?profile_id=`), so a figure on one tab
//! reconciles with the same figure on another.

use super::*;

pub(super) const STATE_PATH: &str = "/api/arbitrage/api/v1/state";

/// `path` scoped to one bot (`profile_id=`), or unchanged when none is selected.
pub(super) fn scoped(path: &str, profile_id: &str) -> String {
    if profile_id.is_empty() {
        return path.to_string();
    }
    let sep = if path.contains('?') { '&' } else { '?' };
    format!("{path}{sep}profile_id={profile_id}")
}

pub(super) fn profile_list(ctx: &ArbCtx) -> Vec<Value> {
    ctx.profiles
        .read()
        .as_ref()
        .and_then(|o| o.as_ref())
        .map(top_array)
        .unwrap_or_default()
}

pub(super) fn account_list(ctx: &ArbCtx) -> Vec<Value> {
    ctx.accounts
        .read()
        .as_ref()
        .and_then(|o| o.as_ref())
        .map(top_array)
        .unwrap_or_default()
}

pub(super) fn find_profile(ctx: &ArbCtx, id: &str) -> Option<Value> {
    if id.is_empty() {
        return None;
    }
    profile_list(ctx).into_iter().find(|p| str_field(p, "profile_id") == id)
}

fn profile_name(p: &Value) -> String {
    let n = str_field(p, "name");
    if n.is_empty() || n == "—" { str_field(p, "profile_id") } else { n }
}

/// Paper = real market data, simulated fills. A profile is live only when its
/// metadata says `mode=live` and it is not paper-flagged (the service's rule).
fn profile_is_paper(p: &Value) -> bool {
    let meta = p.get("metadata");
    let paper = meta.and_then(|m| m.get("paper_trading")).and_then(Value::as_bool).unwrap_or(false);
    let live = meta.and_then(|m| m.get("mode")).and_then(Value::as_str) == Some("live");
    paper || !live
}

fn profile_mode_label(p: &Value) -> &'static str {
    if profile_is_paper(p) { "Paper test · simulated fills" } else { "Live" }
}

fn profile_description(p: &Value) -> String {
    let d = str_field(p, "description");
    if d.is_empty() || d == "—" { "No description provided.".to_string() } else { d }
}

/// "`name · mode · active`" for bot pickers.
fn picker_label(p: &Value) -> String {
    format!(
        "{} · {} · {}",
        profile_name(p),
        if profile_is_paper(p) { "Paper" } else { "Live" },
        if bool_field(p, "is_active") { "active" } else { "stopped" }
    )
}

/// Seconds since an RFC-3339 timestamp, if parseable.
fn age_secs(iso: &str) -> Option<f64> {
    parse_iso_ms(iso).map(|ms| ((now_ms() - ms) / 1000.0).max(0.0))
}

fn relative(iso: &str) -> String {
    match age_secs(iso) {
        None => "—".to_string(),
        Some(s) if s < 60.0 => format!("{}s ago", s.round() as i64),
        Some(s) if s < 3600.0 => format!("{}m ago", (s / 60.0).round() as i64),
        Some(s) if s < 86_400.0 => format!("{}h ago", (s / 3600.0).round() as i64),
        Some(s) => format!("{}d ago", (s / 86_400.0).round() as i64),
    }
}

/// A labelled stat tile (`arb-stat`) with a tone and a caption.
fn tile(label: &str, value: String, tone: &str, hint: &str) -> Element {
    let cls = format!("sv {}", if tone.is_empty() { "flat" } else { tone });
    rsx! {
        div { class: "arb-stat",
            p { class: "sl", "{label}" }
            div { class: "{cls}", "{value}" }
            if !hint.is_empty() {
                p { class: "sh", "{hint}" }
            }
        }
    }
}

/// Execution-derived counts for one bot's recent executions (the snapshot's
/// capped window).
pub(super) struct ExecStats {
    pub attempts: usize,
    pub clean: usize,
    pub hedged: usize,
    pub failed: usize,
    pub realized_count: usize,
    pub avg_realized_bps: Option<f64>,
    pub wins: usize,
    pub losses: usize,
}

pub(super) fn exec_stats(executions: &[Value]) -> ExecStats {
    let mut s = ExecStats {
        attempts: executions.len(),
        clean: 0,
        hedged: 0,
        failed: 0,
        realized_count: 0,
        avg_realized_bps: None,
        wins: 0,
        losses: 0,
    };
    let mut sum = 0.0;
    for e in executions {
        match str_field(e, "status").as_str() {
            "success" => s.clean += 1,
            "buy_only_hedged" | "sell_only_hedged" => s.hedged += 1,
            "failed" => s.failed += 1,
            _ => {}
        }
        if let Some(r) = num_opt(e, "realized_edge_bps") {
            s.realized_count += 1;
            sum += r;
            if r > 0.0 {
                s.wins += 1;
            } else if r < 0.0 {
                s.losses += 1;
            }
        }
    }
    if s.realized_count > 0 {
        s.avg_realized_bps = Some(sum / s.realized_count as f64);
    }
    s
}

fn pct(n: usize, d: usize) -> Option<f64> {
    if d == 0 { None } else { Some(n as f64 * 100.0 / d as f64) }
}

/// Newest of the snapshot's `updated_at` and its freshest quote. The snapshot
/// only ticks on state pushes and can lag a streaming feed by tens of seconds.
fn last_update_age_secs(state: &Value) -> Option<f64> {
    let mut newest = parse_iso_ms(&str_field(state, "updated_at"));
    for q in array_at(state, "quotes") {
        if let Some(ms) = parse_iso_ms(&str_field(&q, "observed_at")) {
            newest = Some(newest.map_or(ms, |n: f64| n.max(ms)));
        }
    }
    newest.map(|ms| ((now_ms() - ms) / 1000.0).max(0.0))
}

/// Bot focus picker shared by Bots, Live Feed and History.
#[component]
pub(super) fn BotScopePicker(label: String, hint: String) -> Element {
    let mut ctx = use_context::<ArbCtx>();
    let bots = profile_list(&ctx);
    if bots.is_empty() {
        return rsx!();
    }
    let current = (ctx.selected)();
    rsx! {
        div { class: "arb-botbar",
            div { class: "arb-field",
                label { "{label}" }
                select {
                    value: "{current}",
                    onchange: move |e| ctx.selected.set(e.value()),
                    if current.is_empty() {
                        option { value: "", disabled: true, "Select a saved bot" }
                    }
                    for b in bots.iter() {
                        {
                            let id = str_field(b, "profile_id");
                            let text = picker_label(b);
                            rsx!( option { value: "{id}", selected: id == current, "{text}" } )
                        }
                    }
                }
            }
            p { class: "arb-sub", style: "margin: 0; font-size: 0.78rem;", "{hint}" }
        }
    }
}

/// Live snapshot of the focused bot, re-read on the feed cadence.
fn use_scoped_state(ctx: ArbCtx) -> Resource<Option<Value>> {
    let mut tick = use_signal(|| 0u32);
    use_future(move || async move {
        loop {
            sleep_ms(FEED_POLL_MS).await;
            tick += 1;
        }
    });
    use_resource(move || {
        let profile = (ctx.selected)();
        let _ = tick();
        async move { fetch(&scoped(STATE_PATH, &profile)).await }
    })
}

/// Overview: workspace status for the focused bot - service health, feed
/// freshness, fill reliability and edge - plus the suggested operating flow.
#[component]
pub(super) fn OverviewStatus(lang: Language) -> Element {
    let _ = lang; // copy here is not translated yet; kept for parity with sibling tabs
    let mut ctx = use_context::<ArbCtx>();
    let state = use_scoped_state(ctx);
    let bots = profile_list(&ctx);
    let accounts = account_list(&ctx);
    let selected = find_profile(&ctx, &(ctx.selected)());

    let state_read = state.read();
    let loaded = state_read.is_some();
    let snapshot: Option<Value> = state_read.as_ref().and_then(|o| o.clone()).filter(|v| !v.is_null());
    let service_ok = matches!(state_read.as_ref(), Some(Some(_)));
    drop(state_read);

    let active_bots = bots.iter().filter(|b| bool_field(b, "is_active")).count();
    let pairs = selected.as_ref().map(|p| array_at(p, "symbols").len()).unwrap_or(0);
    let quotes = snapshot.as_ref().map(|v| array_at(v, "quotes")).unwrap_or_default();
    let executions = snapshot.as_ref().map(|v| array_at(v, "executions")).unwrap_or_default();
    let opportunities = snapshot
        .as_ref()
        .and_then(|v| v.get("totals"))
        .and_then(|t| t.get("opportunities_detected"))
        .and_then(Value::as_u64);
    let stale = quotes
        .iter()
        .filter(|q| age_secs(&str_field(q, "observed_at")).map(|s| s > 10.0).unwrap_or(true))
        .count();
    let recent = executions
        .iter()
        .filter(|e| age_secs(&str_field(e, "recorded_at")).map(|s| s < 30.0).unwrap_or(false))
        .count();
    let stats = exec_stats(&executions);
    let clean_pct = pct(stats.clean, stats.attempts);
    let age = snapshot.as_ref().and_then(last_update_age_secs);

    let feed_text = match age {
        None => ("No live data".to_string(), ""),
        Some(s) if s < 5.0 => ("Live".to_string(), "pos"),
        Some(s) => (format!("Delayed {}s", s.round() as i64), if s < 15.0 { "warn" } else { "neg" }),
    };
    let next_step = if accounts.is_empty() {
        "Add an account"
    } else if bots.is_empty() {
        "Create your first bot"
    } else if selected.is_some() {
        "Review feed or history"
    } else {
        "Select a bot"
    };
    let focus_detail = match selected.as_ref() {
        Some(p) => format!(
            "{} · {} · {} pair{}",
            profile_mode_label(p),
            if bool_field(p, "is_active") { "active" } else { "stopped" },
            pairs,
            if pairs == 1 { "" } else { "s" }
        ),
        None => "Create a bot in the Bots tab after adding at least one account.".to_string(),
    };

    rsx! {
        section { class: "arb-card arb-focus",
            div { class: "arb-opp-head",
                div {
                    p { class: "arb-eyebrow", "Current focus" }
                    h3 { { selected.as_ref().map(profile_name).unwrap_or_else(|| "No bot selected".to_string()) } }
                    p { class: "arb-opp-sub", "{focus_detail}" }
                }
                div { class: "arb-focus-side",
                    { tile("Feed status", feed_text.0.clone(), feed_text.1, "") }
                    { tile("Next step", next_step.to_string(), "", "") }
                }
            }
            if loaded && !service_ok {
                div { class: "arb-note warn", "Bot service offline. The dashboard will resume once the service is reachable." }
            }
            div { class: "arb-chips",
                span { class: "arb-chip", "bots: {bots.len()}" }
                span { class: "arb-chip", "active bots: {active_bots}" }
                span { class: "arb-chip", "selected pairs: {pairs}" }
                span { class: "arb-chip", { format!("feed: {}", age.map(|s| format!("{}s ago", s.round() as i64)).unwrap_or_else(|| "—".into())) } }
                if let Some(v) = snapshot.as_ref() {
                    span { class: "arb-chip", { format!("mode: {}", str_field(v, "mode")) } }
                }
            }
            BotScopePicker {
                label: "Bot in focus".to_string(),
                hint: "Live Feed, History and the numbers below all follow this bot.".to_string(),
            }
        }

        div { class: "arb-stat-grid",
            { tile("Bots", bots.len().to_string(), "", "") }
            { tile("Active bots", active_bots.to_string(), "", "") }
            { tile("Accounts", accounts.len().to_string(), "", "") }
            {
                match opportunities {
                    Some(n) => tile("Opportunities", n.to_string(), "", "Detected by the selected bot"),
                    None => tile("Selected pairs", pairs.to_string(), "", ""),
                }
            }
        }

        h3 { class: "arb-section-h", "Workspace summary" }
        p { class: "arb-sub", "A quick operational read of what needs attention before you move into setup or monitoring." }
        div { class: "arb-stat-grid",
            {
                if service_ok {
                    tile("Service", "Online".into(), "pos", "Dashboard actions and polling are available.")
                } else if loaded {
                    tile("Service", "Offline".into(), "warn", "Bot actions will pause until the backend is reachable.")
                } else {
                    tile("Service", "Checking…".into(), "", "")
                }
            }
            {
                match selected.as_ref() {
                    Some(p) => tile(
                        "Selected bot",
                        profile_name(p),
                        "",
                        &format!("{} · {}", profile_mode_label(p), if bool_field(p, "is_active") { "active" } else { "stopped" }),
                    ),
                    None => tile("Selected bot", "None selected".into(), "warn", "Open Bots to pick or create one."),
                }
            }
            {
                tile(
                    "Quote freshness",
                    format!("{}/{} live", quotes.len().saturating_sub(stale), quotes.len()),
                    if stale == 0 { "pos" } else { "warn" },
                    &if stale == 0 { "All tracked quotes are fresh.".to_string() } else { format!("{stale} quotes are stale. Review Live Feed.") },
                )
            }
            {
                tile(
                    "Recent executions",
                    recent.to_string(),
                    if recent > 0 { "pos" } else { "" },
                    &if recent > 0 {
                        format!("{recent} attempt{} in the last 30 s.", if recent == 1 { "" } else { "s" })
                    } else {
                        "No execution attempts in the last 30 s.".to_string()
                    },
                )
            }
            {
                tile(
                    "Clean-fill rate",
                    clean_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()),
                    match clean_pct { None => "", Some(p) if p >= 60.0 => "pos", Some(p) if p >= 40.0 => "", _ => "warn" },
                    &if stats.attempts > 0 {
                        format!("{}/{} clean fills ({} hedged · {} hard).", stats.clean, stats.attempts, stats.hedged, stats.failed)
                    } else {
                        "No executions recorded yet.".to_string()
                    },
                )
            }
            {
                tile(
                    "Avg realized edge",
                    format_bps_as_percent(stats.avg_realized_bps),
                    match stats.avg_realized_bps { Some(v) if v > 0.0 => "pos", Some(_) => "warn", None => "" },
                    &if stats.realized_count > 0 {
                        format!("Across the last {} settled trade{}.", stats.realized_count, if stats.realized_count == 1 { "" } else { "s" })
                    } else {
                        "Edge will populate once trades settle.".to_string()
                    },
                )
            }
        }

        h3 { class: "arb-section-h", "Suggested flow" }
        p { class: "arb-sub", "Use the tabs as a simple operating sequence instead of scanning the full dashboard." }
        div { class: "arb-grid",
            for (idx, title, body, target) in [
                ("01", "Paper test", "Create a bot with Paper trade on (Bots tab - the strategy presets are a fast start). It uses live order books and simulated fills, so no real funds are at risk.", ArbTab::Bots),
                ("02", "Run a sample", "Start the paper bot and let it collect a meaningful set of opportunities and fills. Stop it when the test window is complete.", ArbTab::Bots),
                ("03", "Test results", "Use Live Feed to compare fill rate, captured edge and post-fee P&L for that bot only.", ArbTab::Feed),
                ("04", "History", "Audit each simulated fill, near-miss and its realized outcome before moving a strategy to live trading.", ArbTab::History),
            ] {
                div {
                    class: "arb-card arb-row-click",
                    onclick: move |_| ctx.tab.set(target),
                    p { class: "arb-eyebrow", "{idx}" }
                    h3 { "{title}" }
                    p { class: "arb-opp-sub", "{body}" }
                }
            }
        }
    }
}

/// Bots tab: the focused bot's saved configuration with its actions - edit
/// (loads it into the editor below), duplicate, start/stop and delete.
#[component]
pub(super) fn BotWorkspace(lang: Language) -> Element {
    let mut ctx = use_context::<ArbCtx>();
    let bots = profile_list(&ctx);
    let accounts = account_list(&ctx);
    let selected = find_profile(&ctx, &(ctx.selected)());
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut confirm_delete = use_signal(|| false);

    rsx! {
        section { class: "arb-card", style: "margin-bottom: 1.2rem;",
            div { class: "arb-opp-head",
                div {
                    h3 { "Bot workspace" }
                    p { class: "arb-opp-sub", "Switch between saved bots and inspect the selected bot's configuration. Edit loads it into the editor below; credentials stay in Accounts." }
                }
                button {
                    class: "arb-btn ghost",
                    r#type: "button",
                    onclick: move |_| {
                        ctx.editing.set(String::new());
                        ctx.draft.set(None);
                        ctx.draft_version += 1;
                    },
                    "+ New bot"
                }
            }
            if bots.is_empty() {
                div { class: "arb-empty", "No saved bots yet. Use a strategy preset or fill in the editor below to create one." }
            } else {
                BotScopePicker {
                    label: "Selected bot".to_string(),
                    hint: "Switch which saved bot is loaded into the workspace. Live Feed and History follow the same selection.".to_string(),
                }
            }
            if let Some(bot) = selected.clone() {
                {
                    let id = str_field(&bot, "profile_id");
                    let active = bool_field(&bot, "is_active");
                    let execution = bot.get("execution").cloned().unwrap_or(Value::Null);
                    let scoring = bot.get("scoring").cloned().unwrap_or(Value::Null);
                    let symbols = array_at(&bot, "symbols");
                    let exchanges = array_at(&bot, "exchanges");
                    let updated = bot
                        .get("updated_at_ms")
                        .and_then(Value::as_i64)
                        .map(|ms| relative_ms(ms as f64))
                        .unwrap_or_else(|| "—".into());
                    let id_edit = id.clone();
                    let id_toggle = id.clone();
                    let id_delete = id.clone();
                    let dup_source = bot.clone();
                    rsx! {
                        div { class: "arb-opp-head", style: "margin-top: 1rem;",
                            div {
                                h3 { { profile_name(&bot) } }
                                p { class: "arb-opp-sub", { profile_description(&bot) } }
                            }
                            div { class: "arb-botbar-actions",
                                button {
                                    class: "arb-btn ghost",
                                    r#type: "button",
                                    disabled: busy(),
                                    onclick: move |_| {
                                        ctx.editing.set(id_edit.clone());
                                        ctx.draft.set(None);
                                        ctx.draft_version += 1;
                                    },
                                    "Edit bot"
                                }
                                button {
                                    class: "arb-btn ghost",
                                    r#type: "button",
                                    disabled: busy(),
                                    onclick: move |_| {
                                        // Same configuration, new identity: the editor opens
                                        // it as a new, stopped bot to rename before saving.
                                        let mut copy = dup_source.clone();
                                        if let Some(o) = copy.as_object_mut() {
                                            o.remove("profile_id");
                                            o.insert("name".into(), Value::from(format!("{} (copy)", profile_name(&dup_source))));
                                            o.insert("is_active".into(), Value::from(false));
                                        }
                                        ctx.editing.set(String::new());
                                        ctx.draft.set(Some(copy));
                                        ctx.draft_version += 1;
                                    },
                                    "Duplicate bot"
                                }
                                button {
                                    class: if active { "arb-btn ghost" } else { "arb-btn" },
                                    r#type: "button",
                                    disabled: busy(),
                                    onclick: move |_| {
                                        let body = serde_json::json!({ "is_active": !active }).to_string();
                                        let path = format!("/api/arbitrage/api/v1/profiles/{id_toggle}/activation");
                                        busy.set(true);
                                        spawn(async move {
                                            match post_json(&path, body).await {
                                                Ok(_) => { error.set(None); ctx.profiles.restart(); }
                                                Err(e) => error.set(Some(e)),
                                            }
                                            busy.set(false);
                                        });
                                    },
                                    if active { { t(lang, "arbitrage.bots.pause") } } else { { t(lang, "arbitrage.bots.start") } }
                                }
                                if confirm_delete() {
                                    button {
                                        class: "arb-btn danger",
                                        r#type: "button",
                                        disabled: busy(),
                                        onclick: move |_| {
                                            let id_delete = id_delete.clone();
                                            let path = format!("/api/arbitrage/api/v1/profiles/{id_delete}");
                                            busy.set(true);
                                            spawn(async move {
                                                match send_json("DELETE", &path, String::new()).await {
                                                    Ok(_) => {
                                                        error.set(None);
                                                        ctx.selected.set(String::new());
                                                        if (ctx.editing)() == id_delete {
                                                            ctx.editing.set(String::new());
                                                            ctx.draft_version += 1;
                                                        }
                                                        ctx.profiles.restart();
                                                    }
                                                    Err(e) => error.set(Some(e)),
                                                }
                                                confirm_delete.set(false);
                                                busy.set(false);
                                            });
                                        },
                                        "Confirm delete"
                                    }
                                    button { class: "arb-btn ghost", r#type: "button", onclick: move |_| confirm_delete.set(false), "Keep" }
                                } else {
                                    button {
                                        class: "arb-btn ghost",
                                        r#type: "button",
                                        disabled: busy(),
                                        onclick: move |_| confirm_delete.set(true),
                                        { t(lang, "arbitrage.bots.delete") }
                                    }
                                }
                            }
                        }
                        if let Some(e) = error() {
                            div { class: "arb-note warn", "{e}" }
                        }
                        div { class: "arb-chips",
                            span { class: if active { "arb-pill" } else { "arb-pill warn" }, if active { "active" } else { "stopped" } }
                            span { class: "arb-chip", { profile_mode_label(&bot) } }
                            span { class: "arb-chip", { format!("style: {}", str_field(&execution, "execution_style")) } }
                            span { class: "arb-chip", { format!("concurrency: {}", str_field(&execution, "max_concurrent_executions")) } }
                            span { class: "arb-chip", { format!("adaptive allocation: {}", if bool_field(&execution, "adaptive_allocation_enabled") { "on" } else { "off" }) } }
                            span { class: "arb-chip", "updated: {updated}" }
                        }
                        div { class: "arb-stat-grid",
                            { tile("Pairs", symbols.len().to_string(), "", "") }
                            { tile("Exchanges", exchanges.len().to_string(), "", "") }
                            { tile("Min success rate", str_field(&scoring, "min_success_rate"), "", "") }
                            { tile("Min expected edge", format!("{} bps", str_field(&scoring, "min_expected_edge_bps")), "", "") }
                            { tile("Miss penalty", format!("{} bps", str_field(&scoring, "miss_penalty_bps")), "", "") }
                            { tile("Warmup attempts", str_field(&scoring, "warmup_attempts"), "", "") }
                        }
                        details { class: "arb-preset-row",
                            summary { "Pair rules ({symbols.len()})" }
                            div { class: "arb-grid",
                                for s in symbols.iter() {
                                    {
                                        let line = format!(
                                            "min edge {} · max age {} ms · notional ${} · slippage {} bps",
                                            format_bps_as_percent(num_opt(s, "min_edge_bps")),
                                            str_field(s, "max_quote_age_ms"),
                                            str_field(s, "trade_notional_usd"),
                                            str_field(s, "slippage_tolerance_bps"),
                                        );
                                        rsx! {
                                            div { class: "arb-card",
                                                h3 { { str_field(s, "symbol") } }
                                                p { class: "arb-opp-sub", "{line}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        details { class: "arb-preset-row", open: true,
                            summary { "Exchange connections ({exchanges.len()})" }
                            div { class: "arb-grid",
                                for ex in exchanges.iter() {
                                    {
                                        let acc_id = str_field(ex, "account_id");
                                        let acc = accounts.iter().find(|a| str_field(a, "account_id") == acc_id);
                                        let ex_type = acc.map(|a| str_field(a, "exchange_type")).unwrap_or_else(|| str_field(ex, "exchange_id"));
                                        let label = acc
                                            .map(|a| str_field(a, "label"))
                                            .filter(|l| !l.is_empty() && l != "—")
                                            .unwrap_or_else(|| ex_type.clone());
                                        let fees = format!(
                                            "taker {} · maker {} · poll {} ms",
                                            format_bps_as_percent(num_opt(ex, "taker_fee_bps")),
                                            format_bps_as_percent(num_opt(ex, "maker_fee_bps")),
                                            str_field(ex, "poll_every_ms"),
                                        );
                                        let bound = array_at(ex, "symbols");
                                        rsx! {
                                            div { class: "arb-card",
                                                div { class: "arb-opp-head",
                                                    h3 { "{label}" }
                                                    span { class: "arb-pill", "{ex_type}" }
                                                }
                                                p { class: "arb-opp-sub", "{fees}" }
                                                div { class: "arb-chips",
                                                    if bound.is_empty() {
                                                        span { class: "arb-chip", "all pairs" }
                                                    }
                                                    for b in bound.iter() {
                                                        span { class: "arb-chip", { str_field(b, "canonical_symbol") } }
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
}

fn relative_ms(ms: f64) -> String {
    let s = ((now_ms() - ms) / 1000.0).max(0.0);
    if s < 60.0 {
        format!("{}s ago", s.round() as i64)
    } else if s < 3600.0 {
        format!("{}m ago", (s / 60.0).round() as i64)
    } else if s < 86_400.0 {
        format!("{}h ago", (s / 3600.0).round() as i64)
    } else {
        format!("{}d ago", (s / 86_400.0).round() as i64)
    }
}

/// Live Feed header for the focused bot: identity, run state, freshness and
/// the trade-outcome tiles (fill reliability kept apart from profitability).
#[component]
pub(super) fn FeedBotHero(lang: Language, state: Value) -> Element {
    let _ = lang; // copy here is not translated yet; kept for parity with sibling tabs
    let mut ctx = use_context::<ArbCtx>();
    let Some(bot) = find_profile(&ctx, &(ctx.selected)()) else {
        return rsx! { div { class: "arb-empty", "Pick or create a bot to see its live activity." } };
    };
    let mut busy = use_signal(|| false);
    let id = str_field(&bot, "profile_id");
    let active = bool_field(&bot, "is_active");
    let executions = array_at(&state, "executions");
    let stats = exec_stats(&executions);
    let clean_pct = pct(stats.clean, stats.attempts);
    let profit_pct = pct(stats.wins, stats.wins + stats.losses);
    let hedge_pct = pct(stats.hedged, stats.attempts);
    let fail_pct = pct(stats.failed, stats.attempts);
    let age = last_update_age_secs(&state);
    let healthy = active && age.map(|s| s < 15.0).unwrap_or(false);
    let started = str_field(&state, "started_at");
    let id_edit = id.clone();
    let paper = profile_is_paper(&bot);

    rsx! {
        section { class: "arb-card arb-focus",
            div { class: "arb-opp-head",
                div {
                    h3 {
                        span { class: if healthy { "arb-dot on" } else if active { "arb-dot warn" } else { "arb-dot" } }
                        { profile_name(&bot) }
                    }
                    div { class: "arb-chips",
                        span { class: if active { "arb-pill" } else { "arb-pill warn" }, if active { "Running" } else { "Stopped" } }
                        span { class: "arb-chip", { profile_mode_label(&bot) } }
                    }
                    p { class: "arb-opp-sub", { profile_description(&bot) } }
                }
                div { class: "arb-botbar-actions",
                    button {
                        class: "arb-btn ghost",
                        r#type: "button",
                        onclick: move |_| {
                            ctx.editing.set(id_edit.clone());
                            ctx.draft.set(None);
                            ctx.draft_version += 1;
                            ctx.tab.set(ArbTab::Bots);
                        },
                        "Edit"
                    }
                    button {
                        class: if active { "arb-btn ghost" } else { "arb-btn" },
                        r#type: "button",
                        disabled: busy(),
                        onclick: move |_| {
                            let body = serde_json::json!({ "is_active": !active }).to_string();
                            let path = format!("/api/arbitrage/api/v1/profiles/{id}/activation");
                            busy.set(true);
                            spawn(async move {
                                if post_json(&path, body).await.is_ok() {
                                    ctx.profiles.restart();
                                }
                                busy.set(false);
                            });
                        },
                        if active { "Stop bot" } else { "Start bot" }
                    }
                }
            }
            div { class: "arb-stat-grid",
                { tile("Started", if started.is_empty() || started == "—" { "—".into() } else { relative(&started) }, "", "") }
                {
                    tile(
                        "Last update",
                        age.map(|s| format!("{}s ago{}", s.round() as i64, if healthy { "" } else { " (stale)" })).unwrap_or_else(|| "—".into()),
                        if healthy || age.is_none() { "" } else { "warn" },
                        "",
                    )
                }
                { tile("Clean-fill rate", clean_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()), "", "") }
                { tile("Avg edge / trade", format_bps_as_percent(stats.avg_realized_bps), "", "") }
            }
        }

        h3 { class: "arb-section-h", if paper { "Paper test results" } else { "Performance" } }
        p { class: "arb-sub",
            {
                if paper {
                    "Results are isolated to this paper bot. Fills use live order-book depth and configured fees, but paper mode has synthetic inventory and does not prove that authenticated live orders, withdrawals or rate limits will behave the same.".to_string()
                } else {
                    format!("{} trade{} sampled from the recent execution window.", stats.attempts, if stats.attempts == 1 { "" } else { "s" })
                }
            }
        }
        div { class: "arb-stat-grid",
            {
                tile(
                    "Clean-fill rate",
                    clean_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()),
                    match clean_pct { None => "", Some(p) if p >= 60.0 => "pos", Some(p) if p >= 40.0 => "", _ => "warn" },
                    &if stats.attempts > 0 {
                        format!("{}/{} clean fills - recent two-leg fill reliability, not a profit win rate", stats.clean, stats.attempts)
                    } else {
                        "Recent two-leg fill reliability, not a profit win rate".into()
                    },
                )
            }
            {
                tile(
                    "Profitable outcomes",
                    profit_pct.map(|p| format!("{p:.1}%")).unwrap_or_else(|| "—".into()),
                    match profit_pct { None => "", Some(p) if p >= 60.0 => "pos", Some(p) if p >= 40.0 => "", _ => "warn" },
                    &format!("{} wins / {} losses - positive realized edge among settled rows; open holds and no-fills excluded", stats.wins, stats.losses),
                )
            }
            {
                tile(
                    "Avg trade profit",
                    format_bps_as_percent(stats.avg_realized_bps),
                    match stats.avg_realized_bps { Some(v) if v > 0.0 => "pos", Some(v) if v < 0.0 => "neg", _ => "" },
                    &format!("Average edge captured per completed trade, from {} settled", stats.realized_count),
                )
            }
            {
                tile(
                    "Hedged exits",
                    hedge_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()),
                    match hedge_pct { Some(p) if p >= 50.0 => "warn", _ => "" },
                    &format!("{}/{} trades - one leg filled, the other was hedged to cap the loss", stats.hedged, stats.attempts),
                )
            }
            {
                tile(
                    "Failed trades",
                    fail_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()),
                    match fail_pct { Some(p) if p >= 20.0 => "neg", Some(p) if p >= 10.0 => "warn", _ => "" },
                    &format!("{}/{} trades - neither leg filled, usually a venue rejection or stale quote", stats.failed, stats.attempts),
                )
            }
        }
    }
}

/// Route-level view of the adaptive allocator: each pair + venue direction is
/// sized 0.1×-5× the base amount once past warm-up, from its clean-fill rate,
/// bps earned per fill against the profile's edge bar, and retained edge.
/// Mirrors the bot's scoring, except the bot ages its evidence by a half-life
/// while this weighs every trade in the window equally, so a route that has
/// gone quiet reads higher here than the bot is actually sizing it.
pub(super) fn route_allocation_panel_v2(executions: &[Value], profile: Option<&Value>) -> Element {
    let enabled = profile
        .and_then(|p| p.get("execution"))
        .map(|e| bool_field(e, "adaptive_allocation_enabled"))
        .unwrap_or(false);
    let scoring = profile.and_then(|p| p.get("scoring")).cloned().unwrap_or(Value::Null);
    let warmup = num_opt(&scoring, "warmup_attempts").unwrap_or(3.0).max(1.0);
    let bar = num_opt(&scoring, "min_expected_edge_bps").unwrap_or(1.0).max(1.0);

    #[derive(Default)]
    struct Route {
        attempts: f64,
        successes: f64,
        engaged: f64,
        detected: f64,
        realized: f64,
    }
    let mut routes: BTreeMap<String, Route> = BTreeMap::new();
    for e in executions {
        let label = format!(
            "{} · {} → {}",
            str_field(e, "symbol"),
            str_field(e, "buy_exchange"),
            str_field(e, "sell_exchange"),
        );
        let r = routes.entry(label).or_default();
        r.attempts += 1.0;
        // Zero-fills opened no position, so they say nothing about how much
        // capital the route deserves - the bot excludes them too.
        let status = str_field(e, "status");
        if status != "skipped" {
            r.engaged += 1.0;
        }
        if status == "success" {
            r.successes += 1.0;
            r.detected += num_opt(e, "expected_edge_bps").unwrap_or(0.0);
            r.realized += num_opt(e, "realized_edge_bps").unwrap_or(0.0);
        }
    }
    let unit = |v: f64| v.clamp(0.0, 1.0);
    let mut rows: Vec<(String, Route, bool, f64, f64, f64)> = routes
        .into_iter()
        .map(|(label, r)| {
            let warmed = r.attempts >= warmup && r.successes > 0.0 && r.engaged > 0.0;
            let capture = if r.detected > 0.0 { unit(r.realized / r.detected) } else { 0.0 };
            let per_fill = if r.successes > 0.0 { r.realized / r.successes } else { 0.0 };
            let mut multiplier = 1.0;
            if enabled && warmed {
                let yield_score = unit(per_fill / (bar * 2.0));
                // Success rate multiplies (so it acts as a veto); the three
                // merit weights sum to 1, capture weighted lightly on purpose.
                let merit = 0.35 + 0.45 * yield_score + 0.2 * capture;
                let quality = unit((r.successes / r.engaged) * merit);
                let raw = if quality >= 0.5 {
                    1.0 + 4.0 * ((quality - 0.5) / 0.5).powi(2)
                } else {
                    0.1 + 0.9 * (quality / 0.5).powi(2)
                };
                let confidence = if raw >= 1.0 {
                    r.engaged / (r.engaged + warmup * 3.0)
                } else {
                    r.engaged / (r.engaged + warmup)
                };
                multiplier = (1.0 + (raw - 1.0) * confidence).clamp(0.1, 5.0);
            }
            (label, r, warmed, capture, per_fill, multiplier)
        })
        .collect();
    rows.sort_by(|a, b| b.5.total_cmp(&a.5));

    let range = if enabled { "0.1×–5.0× base amount" } else { "off · 1.0× base amount" };
    let explain = if enabled {
        format!("Amount is adjusted per pair and exchange route after {warmup:.0} attempts: clean fills, retained edge and bps earned per fill decide the size. A route has to keep proving itself - confidence grows with its sample, and depth and risk caps still apply on top.")
    } else {
        "Adaptive allocation is off, so every eligible route uses the base amount. Enable it in the bot editor once you have a meaningful base-size sample.".to_string()
    };

    rsx! {
        div { class: "arb-opp-head",
            h3 { class: "arb-section-h", "Adaptive route allocation" }
            span { class: "arb-pill", "{range}" }
        }
        p { class: "arb-sub", "{explain}" }
        if rows.is_empty() {
            div { class: "arb-empty", "Waiting for completed route history. New routes start at 1.0×." }
        } else {
            div { class: "arb-grid",
                for (label, r, warmed, capture, per_fill, multiplier) in rows.into_iter().take(6) {
                    {
                        let cls = if multiplier >= 1.0 { "arb-opp-edge pos" } else { "arb-opp-edge neg" };
                        let detail = if warmed {
                            format!("{:.0}/{:.0} clean fills · {:.0}% edge retained · {:.1} bps a fill", r.successes, r.attempts, capture * 100.0, per_fill)
                        } else {
                            format!("{:.0}/{:.0} clean fills · warming up", r.successes, r.attempts)
                        };
                        let width = format!("width: {:.0}%;", (multiplier / 5.0 * 100.0).clamp(2.0, 100.0));
                        rsx! {
                            div { class: "arb-card",
                                h3 { class: "arb-route", "{label}" }
                                p { class: "arb-opp-sub", "{detail}" }
                                div { class: "arb-bar", div { class: if multiplier >= 1.0 { "fill good" } else { "fill warn" }, style: "{width}" } }
                                div { class: "arb-kpi",
                                    span { "Allocation" }
                                    span { class: "{cls}", "{multiplier:.2}× amount" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// History: near-misses (ticks where the bot evaluated a pair and nothing
/// cleared its gates), with a click-through breakdown of the calculation.
#[component]
pub(super) fn NearMissPanel(lang: Language, rows: Vec<Value>) -> Element {
    let mut open = use_signal(|| None::<Value>);
    rsx! {
        h3 { class: "arb-section-h", { t(lang, "arbitrage.feed.nearmiss.title") } }
        p { class: "arb-sub", "Live sample of ticks where the bot evaluated a pair but nothing cleared the gates. Click a row for the full breakdown - handy for debugging thin stablecoin spreads." }
        if rows.is_empty() {
            div { class: "arb-empty", { t(lang, "arbitrage.feed.nearmiss.empty") } }
        } else {
            div { class: "arb-table-wrap",
                table { class: "arb-table",
                    thead { tr {
                        th { "When" }
                        th { { t(lang, "arbitrage.feed.col.symbol") } }
                        th { "Route" }
                        th { class: "arb-num", "Gross" }
                        th { class: "arb-num", "Net edge" }
                        th { class: "arb-num", { t(lang, "arbitrage.feed.col.shortby") } }
                        th { "Why no trade" }
                    } }
                    tbody {
                        for m in rows.iter().cloned() {
                            {
                                let for_modal = m.clone();
                                rsx! {
                                    tr {
                                        class: "arb-row-click",
                                        title: "Click to see the full calculation breakdown",
                                        onclick: move |_| open.set(Some(for_modal.clone())),
                                        td { { fmt_time(&str_field(&m, "detected_at")) } }
                                        td { { str_field(&m, "symbol") } }
                                        td { { str_field(&m, "buy_exchange") } " → " { str_field(&m, "sell_exchange") } }
                                        td { class: "arb-num", { format_bps_as_percent(num_opt(&m, "gross_spread_bps")) } }
                                        td { class: "arb-num", { format_bps_as_percent(num_opt(&m, "net_edge_bps")) } }
                                        td { class: "arb-num neg", { format_bps_as_percent(num_opt(&m, "short_by_bps")) } }
                                        td { { str_field(&m, "reason") } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(m) = open() {
            {
                let bps = |k: &str| format_bps_as_percent(num_opt(&m, k));
                let total_fees = num_opt(&m, "buy_fee_bps").unwrap_or(0.0) + num_opt(&m, "sell_fee_bps").unwrap_or(0.0);
                let header = format!(
                    "{} → {} · {} · {}",
                    str_field(&m, "buy_exchange"),
                    str_field(&m, "sell_exchange"),
                    str_field(&m, "execution_style"),
                    fmt_datetime(&str_field(&m, "detected_at"))
                );
                rsx! {
                    div {
                        class: "arb-modal-overlay",
                        onclick: move |_| open.set(None),
                        div {
                            class: "arb-modal",
                            onclick: move |e: MouseEvent| e.stop_propagation(),
                            div { class: "arb-modal-head",
                                div {
                                    h3 { { str_field(&m, "symbol") } }
                                    p { "{header}" }
                                }
                                button { class: "arb-modal-close", onclick: move |_| open.set(None), "✕" }
                            }
                            section { class: "arb-modal-section",
                                h4 { "Prices at that moment" }
                                { kv("Buy price", str_field(&m, "buy_price"), "") }
                                { kv("Sell price", str_field(&m, "sell_price"), "") }
                            }
                            section { class: "arb-modal-section",
                                h4 { "Spread & fees" }
                                { kv("Gross spread", bps("gross_spread_bps"), "") }
                                { kv("Buy fee", bps("buy_fee_bps"), "") }
                                { kv("Sell fee", bps("sell_fee_bps"), "") }
                                { kv("Total fees", format_bps_as_percent(Some(total_fees)), "") }
                                { kv("Net edge", bps("net_edge_bps"), "") }
                                p { class: "arb-modal-phrase", "Which execution path evaluated this, and the per-leg fees it used. A bot set to maker but showing taker fees here means the maker fee wasn't configured." }
                            }
                            section { class: "arb-modal-section",
                                h4 { "How the required edge is computed" }
                                { kv("Min edge (your setting)", bps("min_edge_bps"), "") }
                                { kv("Slippage cushion", bps("slippage_bps"), "") }
                                { kv("Breakeven cushion", bps("breakeven_bps"), "") }
                                { kv("Required edge = max(of the above)", bps("required_edge_bps"), "") }
                            }
                            section { class: "arb-modal-section",
                                h4 { "Net edge vs. required" }
                                { kv("Short by", bps("short_by_bps"), "neg") }
                                p { class: "arb-modal-phrase", { str_field(&m, "reason") } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// History: the focused bot's event log with a level filter.
#[component]
pub(super) fn ActivityLog(lang: Language, logs: Vec<Value>, bot_name: String) -> Element {
    let mut level = use_signal(|| "all".to_string());
    let active = level();
    let shown: Vec<&Value> = logs
        .iter()
        .filter(|l| {
            let lvl = str_field(l, "level").to_lowercase();
            match active.as_str() {
                "all" => true,
                "warn" => lvl == "warn" || lvl == "warning",
                other => lvl == other,
            }
        })
        .collect();
    let title = if bot_name.is_empty() { "Activity log".to_string() } else { format!("Activity log — {bot_name}") };
    rsx! {
        h3 { class: "arb-section-h", "{title}" }
        p { class: "arb-sub", "Each line is an event the bot emitted (start/stop, opportunity detection, execution outcomes and errors), newest last." }
        div { class: "arb-filters",
            for (value, label) in [("all", "All"), ("error", "Error"), ("warn", "Warn"), ("info", "Info")] {
                button {
                    class: if active == value { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| level.set(value.to_string()),
                    "{label}"
                }
            }
        }
        if shown.is_empty() {
            div { class: "arb-empty", { t(lang, "arbitrage.feed.logs.empty") } }
        } else {
            div { class: "arb-log",
                for l in shown {
                    {
                        let lvl = str_field(l, "level");
                        let cls = format!("arb-log-line lvl-{}", lvl.to_lowercase());
                        rsx! {
                            div { class: "{cls}",
                                span { class: "ts", { fmt_time(&str_field(l, "timestamp")) } }
                                span { class: "lvl", "{lvl}" }
                                span { class: "msg", { str_field(l, "message") } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// History: arbitrage candidates the engine flagged on the focused bot's pairs.
pub(super) fn detected_opportunities(opps: &[Value], bot_name: &str) -> Element {
    let title = if bot_name.is_empty() {
        "Detected opportunities".to_string()
    } else {
        format!("Detected opportunities — {bot_name}")
    };
    rsx! {
        h3 { class: "arb-section-h", "{title}" }
        p { class: "arb-sub", "Candidates the engine flagged from the live buffer. Net edge is shown as a percentage of trade size." }
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { "When" }
                    th { "Symbol" }
                    th { "Buy → Sell" }
                    th { class: "arb-num", "Net edge" }
                } }
                tbody {
                    if opps.is_empty() {
                        tr { td { colspan: "4", "No opportunities detected yet." } }
                    }
                    for o in opps.iter() {
                        {
                            let edge = num_opt(o, "net_edge_bps");
                            let tone = if edge.map(|e| e < 0.0).unwrap_or(false) { "arb-num neg" } else { "arb-num pos" };
                            rsx! {
                                tr {
                                    td { { fmt_time(&str_field(o, "detected_at")) } }
                                    td { { str_field(o, "symbol") } }
                                    td { { str_field(o, "buy_exchange") } " → " { str_field(o, "sell_exchange") } }
                                    td { class: "{tone}", { format_bps_as_percent(edge) } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
