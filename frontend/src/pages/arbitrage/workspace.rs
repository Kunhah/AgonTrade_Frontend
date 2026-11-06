//! The selected-bot workspace shared across tabs, ported from the source
//! dashboard: one bot is "in focus" (switched in the focus bar) and the
//! Overview status, Bots summary, Live Feed and History all read that bot's
//! slice of the service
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

fn profile_description(lang: Language, p: &Value) -> String {
    let d = str_field(p, "description");
    if d.is_empty() || d == "—" { t(lang, "arbitrage.ws.no_description").to_string() } else { d }
}

/// "`name · mode · active`" for bot pickers.
fn picker_label(lang: Language, p: &Value) -> String {
    format!(
        "{} · {} · {}",
        profile_name(p),
        t(lang, if profile_is_paper(p) { "arbitrage.ws.paper" } else { "arbitrage.ws.live" }),
        t(lang, if bool_field(p, "is_active") { "arbitrage.ws.active" } else { "arbitrage.ws.stopped" })
    )
}

/// Seconds since an RFC-3339 timestamp, if parseable.
fn age_secs(iso: &str) -> Option<f64> {
    parse_iso_ms(iso).map(|ms| ((now_ms() - ms) / 1000.0).max(0.0))
}

fn relative(lang: Language, iso: &str) -> String {
    match parse_iso_ms(iso) {
        None => "—".to_string(),
        Some(ms) => relative_ms(lang, ms),
    }
}

/// A labelled stat tile (`arb-stat`) with a tone and a caption.
pub(super) fn tile(label: &str, value: String, tone: &str, hint: &str) -> Element {
    // Figures (counts, %, money, "—") take the mono face; words don't.
    let fig = value.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '−' | '$' | '—'));
    let cls = format!("sv {}{}", if fig { "fig " } else { "" }, if tone.is_empty() { "flat" } else { tone });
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

