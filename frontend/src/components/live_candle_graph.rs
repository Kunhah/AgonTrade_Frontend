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
use super::pro_candle_graph::ProCandleGraph;
use crate::i18n::Language;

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

fn live_graph_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "connecting" => "Connecting...",
            "reconnecting" => "Reconnecting...",
            "fetching" => "Fetching history...",
            "offline" => "Offline preview",
            "error" => "Error",
            "bot_data" => "Bot Data",
            "live" => "Live",
            "no_data_ssr" => "No data (SSR)",
            _ => key,
        },
        Language::PtBr => match key {
            "connecting" => "Conectando...",
            "reconnecting" => "Reconectando...",
            "fetching" => "Buscando historico...",
            "offline" => "Previa offline",
            "error" => "Erro",
            "bot_data" => "Dados do Bot",
            "live" => "Ao vivo",
            "no_data_ssr" => "Sem dados (SSR)",
            _ => live_graph_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "connecting" => "Conectando...",
            "reconnecting" => "Reconectando...",
            "fetching" => "Cargando historial...",
            "offline" => "Vista previa offline",
            "error" => "Error",
            "bot_data" => "Datos del Bot",
            "live" => "En vivo",
            "no_data_ssr" => "Sin datos (SSR)",
            _ => live_graph_text(Language::EnUs, key),
        },
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DataSource {
    Binance {
        symbol: String,
        interval: String,
    },
    TradingBot {
        bot_id: String,
        ws_url: String,
        // Optional Binance-compatible symbol (e.g. "BTCUSDT") used to seed the
        // chart with historical klines while the bot websocket establishes.
        symbol: Option<String>,
        // Optional interval ("1m"|"5m"|...) for that historical seed.
        interval: Option<String>,
    },
    Mock,
}

impl Default for DataSource {
    fn default() -> Self {
        DataSource::Mock
    }
}

impl DataSource {
    pub fn trading_bot(bot_id: impl Into<String>, ws_url: impl Into<String>) -> Self {
        DataSource::TradingBot {
            bot_id: bot_id.into(),
            ws_url: ws_url.into(),
            symbol: None,
            interval: None,
        }
    }

