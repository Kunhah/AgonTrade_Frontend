use dioxus::prelude::*;
use serde::Deserialize;

#[cfg(target_arch = "wasm32")]
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
use std::{cell::RefCell, rc::Rc};

#[cfg(target_arch = "wasm32")]
use {
    wasm_bindgen::prelude::*,
    wasm_bindgen::JsCast,
    wasm_bindgen_futures::JsFuture,
    wasm_bindgen_futures::spawn_local,
    gloo_timers::future::TimeoutFuture,
    web_sys::{MessageEvent, Request, RequestCredentials, RequestInit, RequestMode, Response, WebSocket},
};

use super::candle_graph::{Candle, CandleGraph};

const MAX_CANDLES: usize = 20;
const BINANCE_WS_BASE: &str = "wss://stream.binance.com:9443/ws";
const BINANCE_REST_BASE: &str = "https://api.binance.com/api/v3/klines";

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
    _on_error: Closure<dyn FnMut()>,
    _on_close: Closure<dyn FnMut()>,
}

#[cfg(target_arch = "wasm32")]
impl Drop for WsHandle {
    fn drop(&mut self) {
        let _ = self.socket.close();
    }
}

#[component]
pub fn LiveCandleGraph(
    #[props(default = DataSource::Mock)] source: DataSource,
    #[props(default = 260)] height: u32,
) -> Element {
    let mut candles = use_signal(Vec::<Candle>::new);
    let mut connection_status = use_signal(|| "Connecting...");
    let mut display_pair = use_signal(|| "BTC/USDT".to_string());
    let mut display_timeframe = use_signal(|| "1m".to_string());
    let mut attempted_source = use_signal(|| Option::<String>::None);

    #[cfg(target_arch = "wasm32")]
    let ws_handle: Signal<Option<Rc<RefCell<Option<WsHandle>>>>> = use_signal(|| None);

    #[cfg(target_arch = "wasm32")]
    {
        let source_clone = source.clone();
        #[cfg(target_arch = "wasm32")]
        let mut ws_handle = ws_handle.clone();
        
        use_effect(move || {
            let source_key = data_source_key(&source_clone);
            if attempted_source.read().as_deref() == Some(source_key.as_str()) {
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
                    if let Some(handle) = create_binance_ws(symbol.clone(), interval.clone(), candles, connection_status) {
                        ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                    } else {
                        connection_status.set("Error");
                    }
                }
                DataSource::TradingBot { bot_id: _, ws_url } => {
                    display_pair.set("Bot Data".to_string());
                    display_timeframe.set("Live".to_string());
                    connection_status.set("Connecting...");
                    if let Some(handle) = create_bot_ws(ws_url.clone(), candles, connection_status) {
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

    rsx! {
        div {
            class: "live-candle-wrapper",
            style: "position: relative;",
            div {
                style: "position: absolute; top: 8px; right: 8px; z-index: 10; display: flex; align-items: center; gap: 6px;",
                span {
                    style: format!(
                        "width: 8px; height: 8px; border-radius: 50%; background: {};",
                        if status == "Connected" { "#1dd29b" } else if status == "Connecting..." { "#ffc107" } else { "#ff5b6b" }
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
) -> Option<WsHandle> {
    let stream = format!("{}@kline_{}", symbol.to_lowercase(), interval);
    let url = format!("{}/{}", BINANCE_WS_BASE, stream);

    let ws = match WebSocket::new(&url) {
        Ok(ws) => ws,
        Err(_) => {
            status.set("Error");
            return None;
        }
    };

    let on_open = Closure::wrap(Box::new(move || {
        status.set("Connected");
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

    let on_error = Closure::wrap(Box::new(move || {
        status.set("Error");
        spawn_local(send_frontend_log("binance", "error", "ws_error", None));
    }) as Box<dyn FnMut()>);
    ws.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    let on_close = Closure::wrap(Box::new(move || {
        status.set("Disconnected");
        spawn_local(send_frontend_log("binance", "warn", "ws_close", None));
    }) as Box<dyn FnMut()>);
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
) -> Option<WsHandle> {
    let ws = match WebSocket::new(&ws_url) {
        Ok(ws) => ws,
        Err(_) => {
            status.set("Error");
            return None;
        }
    };

    let on_open = Closure::wrap(Box::new(move || {
        status.set("Connected");
    }) as Box<dyn FnMut()>);
    ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));

    let on_message = Closure::wrap(Box::new(move |e: MessageEvent| {
        if let Some(txt) = extract_text_from_message(&e) {
            if let Ok(msg) = serde_json::from_str::<TradingBotCandleMessage>(&txt) {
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
                }
            }
        }
    }) as Box<dyn FnMut(MessageEvent)>);
    ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

    let on_error = Closure::wrap(Box::new(move || {
        status.set("Error");
    }) as Box<dyn FnMut()>);
    ws.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    let on_close = Closure::wrap(Box::new(move || {
        status.set("Disconnected");
    }) as Box<dyn FnMut()>);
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
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    opts.set_credentials(RequestCredentials::SameOrigin);
    opts.set_body(&JsValue::from_str(&payload.to_string()));

    if let Ok(request) = Request::new_with_str_and_init("/api/log", &opts) {
        let _ = request.headers().set("Content-Type", "application/json");
        if let Some(window) = web_sys::window() {
            let _ = JsFuture::from(window.fetch_with_request(&request)).await;
        }
    }
}
