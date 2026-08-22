//! The live market-analytics surface, in the dashboard.
//!
//! Around forty tools — heatmaps, funding and open interest, order flow,
//! liquidation modelling, positioning, cross-venue comparison, briefings.
//!
//! # Why the menu is not hard-coded
//!
//! The backend publishes a catalogue at `/api/market/capabilities`, and this
//! panel builds its menu from it. A tool added server-side appears here without
//! a frontend deploy, and a tool removed there stops being a dead button. The
//! alternative — forty names duplicated in this file — is wrong within a
//! release or two, and wrong in the direction that produces 404s.
//!
//! Results are rendered generically by `utils::market_render`, with three
//! fields lifted into fixed positions above the numbers: **provenance**,
//! **coverage** and **caveat**. A modelled figure never shares a style with a
//! measured one, which is the single rule the whole analytics surface is built
//! around.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::utils::market_render::Rendered;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ToolDto {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub label: String,
    /// API path, used verbatim — this panel never builds one itself.
    #[serde(default)]
    pub path: String,
    /// `observed`, `derived` or `modelled`.
    #[serde(default)]
    pub provenance: String,
}

impl ToolDto {
    /// Whether this tool takes a symbol list or a single symbol.
    ///
    /// Derived from the key rather than declared by the server, so there is one
    /// less field for the two sides to disagree about. The list below is the
    /// board-wide set; everything else is per-symbol.
    pub fn takes_symbol_list(&self) -> bool {
        matches!(
            self.key.as_str(),
            "rsi_heatmap"
                | "ema_heatmap"
                | "funding_heatmap"
                | "funding_zscore"
                | "long_short"
                | "correlation"
                | "altcoin_index"
                | "onchain"
                | "sentiment"
                | "listings"
                | "trending"
                | "daily"
                | "weekly"
                | "alerts"
                | "orderflow_screener"
                | "oi_momentum"
                | "observed"
                | "leaderboard"
        )
    }

    /// Tools with a body of their own, opened as a form rather than a fetch.
    pub fn is_form(&self) -> bool {
        matches!(self.key.as_str(), "position_size" | "tone")
    }