    pub fn trading_bot_with_history(
        bot_id: impl Into<String>,
        ws_url: impl Into<String>,
        symbol: impl Into<String>,
        interval: impl Into<String>,
    ) -> Self {
        DataSource::TradingBot {
            bot_id: bot_id.into(),
            ws_url: ws_url.into(),
            symbol: Some(symbol.into()),
            interval: Some(interval.into()),
        }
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
pub struct CandleStats {
    pub count: usize,
    pub lowest: Option<f64>,
    pub highest: Option<f64>,
    pub ma_fast: Option<f64>,
    pub ma_slow: Option<f64>,
    pub last_volume: Option<f64>,
    pub time_start: Option<String>,
    pub time_end: Option<String>,
    pub last_price: Option<f64>,
    pub rsi: Option<f64>,
    pub macd: Option<f64>,
    pub macd_signal: Option<f64>,
    pub ema_short: Option<f64>,
    pub ema_long: Option<f64>,
    pub vwap: Option<f64>,
    pub bollinger_upper: Option<f64>,
    pub bollinger_lower: Option<f64>,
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
    #[props(default = Language::EnUs)] lang: Language,
    #[props(default = DataSource::Mock)] source: DataSource,
    #[props(default = 260)] height: u32,
    #[props(default)] on_bot_snapshot: Option<EventHandler<BotRealtimeSnapshot>>,
    #[props(default)] on_candle_stats: Option<EventHandler<CandleStats>>,
    /// When true, renders the pro-grade chart with crosshair, tooltip, zoom, pan,
    /// and interval selector. Otherwise the simple inline candle graph is shown.
    #[props(default = false)] pro: bool,
    /// Called when the user clicks an interval button (only fires when pro=true).
    #[props(default)] on_interval_change: Option<EventHandler<String>>,
    /// Maximum number of candles to fetch and keep in the rolling buffer.
    /// Binance allows up to 1000. The default 72 is right for the homepage's
    /// tiny inline chart; the dashboard pro chart should request more (e.g. 500).
    #[props(default = MAX_CANDLES)] max_candles: usize,
) -> Element {
    let mut candles = use_signal(Vec::<Candle>::new);
    let mut connection_status = use_signal(|| live_graph_text(lang, "connecting"));
    let mut display_pair = use_signal(|| "BTC/USDT".to_string());
    let mut display_timeframe = use_signal(|| "1m".to_string());
    let _attempted_source = use_signal(|| Option::<String>::None);

    #[cfg(target_arch = "wasm32")]
    let ws_handle: Signal<Option<Rc<RefCell<Option<WsHandle>>>>> = use_signal(|| None);

    #[cfg(target_arch = "wasm32")]
    {
        #[cfg(target_arch = "wasm32")]
        let mut ws_handle = ws_handle.clone();
        let mut attempted_source = _attempted_source.clone();

        // use_reactive! turns the non-reactive `source` prop into a reactive
        // dependency, so the effect actually re-runs when the parent passes a
        // new source (e.g. when the homepage's landing bot loads async and
        // upgrades the source from Mock → Binance/TradingBot).
        use_effect(use_reactive!(|source| {
            let source_clone = source.clone();
            let fallback_stage = Rc::new(Cell::new(0u8));
            let source_key = data_source_key(&source_clone);
            if attempted_source.peek().as_deref() == Some(source_key.as_str()) {
                return;
            }
            attempted_source.set(Some(source_key.clone()));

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
                    connection_status.set(live_graph_text(lang, "fetching"));
                    spawn_local({
                        let mut candles = candles.clone();
                        let mut status = connection_status.clone();
                        async move {
                            TimeoutFuture::new(4000).await;
                            // The 4s wait can outlive this component when bots
                            // are switched or deleted rapidly, which drops these
                            // signals. Reading a dropped signal panics with
                            // Dropped(ValueDroppedError) and aborts the whole WASM
                            // module, so guard every access with try_read/try_write
                            // and bail out if the component is already gone.
                            let Ok(status_value) = status.try_read().map(|s| *s) else {
                                return;
                            };
                            let Ok(is_empty) = candles.try_read().map(|c| c.is_empty()) else {
                                return;
                            };
                            if is_empty
                                && (status_value == live_graph_text(lang, "fetching") || status_value == live_graph_text(lang, "connecting"))
                            {
                                if let Ok(mut c) = candles.try_write() {
                                    *c = mock_live_candles();
                                }
                                if let Ok(mut s) = status.try_write() {
                                    *s = live_graph_text(lang, "offline");
                                }
                            }
                        }
                    });
                    spawn_local({
                        let symbol = symbol.clone();
                        let interval = interval.clone();
                        let mut candles = candles.clone();
                        let mut status = connection_status.clone();
                        async move {
                            match fetch_binance_klines(&symbol, &interval, max_candles).await {
                                Ok(list) => {
                                    candles.set(list);
                                    if *status.read() != "Connected" {
                                        status.set(live_graph_text(lang, "connecting"));
                                    }
                                }
                                Err(_) => {
                                    if *status.read() != "Connected" {
                                        candles.set(mock_live_candles());
                                        status.set(live_graph_text(lang, "offline"));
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
                                    max_candles,
                                ),
                                1 => create_coinbase_ws(
                                    coinbase_product.clone(),
                                    interval_secs,
                                    candles.clone(),
                                    status.clone(),
                                    fallback_next.clone(),
                                    max_candles,
                                ),
                                2 => create_bitstamp_ws(
                                    bitstamp_channel.clone(),
                                    interval_secs,
                                    candles.clone(),
                                    status.clone(),
                                    fallback_next.clone(),
                                    max_candles,
                                ),
                                _ => {
                                    log_ws("fallback", "all websocket providers failed; using offline preview");
                                    status.set(live_graph_text(lang, "offline"));
                                    candles.set(mock_live_candles());
                                    None
                                }
                            };
                            if let Some(handle) = handle {
                                ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                                fallback_running_for_closure.set(false);
                            } else if stage >= 2 {
                                status.set(live_graph_text(lang, "offline"));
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
                        on_bot_snapshot.clone(),
                        max_candles,
                    ) {
                        ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                    } else {
                        connection_status.set(live_graph_text(lang, "error"));
                        (*fallback.borrow_mut())();
                    }
                }
                DataSource::TradingBot {
                    bot_id: _,
                    ws_url,
                    symbol,
                    interval,
                } => {
                    if let Some(sym) = symbol.as_ref() {
                        display_pair.set(format_pair(sym));
                    } else {
                        display_pair.set(live_graph_text(lang, "bot_data").to_string());
                    }
                    if let Some(iv) = interval.as_ref() {
                        display_timeframe.set(iv.clone());
                    } else {
                        display_timeframe.set(live_graph_text(lang, "live").to_string());
                    }
                    connection_status.set(live_graph_text(lang, "connecting"));
                    // Seed history from Binance when a fallback symbol+interval is provided.
                    if let (Some(sym), Some(iv)) = (symbol.clone(), interval.clone()) {
                        spawn_local({
                            let mut candles = candles.clone();
                            async move {
                                if let Ok(list) = fetch_binance_klines(&sym, &iv, max_candles).await {
                                    // Adopt Binance history if it's longer than
                                    // whatever the bot WS may have already
                                    // populated — this is the user's "longer
                                    // history" expectation for the dashboard.
                                    // try_read/try_write guard against the component
                                    // unmounting during the fetch (rapid bot switching
                                    // drops the signal, and .read()/.set() on a dropped
                                    // signal panics and aborts the WASM module).
                                    let Ok(take) = candles.try_read().map(|c| {
                                        !list.is_empty() && (c.is_empty() || list.len() > c.len())
                                    }) else {
                                        return;
                                    };
                                    if take {
                                        if let Ok(mut c) = candles.try_write() {
                                            *c = list;
                                        }
                                    }
                                }
                            }
                        });
                    }
                    spawn_local({
                        let mut candles = candles.clone();
                        let mut status = connection_status.clone();
                        async move {
                            TimeoutFuture::new(4000).await;
                            // The 4s wait can outlive this component when bots
                            // are switched or deleted rapidly, which drops these
                            // signals. Reading a dropped signal panics with
                            // Dropped(ValueDroppedError) and aborts the whole WASM
                            // module, so guard every access with try_read/try_write
                            // and bail out if the component is already gone.
                            let Ok(status_value) = status.try_read().map(|s| *s) else {
                                return;
                            };
                            let Ok(is_empty) = candles.try_read().map(|c| c.is_empty()) else {
                                return;
                            };
                            if is_empty
                                && (status_value == live_graph_text(lang, "connecting") || status_value == live_graph_text(lang, "error"))
                            {
                                if let Ok(mut c) = candles.try_write() {
                                    *c = mock_live_candles();
                                }
                                if let Ok(mut s) = status.try_write() {
                                    *s = live_graph_text(lang, "offline");
                                }
                            }
                        }
                    });
                    // Bot WS with auto-reconnect. `connect` rebuilds the socket
                    // and stores the fresh handle; the reconnect callback we
                    // hand to create_bot_ws re-invokes `connect` after a capped
                    // linear backoff whenever the socket drops abnormally. The
                    // existing candles/indicators stay on screen meanwhile, so a
                    // transient 1006 no longer blanks the chart until reload.
                    {
                        let ws_url = ws_url.clone();
                        let on_bot_snapshot = on_bot_snapshot.clone();
                        let attempts = Rc::new(Cell::new(0u32));
                        let connect_ref: Rc<RefCell<Option<Rc<RefCell<dyn FnMut()>>>>> =
                            Rc::new(RefCell::new(None));
                        let connect_ref_inner = connect_ref.clone();
                        let mut ws_handle = ws_handle.clone();
                        let guard_source_key = source_key.clone();
                        let guard_attempted = attempted_source.clone();
                        let connect: Rc<RefCell<dyn FnMut()>> = Rc::new(RefCell::new(move || {
                            // Bail if the user has since switched bots/sources: a
                            // stale reconnect must not resurrect the old socket
                            // and clobber the current bot's handle.
                            if guard_attempted.peek().as_deref() != Some(guard_source_key.as_str()) {
                                return;
                            }
                            // Build the per-attempt reconnect callback fresh each
                            // time so it never reuses a consumed closure.
                            let reconnect_cb: Rc<RefCell<dyn FnMut()>> = {
                                let attempts = attempts.clone();
                                let connect_ref = connect_ref_inner.clone();
                                let mut status = connection_status.clone();
                                Rc::new(RefCell::new(move || {
                                    let n = attempts.get().saturating_add(1);
                                    attempts.set(n);
                                    if n > 8 {
                                        status.set(live_graph_text(lang, "offline"));
                                        log_ws("bot", "reconnect giving up after 8 attempts");
                                        return;
                                    }
                                    status.set(live_graph_text(lang, "reconnecting"));
                                    let delay = (n * 1000).min(10_000);
                                    log_ws(
                                        "bot",
                                        &format!("reconnect scheduled attempt={} delay_ms={}", n, delay),
                                    );
                                    let connect_ref = connect_ref.clone();
                                    spawn_local(async move {
                                        TimeoutFuture::new(delay).await;
                                        if let Some(connect) = connect_ref.borrow().as_ref() {
                                            let connect = connect.clone();
                                            (connect.borrow_mut())();
                                        }
                                    });
                                }))
                            };
                            if let Some(handle) = create_bot_ws(
                                ws_url.clone(),
                                candles,
                                connection_status,
                                on_bot_snapshot.clone(),
                                max_candles,
                                Some(reconnect_cb),
                                attempts.clone(),
                            ) {
                                ws_handle.set(Some(Rc::new(RefCell::new(Some(handle)))));
                            } else {
                                connection_status.set(live_graph_text(lang, "error"));
                            }
                        }));
                        *connect_ref.borrow_mut() = Some(connect.clone());
                        (connect.borrow_mut())();
                    }
                }
                DataSource::Mock => {
                    candles.set(mock_live_candles());
                    connection_status.set(live_graph_text(lang, "offline"));
                }
            }
        }));
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        use_effect(move || {
            candles.set(Vec::new());
            connection_status.set(live_graph_text(lang, "no_data_ssr"));
        });
    }

    let current_candles = candles.read().clone();
    {
        let handler = on_candle_stats.clone();
        let candles_signal = candles.clone();
        use_effect(move || {
            let current = candles_signal.read().clone();
            let stats = compute_candle_stats(&current);
            if let Some(handler) = handler.as_ref() {
                handler.call(stats);
            }
        });
    }
    let pair = display_pair.read().clone();
    let timeframe = display_timeframe.read().clone();
    let status = *connection_status.read();
    let is_connected = status.starts_with("Connected");
    let is_connecting = status == live_graph_text(lang, "connecting")
        || status == live_graph_text(lang, "fetching")
        || status == STATUS_SWITCHING;

    if pro {
        return rsx! {
            ProCandleGraph {
                lang: lang,
                pair: pair,
                timeframe: timeframe,
                data: current_candles,
                height: height,
                status_label: status.to_string(),
                is_connected: is_connected,
                is_connecting: is_connecting,
                on_interval_change: on_interval_change.clone(),
            }
        };
    }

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
                lang: lang,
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
        DataSource::TradingBot {
            bot_id,
            ws_url,
            symbol,
            interval,
        } => format!(
            "bot:{bot_id}:{ws_url}:{}:{}",
            symbol.as_deref().unwrap_or("-"),
            interval.as_deref().unwrap_or("-"),
        ),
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
        "1s" => 1,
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
async fn fetch_binance_klines(
    symbol: &str,
    interval: &str,
    limit: usize,
) -> Result<Vec<Candle>, String> {
    let url = format!(
        "{BINANCE_REST_BASE}?symbol={}&interval={}&limit={}",
        symbol.to_uppercase(),
        interval,
        limit.clamp(1, 1000)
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
    let interval_secs = binance_interval_to_secs(interval);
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
                        time: format_candle_time(open_time, interval_secs),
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

fn compute_candle_stats(candles: &[Candle]) -> CandleStats {
    if candles.is_empty() {
        return CandleStats::default();
    }
    let highest = candles.iter().map(|c| c.high).fold(f64::MIN, f64::max);
    let lowest = candles.iter().map(|c| c.low).fold(f64::MAX, f64::min);
    let last_volume = candles.last().map(|c| c.volume);
    let last_price = candles.last().map(|c| c.close);
    let time_start = candles.first().map(|c| c.time.clone());
    let time_end = candles.last().map(|c| c.time.clone());
    let ma_fast = moving_average_close(candles, 7);
    let ma_slow = moving_average_close(candles, 21);
    let rsi = compute_rsi(candles, 14);
    let ema_short = compute_ema(candles, 12);
    let ema_long = compute_ema(candles, 26);
    let (macd, macd_signal) = compute_macd(candles);
    let (bollinger_upper, bollinger_lower) = compute_bollinger(candles, 20, 2.0);
    let vwap = compute_vwap(candles);
    CandleStats {
        count: candles.len(),
        lowest: if lowest.is_finite() { Some(lowest) } else { None },
        highest: if highest.is_finite() { Some(highest) } else { None },
        ma_fast,
        ma_slow,
        last_volume,
        time_start,
        time_end,
        last_price,
        rsi,
        macd,
        macd_signal,
        ema_short,
        ema_long,
        vwap,
        bollinger_upper,
        bollinger_lower,
    }
}

fn moving_average_close(candles: &[Candle], period: usize) -> Option<f64> {
    if candles.len() < period || period == 0 {
        return None;
    }
    let slice = &candles[candles.len() - period..];
    let sum: f64 = slice.iter().map(|c| c.close).sum();
    Some(sum / period as f64)
}

fn compute_rsi(candles: &[Candle], period: usize) -> Option<f64> {
    if candles.len() <= period || period == 0 {
        return None;
    }
    let mut gains = 0.0_f64;
    let mut losses = 0.0_f64;
    // Wilder's smoothing seed on the first `period` differences.
    for i in 1..=period {
        let diff = candles[i].close - candles[i - 1].close;
        if diff >= 0.0 {
            gains += diff;
        } else {
            losses += -diff;
        }
    }
    let mut avg_gain = gains / period as f64;
    let mut avg_loss = losses / period as f64;
    for i in (period + 1)..candles.len() {
        let diff = candles[i].close - candles[i - 1].close;
        let gain = if diff >= 0.0 { diff } else { 0.0 };
        let loss = if diff < 0.0 { -diff } else { 0.0 };
        avg_gain = (avg_gain * (period as f64 - 1.0) + gain) / period as f64;
        avg_loss = (avg_loss * (period as f64 - 1.0) + loss) / period as f64;
    }
    if avg_loss == 0.0 {
        return if avg_gain > 0.0 { Some(100.0) } else { Some(50.0) };
    }
    let rs = avg_gain / avg_loss;
    Some(100.0 - 100.0 / (1.0 + rs))
}

fn compute_ema(candles: &[Candle], period: usize) -> Option<f64> {
    if candles.len() < period || period == 0 {
        return None;
    }
    let k = 2.0 / (period as f64 + 1.0);
    // Seed with SMA of the first `period` closes.
    let seed: f64 = candles[..period].iter().map(|c| c.close).sum::<f64>() / period as f64;
    let mut ema = seed;
    for candle in &candles[period..] {
        ema = candle.close * k + ema * (1.0 - k);
    }
    Some(ema)
}

fn compute_ema_series(closes: &[f64], period: usize) -> Vec<f64> {
    if closes.len() < period || period == 0 {
        return Vec::new();
    }
    let k = 2.0 / (period as f64 + 1.0);
    let mut out = Vec::with_capacity(closes.len() - period + 1);
    let seed: f64 = closes[..period].iter().sum::<f64>() / period as f64;
    out.push(seed);
    let mut prev = seed;
    for &price in &closes[period..] {
        let next = price * k + prev * (1.0 - k);
        out.push(next);
        prev = next;
    }
    out
}

fn compute_macd(candles: &[Candle]) -> (Option<f64>, Option<f64>) {
    if candles.len() < 35 {
        return (None, None);
    }
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let ema12 = compute_ema_series(&closes, 12);
    let ema26 = compute_ema_series(&closes, 26);
    if ema12.is_empty() || ema26.is_empty() {
        return (None, None);
    }
    // Align ema12 and ema26 on the latest `ema26.len()` values.
    let offset = ema12.len() - ema26.len();
    let macd_series: Vec<f64> = (0..ema26.len())
        .map(|i| ema12[i + offset] - ema26[i])
        .collect();
    let macd_last = *macd_series.last().unwrap();
    let signal_series = compute_ema_series(&macd_series, 9);
    let signal_last = signal_series.last().copied();
    (Some(macd_last), signal_last)
}

fn compute_bollinger(candles: &[Candle], period: usize, stddev_mult: f64) -> (Option<f64>, Option<f64>) {
    if candles.len() < period || period == 0 {
        return (None, None);
    }
    let slice = &candles[candles.len() - period..];
    let mean: f64 = slice.iter().map(|c| c.close).sum::<f64>() / period as f64;
    let variance: f64 = slice
        .iter()
        .map(|c| {
            let d = c.close - mean;
            d * d
        })
        .sum::<f64>()
        / period as f64;
    let stddev = variance.sqrt();
    (
        Some(mean + stddev_mult * stddev),
        Some(mean - stddev_mult * stddev),
    )
}

fn compute_vwap(candles: &[Candle]) -> Option<f64> {
    let total_volume: f64 = candles.iter().map(|c| c.volume).sum();
    if total_volume <= 0.0 {
        return None;
    }
    let typical_sum: f64 = candles
        .iter()
        .map(|c| ((c.high + c.low + c.close) / 3.0) * c.volume)
        .sum();
    Some(typical_sum / total_volume)
}

#[cfg(target_arch = "wasm32")]
fn create_binance_ws(
    symbol: String,
    interval: String,
    mut candles: Signal<Vec<Candle>>,
    mut status: Signal<&'static str>,
    fallback: Option<Rc<RefCell<dyn FnMut()>>>,
    on_bot_snapshot: Option<EventHandler<BotRealtimeSnapshot>>,
    max_candles: usize,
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

    let on_message_symbol = symbol.clone();
    let interval_secs = binance_interval_to_secs(&interval);
    let on_message = Closure::wrap(Box::new(move |e: MessageEvent| {
        if let Some(txt) = extract_text_from_message(&e) {
            if let Ok(event) = serde_json::from_str::<BinanceKlineEvent>(&txt) {
                let k = &event.kline;
                let price: f64 = k.close.parse().unwrap_or(0.0);
                let volume: f64 = k.volume.parse().unwrap_or(0.0);
                let new_candle = Candle {
                    time: format_candle_time(k.open_time, interval_secs),
                    open: k.open.parse().unwrap_or(0.0),
                    high: k.high.parse().unwrap_or(0.0),
                    low: k.low.parse().unwrap_or(0.0),
                    close: price,
                    volume,
                };

                let mut current = candles.read().clone();

                // Upsert on the candle's open time. Keying on `is_closed`
                // pushed the closing update of a candle as a second copy of
                // it, and a `1s` stream closes a candle on nearly every
                // message, so the chart would have filled with duplicates.
                match current.last_mut() {
                    Some(last) if last.time == new_candle.time => *last = new_candle,
                    _ => {
                        current.push(new_candle);
                        if current.len() > max_candles {
                            current.remove(0);
                        }
                    }
                }

                candles.set(current);

                if let Some(handler) = on_bot_snapshot.as_ref() {
                    let snapshot = BotRealtimeSnapshot {
                        msg_type: Some(event.event_type.clone()),
                        symbol: Some(on_message_symbol.clone()),
                        price: Some(price),
                        volume: Some(volume),
                        ..Default::default()
                    };
                    handler.call(snapshot);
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
    max_candles: usize,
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
                    if trimmed.len() > max_candles {
                        trimmed = trimmed.split_off(trimmed.len() - max_candles);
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
                                if current.len() > max_candles {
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
fn upsert_tick_candle(
    mut candles: Signal<Vec<Candle>>,
    price: f64,
    volume: f64,
    interval_secs: u64,
    max_candles: usize,
) {
    let now_ms = js_sys::Date::now() as i64;
    let bucket = (now_ms / (interval_secs as i64 * 1000)) * (interval_secs as i64 * 1000);
    let bucket_label = format_candle_time(bucket, interval_secs);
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

    if current.len() > max_candles {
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
    max_candles: usize,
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
                    upsert_tick_candle(candles.clone(), price, volume, interval_secs, max_candles);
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
    max_candles: usize,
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
                        upsert_tick_candle(candles.clone(), price, volume, interval_secs, max_candles);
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
    max_candles: usize,
    // Fires on a non-clean close (e.g. code 1006) so the caller can rebuild the
    // socket with backoff. The live feed should survive a transient drop
    // instead of going dark until a page reload.
    on_disconnect: Option<Rc<RefCell<dyn FnMut()>>>,
    // Shared retry counter: reset to 0 once the socket opens so a later drop
    // restarts from the shortest backoff rather than the last (long) delay.
    reconnect_attempts: Rc<Cell<u32>>,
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

    let on_open = {
        let reconnect_attempts = reconnect_attempts.clone();
        Closure::wrap(Box::new(move || {
            reconnect_attempts.set(0);
            status.set("Connected");
            log_ws("bot", "open");
        }) as Box<dyn FnMut()>)
    };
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
                    // Only adopt the bot's bulk array if it's at least as long
                    // as what we already have. Otherwise the (longer) Binance
                    // historical seed we just fetched would be clobbered by a
                    // small handful of candles the bot streams on connect,
                    // making the chart appear zoomed in.
                    let mut adopt = candles.read().is_empty()
                        || new_candles.len() >= candles.read().len();
                    if adopt && new_candles.len() > max_candles {
                        adopt = true;
                    }
                    if adopt {
                        let mut trimmed = new_candles;
                        if trimmed.len() > max_candles {
                            let drop = trimmed.len() - max_candles;
                            trimmed.drain(0..drop);
                        }
                        candles.set(trimmed);
                    }
                } else if let Some(candle) = msg.candle {
                    let mut current = candles.read().clone();
                    current.push(candle.into());
                    if current.len() > max_candles {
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
                        upsert_tick_candle(candles.clone(), price, volume, 60, max_candles);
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
        // A clean 1000 close means the source changed or the component is
        // tearing down (the handle's Drop nulls onclose first, so we only get
        // here for genuine server/network drops). Anything else — notably the
        // 1006 abnormal closure — should trigger a reconnect rather than
        // leaving the chart frozen on the last candle until reload.
        if evt.code() != 1000 {
            if let Some(reconnect) = on_disconnect.as_ref() {
                status.set("Disconnected");
                (reconnect.borrow_mut())();
                return;
            }
        }
        status.set("Disconnected");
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

// Timestamps are stored as "YYYY-MM-DD HH:MM" so the chart can show useful
// labels for any interval (intraday → HH:MM is the differentiator, daily+ →
// the date is). Renderers pick the appropriate substring.
#[cfg(target_arch = "wasm32")]
fn format_timestamp(ms: i64) -> String {
    let date = js_sys::Date::new(&JsValue::from_f64(ms as f64));
    let year = date.get_utc_full_year();
    let month = date.get_utc_month() + 1; // JS months are 0-indexed
    let day = date.get_utc_date();
    let hours = date.get_utc_hours();
    let mins = date.get_utc_minutes();
    format!("{year:04}-{month:02}-{day:02} {hours:02}:{mins:02}")
}

/// Candle label for an interval. Sub-minute candles get seconds appended
/// ("YYYY-MM-DD HH:MM:SS"): at minute resolution every candle inside the same
/// minute would share one label, which both repeats the axis text and makes
/// the time-keyed upserts merge a whole minute into a single candle.
#[cfg(target_arch = "wasm32")]
fn format_candle_time(ms: i64, interval_secs: u64) -> String {
    let base = format_timestamp(ms);
    if interval_secs >= 60 {
        return base;
    }
    let secs = js_sys::Date::new(&JsValue::from_f64(ms as f64)).get_utc_seconds();
    format!("{base}:{secs:02}")
}

#[cfg(not(target_arch = "wasm32"))]
fn format_timestamp(ms: i64) -> String {
    let secs = ms / 1000;
    let mins = (secs / 60) % 60;
    let hours = (secs / 3600) % 24;
    format!("0000-00-00 {:02}:{:02}", hours, mins)
}

#[cfg(target_arch = "wasm32")]
fn format_rfc3339_time(ts: &str) -> String {
    let date = js_sys::Date::new(&JsValue::from_str(ts));
    let year = date.get_utc_full_year();
    let month = date.get_utc_month() + 1;
    let day = date.get_utc_date();
    let hours = date.get_utc_hours();
    let mins = date.get_utc_minutes();
    format!("{year:04}-{month:02}-{day:02} {hours:02}:{mins:02}")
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
