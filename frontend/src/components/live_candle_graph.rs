#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
use std::{cell::{Cell, RefCell}, rc::Rc};

#[cfg(target_arch = "wasm32")]
use {
    wasm_bindgen::prelude::*,
    wasm_bindgen::JsCast,
    wasm_bindgen_futures::{spawn_local, JsFuture},
    gloo_timers::future::TimeoutFuture,
    web_sys::{CloseEvent, Event, MessageEvent, WebSocket},
};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

use super::candle_graph::{Candle, CandleGraph};

const MAX_CANDLES: usize = 72;
// Prefer standard TLS port 443 so production proxies/firewalls are less likely to block it.
const BINANCE_WS_BASE: &str = "wss://stream.binance.com:443/ws";
const BINANCE_REST_BASE: &str = "https://api.binance.com/api/v3/klines";
const KRAKEN_WS_BASE: &str = "wss://ws.kraken.com/v2";
const COINBASE_WS_BASE: &str = "wss://ws-feed.exchange.coinbase.com";
const BITSTAMP_WS_BASE: &str = "wss://ws.bitstamp.net";
const STATUS_CONNECTED: &str = "Connected";
const STATUS_CONNECTED_KRAKEN: &str = "Connected (Kraken)";
const STATUS_CONNECTED_COINBASE: &str = "Connected (Coinbase)";
const STATUS_CONNECTED_BITSTAMP: &str = "Connected (Bitstamp)";
const STATUS_SWITCHING: &str = "Switching broker...";

#[derive(Clone, Debug, PartialEq)]
pub enum DataSource {
    Binance { symbol: String, interval: String },
    TradingBot { bot_id: String, ws_url: String },
    Mock,
}