    pub fn wants_side(&self) -> bool {
        matches!(self.key.as_str(), "stop_target" | "cascade")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ToolGroupDto {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub tools: Vec<ToolDto>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct VenueDto {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub derivatives: bool,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct CatalogueDto {
    #[serde(default)]
    pub venues: Vec<VenueDto>,
    #[serde(default)]
    pub intervals: Vec<String>,
    #[serde(default)]
    pub groups: Vec<ToolGroupDto>,
}

impl CatalogueDto {
    pub fn tool_count(&self) -> usize {
        self.groups.iter().map(|group| group.tools.len()).sum()
    }
}

/// Whether a catalogue-supplied path is one this app will call.
///
/// The catalogue arrives over the network. A path taken from it and followed
/// blindly would be a way to aim an authenticated, cookie-carrying request at
/// something other than this API, so it must be relative, rooted at `/api/`,
/// and free of traversal — whether or not the catalogue is genuine.
pub fn is_local_api_path(path: &str) -> bool {
    path.starts_with("/api/")
        && !path.starts_with("//")
        && !path.contains("://")
        && !path.contains("..")
}

/// Minimal percent-encoding for a query value.
fn encode(value: &str) -> String {
    value
        .chars()
        .flat_map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '~' | ',')
            {
                vec![character]
            } else {
                format!("%{:02X}", character as u32 as u8).chars().collect()
            }
        })
        .collect()
}

/// Build a tool's query string, sending only the parameters it can use.
pub fn query_for(tool: &ToolDto, symbols: &str, venue: &str, interval: &str, side: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let symbols = symbols.trim();
    if !symbols.is_empty() {
        if tool.takes_symbol_list() {
            parts.push(format!("symbols={}", encode(symbols)));
        } else {
            let first = symbols.split(',').next().unwrap_or(symbols).trim();
            parts.push(format!("symbol={}", encode(first)));
        }
    }
    if !venue.trim().is_empty() {
        parts.push(format!("venue={}", encode(venue.trim())));
    }
    if !interval.trim().is_empty() {
        parts.push(format!("interval={}", encode(interval.trim())));
    }
    if tool.wants_side() && !side.trim().is_empty() {
        parts.push(format!("side={}", encode(side.trim())));
    }
    if parts.is_empty() { String::new() } else { format!("?{}", parts.join("&")) }
}

// ---------------------------------------------------------------------------
// Panel
// ---------------------------------------------------------------------------

#[component]
pub fn MarketToolsPanel() -> Element {
    let mut catalogue = use_signal(CatalogueDto::default);
    let mut catalogue_status = use_signal(String::new);
    let mut loaded = use_signal(|| false);

    let mut symbols = use_signal(|| "BTCUSDT,ETHUSDT,SOLUSDT".to_string());
    let mut venue = use_signal(|| "binance".to_string());
    let mut interval = use_signal(|| "1h".to_string());
    let mut side = use_signal(|| "long".to_string());

    let mut active = use_signal(|| None::<ToolDto>);
    let mut result = use_signal(|| None::<Value>);
    let mut result_status = use_signal(String::new);
    let mut running = use_signal(|| false);

    // Load the catalogue once. `loaded` is set before the request rather than
    // after it, so a failure leaves an error on screen instead of re-firing the
    // effect for as long as the panel is open.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect(move || {
            if *loaded.read() {
                return;
            }
            loaded.set(true);
            spawn(async move {
                catalogue_status.set("Loading the tool catalogue…".to_string());
                match rest_json::<CatalogueDto>("GET", "/api/market/capabilities", None).await {
                    Ok(response) => {
                        catalogue.set(response);
                        catalogue_status.set(String::new());
                    }
                    Err(error) => catalogue_status.set(error),
                }
            });
        });
    }

    let run = move |tool: ToolDto| {
        if !is_local_api_path(&tool.path) {
            result_status.set("That tool's address is not one this dashboard will call.".to_string());
            return;
        }
        // Form tools are POST endpoints with a body of their own. Fetching one
        // with a GET returns 405 and shows the user an error for doing exactly
        // what the button invited them to do.
        if tool.is_form() {
            active.set(Some(tool));
            result.set(None);
            result_status.set(String::new());
            return;
        }
        let url = format!(
            "{}{}",
            tool.path,
            query_for(
                &tool,
                &symbols.read(),
                &venue.read(),
                &interval.read(),
                &side.read(),
            )
        );
        active.set(Some(tool.clone()));
        result.set(None);
        result_status.set(String::new());
        running.set(true);
        #[cfg(target_arch = "wasm32")]
        spawn(async move {
            match rest_json::<Value>("GET", &url, None).await {
                Ok(value) => result.set(Some(value)),
                Err(error) => result_status.set(error),
            }
            running.set(false);
        });
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = url;
            running.set(false);
        }
    };

    let current = active.read().clone();
    let catalogue_now = catalogue.read().clone();
    // Fall back to the known venue set while the catalogue is in flight.
    // Without this the picker renders with no options at all on first paint,
    // which reads as "no venues" rather than "still loading" — and the request
    // would go out with a venue the user never saw selected.
    let venues = if catalogue_now.venues.is_empty() {
        ["binance", "bybit", "okx", "bitget", "kucoin"]
            .into_iter()
            .map(|key| VenueDto {
                key: key.to_string(),
                derivatives: matches!(key, "binance" | "bybit" | "okx"),
                note: String::new(),
            })
            .collect()
    } else {
        catalogue_now.venues.clone()
    };
    let intervals = if catalogue_now.intervals.is_empty() {
        vec!["5m".to_string(), "15m".to_string(), "1h".to_string(), "4h".to_string(), "1d".to_string()]
    } else {
        catalogue_now.intervals.clone()
    };

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Market tools" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.9rem; line-height: 1.5; max-width: 92ch;",
                "Live derivatives, order flow and on-chain reads across five venues. Every result says which venues answered, and whether its numbers were "
                b { "observed" } " (the venue reported them), " b { "derived" } " (arithmetic on those) or "
                b { "modelled" } " (an assumption the market does not publish was required)."
            }

            // ---- parameters, shared by every tool ----
            div { style: "display:flex; gap:0.6rem; flex-wrap:wrap; align-items:flex-end; margin-bottom:0.9rem;",
                div { style: "display:flex; flex-direction:column; gap:0.15rem; min-width:220px; flex:1 1 220px;",
                    span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "Symbols" }
                    input {
                        class: "dex-trade-input",
                        value: "{symbols}",
                        placeholder: "BTCUSDT,ETHUSDT",
                        oninput: move |event| symbols.set(event.value()),
                    }
                }
                div { style: "display:flex; flex-direction:column; gap:0.15rem;",
                    span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "Venue" }
                    select {
                        class: "dex-trade-input",
                        value: "{venue}",
                        onchange: move |event| venue.set(event.value()),
                        for entry in venues.iter() {
                            option { value: "{entry.key}",
                                "{entry.key}"
                                if !entry.derivatives { " (price only)" }
                            }
                        }
                    }
                }
                div { style: "display:flex; flex-direction:column; gap:0.15rem;",
                    span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "Interval" }
                    select {
                        class: "dex-trade-input",
                        value: "{interval}",
                        onchange: move |event| interval.set(event.value()),
                        for entry in intervals.iter() {
                            option { value: "{entry}", "{entry}" }
                        }
                    }
                }
                div { style: "display:flex; flex-direction:column; gap:0.15rem;",
                    span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "Side" }
                    select {
                        class: "dex-trade-input",
                        value: "{side}",
                        onchange: move |event| side.set(event.value()),
                        option { value: "long", "long" }
                        option { value: "short", "short" }
                    }
                }
            }
            p { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem; margin: -0.5rem 0 0.9rem;",
                "Board-wide tools use the whole symbol list; per-symbol tools use the first entry. Side is only sent to the tools that use it."
            }

            if !catalogue_status.read().is_empty() {
                p { style: "color:#fca5a5; font-size:0.8rem;", "{catalogue_status}" }
            }

            // ---- the catalogue ----
            if catalogue_now.tool_count() > 0 {
                p { style: "color: rgba(148,163,184,0.55); font-size: 0.72rem;",
                    "{catalogue_now.tool_count()} tools, from this deployment's own catalogue."
                }
                for group in catalogue_now.groups.iter() {
                    div { style: "margin-bottom: 0.85rem;",
                        div { style: "color: rgba(226,232,240,0.9); font-weight: 700; font-size: 0.82rem; margin-bottom: 0.35rem;",
                            "{group.label}"
                        }
                        div { style: "display:flex; flex-wrap:wrap; gap:0.4rem;",
                            for tool in group.tools.iter() {
                                ToolButton {
                                    tool: tool.clone(),
                                    selected: current.as_ref().is_some_and(|active| active.key == tool.key),
                                    on_pick: {
                                        let tool = tool.clone();
                                        let mut run = run;
                                        EventHandler::new(move |_| run(tool.clone()))
                                    },
                                }
                            }
                        }
                    }
                }
            }

            // ---- the result ----
            if let Some(tool) = current {
                div { style: "border-top:1px solid rgba(148,163,184,0.18); margin-top:0.6rem; padding-top:0.8rem;",
                    div { style: "display:flex; justify-content:space-between; align-items:center; gap:0.6rem; flex-wrap:wrap;",
                        div { style: "color:#f8fafc; font-weight:800;", "{tool.label}" }
                        span { style: provenance_style(&tool.provenance), "{tool.provenance}" }
                    }
                    if *running.read() {
                        p { style: "color: rgba(148,163,184,0.8); font-size:0.82rem;",
                            "Running — some of these query several exchanges."
                        }
                    }
                    if !result_status.read().is_empty() {
                        p { style: "color:#fca5a5; font-size:0.82rem;", "{result_status}" }
                    }
                    if tool.is_form() {
                        p { style: "color: rgba(148,163,184,0.75); font-size:0.82rem;",
                            "This tool takes inputs of its own rather than a symbol. Open the "
                            b { "Position sizing" }
                            " or "
                            b { "News and tone" }
                            " sub-tab above to use it."
                        }
                    }
                    if let Some(value) = result.read().clone() {
                        ToolResult { provenance: tool.provenance.clone(), value }
                    }
                }
            }
        }
    }
}