/// The bot in focus, pinned above every bot-scoped view (Overview, Bots, Live
/// Feed, History): switch bots, see run state and mode, and start/stop, edit
/// or create one without hunting for the right tab.
#[component]
pub(super) fn FocusBar(lang: Language) -> Element {
    let mut ctx = use_context::<ArbCtx>();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let loading = ctx.profiles.read().is_none();
    let bots = profile_list(&ctx);
    let no_accounts = ctx.accounts.read().is_some() && account_list(&ctx).is_empty();
    let current = (ctx.selected)();
    let bot = find_profile(&ctx, &current);

    let mut new_bot = move || {
        ctx.editing.set(String::new());
        ctx.draft.set(None);
        ctx.draft_version += 1;
        ctx.tab.set(ArbTab::Bots);
    };

    // A user with no bot is sent straight to creating one (or to connecting
    // an account first, which a bot needs). Once per visit, so it never
    // fights a user who chose to look at another tab.
    let mut redirected = use_signal(|| false);
    let accounts_known = ctx.accounts.read().is_some();
    let no_bots = !loading && bots.is_empty();
    use_effect(move || {
        if !no_bots || !accounts_known || *redirected.peek() {
            return;
        }
        redirected.set(true);
        if no_accounts {
            ctx.tab.set(ArbTab::Accounts);
        } else {
            ctx.editing.set(String::new());
            ctx.draft.set(None);
            ctx.draft_version += 1;
            ctx.tab.set(ArbTab::Bots);
        }
    });

    if loading {
        return rsx! { div { class: "arb-focusbar", span { class: "arb-sub", { t(lang, "arbitrage.ws.loading_bots") } } } };
    }
    if bots.is_empty() {
        return rsx! {
            div { class: "arb-focusbar",
                div { class: "arb-focusbar-id",
                    span { class: "arb-dot" }
                    div {
                        p { class: "arb-focusbar-k", { t(lang, "arbitrage.ws.bot_in_focus") } }
                        p { class: "arb-focusbar-v",
                            if no_accounts { { t(lang, "arbitrage.ws.empty_no_accounts") } } else { { t(lang, "arbitrage.ws.empty_no_bots") } }
                        }
                    }
                }
                div { class: "arb-botbar-actions",
                    if no_accounts {
                        button { class: "arb-btn", r#type: "button", onclick: move |_| ctx.tab.set(ArbTab::Accounts), { t(lang, "arbitrage.ws.connect_account") } }
                    } else {
                        button { class: "arb-btn", r#type: "button", onclick: move |_| new_bot(), { t(lang, "arbitrage.ws.new_bot") } }
                    }
                }
            }
        };
    }

    let active = bot.as_ref().map(|b| bool_field(b, "is_active")).unwrap_or(false);
    let pairs = bot.as_ref().map(|b| array_at(b, "symbols").len()).unwrap_or(0);
    let id = current.clone();
    let id_edit = current.clone();

    rsx! {
        div { class: "arb-focusbar",
            div { class: "arb-focusbar-id",
                span { class: if active { "arb-dot on" } else { "arb-dot" } }
                div { class: "arb-field",
                    label { r#for: "arb-focus-select", { t(lang, "arbitrage.ws.bot_in_focus") } }
                    select {
                        id: "arb-focus-select",
                        value: "{current}",
                        onchange: move |e| ctx.selected.set(e.value()),
                        if current.is_empty() {
                            option { value: "", disabled: true, { t(lang, "arbitrage.ws.select_bot") } }
                        }
                        for b in bots.iter() {
                            {
                                let id = str_field(b, "profile_id");
                                let text = picker_label(lang, b);
                                rsx!( option { value: "{id}", selected: id == current, "{text}" } )
                            }
                        }
                    }
                }
            }
            if let Some(b) = bot.as_ref() {
                div { class: "arb-chips arb-focusbar-chips",
                    span { class: if active { "arb-pill" } else { "arb-pill warn" }, { t(lang, if active { "arbitrage.ws.running" } else { "arbitrage.ws.stopped_cap" }) } }
                    span { class: "arb-chip", { t(lang, if profile_is_paper(b) { "arbitrage.ws.paper" } else { "arbitrage.ws.live" }) } }
                    span { class: "arb-chip", { tn(lang, "arbitrage.ws.pairs_one", "arbitrage.ws.pairs_many", pairs) } }
                }
            }
            div { class: "arb-botbar-actions",
                if bot.is_some() {
                    button {
                        class: if active { "arb-btn ghost" } else { "arb-btn" },
                        r#type: "button",
                        disabled: busy(),
                        onclick: move |_| {
                            let body = serde_json::json!({ "is_active": !active }).to_string();
                            let path = format!("/api/arbitrage/api/v1/profiles/{id}/activation");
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
                    button {
                        class: "arb-btn ghost",
                        r#type: "button",
                        onclick: move |_| {
                            ctx.editing.set(id_edit.clone());
                            ctx.draft.set(None);
                            ctx.draft_version += 1;
                            ctx.tab.set(ArbTab::Bots);
                        },
                        { t(lang, "arbitrage.ws.edit") }
                    }
                }
                button { class: "arb-btn ghost", r#type: "button", onclick: move |_| new_bot(), { t(lang, "arbitrage.ws.new_bot") } }
            }
        }
        if let Some(e) = error() {
            div { class: "arb-note err", style: "margin: -0.6rem 0 1.2rem;", "{e}" }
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

/// Overview: a setup checklist until the first results are in, then one grid
/// of workspace health for the focused bot - service, feed freshness, fill
/// reliability and edge. Bot identity and actions live in the focus bar.
#[component]
pub(super) fn OverviewStatus(lang: Language) -> Element {
    let mut ctx = use_context::<ArbCtx>();
    let state = use_scoped_state(ctx);
    let bots = profile_list(&ctx);
    let accounts = account_list(&ctx);

    let state_read = state.read();
    let loaded = state_read.is_some();
    let snapshot: Option<Value> = state_read.as_ref().and_then(|o| o.clone()).filter(|v| !v.is_null());
    let service_ok = matches!(state_read.as_ref(), Some(Some(_)));
    drop(state_read);

    let active_bots = bots.iter().filter(|b| bool_field(b, "is_active")).count();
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

    let feed = match age {
        None => (t(lang, "arbitrage.ws.feed_none").to_string(), "", t(lang, "arbitrage.ws.feed_none_hint").to_string()),
        Some(s) if s < 5.0 => (
            t(lang, "arbitrage.ws.live").to_string(),
            "pos",
            tf(lang, "arbitrage.ws.feed_live_hint", &[("n", (s.round() as i64).to_string())]),
        ),
        Some(s) => (
            tf(lang, "arbitrage.ws.feed_delayed", &[("n", (s.round() as i64).to_string())]),
            if s < 15.0 { "warn" } else { "neg" },
            t(lang, "arbitrage.ws.feed_delayed_hint").to_string(),
        ),
    };

    // The operating sequence, ticked off from what the workspace already has.
    let steps = [
        (t(lang, "arbitrage.ws.step1.title"), t(lang, "arbitrage.ws.step1.body"), !accounts.is_empty(), ArbTab::Accounts),
        (t(lang, "arbitrage.ws.step2.title"), t(lang, "arbitrage.ws.step2.body"), !bots.is_empty(), ArbTab::Bots),
        (t(lang, "arbitrage.ws.step3.title"), t(lang, "arbitrage.ws.step3.body"), active_bots > 0 || stats.attempts > 0, ArbTab::Bots),
        (t(lang, "arbitrage.ws.step4.title"), t(lang, "arbitrage.ws.step4.body"), stats.realized_count > 0, ArbTab::Feed),
    ];
    let all_done = steps.iter().all(|s| s.2);
    let first_open = steps.iter().position(|s| !s.2);
    let advanced = (ctx.advanced)();

    rsx! {
        if loaded && !service_ok {
            div { class: "arb-note err", style: "margin-top: 0; margin-bottom: 1.4rem;", { t(lang, "arbitrage.ws.service_offline_note") } }
        }

        if !all_done {
            h3 { class: "arb-section-h", style: "margin-top: 0;", { t(lang, "arbitrage.ws.get_started") } }
            div { class: "arb-steps",
                for (idx, (title, body, done, target)) in steps.into_iter().enumerate() {
                    button {
                        class: if done { "arb-step done" } else if Some(idx) == first_open { "arb-step current" } else { "arb-step" },
                        r#type: "button",
                        onclick: move |_| ctx.tab.set(target),
                        span { class: "n", if done { { t(lang, "arbitrage.ws.step_done") } } else { { tf(lang, "arbitrage.ws.step_n", &[("n", (idx + 1).to_string())]) } } }
                        span { class: "t", "{title}" }
                        span { class: "d", "{body}" }
                    }
                }
            }
        }

        h3 { class: "arb-section-h", style: if all_done { "margin-top: 0;" } else { "" }, { t(lang, "arbitrage.ws.health") } }
        div { class: "arb-stat-grid",
            {
                if service_ok {
                    tile(t(lang, "arbitrage.ws.service"), t(lang, "arbitrage.ws.online").into(), "pos", t(lang, "arbitrage.ws.online_hint"))
                } else if loaded {
                    tile(t(lang, "arbitrage.ws.service"), t(lang, "arbitrage.ws.offline").into(), "warn", t(lang, "arbitrage.ws.offline_hint"))
                } else {
                    tile(t(lang, "arbitrage.ws.service"), t(lang, "arbitrage.ws.checking").into(), "", "")
                }
            }
            { tile(t(lang, "arbitrage.ws.feed"), feed.0, feed.1, &feed.2) }
            {
                tile(
                    t(lang, "arbitrage.ws.bots_running"),
                    format!("{active_bots} / {}", bots.len()),
                    if active_bots > 0 { "pos" } else { "" },
                    &tn(lang, "arbitrage.ws.accounts_one", "arbitrage.ws.accounts_many", accounts.len()),
                )
            }
            // Quote freshness, opportunity counts and fill quality are
            // diagnostics; simple mode stops at "is it running and live".
            if advanced {
            {
                tile(
                    t(lang, "arbitrage.ws.quote_freshness"),
                    tf(lang, "arbitrage.ws.quotes_live", &[
                        ("live", quotes.len().saturating_sub(stale).to_string()),
                        ("total", quotes.len().to_string()),
                    ]),
                    if stale == 0 { "pos" } else { "warn" },
                    &if quotes.is_empty() {
                        t(lang, "arbitrage.ws.no_quotes").to_string()
                    } else if stale == 0 {
                        t(lang, "arbitrage.ws.quotes_fresh").to_string()
                    } else {
                        tf(lang, "arbitrage.ws.quotes_stale", &[("n", stale.to_string())])
                    },
                )
            }
            {
                tile(
                    t(lang, "arbitrage.ws.opportunities"),
                    opportunities.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
                    "",
                    &tn(lang, "arbitrage.ws.attempts_30s_one", "arbitrage.ws.attempts_30s_many", recent),
                )
            }
            {
                tile(
                    t(lang, "arbitrage.ws.clean_fill_rate"),
                    clean_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()),
                    match clean_pct { None => "", Some(p) if p >= 60.0 => "pos", Some(p) if p >= 40.0 => "", _ => "warn" },
                    &if stats.attempts > 0 {
                        tf(lang, "arbitrage.ws.clean_summary", &[
                            ("clean", stats.clean.to_string()),
                            ("attempts", stats.attempts.to_string()),
                            ("hedged", stats.hedged.to_string()),
                            ("failed", stats.failed.to_string()),
                        ])
                    } else {
                        t(lang, "arbitrage.ws.no_executions").to_string()
                    },
                )
            }
            {
                tile(
                    t(lang, "arbitrage.ws.avg_realized_edge"),
                    format_bps_as_percent(stats.avg_realized_bps),
                    match stats.avg_realized_bps { Some(v) if v > 0.0 => "pos", Some(_) => "warn", None => "" },
                    &if stats.realized_count > 0 {
                        tn(lang, "arbitrage.ws.settled_one", "arbitrage.ws.settled_many", stats.realized_count)
                    } else {
                        t(lang, "arbitrage.ws.settle_pending").to_string()
                    },
                )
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
    let advanced = (ctx.advanced)();

    if bots.is_empty() {
        return rsx!();
    }
    rsx! {
        details { class: "arb-preset-row", style: "margin: 0 0 1.4rem;", open: true,
            summary { { t(lang, "arbitrage.ws.saved_config") } }
            if let Some(bot) = selected.clone() {
                {
                    let id = str_field(&bot, "profile_id");
                    let execution = bot.get("execution").cloned().unwrap_or(Value::Null);
                    let scoring = bot.get("scoring").cloned().unwrap_or(Value::Null);
                    let symbols = array_at(&bot, "symbols");
                    let exchanges = array_at(&bot, "exchanges");
                    let updated = bot
                        .get("updated_at_ms")
                        .and_then(Value::as_i64)
                        .map(|ms| relative_ms(lang, ms as f64))
                        .unwrap_or_else(|| "—".into());
                    let id_delete = id.clone();
                    let dup_source = bot.clone();
                    rsx! {
                        div { class: "arb-opp-head", style: "margin-top: 1rem;",
                            div {
                                h3 { { profile_name(&bot) } }
                                p { class: "arb-opp-sub", { profile_description(lang, &bot) } }
                            }
                            div { class: "arb-botbar-actions",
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
                                            o.insert("name".into(), Value::from(tf(lang, "arbitrage.ws.copy_suffix", &[("name", profile_name(&dup_source))])));
                                            o.insert("is_active".into(), Value::from(false));
                                        }
                                        ctx.editing.set(String::new());
                                        ctx.draft.set(Some(copy));
                                        ctx.draft_version += 1;
                                    },
                                    { t(lang, "arbitrage.ws.duplicate") }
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
                                        { t(lang, "arbitrage.ws.confirm_delete") }
                                    }
                                    button { class: "arb-btn ghost", r#type: "button", onclick: move |_| confirm_delete.set(false), { t(lang, "arbitrage.ws.keep") } }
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
                        if !advanced {
                            div { class: "arb-chips",
                                span { class: "arb-chip", { t(lang, if profile_is_paper(&bot) { "arbitrage.ws.paper" } else { "arbitrage.ws.live" }) } }
                                span { class: "arb-chip", { tn(lang, "arbitrage.ws.pairs_one", "arbitrage.ws.pairs_many", symbols.len()) } }
                                span { class: "arb-chip", { tn(lang, "arbitrage.ws.exchanges_one", "arbitrage.ws.exchanges_many", exchanges.len()) } }
                                span { class: "arb-chip", { tf(lang, "arbitrage.ws.chip_updated", &[("v", updated.clone())]) } }
                            }
                        } else {
                        div { class: "arb-chips",
                            span { class: "arb-chip", { tf(lang, "arbitrage.ws.chip_style", &[("v", str_field(&execution, "execution_style"))]) } }
                            span { class: "arb-chip", { tf(lang, "arbitrage.ws.chip_concurrency", &[("v", str_field(&execution, "max_concurrent_executions"))]) } }
                            span { class: "arb-chip", { t(lang, if bool_field(&execution, "adaptive_allocation_enabled") { "arbitrage.ws.chip_adaptive_on" } else { "arbitrage.ws.chip_adaptive_off" }) } }
                            span { class: "arb-chip", { tf(lang, "arbitrage.ws.chip_updated", &[("v", updated)]) } }
                        }
                        div { class: "arb-stat-grid",
                            { tile(t(lang, "arbitrage.ws.pairs"), symbols.len().to_string(), "", "") }
                            { tile(t(lang, "arbitrage.ws.exchanges"), exchanges.len().to_string(), "", "") }
                            { tile(t(lang, "arbitrage.ws.min_success_rate"), str_field(&scoring, "min_success_rate"), "", "") }
                            { tile(t(lang, "arbitrage.ws.min_expected_edge"), format!("{} bps", str_field(&scoring, "min_expected_edge_bps")), "", "") }
                            { tile(t(lang, "arbitrage.ws.miss_penalty"), format!("{} bps", str_field(&scoring, "miss_penalty_bps")), "", "") }
                            { tile(t(lang, "arbitrage.ws.warmup_attempts"), str_field(&scoring, "warmup_attempts"), "", "") }
                        }
                        details { class: "arb-preset-row",
                            summary { { tf(lang, "arbitrage.ws.pair_rules", &[("n", symbols.len().to_string())]) } }
                            div { class: "arb-grid",
                                for s in symbols.iter() {
                                    {
                                        let line = tf(lang, "arbitrage.ws.pair_rule_line", &[
                                            ("edge", format_bps_as_percent(num_opt(s, "min_edge_bps"))),
                                            ("age", str_field(s, "max_quote_age_ms")),
                                            ("notional", str_field(s, "trade_notional_usd")),
                                            ("slip", str_field(s, "slippage_tolerance_bps")),
                                        ]);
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
                            summary { { tf(lang, "arbitrage.ws.exchange_connections", &[("n", exchanges.len().to_string())]) } }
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
                                        let fees = tf(lang, "arbitrage.ws.fee_line", &[
                                            ("taker", format_bps_as_percent(num_opt(ex, "taker_fee_bps"))),
                                            ("maker", format_bps_as_percent(num_opt(ex, "maker_fee_bps"))),
                                            ("poll", str_field(ex, "poll_every_ms")),
                                        ]);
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
                                                        span { class: "arb-chip", { t(lang, "arbitrage.ws.all_pairs") } }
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
}

fn relative_ms(lang: Language, ms: f64) -> String {
    let s = ((now_ms() - ms) / 1000.0).max(0.0);
    let (key, n) = if s < 60.0 {
        ("arbitrage.ws.ago_s", s)
    } else if s < 3600.0 {
        ("arbitrage.ws.ago_m", s / 60.0)
    } else if s < 86_400.0 {
        ("arbitrage.ws.ago_h", s / 3600.0)
    } else {
        ("arbitrage.ws.ago_d", s / 86_400.0)
    };
    tf(lang, key, &[("n", (n.round() as i64).to_string())])
}

/// Live Feed header for the focused bot: run timing and the trade-outcome
/// tiles, fill reliability kept apart from profitability. Identity and
/// start/stop sit in the focus bar above.
#[component]
pub(super) fn FeedBotHero(lang: Language, state: Value) -> Element {
    let ctx = use_context::<ArbCtx>();
    let Some(bot) = find_profile(&ctx, &(ctx.selected)()) else {
        return rsx! { div { class: "arb-empty", { t(lang, "arbitrage.ws.pick_bot") } } };
    };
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
    let paper = profile_is_paper(&bot);
    let advanced = (ctx.advanced)();

    rsx! {
        h3 { class: "arb-section-h", style: "margin-top: 0;", { t(lang, if paper { "arbitrage.ws.paper_results" } else { "arbitrage.ws.performance" }) } }
        p { class: "arb-sub",
            {
                if paper {
                    t(lang, "arbitrage.ws.paper_disclaimer").to_string()
                } else {
                    tn(lang, "arbitrage.ws.sampled_one", "arbitrage.ws.sampled_many", stats.attempts)
                }
            }
        }
        div { class: "arb-stat-grid",
            { tile(t(lang, "arbitrage.ws.started"), if started.is_empty() || started == "—" { "—".into() } else { relative(lang, &started) }, "", "") }
            {
                tile(
                    t(lang, "arbitrage.ws.last_update"),
                    age.map(|s| {
                        let ago = tf(lang, "arbitrage.ws.ago_s", &[("n", (s.round() as i64).to_string())]);
                        if healthy { ago } else { format!("{ago}{}", t(lang, "arbitrage.ws.stale_suffix")) }
                    })
                    .unwrap_or_else(|| "—".into()),
                    if healthy || age.is_none() { "" } else { "warn" },
                    "",
                )
            }
            if advanced {
                {
                    tile(
                        t(lang, "arbitrage.ws.clean_fill_rate"),
                        clean_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()),
                        match clean_pct { None => "", Some(p) if p >= 60.0 => "pos", Some(p) if p >= 40.0 => "", _ => "warn" },
                        &if stats.attempts > 0 {
                            tf(lang, "arbitrage.ws.clean_fills_hint", &[("clean", stats.clean.to_string()), ("attempts", stats.attempts.to_string())])
                        } else {
                            t(lang, "arbitrage.ws.clean_fills_hint_empty").to_string()
                        },
                    )
                }
            }
            {
                tile(
                    t(lang, "arbitrage.ws.profitable"),
                    profit_pct.map(|p| format!("{p:.1}%")).unwrap_or_else(|| "—".into()),
                    match profit_pct { None => "", Some(p) if p >= 60.0 => "pos", Some(p) if p >= 40.0 => "", _ => "warn" },
                    &tf(lang, "arbitrage.ws.profitable_hint", &[("wins", stats.wins.to_string()), ("losses", stats.losses.to_string())]),
                )
            }
            {
                tile(
                    t(lang, "arbitrage.ws.avg_trade_profit"),
                    format_bps_as_percent(stats.avg_realized_bps),
                    match stats.avg_realized_bps { Some(v) if v > 0.0 => "pos", Some(v) if v < 0.0 => "neg", _ => "" },
                    &tf(lang, "arbitrage.ws.avg_trade_profit_hint", &[("n", stats.realized_count.to_string())]),
                )
            }
            if advanced {
            {
                tile(
                    t(lang, "arbitrage.ws.hedged_exits"),
                    hedge_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()),
                    match hedge_pct { Some(p) if p >= 50.0 => "warn", _ => "" },
                    &tf(lang, "arbitrage.ws.hedged_hint", &[("n", stats.hedged.to_string()), ("total", stats.attempts.to_string())]),
                )
            }
            {
                tile(
                    t(lang, "arbitrage.ws.failed_trades"),
                    fail_pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()),
                    match fail_pct { Some(p) if p >= 20.0 => "neg", Some(p) if p >= 10.0 => "warn", _ => "" },
                    &tf(lang, "arbitrage.ws.failed_hint", &[("n", stats.failed.to_string()), ("total", stats.attempts.to_string())]),
                )
            }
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
pub(super) fn route_allocation_panel_v2(lang: Language, executions: &[Value], profile: Option<&Value>) -> Element {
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

    let range = t(lang, if enabled { "arbitrage.ws.alloc_range_on" } else { "arbitrage.ws.alloc_range_off" });
    let explain = if enabled {
        tf(lang, "arbitrage.ws.alloc_explain_on", &[("n", format!("{warmup:.0}"))])
    } else {
        t(lang, "arbitrage.ws.alloc_explain_off").to_string()
    };

    rsx! {
        div { class: "arb-opp-head",
            h3 { class: "arb-section-h", { t(lang, "arbitrage.ws.alloc_title") } }
            span { class: "arb-pill", "{range}" }
        }
        p { class: "arb-sub", "{explain}" }
        if rows.is_empty() {
            div { class: "arb-empty", { t(lang, "arbitrage.ws.alloc_waiting") } }
        } else {
            div { class: "arb-grid",
                for (label, r, warmed, capture, per_fill, multiplier) in rows.into_iter().take(6) {
                    {
                        let cls = if multiplier >= 1.0 { "arb-opp-edge pos" } else { "arb-opp-edge neg" };
                        let detail = if warmed {
                            tf(lang, "arbitrage.ws.alloc_detail", &[
                                ("clean", format!("{:.0}", r.successes)),
                                ("attempts", format!("{:.0}", r.attempts)),
                                ("kept", format!("{:.0}", capture * 100.0)),
                                ("bps", format!("{per_fill:.1}")),
                            ])
                        } else {
                            tf(lang, "arbitrage.ws.alloc_warming", &[
                                ("clean", format!("{:.0}", r.successes)),
                                ("attempts", format!("{:.0}", r.attempts)),
                            ])
                        };
                        let amount = tf(lang, "arbitrage.ws.alloc_amount", &[("m", format!("{multiplier:.2}"))]);
                        let width = format!("width: {:.0}%;", (multiplier / 5.0 * 100.0).clamp(2.0, 100.0));
                        rsx! {
                            div { class: "arb-card",
                                h3 { class: "arb-route", "{label}" }
                                p { class: "arb-opp-sub", "{detail}" }
                                div { class: "arb-bar", div { class: if multiplier >= 1.0 { "fill good" } else { "fill warn" }, style: "{width}" } }
                                div { class: "arb-kpi",
                                    span { { t(lang, "arbitrage.ws.allocation") } }
                                    span { class: "{cls}", "{amount}" }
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
        p { class: "arb-sub", { t(lang, "arbitrage.ws.nearmiss_sub") } }
        if rows.is_empty() {
            div { class: "arb-empty", { t(lang, "arbitrage.feed.nearmiss.empty") } }
        } else {
            div { class: "arb-table-wrap",
                table { class: "arb-table",
                    thead { tr {
                        th { { t(lang, "arbitrage.ws.col_when") } }
                        th { { t(lang, "arbitrage.feed.col.symbol") } }
                        th { { t(lang, "arbitrage.ws.col_route") } }
                        th { class: "arb-num", { t(lang, "arbitrage.ws.col_gross") } }
                        th { class: "arb-num", { t(lang, "arbitrage.ws.col_net_edge") } }
                        th { class: "arb-num", { t(lang, "arbitrage.feed.col.shortby") } }
                        th { { t(lang, "arbitrage.ws.col_why") } }
                    } }
                    tbody {
                        for m in rows.iter().cloned() {
                            {
                                let for_modal = m.clone();
                                rsx! {
                                    tr {
                                        class: "arb-row-click",
                                        title: t(lang, "arbitrage.ws.row_click"),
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
                                h4 { { t(lang, "arbitrage.ws.m_prices") } }
                                { kv(t(lang, "arbitrage.ws.m_buy_price"), str_field(&m, "buy_price"), "") }
                                { kv(t(lang, "arbitrage.ws.m_sell_price"), str_field(&m, "sell_price"), "") }
                            }
                            section { class: "arb-modal-section",
                                h4 { { t(lang, "arbitrage.ws.m_spread_fees") } }
                                { kv(t(lang, "arbitrage.ws.m_gross_spread"), bps("gross_spread_bps"), "") }
                                { kv(t(lang, "arbitrage.ws.m_buy_fee"), bps("buy_fee_bps"), "") }
                                { kv(t(lang, "arbitrage.ws.m_sell_fee"), bps("sell_fee_bps"), "") }
                                { kv(t(lang, "arbitrage.ws.m_total_fees"), format_bps_as_percent(Some(total_fees)), "") }
                                { kv(t(lang, "arbitrage.ws.col_net_edge"), bps("net_edge_bps"), "") }
                                p { class: "arb-modal-phrase", { t(lang, "arbitrage.ws.m_fees_phrase") } }
                            }
                            section { class: "arb-modal-section",
                                h4 { { t(lang, "arbitrage.ws.m_required_how") } }
                                { kv(t(lang, "arbitrage.ws.m_min_edge"), bps("min_edge_bps"), "") }
                                { kv(t(lang, "arbitrage.ws.m_slippage"), bps("slippage_bps"), "") }
                                { kv(t(lang, "arbitrage.ws.m_breakeven"), bps("breakeven_bps"), "") }
                                { kv(t(lang, "arbitrage.ws.m_required"), bps("required_edge_bps"), "") }
                            }
                            section { class: "arb-modal-section",
                                h4 { { t(lang, "arbitrage.ws.m_vs_required") } }
                                { kv(t(lang, "arbitrage.ws.m_short_by"), bps("short_by_bps"), "neg") }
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
    let title = if bot_name.is_empty() {
        t(lang, "arbitrage.ws.activity_log").to_string()
    } else {
        tf(lang, "arbitrage.ws.activity_log_for", &[("name", bot_name.clone())])
    };
    rsx! {
        h3 { class: "arb-section-h", "{title}" }
        p { class: "arb-sub", { t(lang, "arbitrage.ws.activity_sub") } }
        div { class: "arb-filters",
            for (value, label) in [
                ("all", t(lang, "arbitrage.ws.lvl_all")),
                ("error", t(lang, "arbitrage.ws.lvl_error")),
                ("warn", t(lang, "arbitrage.ws.lvl_warn")),
                ("info", t(lang, "arbitrage.ws.lvl_info")),
            ] {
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
pub(super) fn detected_opportunities(lang: Language, opps: &[Value], bot_name: &str) -> Element {
    let title = if bot_name.is_empty() {
        t(lang, "arbitrage.ws.detected").to_string()
    } else {
        tf(lang, "arbitrage.ws.detected_for", &[("name", bot_name.to_string())])
    };
    rsx! {
        h3 { class: "arb-section-h", "{title}" }
        p { class: "arb-sub", { t(lang, "arbitrage.ws.detected_sub") } }
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { { t(lang, "arbitrage.ws.col_when") } }
                    th { { t(lang, "arbitrage.ws.col_symbol") } }
                    th { { t(lang, "arbitrage.ws.col_buy_sell") } }
                    th { class: "arb-num", { t(lang, "arbitrage.ws.col_net_edge") } }
                } }
                tbody {
                    if opps.is_empty() {
                        tr { td { colspan: "4", { t(lang, "arbitrage.ws.no_detected") } } }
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