impl Default for DataSource {
    fn default() -> Self {
        DataSource::Mock
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BotSignalSnapshot {
    pub buy_strength: Option<f64>,
    pub sell_strength: Option<f64>,
    pub recommendation: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BotIchimokuSnapshot {
    pub tenkan_sen: Option<f64>,
    pub kijun_sen: Option<f64>,
    pub senkou_span_a: Option<f64>,
    pub senkou_span_b: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BotRealtimeSnapshot {
    pub msg_type: Option<String>,
    pub symbol: Option<String>,
    pub price: Option<f64>,
    pub volume: Option<f64>,
    pub change_24h: Option<f64>,
    pub rsi: Option<f64>,
    pub vwap: Option<f64>,
    pub macd: Option<f64>,
    pub signal: Option<f64>,
    pub ema_short: Option<f64>,
    pub ema_long: Option<f64>,
    pub bollinger_upper: Option<f64>,
    pub bollinger_lower: Option<f64>,
    pub ichimoku: BotIchimokuSnapshot,
    pub signals: BotSignalSnapshot,
    pub trade_type: Option<String>,
    pub trade_quantity: Option<f64>,
    pub trade_price: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
struct BinanceKlineEvent {
    #[serde(rename = "e")]
    event_type: String,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "k")]
    kline: BinanceKline,
}

#[derive(Debug, Clone, Deserialize)]
struct BinanceKline {
    #[serde(rename = "t")]
    open_time: i64,
    #[serde(rename = "o")]
    open: String,
    #[serde(rename = "h")]
    high: String,
    #[serde(rename = "l")]
    low: String,
    #[serde(rename = "c")]
    close: String,
    #[serde(rename = "v")]
    volume: String,
    #[serde(rename = "x")]
    is_closed: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct TradingBotCandleMessage {
    #[serde(rename = "type")]
    msg_type: Option<String>,
    bot_name: Option<String>,
    symbol: Option<String>,
    timestamp: Option<String>,
    data: Option<TradingBotTickData>,
    candle: Option<TradingBotCandle>,
    candles: Option<Vec<TradingBotCandle>>,
}

#[derive(Debug, Clone, Deserialize)]
struct TradingBotCandle {
    time: String,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct TradingBotTickData {
    price: Option<Value>,
    volume: Option<Value>,
    change_24h: Option<Value>,
    change_percent_24h: Option<Value>,
    rsi: Option<Value>,
    vwap: Option<Value>,
    macd: Option<Value>,
    signal: Option<Value>,
    ema_short: Option<Value>,
    ema_long: Option<Value>,
    bollinger_upper: Option<Value>,
    bollinger_lower: Option<Value>,
    ichimoku: Option<Value>,
    signals: Option<Value>,
    trade_type: Option<String>,
    quantity: Option<Value>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct KrakenOhlcMessage {
    channel: Option<String>,
    #[serde(rename = "type")]
    msg_type: Option<String>,
    data: Option<Vec<Value>>,
}

impl From<TradingBotCandle> for Candle {
    fn from(c: TradingBotCandle) -> Self {
        Candle {
            time: c.time,
            open: c.open,
            high: c.high,
            low: c.low,
            close: c.close,
            volume: c.volume,
        }
    }
}

#[cfg(target_arch = "wasm32")]
struct WsHandle {
    socket: WebSocket,
    _on_open: Closure<dyn FnMut()>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_error: Closure<dyn FnMut(Event)>,
    _on_close: Closure<dyn FnMut(CloseEvent)>,
}

#[cfg(target_arch = "wasm32")]
impl Drop for WsHandle {
    fn drop(&mut self) {
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onerror(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}

#[component]
pub fn LiveCandleGraph(
    #[props(default = DataSource::Mock)] source: DataSource,
    #[props(default = 260)] height: u32,
    #[props(default)] on_bot_snapshot: Option<EventHandler<BotRealtimeSnapshot>>,
) -> Element {
    let mut candles = use_signal(Vec::<Candle>::new);
    let mut connection_status = use_signal(|| "Connecting...");
    let mut display_pair = use_signal(|| "BTC/USDT".to_string());
    let mut display_timeframe = use_signal(|| "1m".to_string());
    let _attempted_source = use_signal(|| Option::<String>::None);
    let source_state = use_memo(move || source.clone());

    #[cfg(target_arch = "wasm32")]
    let ws_handle: Signal<Option<Rc<RefCell<Option<WsHandle>>>>> = use_signal(|| None);

    #[cfg(target_arch = "wasm32")]
    {
        let source_state_for_effect = source_state.clone();
        #[cfg(target_arch = "wasm32")]
        let mut ws_handle = ws_handle.clone();
        let mut attempted_source = _attempted_source.clone();

        use_effect(move || {
            let source_clone = source_state_for_effect.read().clone();
            let fallback_stage = Rc::new(Cell::new(0u8));
            let source_key = data_source_key(&source_clone);
            if attempted_source.peek().as_deref() == Some(source_key.as_str()) {
                return;
            }
            attempted_source.set(Some(source_key));

            if let Some(handle_rc) = ws_handle.read().as_ref() {
                if let Some(handle) = handle_rc.borrow_mut().take() {
                    drop(handle);
                }
            }
            
            candles.set(Vec::new());
            
            match &source_clone {
                DataSource::Binance { symbol, interval } => {
                    display_pair.set(format_pair(symbol));
                    display_timeframe.set(interval.clone());
                    connection_status.set("Fetching history...");
                    spawn_local({
                        let mut candles = candles.clone();
                        let mut status = connection_status.clone();
                        async move {
                            TimeoutFuture::new(4000).await;
                            let status_value = *status.read();
                            if candles.read().is_empty()
                                && (status_value == "Fetching history..." || status_value == "Connecting...")
                            {
                                candles.set(mock_live_candles());
                                status.set("Offline preview");
                            }
                        }
                    });
                    spawn_local({
                        let symbol = symbol.clone();
                        let interval = interval.clone();
                        let mut candles = candles.clone();
                        let mut status = connection_status.clone();
                        async move {
                            match fetch_binance_klines(&symbol, &interval).await {
                                Ok(list) => {
                                    candles.set(list);
                                    if *status.read() != "Connected" {
                                        status.set("Connecting...");
                                    }
                                }
                                Err(_) => {
                                    if *status.read() != "Connected" {
                                        candles.set(mock_live_candles());
                                        status.set("Offline preview");
                                    }
                                }
                            }
                        }
                    });
                    let fallback_symbol = binance_to_kraken_symbol(symbol);
                    let fallback_interval = binance_interval_to_kraken(interval);
                    let coinbase_product = binance_to_coinbase_product(symbol);
                    let bitstamp_channel = binance_to_bitstamp_channel(symbol);
                    let interval_secs = binance_interval_to_secs(interval);
                    let fallback = {
                        let fallback_symbol = fallback_symbol.clone();
                        let coinbase_product = coinbase_product.clone();
                        let bitstamp_channel = bitstamp_channel.clone();
                        let fallback_stage = fallback_stage.clone();
                        let mut status = connection_status.clone();
                        let mut candles = candles.clone();
                        let mut ws_handle = ws_handle.clone();
                        let fallback_ref: Rc<RefCell<Option<Rc<RefCell<dyn FnMut()>>>>> =
                            Rc::new(RefCell::new(None));
                        let fallback_running = Rc::new(Cell::new(false));
                        let fallback_ref_for_closure = fallback_ref.clone();
                        let fallback_running_for_closure = fallback_running.clone();
                        let fallback_closure: Rc<RefCell<dyn FnMut()>> =
                            Rc::new(RefCell::new(move || {
                            if fallback_running_for_closure.get() {
                                return;
                            }
                            fallback_running_for_closure.set(true);
                            let stage = fallback_stage.get();
                            fallback_stage.set(stage.saturating_add(1));
                            status.set(STATUS_SWITCHING);
                            let stage_name = match stage {
                                0 => "kraken",
                                1 => "coinbase",
                                2 => "bitstamp",
                                _ => "offline",
                            };
                            log_ws("fallback", &format!("advance stage={} target={}", stage, stage_name));
                            spawn_local(send_frontend_log(
                                "ws_fallback",
                                "warn",
                                "advance",
                                Some(format!("stage={} target={}", stage, stage_name)),
                            ));
                            if let Some(handle_rc) = ws_handle.read().as_ref() {
                                if let Some(handle) = handle_rc.borrow_mut().take() {
                                    drop(handle);
                                }
                            }
                            let fallback_next = fallback_ref_for_closure.borrow().as_ref().cloned();
                            let handle = match stage {
                                0 => create_kraken_ws(
                                    fallback_symbol.clone(),
                                    fallback_interval,
                                    candles.clone(),
                                    status.clone(),
                                    fallback_next.clone(),
                                ),
                                1 => create_coinbase_ws(
                                    coinbase_product.clone(),
                                    interval_secs,
                                    candles.clone(),
                                    status.clone(),
                                    fallback_next.clone(),
                                ),
                                2 => create_bitstamp_ws(
                                    bitstamp_channel.clone(),
                                    interval_secs,
                                    candles.clone(),
                                    status.clone(),
                                    fallback_next.clone(),
                                ),
                                _ => {
                                    log_ws("fallback", "all websocket providers failed; using offline preview");
                                    status.set("Offline preview");
                                    candles.set(mock_live_candles());
                                    None
                                }
                            };
                            if let Some(handle) = handle {
                                ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                                fallback_running_for_closure.set(false);
                            } else if stage >= 2 {
                                status.set("Offline preview");
                                candles.set(mock_live_candles());
                                fallback_running_for_closure.set(false);
                            } else if let Some(next) = fallback_next {
                                // Advance asynchronously to avoid recursive wasm closure invocation.
                                let fallback_running = fallback_running_for_closure.clone();
                                spawn_local(async move {
                                    TimeoutFuture::new(0).await;
                                    fallback_running.set(false);
                                    (*next.borrow_mut())();
                                });
                            } else {
                                fallback_running_for_closure.set(false);
                            }
                            }));
                        *fallback_ref.borrow_mut() = Some(fallback_closure.clone());
                        fallback_closure
                    };
                    if let Some(handle) = create_binance_ws(
                        symbol.clone(),
                        interval.clone(),
                        candles,
                        connection_status,
                        Some(fallback.clone()),
                    ) {
                        ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                    } else {
                        connection_status.set("Error");
                        (*fallback.borrow_mut())();
                    }
                }
                DataSource::TradingBot { bot_id: _, ws_url } => {
                    display_pair.set("Bot Data".to_string());
                    display_timeframe.set("Live".to_string());
                    connection_status.set("Connecting...");
                    spawn_local({
                        let mut candles = candles.clone();
                        let mut status = connection_status.clone();
                        async move {
                            TimeoutFuture::new(4000).await;
                            let status_value = *status.read();
                            if candles.read().is_empty()
                                && (status_value == "Connecting..." || status_value == "Error")
                            {
                                candles.set(mock_live_candles());
                                status.set("Offline preview");
                            }
                        }
                    });
                    if let Some(handle) = create_bot_ws(
                        ws_url.clone(),
                        candles,
                        connection_status,
                        on_bot_snapshot.clone(),
                    ) {
                        ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                    } else {
                        connection_status.set("Error");
                    }
                }
                DataSource::Mock => {
                    candles.set(mock_live_candles());
                    connection_status.set("Offline preview");
                }
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        use_effect(move || {
            candles.set(Vec::new());
            connection_status.set("No data (SSR)");
        });
    }

    let current_candles = candles.read().clone();
    let pair = display_pair.read().clone();
    let timeframe = display_timeframe.read().clone();
    let status = *connection_status.read();
    let is_connected = status.starts_with("Connected");
    let is_connecting = matches!(
        status,
        "Connecting..." | "Fetching history..." | STATUS_SWITCHING
    );

    rsx! {
        div {
            class: "live-candle-wrapper",
            style: "position: relative;",
            div {
                style: "position: absolute; top: 8px; right: 8px; z-index: 10; display: flex; align-items: center; gap: 6px;",
                span {
                    style: format!(
                        "width: 8px; height: 8px; border-radius: 50%; background: {};",
                        if is_connected { "#1dd29b" } else if is_connecting { "#ffc107" } else { "#ff5b6b" }
                    ),
                }
                span {
                    style: "font-size: 0.7rem; color: var(--text-muted);",
                    "{status}"
                }
            }
            CandleGraph {
                pair: pair,
                timeframe: timeframe,
                data: current_candles,
                height: height,
            }
        }
    }
}

fn format_pair(symbol: &str) -> String {
    let symbol = symbol.to_uppercase();
    if symbol.ends_with("USDT") {
        format!("{}/USDT", &symbol[..symbol.len()-4])
    } else if symbol.ends_with("BTC") {
        format!("{}/BTC", &symbol[..symbol.len()-3])
    } else {
        symbol
    }
}

fn data_source_key(source: &DataSource) -> String {
    match source {
        DataSource::Binance { symbol, interval } => format!("binance:{symbol}:{interval}"),
        DataSource::TradingBot { bot_id, ws_url } => format!("bot:{bot_id}:{ws_url}"),
        DataSource::Mock => "mock".to_string(),
    }
}

#[cfg(target_arch = "wasm32")]
fn ws_state_label(ws: &WebSocket) -> &'static str {
    match ws.ready_state() {
        WebSocket::CONNECTING => "CONNECTING",
        WebSocket::OPEN => "OPEN",
        WebSocket::CLOSING => "CLOSING",
        WebSocket::CLOSED => "CLOSED",
        _ => "UNKNOWN",
    }
}

#[cfg(target_arch = "wasm32")]
fn log_ws(source: &str, msg: &str) {
    web_sys::console::log_1(&format!("[ws/{source}] {msg}").into());
}

#[cfg(target_arch = "wasm32")]
fn binance_to_kraken_symbol(symbol: &str) -> String {
    let symbol = symbol.to_uppercase();
    let (base, quote) = if symbol.ends_with("USDT") {
        (symbol.trim_end_matches("USDT").to_string(), "USDT")
    } else if symbol.ends_with("USD") {
        (symbol.trim_end_matches("USD").to_string(), "USD")
    } else if symbol.ends_with("USDC") {
        (symbol.trim_end_matches("USDC").to_string(), "USDC")
    } else if symbol.ends_with("BTC") {
        (symbol.trim_end_matches("BTC").to_string(), "BTC")
    } else if symbol.ends_with("ETH") {
        (symbol.trim_end_matches("ETH").to_string(), "ETH")
    } else {
        (symbol, "USD")
    };
    if base.is_empty() {
        "BTC/USD".to_string()
    } else {
        format!("{}/{}", base, quote)
    }
}

#[cfg(target_arch = "wasm32")]
fn binance_interval_to_kraken(interval: &str) -> i64 {
    match interval {
        "1m" => 1,
        "3m" => 1,
        "5m" => 5,
        "15m" => 15,
        "30m" => 30,
        "1h" => 60,
        "2h" => 60,
        "4h" => 240,
        "6h" => 240,
        "8h" => 240,
        "12h" => 240,
        "1d" => 1440,
        "3d" => 1440,
        "1w" => 10080,
        "1M" => 21600,
        _ => 1,
    }
}

#[cfg(target_arch = "wasm32")]
fn binance_interval_to_secs(interval: &str) -> u64 {
    match interval {
        "1m" => 60,
        "3m" => 180,
        "5m" => 300,
        "15m" => 900,
        "30m" => 1800,
        "1h" => 3600,
        "2h" => 7200,
        "4h" => 14400,
        "6h" => 21600,
        "8h" => 28800,
        "12h" => 43200,
        "1d" => 86400,
        "3d" => 259200,
        "1w" => 604800,
        "1M" => 2592000,
        _ => 60,
    }
}

#[cfg(target_arch = "wasm32")]
fn binance_to_coinbase_product(symbol: &str) -> String {
    let symbol = symbol.to_uppercase();
    if symbol.ends_with("USDT") {
        let base = symbol.trim_end_matches("USDT");
        format!("{base}-USD")
    } else if symbol.ends_with("USD") {
        let base = symbol.trim_end_matches("USD");
        format!("{base}-USD")
    } else if symbol.ends_with("USDC") {
        let base = symbol.trim_end_matches("USDC");
        format!("{base}-USDC")
    } else {
        "BTC-USD".to_string()
    }
}

#[cfg(target_arch = "wasm32")]
fn binance_to_bitstamp_channel(symbol: &str) -> String {
    let symbol = symbol.to_lowercase();
    let pair = if symbol.ends_with("usdt") {
        format!("{}usd", symbol.trim_end_matches("usdt"))
    } else if symbol.ends_with("usd") {
        symbol.clone()
    } else if symbol.ends_with("usdc") {
        format!("{}usd", symbol.trim_end_matches("usdc"))
    } else {
        "btcusd".to_string()
    };
    format!("live_trades_{pair}")
}

#[cfg(target_arch = "wasm32")]
async fn fetch_binance_klines(symbol: &str, interval: &str) -> Result<Vec<Candle>, String> {
    let url = format!(
        "{BINANCE_REST_BASE}?symbol={}&interval={}&limit={}",
        symbol.to_uppercase(),
        interval,
        MAX_CANDLES
    );
    let window = web_sys::window().ok_or("No window")?;
    let resp_value = JsFuture::from(window.fetch_with_str(&url))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: web_sys::Response = resp_value.dyn_into().map_err(|_| "Bad response")?;
    send_frontend_log(
        "binance",
        "info",
        "rest_response",
        Some(format!("status={} url={}", resp.status(), url)),
    )
    .await;
    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let json = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Value = json.into_serde().map_err(|e| format!("{e:?}"))?;
    let mut out = Vec::new();
    if let Some(rows) = value.as_array() {
        for row in rows.iter() {
            if let Some(cols) = row.as_array() {
                if cols.len() >= 6 {
                    let open_time = cols[0].as_i64().unwrap_or(0);
                    let open = cols[1].as_str().unwrap_or("0").parse().unwrap_or(0.0);
                    let high = cols[2].as_str().unwrap_or("0").parse().unwrap_or(0.0);
                    let low = cols[3].as_str().unwrap_or("0").parse().unwrap_or(0.0);
                    let close = cols[4].as_str().unwrap_or("0").parse().unwrap_or(0.0);
                    let volume = cols[5].as_str().unwrap_or("0").parse().unwrap_or(0.0);
                    out.push(Candle {
                        time: format_timestamp(open_time),
                        open,
                        high,
                        low,
                        close,
                        volume,
                    });
                }
            }
        }
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
fn extract_text_from_message(e: &MessageEvent) -> Option<String> {
    if let Some(txt) = e.data().as_string() {
        return Some(txt);
    }
    
    if let Ok(array_buffer) = e.data().dyn_into::<js_sys::ArrayBuffer>() {
        let uint8_array = js_sys::Uint8Array::new(&array_buffer);
        let bytes: Vec<u8> = uint8_array.to_vec();
        if let Ok(txt) = String::from_utf8(bytes) {
            return Some(txt);
        }
    }
    
    if let Ok(blob) = e.data().dyn_into::<web_sys::Blob>() {
        let _ = blob;
    }
    
    None
}

#[cfg(target_arch = "wasm32")]
fn create_binance_ws(
    symbol: String,
    interval: String,
    mut candles: Signal<Vec<Candle>>,
    mut status: Signal<&'static str>,
    fallback: Option<Rc<RefCell<dyn FnMut()>>>,
) -> Option<WsHandle> {
    let stream = format!("{}@kline_{}", symbol.to_lowercase(), interval);
    let url = format!("{}/{}", BINANCE_WS_BASE, stream);
    log_ws(
        "binance",
        &format!("connecting url={} symbol={} interval={}", url, symbol, interval),
    );

    let ws = match WebSocket::new(&url) {
        Ok(ws) => ws,
        Err(_) => {
            status.set("Error");
            log_ws("binance", &format!("websocket constructor failed url={}", url));
            return None;
        }
    };

    let ws_for_open_state = ws.clone();
    let on_open = Closure::wrap(Box::new(move || {
        status.set(STATUS_CONNECTED);
        log_ws(
            "binance",
            &format!("open state={}", ws_state_label(&ws_for_open_state)),
        );
        spawn_local(send_frontend_log("binance", "info", "ws_open", None));
    }) as Box<dyn FnMut()>);
    ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));

    let on_message = Closure::wrap(Box::new(move |e: MessageEvent| {
        if let Some(txt) = extract_text_from_message(&e) {
            if let Ok(event) = serde_json::from_str::<BinanceKlineEvent>(&txt) {
                let k = &event.kline;
                let new_candle = Candle {
                    time: format_timestamp(k.open_time),
                    open: k.open.parse().unwrap_or(0.0),
                    high: k.high.parse().unwrap_or(0.0),
                    low: k.low.parse().unwrap_or(0.0),
                    close: k.close.parse().unwrap_or(0.0),
                    volume: k.volume.parse().unwrap_or(0.0),
                };

                let mut current = candles.read().clone();

                if k.is_closed {
                    current.push(new_candle);
                    if current.len() > MAX_CANDLES {
                        current.remove(0);
                    }
                } else if let Some(last) = current.last_mut() {
                    *last = new_candle;
                } else {
                    current.push(new_candle);
                }

                candles.set(current);
            }
        }
    }) as Box<dyn FnMut(MessageEvent)>);
    ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

    let fallback_on_error = fallback.clone();
    let ws_for_error_state = ws.clone();
    let on_error = Closure::wrap(Box::new(move |_evt: Event| {
        status.set("Error");
        let state = ws_state_label(&ws_for_error_state);
        log_ws("binance", &format!("error state={}", state));
        spawn_local(send_frontend_log(
            "binance",
            "error",
            "ws_error",
            Some(format!("state={}", state)),
        ));
        if let Some(fallback) = fallback_on_error.as_ref() {
            (*fallback.borrow_mut())();
        }
    }) as Box<dyn FnMut(Event)>);
    ws.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    let fallback_on_close = fallback.clone();
    let on_close = Closure::wrap(Box::new(move |evt: CloseEvent| {
        status.set("Disconnected");
        let reason = evt.reason();
        let detail = format!(
            "code={} clean={} reason={}",
            evt.code(),
            evt.was_clean(),
            if reason.is_empty() { "<empty>" } else { reason.as_str() }
        );
        log_ws("binance", &format!("close {}", detail));
        spawn_local(send_frontend_log("binance", "warn", "ws_close", Some(detail)));
        if let Some(fallback) = fallback_on_close.as_ref() {
            (*fallback.borrow_mut())();
        }
    }) as Box<dyn FnMut(CloseEvent)>);
    ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    Some(WsHandle {
        socket: ws,
        _on_open: on_open,
        _on_message: on_message,
        _on_error: on_error,
        _on_close: on_close,
    })
}

#[cfg(target_arch = "wasm32")]
fn create_kraken_ws(
    symbol: String,
    interval: i64,
    mut candles: Signal<Vec<Candle>>,
    mut status: Signal<&'static str>,
    fallback: Option<Rc<RefCell<dyn FnMut()>>>,
) -> Option<WsHandle> {
    log_ws(
        "kraken",
        &format!("connecting url={} symbol={} interval={}", KRAKEN_WS_BASE, symbol, interval),
    );
    let ws = match WebSocket::new(KRAKEN_WS_BASE) {
        Ok(ws) => ws,
        Err(_) => {
            status.set("Error");
            log_ws("kraken", "websocket constructor failed");
            return None;
        }
    };

    let ws_for_open = ws.clone();
    let symbol_for_sub = symbol.clone();
    let on_open = Closure::wrap(Box::new(move || {
        status.set(STATUS_CONNECTED_KRAKEN);
        let payload = serde_json::json!({
            "method": "subscribe",
            "params": {
                "channel": "ohlc",
                "symbol": [symbol_for_sub],
                "interval": interval,
                "snapshot": true
            }
        });
        let _ = ws_for_open.send_with_str(&payload.to_string());
        log_ws("kraken", "open and subscription sent");
        spawn_local(send_frontend_log("kraken", "info", "ws_open", None));
    }) as Box<dyn FnMut()>);
    ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));

    let on_message = Closure::wrap(Box::new(move |e: MessageEvent| {
        if let Some(txt) = extract_text_from_message(&e) {
            if let Ok(msg) = serde_json::from_str::<KrakenOhlcMessage>(&txt) {
                if msg.channel.as_deref() != Some("ohlc") {
                    return;
                }
                let data = match msg.data {
                    Some(data) => data,
                    None => return,
                };
                let mut parsed = Vec::new();
                for entry in data.iter() {
                    if let Some(obj) = entry.as_object() {
                        let time = obj
                            .get("interval_begin")
                            .and_then(|v| v.as_str())
                            .map(format_rfc3339_time)
                            .unwrap_or_else(|| "00:00".to_string());
                        let open = value_to_f64(obj.get("open"));
                        let high = value_to_f64(obj.get("high"));
                        let low = value_to_f64(obj.get("low"));
                        let close = value_to_f64(obj.get("close"));
                        let volume = value_to_f64(obj.get("volume"));
                        parsed.push(Candle {
                            time,
                            open,
                            high,
                            low,
                            close,
                            volume,
                        });
                    }
                }

                if parsed.is_empty() {
                    return;
                }

                if msg.msg_type.as_deref() == Some("snapshot") {
                    let mut trimmed = parsed;
                    if trimmed.len() > MAX_CANDLES {
                        trimmed = trimmed.split_off(trimmed.len() - MAX_CANDLES);
                    }
                    candles.set(trimmed);
                } else {
                    let mut current = candles.read().clone();
                    for new_candle in parsed.into_iter() {
                        if let Some(last) = current.last_mut() {
                            if last.time == new_candle.time {
                                *last = new_candle;
                            } else {
                                current.push(new_candle);
                                if current.len() > MAX_CANDLES {
                                    current.remove(0);
                                }
                            }
                        } else {
                            current.push(new_candle);
                        }
                    }
                    candles.set(current);
                }
            }
        }
    }) as Box<dyn FnMut(MessageEvent)>);
    ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

    let fallback_on_error = fallback.clone();
    let ws_for_error_state = ws.clone();
    let on_error = Closure::wrap(Box::new(move |_evt: Event| {
        status.set("Error");
        let state = ws_state_label(&ws_for_error_state);
        log_ws("kraken", &format!("error state={}", state));
        spawn_local(send_frontend_log(
            "kraken",
            "error",
            "ws_error",
            Some(format!("state={}", state)),
        ));
        if let Some(fallback) = fallback_on_error.as_ref() {
            (*fallback.borrow_mut())();
        }
    }) as Box<dyn FnMut(Event)>);
    ws.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    let fallback_on_close = fallback.clone();
    let on_close = Closure::wrap(Box::new(move |evt: CloseEvent| {
        status.set("Disconnected");
        let reason = evt.reason();
        let detail = format!(
            "code={} clean={} reason={}",
            evt.code(),
            evt.was_clean(),
            if reason.is_empty() { "<empty>" } else { reason.as_str() }
        );
        log_ws("kraken", &format!("close {}", detail));
        spawn_local(send_frontend_log("kraken", "warn", "ws_close", Some(detail)));
        if let Some(fallback) = fallback_on_close.as_ref() {
            (*fallback.borrow_mut())();
        }
    }) as Box<dyn FnMut(CloseEvent)>);
    ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    Some(WsHandle {
        socket: ws,
        _on_open: on_open,
        _on_message: on_message,
        _on_error: on_error,
        _on_close: on_close,
    })
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct CoinbaseTickerMessage {
    #[serde(rename = "type")]
    msg_type: Option<String>,
    price: Option<String>,
    last_size: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct BitstampTradeEnvelope {
    event: Option<String>,
    data: Option<BitstampTradeData>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct BitstampTradeData {
    price: Option<String>,
    amount: Option<String>,
}

#[cfg(target_arch = "wasm32")]
fn upsert_tick_candle(mut candles: Signal<Vec<Candle>>, price: f64, volume: f64, interval_secs: u64) {
    let now_ms = js_sys::Date::now() as i64;
    let bucket = (now_ms / (interval_secs as i64 * 1000)) * (interval_secs as i64 * 1000);
    let bucket_label = format_timestamp(bucket);
    let mut current = candles.read().clone();

    if let Some(last) = current.last_mut() {
        if last.time == bucket_label {
            last.high = last.high.max(price);
            last.low = if last.low == 0.0 { price } else { last.low.min(price) };
            last.close = price;
            last.volume += volume;
        } else {
            current.push(Candle {
                time: bucket_label,
                open: price,
                high: price,
                low: price,
                close: price,
                volume,
            });
        }
    } else {
        current.push(Candle {
            time: bucket_label,
            open: price,
            high: price,
            low: price,
            close: price,
            volume,
        });
    }

    if current.len() > MAX_CANDLES {
        current.remove(0);
    }
    candles.set(current);
}

#[cfg(target_arch = "wasm32")]
fn create_coinbase_ws(
    product_id: String,
    interval_secs: u64,
    mut candles: Signal<Vec<Candle>>,
    mut status: Signal<&'static str>,
    fallback: Option<Rc<RefCell<dyn FnMut()>>>,
) -> Option<WsHandle> {
    log_ws(
        "coinbase",
        &format!("connecting url={} product_id={}", COINBASE_WS_BASE, product_id),
    );
    let ws = match WebSocket::new(COINBASE_WS_BASE) {
        Ok(ws) => ws,
        Err(_) => {
            status.set("Error");
            log_ws("coinbase", "websocket constructor failed");
            return None;
        }
    };

    let ws_for_open = ws.clone();
    let product_for_sub = product_id.clone();
    let on_open = Closure::wrap(Box::new(move || {
        status.set(STATUS_CONNECTED_COINBASE);
        let payload = serde_json::json!({
            "type": "subscribe",
            "channels": [{
                "name": "ticker",
                "product_ids": [product_for_sub]
            }]
        });
        let _ = ws_for_open.send_with_str(&payload.to_string());
        log_ws("coinbase", "open and subscription sent");
        spawn_local(send_frontend_log("coinbase", "info", "ws_open", None));
    }) as Box<dyn FnMut()>);
    ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));

    let on_message = Closure::wrap(Box::new(move |e: MessageEvent| {
        if let Some(txt) = extract_text_from_message(&e) {
            if let Ok(msg) = serde_json::from_str::<CoinbaseTickerMessage>(&txt) {
                if msg.msg_type.as_deref() != Some("ticker") {
                    return;
                }
                let price = msg.price.as_deref().unwrap_or("0").parse().unwrap_or(0.0);
                let volume = msg.last_size.as_deref().unwrap_or("0").parse().unwrap_or(0.0);
                if price > 0.0 {
                    upsert_tick_candle(candles.clone(), price, volume, interval_secs);
                }
            }
        }
    }) as Box<dyn FnMut(MessageEvent)>);
    ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

    let fallback_on_error = fallback.clone();
    let ws_for_error_state = ws.clone();
    let on_error = Closure::wrap(Box::new(move |_evt: Event| {
        status.set("Error");
        let state = ws_state_label(&ws_for_error_state);
        log_ws("coinbase", &format!("error state={}", state));
        spawn_local(send_frontend_log(
            "coinbase",
            "error",
            "ws_error",
            Some(format!("state={}", state)),
        ));
        if let Some(fallback) = fallback_on_error.as_ref() {
            (*fallback.borrow_mut())();
        }
    }) as Box<dyn FnMut(Event)>);
    ws.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    let fallback_on_close = fallback.clone();
    let on_close = Closure::wrap(Box::new(move |evt: CloseEvent| {
        status.set("Disconnected");
        let reason = evt.reason();
        let detail = format!(
            "code={} clean={} reason={}",
            evt.code(),
            evt.was_clean(),
            if reason.is_empty() { "<empty>" } else { reason.as_str() }
        );
        log_ws("coinbase", &format!("close {}", detail));
        spawn_local(send_frontend_log("coinbase", "warn", "ws_close", Some(detail)));
        if let Some(fallback) = fallback_on_close.as_ref() {
            (*fallback.borrow_mut())();
        }
    }) as Box<dyn FnMut(CloseEvent)>);
    ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    Some(WsHandle {
        socket: ws,
        _on_open: on_open,
        _on_message: on_message,
        _on_error: on_error,
        _on_close: on_close,
    })
}

#[cfg(target_arch = "wasm32")]
fn create_bitstamp_ws(
    channel: String,
    interval_secs: u64,
    mut candles: Signal<Vec<Candle>>,
    mut status: Signal<&'static str>,
    fallback: Option<Rc<RefCell<dyn FnMut()>>>,
) -> Option<WsHandle> {
    log_ws(
        "bitstamp",
        &format!("connecting url={} channel={}", BITSTAMP_WS_BASE, channel),
    );
    let ws = match WebSocket::new(BITSTAMP_WS_BASE) {
        Ok(ws) => ws,
        Err(_) => {
            status.set("Error");
            log_ws("bitstamp", "websocket constructor failed");
            return None;
        }
    };

    let ws_for_open = ws.clone();
    let channel_for_sub = channel.clone();
    let on_open = Closure::wrap(Box::new(move || {
        status.set(STATUS_CONNECTED_BITSTAMP);
        let payload = serde_json::json!({
            "event": "bts:subscribe",
            "data": {
                "channel": channel_for_sub
            }
        });
        let _ = ws_for_open.send_with_str(&payload.to_string());
        log_ws("bitstamp", "open and subscription sent");
        spawn_local(send_frontend_log("bitstamp", "info", "ws_open", None));
    }) as Box<dyn FnMut()>);
    ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));

    let on_message = Closure::wrap(Box::new(move |e: MessageEvent| {
        if let Some(txt) = extract_text_from_message(&e) {
            if let Ok(msg) = serde_json::from_str::<BitstampTradeEnvelope>(&txt) {
                if msg.event.as_deref() != Some("trade") {
                    return;
                }
                if let Some(data) = msg.data {
                    let price = data.price.as_deref().unwrap_or("0").parse().unwrap_or(0.0);
                    let volume = data.amount.as_deref().unwrap_or("0").parse().unwrap_or(0.0);
                    if price > 0.0 {
                        upsert_tick_candle(candles.clone(), price, volume, interval_secs);
                    }
                }
            }
        }
    }) as Box<dyn FnMut(MessageEvent)>);
    ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

    let fallback_on_error = fallback.clone();
    let ws_for_error_state = ws.clone();
    let on_error = Closure::wrap(Box::new(move |_evt: Event| {
        status.set("Error");
        let state = ws_state_label(&ws_for_error_state);
        log_ws("bitstamp", &format!("error state={}", state));
        spawn_local(send_frontend_log(
            "bitstamp",
            "error",
            "ws_error",
            Some(format!("state={}", state)),
        ));
        if let Some(fallback) = fallback_on_error.as_ref() {
            (*fallback.borrow_mut())();
        }
    }) as Box<dyn FnMut(Event)>);
    ws.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    let fallback_on_close = fallback.clone();
    let on_close = Closure::wrap(Box::new(move |evt: CloseEvent| {
        status.set("Disconnected");
        let reason = evt.reason();
        let detail = format!(
            "code={} clean={} reason={}",
            evt.code(),
            evt.was_clean(),
            if reason.is_empty() { "<empty>" } else { reason.as_str() }
        );
        log_ws("bitstamp", &format!("close {}", detail));
        spawn_local(send_frontend_log("bitstamp", "warn", "ws_close", Some(detail)));
        if let Some(fallback) = fallback_on_close.as_ref() {
            (*fallback.borrow_mut())();
        }
    }) as Box<dyn FnMut(CloseEvent)>);
    ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    Some(WsHandle {
        socket: ws,
        _on_open: on_open,
        _on_message: on_message,
        _on_error: on_error,
        _on_close: on_close,
    })
}

#[cfg(target_arch = "wasm32")]
fn create_bot_ws(
    ws_url: String,
    mut candles: Signal<Vec<Candle>>,
    mut status: Signal<&'static str>,
    on_bot_snapshot: Option<EventHandler<BotRealtimeSnapshot>>,
) -> Option<WsHandle> {
    log_ws("bot", &format!("connecting url={}", ws_url));
    let ws = match WebSocket::new(&ws_url) {
        Ok(ws) => ws,
        Err(_) => {
            status.set("Error");
            log_ws("bot", "websocket constructor failed");
            return None;
        }
    };

    let on_open = Closure::wrap(Box::new(move || {
        status.set("Connected");
        log_ws("bot", "open");
    }) as Box<dyn FnMut()>);
    ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));

    let on_message = Closure::wrap(Box::new(move |e: MessageEvent| {
        if let Some(txt) = extract_text_from_message(&e) {
            if let Ok(msg) = serde_json::from_str::<TradingBotCandleMessage>(&txt) {
                let snapshot = bot_snapshot_from_message(&msg);
                if let Some(handler) = on_bot_snapshot.as_ref() {
                    handler.call(snapshot.clone());
                }
                if let Some(bot_candles) = msg.candles {
                    let new_candles: Vec<Candle> = bot_candles.into_iter().map(Into::into).collect();
                    candles.set(new_candles);
                } else if let Some(candle) = msg.candle {
                    let mut current = candles.read().clone();
                    current.push(candle.into());
                    if current.len() > MAX_CANDLES {
                        current.remove(0);
                    }
                    candles.set(current);
                } else if matches!(
                    msg.msg_type.as_deref(),
                    Some("market_data") | Some("technical_indicators")
                ) {
                    let price = msg
                        .data
                        .as_ref()
                        .and_then(|data| data.price.as_ref())
                        .and_then(|value| Some(value_to_f64(Some(value))))
                        .unwrap_or_default();
                    let volume = msg
                        .data
                        .as_ref()
                        .and_then(|data| data.volume.as_ref())
                        .and_then(|value| Some(value_to_f64(Some(value))))
                        .unwrap_or_default();
                    if price > 0.0 {
                        upsert_tick_candle(candles.clone(), price, volume, 60);
                    }
                }
            }
        }
    }) as Box<dyn FnMut(MessageEvent)>);
    ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

    let ws_for_error_state = ws.clone();
    let on_error = Closure::wrap(Box::new(move |_evt: Event| {
        status.set("Error");
        log_ws("bot", &format!("error state={}", ws_state_label(&ws_for_error_state)));
    }) as Box<dyn FnMut(Event)>);
    ws.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    let on_close = Closure::wrap(Box::new(move |evt: CloseEvent| {
        status.set("Disconnected");
        let reason = evt.reason();
        log_ws(
            "bot",
            &format!(
                "close code={} clean={} reason={}",
                evt.code(),
                evt.was_clean(),
                if reason.is_empty() { "<empty>" } else { reason.as_str() }
            ),
        );
    }) as Box<dyn FnMut(CloseEvent)>);
    ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    Some(WsHandle {
        socket: ws,
        _on_open: on_open,
        _on_message: on_message,
        _on_error: on_error,
        _on_close: on_close,
    })
}

fn format_timestamp(ms: i64) -> String {
    let secs = ms / 1000;
    let mins = (secs / 60) % 60;
    let hours = (secs / 3600) % 24;
    format!("{:02}:{:02}", hours, mins)
}

#[cfg(target_arch = "wasm32")]
fn format_rfc3339_time(ts: &str) -> String {
    let date = js_sys::Date::new(&JsValue::from_str(ts));
    let hours = date.get_utc_hours();
    let mins = date.get_utc_minutes();
    format!("{:02}:{:02}", hours, mins)
}

#[cfg(target_arch = "wasm32")]
fn value_to_f64(value: Option<&Value>) -> f64 {
    match value {
        Some(v) => {
            if let Some(num) = v.as_f64() {
                num
            } else if let Some(txt) = v.as_str() {
                txt.parse().unwrap_or(0.0)
            } else {
                0.0
            }
        }
        None => 0.0,
    }
}

fn value_to_option_f64(value: Option<&Value>) -> Option<f64> {
    value.and_then(|v| {
        if let Some(num) = v.as_f64() {
            Some(num)
        } else {
            v.as_str().and_then(|txt| txt.parse().ok())
        }
    })
}

fn bot_snapshot_from_message(msg: &TradingBotCandleMessage) -> BotRealtimeSnapshot {
    let ichimoku = msg
        .data
        .as_ref()
        .and_then(|data| data.ichimoku.as_ref())
        .cloned()
        .unwrap_or(Value::Null);
    let signals = msg
        .data
        .as_ref()
        .and_then(|data| data.signals.as_ref())
        .cloned()
        .unwrap_or(Value::Null);

    BotRealtimeSnapshot {
        msg_type: msg.msg_type.clone(),
        symbol: msg.symbol.clone(),
        price: value_to_option_f64(msg.data.as_ref().and_then(|data| data.price.as_ref())),
        volume: value_to_option_f64(msg.data.as_ref().and_then(|data| data.volume.as_ref())),
        change_24h: value_to_option_f64(
            msg.data
                .as_ref()
                .and_then(|data| data.change_percent_24h.as_ref().or(data.change_24h.as_ref())),
        ),
        rsi: value_to_option_f64(msg.data.as_ref().and_then(|data| data.rsi.as_ref())),
        vwap: value_to_option_f64(msg.data.as_ref().and_then(|data| data.vwap.as_ref())),
        macd: value_to_option_f64(msg.data.as_ref().and_then(|data| data.macd.as_ref())),
        signal: value_to_option_f64(msg.data.as_ref().and_then(|data| data.signal.as_ref())),
        ema_short: value_to_option_f64(msg.data.as_ref().and_then(|data| data.ema_short.as_ref())),
        ema_long: value_to_option_f64(msg.data.as_ref().and_then(|data| data.ema_long.as_ref())),
        bollinger_upper: value_to_option_f64(
            msg.data.as_ref().and_then(|data| data.bollinger_upper.as_ref()),
        ),
        bollinger_lower: value_to_option_f64(
            msg.data.as_ref().and_then(|data| data.bollinger_lower.as_ref()),
        ),
        ichimoku: BotIchimokuSnapshot {
            tenkan_sen: value_to_option_f64(ichimoku.get("tenkan_sen")),
            kijun_sen: value_to_option_f64(ichimoku.get("kijun_sen")),
            senkou_span_a: value_to_option_f64(ichimoku.get("senkou_span_a")),
            senkou_span_b: value_to_option_f64(ichimoku.get("senkou_span_b")),
        },
        signals: BotSignalSnapshot {
            buy_strength: value_to_option_f64(signals.get("buy_strength")),
            sell_strength: value_to_option_f64(signals.get("sell_strength")),
            recommendation: signals
                .get("recommendation")
                .and_then(|value| value.as_str())
                .map(|value| value.to_string()),
        },
        trade_type: msg
            .data
            .as_ref()
            .and_then(|data| data.trade_type.clone()),
        trade_quantity: value_to_option_f64(msg.data.as_ref().and_then(|data| data.quantity.as_ref())),
        trade_price: value_to_option_f64(msg.data.as_ref().and_then(|data| data.price.as_ref())),
    }
}

fn mock_live_candles() -> Vec<Candle> {
    vec![
        Candle { time: "00:00".into(), open: 42150.0, high: 42280.0, low: 42050.0, close: 42210.0, volume: 125.5 },
        Candle { time: "00:01".into(), open: 42210.0, high: 42350.0, low: 42180.0, close: 42320.0, volume: 98.2 },
        Candle { time: "00:02".into(), open: 42320.0, high: 42400.0, low: 42250.0, close: 42280.0, volume: 112.8 },
        Candle { time: "00:03".into(), open: 42280.0, high: 42320.0, low: 42150.0, close: 42180.0, volume: 145.3 },
        Candle { time: "00:04".into(), open: 42180.0, high: 42250.0, low: 42100.0, close: 42220.0, volume: 88.7 },
        Candle { time: "00:05".into(), open: 42220.0, high: 42380.0, low: 42200.0, close: 42340.0, volume: 167.2 },
    ]
}

#[cfg(target_arch = "wasm32")]
async fn send_frontend_log(
    source: &str,
    level: &str,
    event: &str,
    detail: Option<String>,
) {
    let message = if let Some(detail) = detail {
        format!("{event} | {detail}")
    } else {
        event.to_string()
    };
    let payload = serde_json::json!({
        "source": source,
        "level": level,
        "message": message,
    });
    if let Err(err) = grpc_text("POST", "/api/log", Some(payload.to_string())).await {
        log_ws(
            source,
            &format!("frontend_log_delivery_failed event={} err={}", event, err),
        );
    }
}