#[component]
fn ToolButton(tool: ToolDto, selected: bool, on_pick: EventHandler<()>) -> Element {
    let border = if selected { "rgba(52,211,153,0.85)" } else { "rgba(148,163,184,0.22)" };
    rsx! {
        button {
            r#type: "button",
            style: "display:flex; align-items:center; gap:0.4rem; padding:0.45rem 0.7rem; border-radius:9px; border:1px solid {border}; background: rgba(20,33,50,0.75); color:#e2e8f0; font-size:0.8rem; font-weight:600; cursor:pointer;",
            onclick: move |_| on_pick.call(()),
            span { "{tool.label}" }
            span { style: provenance_style(&tool.provenance), "{short_provenance(&tool.provenance)}" }
        }
    }
}

fn short_provenance(provenance: &str) -> &'static str {
    match provenance {
        "observed" => "obs",
        "modelled" => "model",
        _ => "calc",
    }
}

/// Modelled figures get a distinct, warmer chip. Rendering them in the same
/// style as an observed one is the exact failure this surface is built to
/// avoid.
fn provenance_style(provenance: &str) -> &'static str {
    match provenance {
        "observed" => "font-size:0.64rem; font-weight:800; letter-spacing:0.04em; text-transform:uppercase; padding:0.1rem 0.4rem; border-radius:999px; color:#34d399; background:rgba(5,46,29,0.9); border:1px solid #14532d;",
        "modelled" => "font-size:0.64rem; font-weight:800; letter-spacing:0.04em; text-transform:uppercase; padding:0.1rem 0.4rem; border-radius:999px; color:#fbbf24; background:rgba(42,32,7,0.9); border:1px solid #4d3a0c;",
        _ => "font-size:0.64rem; font-weight:800; letter-spacing:0.04em; text-transform:uppercase; padding:0.1rem 0.4rem; border-radius:999px; color:#94a3b8; background:rgba(20,33,50,0.9); border:1px solid rgba(148,163,184,0.25);",
    }
}

