//! P2P paper bots: simulate taking the P2P scanner's routes against the live
//! ad books, through the real lifecycle (pay, wait for release, move, sell at
//! whatever the market pays when the coins arrive), and compare what each
//! trade was *advertised* to make with what it *would have* made.
//!
//! Nothing here touches money. The engine is `src/p2p_paper.rs` in the
//! arbitrage service; the same engine replays recordings from the CLI.

use super::*;

const BOTS_PATH: &str = "/api/arbitrage/api/v1/p2p/bots";

fn f(v: &Value, key: &str) -> f64 {
    num_opt(v, key).unwrap_or(0.0)
}

fn edge_class(n: Option<f64>) -> &'static str {
    match n {
        Some(n) if n > 0.0 => "arb-num pos",
        Some(n) if n < 0.0 => "arb-num neg",
        _ => "arb-num",
    }
}

fn reason_label(lang: Language, reason: &str) -> &'static str {
    match reason {
        "sold" => t(lang, "arbitrage.p2pp.reason.sold"),
        "sold_elsewhere" => t(lang, "arbitrage.p2pp.reason.sold_elsewhere"),
        "maker_filled" => t(lang, "arbitrage.p2pp.reason.maker_filled"),
        "maker_timeout" => t(lang, "arbitrage.p2pp.reason.maker_timeout"),
        "maker_skipped_thin_book" => t(lang, "arbitrage.p2pp.reason.thin_book"),
        _ => "—",
    }
}

fn phase_label(lang: Language, phase: &str) -> &'static str {
    match phase {
        "settling" => t(lang, "arbitrage.p2pp.phase.settling"),
        "selling" => t(lang, "arbitrage.p2pp.phase.selling"),
        "listed" => t(lang, "arbitrage.p2pp.phase.listed"),
        "closed" => t(lang, "arbitrage.p2pp.phase.closed"),
        _ => "—",
    }
}

#[derive(Props, Clone, PartialEq)]
pub(super) struct P2pPaperPanelProps {
    pub lang: Language,
    /// The scanner's current filters, offered as the new bot's starting point.
    pub fiat: String,
    pub ticket: String,
    pub payment: String,
    pub open_only: bool,
}

