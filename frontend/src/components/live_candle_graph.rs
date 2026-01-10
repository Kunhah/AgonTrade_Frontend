use dioxus::prelude::*;
use serde::Deserialize;

#[cfg(target_arch = "wasm32")]
use std::{cell::RefCell, rc::Rc};

#[cfg(target_arch = "wasm32")]
use {
    wasm_bindgen::prelude::*,
    wasm_bindgen::JsCast,
    web_sys::{MessageEvent, WebSocket},
};

use super::candle_graph::{Candle, CandleGraph};

const MAX_CANDLES: usize = 20;
const BINANCE_WS_BASE: &str = "wss://stream.binance.com:9443/ws";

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

    #[cfg(target_arch = "wasm32")]
    let ws_handle: Signal<Option<Rc<RefCell<Option<WsHandle>>>>> = use_signal(|| None);

    #[cfg(target_arch = "wasm32")]
    {
        let source_clone = source.clone();
        #[cfg(target_arch = "wasm32")]
        let mut ws_handle = ws_handle.clone();
        
        use_effect(move || {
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
                    if let Some(handle) = create_binance_ws(symbol.clone(), interval.clone(), candles, connection_status) {
                        ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                    }
                }
                DataSource::TradingBot { bot_id: _, ws_url } => {
                    display_pair.set("Bot Data".to_string());
                    display_timeframe.set("Live".to_string());
                    if let Some(handle) = create_bot_ws(ws_url.clone(), candles, connection_status) {
                        ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                    }
                }
                DataSource::Mock => {
                    candles.set(mock_live_candles());
                    connection_status.set("Mock Data");
                }
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        use_effect(move || {
            candles.set(mock_live_candles());
            connection_status.set("Mock Data (SSR)");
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

    let ws = WebSocket::new(&url).ok()?;

    let on_open = Closure::wrap(Box::new(move || {
        status.set("Connected");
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

#[cfg(target_arch = "wasm32")]
fn create_bot_ws(
    ws_url: String,
    mut candles: Signal<Vec<Candle>>,
    mut status: Signal<&'static str>,
) -> Option<WsHandle> {
    let ws = WebSocket::new(&ws_url).ok()?;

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
