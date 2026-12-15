//! Graveyard Test: strategies replayed on Solana pools including the dead
//! ones, with Coingecko onchain data. Reads the bot's `/api/graveyard/*`
//! routes (see AgonTrade_Bot/docs/GRAVEYARD_TEST.md).
//!
//! Two parts: check a wallet or a token (each token's main pool, the rules
//! against holding, and the per-token gate), and the latest cohort report
//! (survivors only vs. every pool, how fast pools die, the gate).

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code, unused_variables, unused_mut))]
use dioxus::prelude::*;
use serde_json::Value;

use crate::i18n::{t, Language};

fn f(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// UTC date of a unix timestamp, as YYYY-MM-DD (civil-from-days).
fn ymd(ts: i64) -> String {
    let z = ts.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

fn pct(x: f64) -> String {
    if x.is_finite() { format!("{:+.1}%", x * 100.0) } else { "—".into() }
}

fn drop_pct(x: f64) -> String {
    if !x.is_finite() { "—".into() } else if x.abs() < 0.0005 { "0%".into() } else { format!("-{:.1}%", x.abs() * 100.0) }
}

#[cfg(target_arch = "wasm32")]
async fn fetch(path: &str) -> Result<Value, String> {
    crate::utils::http::rest_json::<Value>("GET", path, None).await.map_err(|e| {
        serde_json::from_str::<Value>(&e)
            .ok()
            .and_then(|v| v.get("error").and_then(Value::as_str).map(String::from))
            .unwrap_or(e)
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch(_path: &str) -> Result<Value, String> {
    Err(String::new())
}

/// One-click example tokens (symbol, mint).
const EXAMPLE_POOLS: &str = "58oQChx4yWmvKdwLLZzBi4ChoCc2fqCUWBkwMihLYQo2\n5zpyutJu9ee6jFymDGoK7F6S5Kczqtc9FomP3ueKuyA9\n32sUzfWontWhnMUvSbmrGU67qdra6jNN3iv1CUzfdFGD\nC9H81fePsagCjHMuaMFMaW5M4ZmDZhYwU2QChdN2psQi";

const DEFAULT_POOLS: [&str; 11] = [
    "58oQChx4yWmvKdwLLZzBi4ChoCc2fqCUWBkwMihLYQo2",
    "5zpyutJu9ee6jFymDGoK7F6S5Kczqtc9FomP3ueKuyA9",
    "2Sra9Xw28W25LecbFhHzV4nP2BoWx7G1mqyMJPnJHFF5",
    "32sUzfWontWhnMUvSbmrGU67qdra6jNN3iv1CUzfdFGD",
    "C9H81fePsagCjHMuaMFMaW5M4ZmDZhYwU2QChdN2psQi",
    "EEowYvJLaAwF6uxDSVV1U4W4uQqNTR8NWZz95HhexBkg",
    "CZvokTffyW1nj3mRLuu32zd5EyH4rgLDXPcoNMe84twX",
    "32sVdS9h4xxTmT7fNWeuSTD1Bbmk1qwQn5xUtyyJyfeT",
    "2eLU9zLZamAa8UBgBEiJWB5HdVdX4DbaQrBohTy6RVc3",
    "76beg4SzWP8D9MnEmXwKch252yE1JCqpzLYx8sKeDSQS",
    "6KS17yzNS5jCpbReadbEGE4pPcud6nV7ybK2WvNn8Af2",
];

const EXAMPLES: [(&str, &str); 5] = [
    ("JUP", "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN"),
    ("BONK", "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263"),
    ("WIF", "EKpQGSJtjMFqKZ9KQanSqYXRcF8fBopzLHYxdM65zcjm"),
    ("POPCAT", "7GCihgDB8fe6KNjn2MYtkzZcRjQy3t9GHdC8uHYmW2hr"),
    ("RAY", "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R"),
];

const CSS: &str = r#"
.gy { display: grid; gap: 1rem; margin-top: 14px; }
.gy-card { border: 1px solid rgba(255,255,255,.08); border-radius: 12px; padding: 1rem 1.1rem; background: rgba(255,255,255,.02); }
.gy-card h3 { font-size: 1.05rem; margin: 0 0 .25rem; }
.gy-sub { color: rgba(237,247,244,.65); font-size: .85rem; margin: 0 0 .8rem; }
.gy-row { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; }
.gy-row input { flex: 1 1 320px; min-width: 0; background: rgba(0,0,0,.3); border: 1px solid rgba(255,255,255,.12); border-radius: 8px; color: inherit; padding: .5rem .7rem; font-family: ui-monospace, monospace; font-size: .85rem; }
.gy-table { width: 100%; border-collapse: collapse; font-size: .85rem; margin-top: .6rem; }
.gy-table th { text-align: left; font-weight: 600; color: rgba(237,247,244,.6); padding: .35rem .5rem; border-bottom: 1px solid rgba(255,255,255,.08); }
.gy-table td { padding: .35rem .5rem; border-bottom: 1px solid rgba(255,255,255,.04); font-variant-numeric: tabular-nums; }
.gy-pass { color: #34d399; font-weight: 600; }
.gy-fail { color: #f87171; font-weight: 600; }
.gy-token { border-top: 1px solid rgba(255,255,255,.06); padding-top: .8rem; margin-top: .8rem; }
.gy-token-head { display: flex; gap: .6rem; align-items: baseline; flex-wrap: wrap; }
.gy-verdict { font-size: .75rem; padding: .1rem .5rem; border-radius: 999px; background: rgba(255,255,255,.08); }
.gy-stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: .6rem; margin: .4rem 0 .2rem; }
.gy-stat { background: rgba(0,0,0,.25); border-radius: 8px; padding: .55rem .7rem; }
.gy-stat b { display: block; font-size: 1.15rem; }
.gy-stat span { font-size: .75rem; color: rgba(237,247,244,.6); }
.gy-btn { background: transparent; color: #edf7f4; border: 1px solid rgba(255,255,255,.25); border-radius: 8px; padding: .45rem .9rem; font-weight: 600; }
.gy-btn:hover:not(:disabled) { border-color: #00b2fc; color: #00b2fc; }
.gy-btn:disabled { opacity: .5; }
.gy-chip { background: rgba(0,178,252,.1); color: #7dd3fc; border: 1px solid rgba(0,178,252,.35); border-radius: 999px; padding: .2rem .75rem; font-size: .8rem; font-weight: 600; }
.gy-chip:hover:not(:disabled) { background: rgba(0,178,252,.2); }
.gy-headline { font-size: 1rem; font-weight: 600; margin: .5rem 0 .2rem; }
.gy-good { color: #34d399; }
.gy-bad { color: #fca5a5; }
.gy-stat span { display: block; }
.gy-more { margin-top: .7rem; }
.gy-more summary { cursor: pointer; color: #7dd3fc; font-size: .85rem; font-weight: 600; }
.gy-run { display: grid; gap: .5rem; margin: .4rem 0 .8rem; }
.gy-run textarea { width: 100%; background: rgba(0,0,0,.3); border: 1px solid rgba(255,255,255,.12); border-radius: 8px; color: inherit; padding: .5rem .7rem; font-family: ui-monospace, monospace; font-size: .8rem; }
.gy-err { color: #f87171; font-size: .85rem; margin-top: .6rem; }
.gy-note { font-size: .78rem; color: rgba(237,247,244,.55); margin-top: .6rem; }
"#;

fn rule_table(lang: Language, rules: &[Value]) -> Element {
    rsx! {
        table { class: "gy-table",
            thead { tr {
                th { {t(lang, "gy.col.rule")} }
                th { {t(lang, "gy.col.return")} }
                th { {t(lang, "gy.col.hold_return")} }
                th { {t(lang, "gy.col.drop")} }
                th { {t(lang, "gy.col.hold_drop")} }
                th { {t(lang, "gy.col.gate")} }
            } }
            tbody {
                for r in rules.iter() {
                    tr {
                        td { {s(r, "label")} }
                        td { {pct(f(r, "return_rule"))} }
                        td { {pct(f(r, "return_hold"))} }
                        td { {drop_pct(f(r, "max_dd_rule"))} }
                        td { {drop_pct(f(r, "max_dd_hold"))} }
                        td {
                            if r.get("pass").and_then(Value::as_bool).unwrap_or(false) {
                                span { class: "gy-pass", {t(lang, "gy.pass")} }
                            } else {
                                span { class: "gy-fail", {t(lang, "gy.fail")} }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn token_block(lang: Language, tok: &Value) -> Element {
    let rules: Vec<Value> = tok.get("rules").and_then(Value::as_array).cloned().unwrap_or_default();
    let pool = s(tok, "pool_name");
    let days = f(tok, "history_days");
    let passes = rules.iter().filter(|r| r["pass"].as_bool().unwrap_or(false)).count();
    let hold = rules.first().map(|r| (f(r, "return_hold"), f(r, "max_dd_hold")));
    let best = rules
        .iter()
        .min_by(|a, b| f(a, "max_dd_rule").partial_cmp(&f(b, "max_dd_rule")).unwrap_or(std::cmp::Ordering::Equal))
        .cloned();
    let verdict = if rules.is_empty() {
        s(tok, "summary")
    } else if passes == 0 {
        t(lang, "gy.v.none").to_string()
    } else {
        t(lang, "gy.v.some").replace("{n}", &passes.to_string()).replace("{total}", &rules.len().to_string())
    };
    rsx! {
        div { class: "gy-token",
            div { class: "gy-token-head",
                strong { style: "font-size:1.1rem;", {s(tok, "symbol")} }
                if !pool.is_empty() {
                    span { class: "gy-sub", style: "margin:0;",
                        "{pool}"
                        if days.is_finite() { " · {days:.0} " {t(lang, "gy.days")} " " {t(lang, "gy.of_history")} }
                    }
                }
            }
            p { class: if passes > 0 { "gy-headline gy-good" } else { "gy-headline gy-bad" }, "{verdict}" }
            if let (Some((hr, hd)), Some(b)) = (hold, best.as_ref()) {
                div { class: "gy-stats",
                    div { class: "gy-stat",
                        span { {t(lang, "gy.t.hold")} }
                        b { {pct(hr)} }
                        span { {t(lang, "gy.t.worst")} " " {drop_pct(hd)} }
                    }
                    div { class: "gy-stat",
                        span { {t(lang, "gy.t.best")} " " {short_label(&s(b, "label"))} }
                        b { {pct(f(b, "return_rule"))} }
                        span { {t(lang, "gy.t.worst")} " " {drop_pct(f(b, "max_dd_rule"))} }
                    }
                }
            }
            if !rules.is_empty() {
                details { class: "gy-more",
                    summary { {t(lang, "gy.see_all")} }
                    {rule_table(lang, &rules)}
                    p { class: "gy-note", {s(tok, "summary")} }
                }
            }
        }
    }
}

/// "Breakout (buy 20-day high, …)" -> "Breakout".
fn short_label(label: &str) -> String {
    label.split(" (").next().unwrap_or(label).to_string()
}

fn report_block(lang: Language, rep: &Value) -> Element {
    let n = |k: &str| rep.get(k).and_then(Value::as_u64).unwrap_or(0);
    let dead_within: Vec<Value> = rep.get("dead_within").and_then(Value::as_array).cloned().unwrap_or_default();
    let sets: Vec<Value> = rep.get("sets").and_then(Value::as_array).cloned().unwrap_or_default();
    let gate: Vec<Value> = rep.get("gate").and_then(Value::as_array).cloned().unwrap_or_default();
    let set_of = |name: &str| sets.iter().find(|x| s(x, "set") == name).cloned();
    let all = set_of("all_pools").or_else(|| sets.last().cloned());
    let surv = set_of("survivors_only").or_else(|| sets.first().cloned());
    // Rows: hold from rule start, then each rule; columns: survivors vs all.
    let mut rows: Vec<(String, Value, Value)> = Vec::new();
    if let (Some(a), Some(sv)) = (all.as_ref(), surv.as_ref()) {
        rows.push((t(lang, "gy.hold").to_string(), sv["hold_from_rule_start"].clone(), a["hold_from_rule_start"].clone()));
        let label_of = |rule: &str| {
            gate.iter().find(|g| s(g, "rule") == rule).map(|g| s(g, "label")).unwrap_or_else(|| rule.to_string())
        };
        if let (Some(ar), Some(sr)) = (a["rules"].as_array(), sv["rules"].as_array()) {
            for pair in ar {
                let name = pair[0].as_str().unwrap_or("");
                let surv_stats = sr.iter().find(|p| p[0].as_str() == Some(name)).map(|p| p[1].clone()).unwrap_or(Value::Null);
                rows.push((label_of(name), surv_stats, pair[1].clone()));
            }
        }
    }
    let launch = all.as_ref().map(|a| a["hold_from_launch"].clone()).unwrap_or(Value::Null);
    let gate_pass = gate.iter().filter(|g| g["all_pools"]["pass"].as_bool().unwrap_or(false)).count();
    rsx! {
        div { class: "gy-stats",
            div { class: "gy-stat", span { {t(lang, "gy.r.launch")} } b { {pct(f(&launch, "portfolio_return"))} } }
            div { class: "gy-stat", span { {t(lang, "gy.r.lost90")} } b { {format!("{:.0}%", f(&launch, "share_lost_90pct") * 100.0)} } }
            div { class: "gy-stat", span { {t(lang, "gy.r.died_early")} } b { "{n(\"died_before_rules_could_trade\")} / {n(\"pools_with_data\")}" } }
            div { class: "gy-stat", span { {t(lang, "gy.r.gate")} } b { "{gate_pass} / {gate.len()}" } }
        }
        {
            let (total, dead, early) = (n("pools_with_data"), n("dead_at_end"), n("died_before_rules_could_trade"));
            let key = if dead == 0 { "gy.r.explain_none" } else if early == 0 { "gy.r.explain_late" } else { "gy.r.explain" };
            let text = t(lang, key)
                .replace("{dead}", &dead.to_string())
                .replace("{early}", &early.to_string())
                .replace("{n}", &total.to_string());
            rsx! { p { class: "gy-sub", style: "margin:.6rem 0 0;", "{text}" } }
        }
        if n("cohort_pools") < 100 {
            p { class: "gy-note", {t(lang, "gy.small_set")} }
        }
        details { class: "gy-more",
        summary { {t(lang, "gy.see_numbers")} }
        div { class: "gy-stats",
            div { class: "gy-stat", b { "{n(\"pools_with_data\")}" } span { {t(lang, "gy.stat.pools")} } }
            div { class: "gy-stat", b { "{n(\"dead_at_end\")}" } span { {t(lang, "gy.stat.dead")} } }
            div { class: "gy-stat", b { "{n(\"died_before_rules_could_trade\")}" } span { {t(lang, "gy.stat.died_early")} } }
        }
        if !dead_within.is_empty() {
            table { class: "gy-table",
                thead { tr {
                    th { {t(lang, "gy.col.after")} }
                    for d in dead_within.iter() { th { {t(lang, "gy.day")} " {d[0].as_u64().unwrap_or(0)}" } }
                } }
                tbody { tr {
                    td { {t(lang, "gy.col.dead_share")} }
                    for d in dead_within.iter() {
                        td { "{d[1].as_f64().unwrap_or(0.0) * 100.0:.0}% (n={d[2].as_u64().unwrap_or(0)})" }
                    }
                } }
            }
        }
        h4 { style: "margin:1rem 0 0; font-size:.95rem;", {t(lang, "gy.bias_title")} }
        table { class: "gy-table",
            thead { tr {
                th { {t(lang, "gy.col.strategy")} }
                th { {t(lang, "gy.col.survivors")} }
                th { {t(lang, "gy.col.all")} }
                th { {t(lang, "gy.col.drop_all")} }
            } }
            tbody {
                for (label, sv, a) in rows.iter() {
                    tr {
                        td { "{label}" }
                        td { {pct(f(sv, "portfolio_return"))} }
                        td { {pct(f(a, "portfolio_return"))} }
                        td { {drop_pct(f(a, "median_max_dd"))} }
                    }
                }
            }
        }
        h4 { style: "margin:1rem 0 0; font-size:.95rem;", {t(lang, "gy.gate_title")} }
        table { class: "gy-table",
            thead { tr {
                th { {t(lang, "gy.col.strategy")} }
                th { "G1" } th { "G2" } th { "G3 p (Bonferroni)" }
                th { {t(lang, "gy.col.gate")} }
            } }
            tbody {
                for g in gate.iter() {
                    {
                        let r = &g["all_pools"];
                        let pass = r["pass"].as_bool().unwrap_or(false);
                        rsx! {
                            tr {
                                td { {s(g, "label")} }
                                td { {format!("{:.0}%", f(r, "g1") * 100.0)} }
                                td { {format!("{:.0}%", f(r, "g2") * 100.0)} }
                                td { {format!("{:.2} ({} tests)", f(r, "p_adj"), r["tests_counted"].as_u64().unwrap_or(0))} }
                                td {
                                    if pass { span { class: "gy-pass", {t(lang, "gy.pass")} } }
                                    else { span { class: "gy-fail", {t(lang, "gy.fail")} } }
                                }
                            }
                        }
                    }
                }
            }
        }
        }
        p { class: "gy-note", {t(lang, "gy.source")} " " {s(rep, "data_source")} }
    }
}

#[component]
pub fn GraveyardPanel(lang: Language) -> Element {
    let mut address = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut result = use_signal(|| None::<Result<Value, String>>);
    let mut report = use_resource(|| async move { fetch("/api/graveyard/report").await });
    let mut pool_text = use_signal(String::new);
    let mut studying = use_signal(|| false);
    let mut study_error = use_signal(|| None::<String>);
    let run_study = move |_| {
        if *studying.peek() {
            return;
        }
        let pools = pool_text.peek().clone();
        let count = pools.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).count();
        if count == 1 {
            study_error.set(Some(t(lang, "gy.run.need_more").to_string()));
            return;
        }
        studying.set(true);
        study_error.set(None);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let body = serde_json::json!({ "pools": pools });
            match crate::utils::http::rest_json::<Value>("POST", "/api/graveyard/study", Some(body.to_string())).await {
                Ok(_) => report.restart(),
                Err(e) => study_error.set(Some(
                    serde_json::from_str::<Value>(&e)
                        .ok()
                        .and_then(|v| v.get("error").and_then(Value::as_str).map(String::from))
                        .unwrap_or(e),
                )),
            }
            studying.set(false);
        });
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (pools, &mut report);
    };

    let mut run = move |kind: &'static str| {
        let addr = address.peek().trim().to_string();
        if addr.is_empty() || *busy.peek() {
            return;
        }
        busy.set(true);
        result.set(None);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let r = fetch(&format!("/api/graveyard/{kind}/{addr}")).await;
            result.set(Some(r));
            busy.set(false);
        });
    };

    let use_wallet = move |_| {
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            match crate::utils::solana_wallet::connect().await {
                Ok(w) => address.set(w.pubkey),
                Err(e) => result.set(Some(Err(e))),
            }
        });
    };

    let tokens: Vec<Value> = match &*result.read() {
        Some(Ok(v)) => match v.get("tokens").and_then(Value::as_array) {
            Some(list) => list.clone(),
            None => vec![v.clone()],
        },
        _ => Vec::new(),
    };
    let error = match &*result.read() {
        Some(Err(e)) => Some(if e.is_empty() { t(lang, "gy.error").to_string() } else { e.clone() }),
        _ => None,
    };
    let note = match &*result.read() {
        Some(Ok(v)) => s(v, "note"),
        _ => String::new(),
    };
    let empty_wallet = matches!(&*result.read(), Some(Ok(v)) if v.get("tokens").and_then(Value::as_array).is_some_and(|l| l.is_empty()));

    rsx! {
        style { {CSS} }
        div { class: "gy",
            div { class: "gy-card",
                h3 { {t(lang, "gy.title")} }
                p { class: "gy-sub", {t(lang, "gy.sub")} }
                div { class: "gy-row",
                    input {
                        r#type: "text",
                        placeholder: t(lang, "gy.placeholder"),
                        "aria-label": t(lang, "gy.placeholder"),
                        value: "{address}",
                        oninput: move |e| address.set(e.value()),
                    }
                    button { r#type: "button", class: "gy-btn", onclick: use_wallet,
                        {t(lang, "gy.use_wallet")}
                    }
                    button { r#type: "button", class: "btn btn-primary", disabled: busy(), onclick: move |_| run("wallet"),
                        {t(lang, "gy.check_wallet")}
                    }
                    button { r#type: "button", class: "gy-btn", disabled: busy(), onclick: move |_| run("token"),
                        {t(lang, "gy.check_token")}
                    }
                }
                div { class: "gy-row", style: "margin-top:.6rem;",
                    span { class: "gy-sub", style: "margin:0;", {t(lang, "gy.try")} }
                    for (sym, mint) in EXAMPLES.iter() {
                        button {
                            r#type: "button",
                            class: "gy-chip",
                            disabled: busy(),
                            onclick: move |_| { address.set(mint.to_string()); run("token"); },
                            "{sym}"
                        }
                    }
                }
                if busy() {
                    p { class: "gy-note", role: "status", {t(lang, "gy.loading")} }
                }
                if let Some(e) = error {
                    p { class: "gy-err", role: "alert", "{e}" }
                }
                if empty_wallet {
                    p { class: "gy-err", role: "status", {t(lang, "gy.empty_wallet")} }
                }
                for tok in tokens.iter() {
                    {token_block(lang, tok)}
                }
                if !note.is_empty() {
                    p { class: "gy-note", "{note}" }
                }
            }
            div { class: "gy-card",
                h3 { {t(lang, "gy.report_title")} }
                {
                    let (date, pools) = match &*report.read() {
                        Some(Ok(rep)) => (
                            rep.pointer("/config/end_ts").and_then(Value::as_i64).map(ymd).unwrap_or_default(),
                            rep.get("pools_with_data").and_then(Value::as_u64).unwrap_or(0).to_string(),
                        ),
                        _ => (String::new(), String::new()),
                    };
                    rsx! { p { class: "gy-sub", {t(lang, "gy.report_sub").replace("{date}", &date).replace("{n}", &pools)} } }
                }
                div { class: "gy-run",
                    p { class: "gy-note", style: "margin:0;", {t(lang, "gy.run.steps")} }
                    div { class: "gy-row",
                        button { r#type: "button", class: "gy-chip", disabled: studying(),
                            onclick: move |_| pool_text.set(EXAMPLE_POOLS.to_string()),
                            {t(lang, "gy.run.examples")}
                        }
                    }
                    details { class: "gy-note", style: "margin:0;",
                        summary { {t(lang, "gy.run.default_title")} }
                        p { style: "margin:.3rem 0;", {t(lang, "gy.run.default_note")} }
                        ol { style: "margin:0; padding-left:1.4rem; font-family: ui-monospace, monospace; font-size:.78rem;",
                            for addr in DEFAULT_POOLS.iter() {
                                li { key: "{addr}",
                                    a { href: "https://www.geckoterminal.com/solana/pools/{addr}", target: "_blank", rel: "noopener", "{addr}" }
                                }
                            }
                        }
                    }
                    textarea {
                        rows: "3",
                        placeholder: t(lang, "gy.run.placeholder"),
                        "aria-label": t(lang, "gy.run.placeholder"),
                        value: "{pool_text}",
                        oninput: move |e| pool_text.set(e.value()),
                    }
                    div { class: "gy-row",
                        button { r#type: "button", class: "btn btn-primary", disabled: studying(), onclick: run_study,
                            {t(lang, if studying() { "gy.run.running" } else { "gy.run.button" })}
                        }
                        span { class: "gy-note", style: "margin:0;", {t(lang, "gy.run.hint")} }
                    }
                    if let Some(e) = study_error() {
                        p { class: "gy-err", role: "alert", "{e}" }
                    }
                }
                match &*report.read() {
                    Some(Ok(rep)) => report_block(lang, rep),
                    Some(Err(_)) => rsx! { p { class: "gy-note", {t(lang, "gy.no_report")} } },
                    None => rsx! { p { class: "gy-note", {t(lang, "gy.loading")} } },
                }
            }
        }
    }
}