#[component]
pub(super) fn P2pPaperPanel(props: P2pPaperPanelProps) -> Element {
    let lang = props.lang;
    let mut bots = use_resource(|| async move { fetch(BOTS_PATH).await });
    let mut selected = use_signal(String::new);

    let mut name = use_signal(String::new);
    let mut taker = use_signal(|| true);
    let mut maker = use_signal(|| false);
    let mut min_net = use_signal(|| "20".to_string());
    let mut pay_minutes = use_signal(|| "15".to_string());
    let mut transfer_minutes = use_signal(|| "10".to_string());
    let mut max_open = use_signal(|| "1".to_string());
    let mut status = use_signal(String::new);

    let prefill = props.clone();
    let submit = move |_| {
        let n = name().trim().to_string();
        if n.is_empty() {
            status.set(t(lang, "arbitrage.p2pp.need_name").to_string());
            return;
        }
        let fiat = if prefill.fiat.is_empty() || prefill.fiat == "—" { "BRL".to_string() } else { prefill.fiat.clone() };
        // Decimal fields go as strings; rust_decimal deserializes them.
        let body = serde_json::json!({
            "name": n,
            "is_active": true,
            "config": {
                "fiat": fiat,
                "ticket_usdt": prefill.ticket.trim(),
                "payment": if prefill.payment.is_empty() { Value::Null } else { Value::from(prefill.payment.clone()) },
                "open_only": prefill.open_only,
                "taker_routes": taker(),
                "maker_routes": maker(),
                "min_net_bps": min_net().trim(),
                "pay_minutes": pay_minutes().trim().parse::<i64>().unwrap_or(15),
                "transfer_minutes": transfer_minutes().trim().parse::<i64>().unwrap_or(10),
                "max_open_trades": max_open().trim().parse::<u64>().unwrap_or(1),
            }
        })
        .to_string();
        spawn(async move {
            match post_json(BOTS_PATH, body).await {
                Ok(bot) => {
                    name.set(String::new());
                    status.set(String::new());
                    selected.set(str_field(&bot, "bot_id"));
                    bots.restart();
                }
                Err(e) => status.set(e),
            }
        });
    };

    let rows = bots
        .read()
        .as_ref()
        .and_then(|r| r.as_ref())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();

    rsx! {
        div { class: "arb-card", style: "margin-top: 1rem;",
            div { class: "arb-opp-head",
                div {
                    h3 { { t(lang, "arbitrage.p2pp.title") } }
                    p { class: "arb-opp-sub", { t(lang, "arbitrage.p2pp.sub") } }
                }
            }

            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.p2pp.bot_name") } }
                    input { value: "{name}", placeholder: t(lang, "arbitrage.p2pp.bot_name_ph"), oninput: move |e| name.set(e.value()) }
                    span { class: "hint", { tf(lang, "arbitrage.p2pp.bot_name_hint", &[("fiat", props.fiat.clone()), ("ticket", props.ticket.clone())]) } }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.p2pp.min_net") } }
                    input { r#type: "number", value: "{min_net}", oninput: move |e| min_net.set(e.value()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.p2pp.pay_window") } }
                    input { r#type: "number", min: "0", value: "{pay_minutes}", oninput: move |e| pay_minutes.set(e.value()) }
                    span { class: "hint", { t(lang, "arbitrage.p2pp.pay_window_hint") } }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.p2pp.transfer") } }
                    input { r#type: "number", min: "0", value: "{transfer_minutes}", oninput: move |e| transfer_minutes.set(e.value()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.p2pp.max_open") } }
                    input { r#type: "number", min: "1", max: "10", value: "{max_open}", oninput: move |e| max_open.set(e.value()) }
                }
                div { class: "arb-field",
                    label {
                        input { r#type: "checkbox", checked: taker(), oninput: move |e| taker.set(e.checked()) }
                        { t(lang, "arbitrage.p2pp.take_both") }
                    }
                    label {
                        input { r#type: "checkbox", checked: maker(), oninput: move |e| maker.set(e.checked()) }
                        { t(lang, "arbitrage.p2pp.take_list") }
                    }
                }
            }
            div { class: "arb-botbar-actions",
                button { class: "arb-btn", onclick: submit, { t(lang, "arbitrage.p2pp.create") } }
                if !status().is_empty() { span { class: "arb-opp-sub", "{status}" } }
            }

            if rows.is_empty() {
                div { class: "arb-empty", style: "margin-top: 0.8rem;", { t(lang, "arbitrage.p2pp.none") } }
            } else {
                div { class: "arb-grid", style: "margin-top: 0.8rem;",
                    for bot in rows.iter() {
                        {
                            let id = str_field(bot, "bot_id");
                            let active = bool_field(bot, "is_active");
                            let cfg = bot.get("config").cloned().unwrap_or(Value::Null);
                            let kinds = t(lang, match (bool_field(&cfg, "taker_routes"), bool_field(&cfg, "maker_routes")) {
                                (true, true) => "arbitrage.p2pp.kinds.both_list",
                                (false, true) => "arbitrage.p2pp.kinds.list",
                                _ => "arbitrage.p2pp.kinds.both",
                            });
                            let summary_line = tf(lang, "arbitrage.p2pp.summary", &[
                                ("fiat", str_field(&cfg, "fiat")),
                                ("ticket", str_field(&cfg, "ticket_usdt")),
                                ("kinds", kinds.to_string()),
                                ("min", str_field(&cfg, "min_net_bps")),
                                ("pay", str_field(&cfg, "pay_minutes")),
                                ("move", str_field(&cfg, "transfer_minutes")),
                            ]);
                            let is_selected = selected() == id;
                            let (id_toggle, id_reset, id_del, id_sel) = (id.clone(), id.clone(), id.clone(), id.clone());
                            rsx! {
                                div { class: "arb-card",
                                    div { class: "arb-opp-head",
                                        h3 { { str_field(bot, "name") } }
                                        span { class: if active { "arb-pill" } else { "arb-pill warn" }, { t(lang, if active { "arbitrage.p2pp.running" } else { "arbitrage.p2pp.paused" }) } }
                                    }
                                    p { class: "arb-opp-sub", "{summary_line}" }
                                    div { class: "arb-botbar-actions",
                                        button {
                                            class: if is_selected { "arb-btn" } else { "arb-btn ghost" },
                                            onclick: move |_| selected.set(id_sel.clone()),
                                            { t(lang, "arbitrage.p2pp.results") }
                                        }
                                        button {
                                            class: "arb-btn ghost",
                                            onclick: move |_| {
                                                let body = serde_json::json!({ "is_active": !active }).to_string();
                                                let path = format!("{BOTS_PATH}/{id_toggle}/activation");
                                                spawn(async move {
                                                    if post_json(&path, body).await.is_ok() { bots.restart(); }
                                                });
                                            },
                                            { t(lang, if active { "arbitrage.p2pp.pause" } else { "arbitrage.p2pp.start" }) }
                                        }
                                        button {
                                            class: "arb-btn ghost",
                                            title: t(lang, "arbitrage.p2pp.reset_tip"),
                                            onclick: move |_| {
                                                let path = format!("{BOTS_PATH}/{id_reset}/trades");
                                                spawn(async move {
                                                    if send_json("DELETE", &path, String::new()).await.is_ok() { bots.restart(); }
                                                });
                                            },
                                            { t(lang, "arbitrage.p2pp.reset") }
                                        }
                                        button {
                                            class: "arb-btn ghost",
                                            onclick: move |_| {
                                                let path = format!("{BOTS_PATH}/{id_del}");
                                                spawn(async move {
                                                    if send_json("DELETE", &path, String::new()).await.is_ok() { bots.restart(); }
                                                });
                                            },
                                            { t(lang, "arbitrage.p2pp.delete") }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if !selected().is_empty() {
                P2pPaperResults { lang, bot_id: selected() }
            }

            details { style: "margin-top: 0.8rem;",
                summary { { t(lang, "arbitrage.p2pp.backtest") } }
                p { class: "arb-opp-sub", { t(lang, "arbitrage.p2pp.backtest_sub") } }
                code { class: "arb-code", "ARB_RUN_MODE=backtest-p2p P2P_BACKTEST_IN=p2p.jsonl.gz P2P_BACKTEST_CONFIG='{{\"fiat\":\"BRL\",\"ticket_usdt\":\"200\"}}' P2P_BACKTEST_OUT=report.json" }
            }
            p { class: "arb-opp-sub", { t(lang, "arbitrage.p2pp.footer") } }
        }
    }
}

#[component]
fn P2pPaperResults(lang: Language, bot_id: String) -> Element {
    let path = format!("{BOTS_PATH}/{bot_id}/trades?limit=500");
    let mut data = use_resource(use_reactive!(|path| async move { fetch(&path).await }));
    // Refresh once a minute, in step with the scanner.
    use_future(move || async move {
        loop {
            sleep_ms(60_000).await;
            data.restart();
        }
    });
    let value = data.read().as_ref().and_then(|r| r.as_ref()).cloned();
    let Some(v) = value else {
        return rsx!( div { class: "arb-empty", { t(lang, "arbitrage.p2pp.loading") } } );
    };
    let s = v.get("summary").cloned().unwrap_or(Value::Null);
    let trades = array_at(&v, "trades");
    let fiat = trades.first().map(|row| str_field(row, "fiat")).unwrap_or_default();
    let pnl = num_opt(&s, "total_pnl_fiat");
    let gap = num_opt(&s, "avg_slippage_bps");
    let reasons: Vec<String> = s
        .get("by_reason")
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, n)| format!("{} · {}", reason_label(lang, k), n)).collect())
        .unwrap_or_default();
    rsx! {
        div { style: "margin-top: 1rem;",
            div { class: "arb-kpi",
                span { { t(lang, "arbitrage.p2pp.k.closed") } " " b { { str_field(&s, "trades_closed") } } }
                span { { t(lang, "arbitrage.p2pp.k.in_flight") } " " b { { str_field(&s, "trades_open") } } }
                span { { t(lang, "arbitrage.p2pp.k.won_lost") } " " b { { format!("{} / {}", str_field(&s, "wins"), str_field(&s, "losses")) } } }
                span { { t(lang, "arbitrage.p2pp.k.pnl") } " " b { class: edge_class(pnl), { format!("{:.2} {fiat}", pnl.unwrap_or(0.0)) } } }
                span { { t(lang, "arbitrage.p2pp.k.advertised") } " " b { { format_bps_as_percent(num_opt(&s, "avg_expected_net_bps")) } } }
                span { { t(lang, "arbitrage.p2pp.k.realized") } " " b { class: edge_class(num_opt(&s, "avg_realized_net_bps")), { format_bps_as_percent(num_opt(&s, "avg_realized_net_bps")) } } }
                span { title: t(lang, "arbitrage.p2pp.k.gap_tip"), { t(lang, "arbitrage.p2pp.k.gap") } " " b { class: edge_class(gap), { format_bps_as_percent(gap) } } }
            }
            if !reasons.is_empty() {
                div { class: "arb-presets",
                    for r in reasons.iter() { span { class: "arb-pill", "{r}" } }
                }
            }
            if trades.is_empty() {
                div { class: "arb-empty", { t(lang, "arbitrage.p2pp.no_trades") } }
            } else {
                div { class: "arb-table-wrap",
                    table { class: "arb-table",
                        thead { tr {
                            th { { t(lang, "arbitrage.p2pp.col.opened") } }
                            th { { t(lang, "arbitrage.p2pp.col.route") } }
                            th { class: "arb-num", { t(lang, "arbitrage.p2pp.col.bought") } }
                            th { class: "arb-num", { t(lang, "arbitrage.p2pp.col.adv_sell") } }
                            th { class: "arb-num", { t(lang, "arbitrage.p2pp.col.sold") } }
                            th { class: "arb-num", { t(lang, "arbitrage.p2pp.col.adv_net") } }
                            th { class: "arb-num", { t(lang, "arbitrage.p2pp.col.realized_net") } }
                            th { class: "arb-num", { t(lang, "arbitrage.p2pp.col.pnl") } }
                            th { { t(lang, "arbitrage.p2pp.col.status") } }
                        } }
                        tbody {
                            for trade in trades.iter() {
                                {
                                    let maker = str_field(trade, "kind") == "taker_maker";
                                    let sold_venue = str_field(trade, "sold_venue");
                                    let route = format!(
                                        "{} {} → {}",
                                        t(lang, if maker { "arbitrage.p2pp.route_list" } else { "arbitrage.p2pp.route_take" }),
                                        str_field(trade, "buy_venue"),
                                        if sold_venue != "—" { sold_venue } else { str_field(trade, "sell_venue") }
                                    );
                                    let realized = num_opt(trade, "realized_net_bps");
                                    let phase = str_field(trade, "phase");
                                    let mut state = if phase == "closed" {
                                        reason_label(lang, &str_field(trade, "close_reason")).to_string()
                                    } else {
                                        phase_label(lang, &phase).to_string()
                                    };
                                    let notes: Vec<String> = array_at(trade, "notes").iter().filter_map(|n| n.as_str().map(String::from)).collect();
                                    if !notes.is_empty() {
                                        state.push_str(&format!(" · {}", notes.join("; ")));
                                    }
                                    let sold = num_opt(trade, "sell_price").map(format_price).unwrap_or_else(|| "—".into());
                                    let pnl = num_opt(trade, "pnl_fiat");
                                    let pnl_text = pnl.map(|p| format!("{p:.2}")).unwrap_or_else(|| "—".into());
                                    rsx! {
                                        tr {
                                            td { { fmt_time(&str_field(trade, "opened_at")) } }
                                            td { "{route}" }
                                            td { class: "arb-num", { format_price(f(trade, "buy_price")) } }
                                            td { class: "arb-num", { format_price(f(trade, "expected_sell_price")) } }
                                            td { class: "arb-num", "{sold}" }
                                            td { class: "arb-num", { format_bps_as_percent(num_opt(trade, "expected_net_bps")) } }
                                            td { class: edge_class(realized), { format_bps_as_percent(realized) } }
                                            td { class: edge_class(pnl), "{pnl_text}" }
                                            td { class: "arb-opp-sub", "{state}" }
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