/// One tool's response, rendered generically.
#[component]
pub fn ToolResult(provenance: String, value: Value) -> Element {
    let rendered = Rendered::from_value(&value);
    let modelled = provenance == "modelled" || rendered.has_modelled;

    rsx! {
        // Provenance first, then coverage, then the caveat — above the numbers,
        // because a caveat placed after a conclusion is a caveat nobody reads.
        if modelled {
            div { style: "border-left:3px solid #fbbf24; background:rgba(27,22,8,0.9); padding:0.6rem 0.75rem; border-radius:0 10px 10px 0; margin:0.6rem 0; font-size:0.82rem;",
                b { "Modelled, not measured. " }
                "No venue publishes this. The assumptions are in the notes below, and every one of them is wrong in some detail."
            }
        }
        if let Some(coverage) = rendered.coverage.clone() {
            p { style: "color: rgba(148,163,184,0.75); font-size:0.76rem; margin:0.4rem 0;",
                b { "Coverage: " } "{coverage}"
            }
        }
        if let Some(caveat) = rendered.caveat.clone() {
            div { style: "border-left:3px solid rgba(148,163,184,0.5); background:rgba(20,33,50,0.6); padding:0.6rem 0.75rem; border-radius:0 10px 10px 0; margin:0.5rem 0; font-size:0.8rem; color:rgba(226,232,240,0.85);",
                "{caveat}"
            }
        }

        if rendered.is_empty() {
            p { style: "color: rgba(148,163,184,0.75); font-size:0.82rem;",
                "Nothing came back for this selection. That is usually a real answer — no qualifying events in the window — rather than a failure."
            }
        }

        if !rendered.scalars.is_empty() {
            div { style: "display:grid; grid-template-columns:repeat(auto-fill,minmax(210px,1fr)); gap:0.5rem; margin:0.6rem 0;",
                for (name, reading) in rendered.scalars.iter() {
                    div { style: "background:rgba(20,33,50,0.7); border:1px solid rgba(148,163,184,0.15); border-radius:10px; padding:0.5rem 0.6rem;",
                        div { style: "color:rgba(148,163,184,0.7); font-size:0.68rem; text-transform:uppercase; letter-spacing:0.03em;", "{name}" }
                        div { style: "color:#f8fafc; font-weight:700; font-variant-numeric:tabular-nums;", "{reading}" }
                    }
                }
            }
        }

        for (name, values) in rendered.lists.iter() {
            div { style: "margin:0.5rem 0;",
                div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.8rem;", "{name}" }
                for entry in values.iter() {
                    p { style: "color:rgba(148,163,184,0.85); font-size:0.78rem; margin:0.15rem 0;", "• {entry}" }
                }
            }
        }

        for table in rendered.tables.iter() {
            div { style: "margin:0.7rem 0;",
                div { style: "display:flex; justify-content:space-between; align-items:baseline; gap:0.5rem;",
                    div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.8rem;", "{table.name}" }
                    span { style: "color:rgba(148,163,184,0.6); font-size:0.7rem;", "{table.total_rows} rows" }
                }
                div { style: "overflow-x:auto; max-height:420px; overflow-y:auto; border:1px solid rgba(148,163,184,0.15); border-radius:10px;",
                    table { style: "width:100%; border-collapse:collapse; font-size:0.76rem; font-variant-numeric:tabular-nums;",
                        thead {
                            tr {
                                for column in table.columns.iter() {
                                    th { style: "position:sticky; top:0; background:rgba(14,24,38,0.98); color:rgba(148,163,184,0.85); text-align:right; padding:0.35rem 0.5rem; border-bottom:1px solid rgba(148,163,184,0.2); white-space:nowrap;",
                                        "{column}"
                                    }
                                }
                            }
                        }
                        tbody {
                            for row in table.rows.iter() {
                                tr {
                                    for cell in row.iter() {
                                        td { style: "text-align:right; padding:0.3rem 0.5rem; border-bottom:1px solid rgba(148,163,184,0.08); color:#e2e8f0; white-space:nowrap;",
                                            "{cell}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if table.truncated {
                    p { style: "color:rgba(148,163,184,0.6); font-size:0.7rem; margin:0.25rem 0;",
                        "Showing the first {table.rows.len()} of {table.total_rows}. The rest were dropped for the page, not by the server."
                    }
                }
            }
        }

        for (name, text) in rendered.notes.iter() {
            div { style: "margin:0.5rem 0;",
                div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.8rem;", "{name}" }
                p { style: "color:rgba(148,163,184,0.82); font-size:0.78rem; line-height:1.5; margin:0.2rem 0;", "{text}" }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Position sizing
// ---------------------------------------------------------------------------

/// Sizing from the stop, with the two checks that usually get skipped: whether
/// the stop is even reachable before liquidation, and what the round-trip fees
/// cost as a fraction of the amount at risk.
#[component]
pub fn PositionSizingPanel() -> Element {
    let mut entry = use_signal(String::new);
    let mut stop = use_signal(String::new);
    let mut equity = use_signal(String::new);
    let mut risk = use_signal(|| "1".to_string());
    let mut leverage = use_signal(String::new);
    let mut long = use_signal(|| true);
    let mut result = use_signal(|| None::<Value>);
    let mut status = use_signal(String::new);

    let submit = move |_| {
        let parse = |value: String| value.trim().replace(',', "").parse::<f64>().ok();
        let (Some(entry_price), Some(stop_price), Some(account)) = (
            parse(entry.read().clone()),
            parse(stop.read().clone()),
            parse(equity.read().clone()),
        ) else {
            status.set("Enter the entry, the stop and your account size as numbers.".to_string());
            return;
        };
        let body = json!({
            "entry": entry_price,
            "stop": stop_price,
            "side": if *long.read() { "long" } else { "short" },
            "account_equity": account,
            "risk_fraction": parse(risk.read().clone()).unwrap_or(1.0) / 100.0,
            "leverage": parse(leverage.read().clone()),
        })
        .to_string();
        status.set(String::new());
        result.set(None);
        #[cfg(target_arch = "wasm32")]
        spawn(async move {
            match rest_json::<Value>("POST", "/api/market/tools/position-size", Some(body)).await {
                Ok(value) => result.set(Some(value)),
                Err(error) => status.set(error),
            }
        });
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = body;
        }
    };

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Position sizing" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.9rem; line-height:1.5; max-width:92ch;",
                "Size from the stop, so the loss stays fixed when the stop moves. Your account size is sent to compute one number and is not stored — it goes in the request body rather than the URL, so it never reaches a proxy log or a browser history."
            }
            div { style: "display:flex; gap:0.6rem; flex-wrap:wrap; align-items:flex-end;",
                div { style: "display:flex; flex-direction:column; gap:0.15rem;",
                    span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "Side" }
                    select {
                        class: "dex-trade-input",
                        onchange: move |event| long.set(event.value() == "long"),
                        option { value: "long", "long" }
                        option { value: "short", "short" }
                    }
                }
                SizingField { label: "Entry", value: entry, placeholder: "64250" }
                SizingField { label: "Stop", value: stop, placeholder: "62800" }
                SizingField { label: "Account size", value: equity, placeholder: "10000" }
                SizingField { label: "Risk per trade (%)", value: risk, placeholder: "1" }
                SizingField { label: "Leverage (optional)", value: leverage, placeholder: "10" }
                button { r#type: "button", class: "dex-research-action backtest", onclick: submit,
                    i { class: "fas fa-calculator" }
                    span { "Size it" }
                }
            }
            p { style: "color: rgba(148,163,184,0.55); font-size:0.72rem; margin:0.5rem 0 0;",
                "Supplying leverage checks whether your stop sits beyond the liquidation price. A stop that can never fill is the failure this screen exists to catch."
            }
            if !status.read().is_empty() {
                p { style: "color:#fca5a5; font-size:0.82rem;", "{status}" }
            }
            if let Some(value) = result.read().clone() {
                ToolResult { provenance: "derived".to_string(), value }
            }
        }
    }
}

#[component]
fn SizingField(label: String, value: Signal<String>, placeholder: String) -> Element {
    let mut value = value;
    rsx! {
        div { style: "display:flex; flex-direction:column; gap:0.15rem;",
            span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "{label}" }
            input {
                class: "dex-trade-input",
                style: "max-width: 140px;",
                value: "{value}",
                placeholder: "{placeholder}",
                oninput: move |event| value.set(event.value()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(key: &str) -> ToolDto {
        ToolDto {
            key: key.into(),
            label: key.into(),
            path: format!("/api/market/{key}"),
            provenance: "derived".into(),
        }
    }

    /// The catalogue arrives over the network, and requests from this page
    /// carry the session cookie. A path from it is validated, not trusted.
    #[test]
    fn only_relative_api_paths_are_callable() {
        for path in [
            "https://evil.test/steal",
            "//evil.test/steal",
            "/../etc/passwd",
            "/api/../../x",
            "notapath",
            "",
        ] {
            assert!(!is_local_api_path(path), "`{path}` was not refused");
        }
        assert!(is_local_api_path("/api/market/cvd"));
        assert!(is_local_api_path("/api/chart-reader/education"));
    }

    #[test]
    fn board_wide_tools_get_a_list_and_per_symbol_tools_get_one_symbol() {
        let query = query_for(&tool("rsi_heatmap"), "BTCUSDT,ETHUSDT", "binance", "1h", "long");
        assert!(query.contains("symbols=BTCUSDT%2CETHUSDT") || query.contains("symbols=BTCUSDT,ETHUSDT"), "{query}");

        let single = query_for(&tool("cvd"), "BTCUSDT,ETHUSDT", "binance", "1h", "long");
        assert!(single.contains("symbol=BTCUSDT"), "{single}");
        assert!(!single.contains("ETHUSDT"), "a per-symbol tool was sent a list: {single}");
    }

    #[test]
    fn side_is_only_sent_to_the_tools_that_use_it() {
        assert!(query_for(&tool("stop_target"), "BTCUSDT", "binance", "1h", "short").contains("side=short"));
        assert!(!query_for(&tool("cvd"), "BTCUSDT", "binance", "1h", "short").contains("side="));
    }

    #[test]
    fn every_catalogue_key_is_classified() {
        for key in [
            "rsi_heatmap", "ema_heatmap", "funding_heatmap", "funding_zscore", "long_short",
            "correlation", "altcoin_index", "onchain", "sentiment", "listings", "trending",
            "daily", "weekly", "alerts", "orderflow_screener", "oi_momentum", "observed",
            "leaderboard",
        ] {
            assert!(tool(key).takes_symbol_list(), "`{key}` should take a list");
        }
        for key in [
            "cvd", "depth", "footprint", "volume_profile", "open_interest", "funding",
            "funding_prediction", "funding_venues", "taker_flow", "liquidation_levels", "cascade",
            "whale_radar", "whale_retail", "position_xray", "stop_target", "stop_hunt",
            "exchange_race", "lead_lag", "signals", "sessions", "distribution", "news",
        ] {
            assert!(!tool(key).takes_symbol_list(), "`{key}` should take one symbol");
        }
    }

    /// A form tool is a POST endpoint. Fetching one with a GET returns 405 and
    /// blames the user for pressing a button the page offered them.
    #[test]
    fn form_tools_are_recognised_so_they_are_not_fetched() {
        assert!(tool("position_size").is_form());
        assert!(tool("tone").is_form());
        assert!(!tool("cvd").is_form());
        assert!(!tool("news").is_form());
    }

    #[test]
    fn query_values_are_encoded() {
        let query = query_for(&tool("cvd"), "BTC/USDT", "binance", "1h", "long");
        assert!(query.contains("BTC%2FUSDT"), "{query}");
    }

    #[test]
    fn an_empty_selection_produces_no_query() {
        assert_eq!(query_for(&tool("alerts"), "", "", "", ""), String::new());
    }

    /// A modelled figure must not share a chip style with an observed one.
    #[test]
    fn provenance_styles_are_distinct() {
        let observed = provenance_style("observed");
        let modelled = provenance_style("modelled");
        let derived = provenance_style("derived");
        assert_ne!(observed, modelled);
        assert_ne!(observed, derived);
        assert_ne!(modelled, derived);
    }
}
