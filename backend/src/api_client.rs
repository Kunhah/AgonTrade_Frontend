use chrono::{DateTime, Utc};
use reqwest::Client;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use tonic::Request as GrpcRequest;
use uuid::Uuid;

pub mod agontrade_bot {
    tonic::include_proto!("agontrade.bot");
}

pub mod agontrade_frontend {
    tonic::include_proto!("agontrade.frontend");
}

// The bot serves agontrade.bot.BotService — that's the service whose
// Proxy RPC we want here. agontrade.frontend.FrontendService is the
// service the frontend backend itself exposes (for inbound RPCs from
// other services). Calling FrontendServiceClient::proxy on the bot's
// gRPC port returns gRPC code Unimplemented because the bot doesn't
// serve that service descriptor.
use agontrade_bot::bot_service_client::BotServiceClient;
use agontrade_bot::ProxyRequest as FrontendProxyRequest;

// Data structures matching the backend
#[derive(Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginResponse {
    pub success: bool,
    pub user_id: Uuid,
    pub username: String,
    pub tier: i32,
    pub is_admin: bool,
    pub post_login_path: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub token_type: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TradingBot {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub is_active: bool,
    pub is_minimal: bool,
    pub simulation_mode: bool,
    pub profit: Decimal,
    pub total_trades: i32,
    pub winning_trades: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TradingBotSummary {
    pub id: Uuid,
    pub name: String,
    pub symbol: String,
    pub is_active: bool,
    pub simulation_mode: bool,
    pub profit: Decimal,
    pub total_trades: i32,
    pub winning_trades: i32,
    pub win_rate: f64,
    pub created_at: DateTime<Utc>,
    /// Human-readable label of the saved API credential the bot uses (e.g.
    /// "real binance", "test binance"). `None` for legacy bots that pre-date
    /// the vault. `#[serde(default)]` keeps the field optional on the wire.
    #[serde(default)]
    pub credential_label: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateTradingBot {
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub watchlist: Option<Vec<String>>,
    pub only_best_signal: Option<bool>,
    pub is_minimal: Option<bool>,
    pub simulation_mode: Option<bool>,
    pub sensitivity_buy: Option<Decimal>,
    pub sensitivity_sell: Option<Decimal>,
    pub threshold: Option<Decimal>,
    pub quantity: Decimal,
    pub position_sizing_mode: Option<String>,
    pub balance_allocation_pct: Option<Decimal>,
    pub risk_per_trade_pct: Option<Decimal>,
    pub stop_loss_partial: Option<Decimal>,
    pub stop_loss_lower_half_average: Option<Decimal>,
    pub stop_loss_last: Option<Decimal>,
    pub stop_loss_trailing_start: Option<Decimal>,
    pub stop_loss_trailing_end: Option<Decimal>,
    pub take_profit_partial: Option<Decimal>,
    pub take_profit_lower_half_average: Option<Decimal>,
    pub take_profit_last: Option<Decimal>,
    pub take_profit_trailing_start: Option<Decimal>,
    pub take_profit_trailing_end: Option<Decimal>,
    pub ema_short_period: Option<i32>,
    pub ema_long_period: Option<i32>,
    pub bollinger_period: Option<i32>,
    pub signal_period: Option<i32>,
    pub tenkan_period: Option<i32>,
    pub kijun_period: Option<i32>,
    pub senkou_span_b_period: Option<i32>,
    pub chikou_span_period: Option<i32>,
    pub ema_exponent: Option<Decimal>,
    pub bollinger_exponent: Option<Decimal>,
    pub macd_exponent: Option<Decimal>,
    pub rsi_exponent: Option<Decimal>,
    pub vwap_exponent: Option<Decimal>,
    pub ichimoku_exponent: Option<Decimal>,
    pub selling_exponent: Option<Decimal>,
    pub api_key: Option<String>,
    pub secret_key: Option<String>,
    pub passphrase: Option<String>,
    pub credential_id: Option<Uuid>,
    pub strategy_id: Option<Uuid>,
    pub org_id: Option<Uuid>,
    pub leverage: Option<i32>,
    pub margin_type: Option<String>,
    pub position_side: Option<String>,
    pub timeframe: Option<String>,
    pub indicator_config: Option<IndicatorConfig>,
    pub chain: Option<String>,
    /// Catch-all for advanced TOP-LEVEL keys the frontend emits next to the
    /// modeled fields and the Bot service splices into `indicator_config`:
    /// `regime_filter`, `protective_exit`, `market_filter`. Without this flatten
    /// the gateway deserializes into this typed struct and re-serializes for the
    /// Bot service, silently dropping any top-level key it doesn't model — so a
    /// bot CREATED (not just updated) through the gateway would lose its regime
    /// filter / protective exit / volatility-volume filter. The Bot service owns
    /// the typed schema for these; the gateway only needs to pass them through.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MarketData {
    pub symbol: String,
    pub price: Decimal,
    pub volume: Decimal,
    pub timestamp: DateTime<Utc>,
    pub change_24h: Option<Decimal>,
    pub change_percent_24h: Option<Decimal>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TechnicalIndicators {
    pub bot_id: Uuid,
    pub symbol: String,
    pub timestamp: DateTime<Utc>,
    pub price: Decimal,
    pub volume: Decimal,
    pub rsi: Option<Decimal>,
    pub vwap: Option<Decimal>,
    pub macd: Option<Decimal>,
    pub signal: Option<Decimal>,
    pub short_ema: Option<Decimal>,
    pub long_ema: Option<Decimal>,
    pub upper_band: Option<Decimal>,
    pub lower_band: Option<Decimal>,
    pub buy_signals: Decimal,
    pub sell_signals: Decimal,
    pub recommendation: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct IndicatorDescriptor {
    pub name: String,
    pub category: String,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct IndicatorConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sma_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ema_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wma_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hma_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vwma_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub macd_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adx_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parabolic_sar_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ichimoku_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supertrend_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rsi_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stoch_rsi_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfi_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cci_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub momentum_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roc_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bollinger_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atr_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keltner_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub donchian_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obv_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vwap_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_osc_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmf_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub support_resistance_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot_points_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fibonacci_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candles_weight: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bollinger_stddev: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub macd_fast: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub macd_slow: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub macd_signal: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rsi_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rsi_overbought: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rsi_oversold: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stoch_rsi_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stoch_overbought: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stoch_oversold: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfi_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfi_overbought: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfi_oversold: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cci_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cci_overbought: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cci_oversold: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub momentum_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roc_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adx_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adx_trend_threshold: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supertrend_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supertrend_multiplier: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atr_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keltner_multiplier: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub donchian_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_osc_short: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_osc_long: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmf_period: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub support_resistance_lookback: Option<usize>,
    /// Catch-all for advanced keys this gateway struct does not model explicitly
    /// (`bot_type`/`grid_config`/`cash_carry_config`/`funding_fade_config`,
    /// `order_notional_usd`, `target_annualized_vol`, `sizing_equity_cap_usd`,
    /// `trend_filter_ma_bars`, `risk_distribution`, …). Without this flatten the
    /// proxy would silently drop them when it re-serializes a created/updated
    /// bot, so the bot service never sees the user's config. The Bot service owns
    /// the typed schema for these — the gateway only needs to pass them through.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateLimitOrder {
    pub bot_id: Uuid,
    pub symbol: String,
    pub trigger_type: String,
    pub trigger_price: Option<Decimal>,
    pub trigger_percentage: Option<Decimal>,
    pub trigger_market_cap: Option<Decimal>,
    pub side: String,
    pub quantity: Decimal,
    pub max_slippage: Decimal,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateLimitOrder {
    pub is_active: Option<bool>,
    pub trigger_price: Option<Decimal>,
    pub trigger_percentage: Option<Decimal>,
    pub trigger_market_cap: Option<Decimal>,
    pub quantity: Option<Decimal>,
    pub max_slippage: Option<Decimal>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LimitOrderResponse {
    pub success: bool,
    pub message: String,
    pub order_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LimitOrder {
    pub user_id: Uuid,
    pub order_id: Uuid,
    pub bot_id: Uuid,
    pub broker: String,
    pub symbol: String,
    pub order_type: String,
    pub is_active: bool,
    pub trigger_type: String,
    pub trigger_price: Option<Decimal>,
    pub trigger_percentage: Option<Decimal>,
    pub trigger_market_cap: Option<Decimal>,
    pub side: String,
    pub quantity: Decimal,
    pub max_slippage: Decimal,
    pub status: String,
    pub executed_price: Option<Decimal>,
    pub executed_quantity: Option<Decimal>,
    pub created_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DCAStrategy {
    pub strategy_id: Uuid,
    pub bot_id: Uuid,
    pub broker: String,
    pub symbol: String,
    pub is_active: bool,
    pub interval_type: String,
    pub interval_value: i32,
    pub next_execution_at: Option<DateTime<Utc>>,
    pub amount_per_execution: Decimal,
    pub total_budget: Decimal,
    pub remaining_budget: Decimal,
    pub total_executions: i32,
    pub successful_executions: i32,
    pub failed_executions: i32,
    pub total_invested: Decimal,
    pub average_buy_price: Decimal,
    pub created_at: Option<DateTime<Utc>>,
    pub last_execution_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateDCAStrategy {
    pub bot_id: Uuid,
    pub symbol: String,
    pub interval_type: String,
    pub interval_value: i32,
    pub amount_per_execution: Decimal,
    pub total_budget: Decimal,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateDCAStrategy {
    pub is_active: Option<bool>,
    pub interval_type: Option<String>,
    pub interval_value: Option<i32>,
    pub amount_per_execution: Option<Decimal>,
    pub total_budget: Option<Decimal>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DCAStrategyResponse {
    pub success: bool,
    pub message: String,
    pub strategy_id: Option<Uuid>,
    pub next_execution_at: Option<DateTime<Utc>>,
}

pub struct ApiClient {
    client: Client,
    base_url: String,
    grpc_base_url: String,
    internal_admin_secret: Option<String>,
}

impl ApiClient {
    pub fn new(base_url: String) -> Self {
        let grpc_base_url = std::env::var("agontrade_BACKEND_GRPC_URL").unwrap_or_else(|_| {
            // Inside Docker (any compose layout), 127.0.0.1:5001 has no
            // listener — every gRPC call would fail with "transport
            // error" and surface as a 500. Log loudly so the misconfig
            // is obvious in startup output.
            tracing::warn!(
                "agontrade_BACKEND_GRPC_URL not set — defaulting to \
                     http://localhost:5001. In Docker this WILL fail; set it \
                     to http://backend:5001 (legacy) or \
                     http://backend-${{STACK_COLOR}}:5001 (blue/green)."
            );
            "http://localhost:5001".to_string()
        });
        tracing::info!(
            grpc_base_url = %grpc_base_url,
            http_base_url = %base_url,
            "ApiClient initialized"
        );
        let internal_admin_secret = std::env::var("BOT_INTERNAL_ADMIN_SECRET")
            .ok()
            .or_else(|| std::env::var("INTERNAL_SYNC_SECRET").ok())
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        Self {
            client: Client::new(),
            base_url,
            grpc_base_url,
            internal_admin_secret,
        }
    }

    fn auth_headers(&self, token: &str) -> HashMap<String, String> {
        let mut headers = HashMap::new();
        if !token.is_empty() {
            headers.insert("authorization".to_string(), format!("Bearer {}", token));
        }
        headers
    }

    fn internal_admin_headers(&self, token: &str) -> Result<HashMap<String, String>, String> {
        let mut headers = self.auth_headers(token);
        let secret = self
            .internal_admin_secret
            .as_ref()
            .ok_or_else(|| "BOT_INTERNAL_ADMIN_SECRET is not configured".to_string())?;
        headers.insert("x-internal-admin-secret".to_string(), secret.clone());
        Ok(headers)
    }

    async fn grpc_proxy(
        &self,
        method: &str,
        path: &str,
        body: Vec<u8>,
        headers: HashMap<String, String>,
    ) -> Result<(u16, Vec<u8>, String), String> {
        let mut grpc_client = BotServiceClient::connect(self.grpc_base_url.clone())
            .await
            .map_err(|e| e.to_string())?;

        let request = FrontendProxyRequest {
            method: method.to_string(),
            path: path.to_string(),
            body,
            headers: headers.clone(),
        };

        // The bot's JwtAuthInterceptor reads "authorization" and "cookie"
        // from the gRPC METADATA, not from the protobuf body's headers map.
        // Without this, the interceptor rejects every call with
        // Unauthenticated ("authorization token missing") before the
        // handler runs. The handler also re-uses these metadata entries
        // to forward auth onto the bot's internal HTTP request, so this
        // is the single source of truth for caller identity.
        let mut grpc_request = GrpcRequest::new(request);
        let metadata = grpc_request.metadata_mut();
        for key in [
            "authorization",
            "cookie",
            "x-internal-admin-secret",
            "x-api-key",
        ] {
            if let Some(value) = headers.get(key) {
                if let Ok(parsed) = value.parse() {
                    metadata.insert(key, parsed);
                } else {
                    tracing::warn!(
                        header = %key,
                        "grpc_proxy: failed to parse header into gRPC metadata; skipping"
                    );
                }
            }
        }

        let response = grpc_client
            .proxy(grpc_request)
            .await
            .map_err(|e| e.to_string())?
            .into_inner();

        Ok((response.status as u16, response.body, response.content_type))
    }

    async fn grpc_json(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        mut headers: HashMap<String, String>,
    ) -> Result<Value, String> {
        // Tell the bot's axum Json extractor that the body is JSON. Without
        // this header, axum returns 415 Unsupported Media Type and the
        // handler never runs. Only set when a body is actually present and
        // no caller-supplied content-type is already in the map.
        if body.as_ref().map(|b| !b.is_empty()).unwrap_or(false) {
            headers
                .entry("content-type".to_string())
                .or_insert_with(|| "application/json".to_string());
        }
        let (status, bytes, content_type) = self
            .grpc_proxy(method, path, body.unwrap_or_default(), headers)
            .await?;
        // Excerpt the body so we don't drown the log with megabytes if the
        // upstream returns HTML / a giant payload.
        let body_excerpt: String = String::from_utf8_lossy(&bytes).chars().take(512).collect();
        if !(200..300).contains(&status) {
            tracing::warn!(
                method = %method,
                path = %path,
                upstream_status = status,
                content_type = %content_type,
                body_len = bytes.len(),
                body_excerpt = %body_excerpt,
                "grpc_json: upstream returned non-success status"
            );
            return Err(format!(
                "upstream HTTP {} {} {}: {}",
                status, method, path, body_excerpt
            ));
        }
        serde_json::from_slice::<Value>(&bytes).map_err(|e| {
            tracing::warn!(
                method = %method,
                path = %path,
                upstream_status = status,
                body_len = bytes.len(),
                body_excerpt = %body_excerpt,
                error = %e,
                "grpc_json: failed to parse upstream JSON body"
            );
            format!("parse {} {}: {}", method, path, e)
        })
    }

    async fn http_json(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        headers: HashMap<String, String>,
    ) -> Result<Value, String> {
        let method_str = method.to_string();
        let method = reqwest::Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
        let url = format!("{}{}", self.base_url.trim_end_matches('/'), path);
        tracing::info!(
            method = %method_str,
            url = %url,
            base_url = %self.base_url,
            body_len = body.as_ref().map(|b| b.len()).unwrap_or(0),
            "http_json: sending request"
        );
        let mut request = self.client.request(method, &url);
        for (key, value) in headers {
            request = request.header(&key, &value);
        }
        if let Some(payload) = body {
            if !payload.is_empty() {
                request = request
                    .header(reqwest::header::CONTENT_TYPE, "application/json")
                    .body(payload);
            }
        }
        let response = match request.send().await {
            Ok(r) => r,
            Err(e) => {
                tracing::error!(
                    method = %method_str,
                    url = %url,
                    error = %e,
                    is_connect = e.is_connect(),
                    is_timeout = e.is_timeout(),
                    "http_json: send failed"
                );
                return Err(e.to_string());
            }
        };
        let status = response.status();
        let text = response.text().await.map_err(|e| e.to_string())?;
        tracing::info!(
            method = %method_str,
            url = %url,
            status = %status,
            body_len = text.len(),
            "http_json: upstream responded"
        );
        if !status.is_success() {
            let detail = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|value| {
                    value
                        .get("message")
                        .and_then(|msg| msg.as_str())
                        .map(str::to_string)
                        .or_else(|| {
                            value
                                .get("error")
                                .and_then(|msg| msg.as_str())
                                .map(str::to_string)
                        })
                })
                .unwrap_or_else(|| text.clone());
            return Err(format!("HTTP {}: {}", status.as_u16(), detail));
        }
        serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())
    }

    pub async fn post_public_json_value<T: Serialize + ?Sized>(
        &self,
        path: &str,
        body: &T,
    ) -> Result<Value, String> {
        let payload = serde_json::to_vec(body).map_err(|e| e.to_string())?;
        self.grpc_json("POST", path, Some(payload), HashMap::new())
            .await
    }

    pub async fn get_json_with_api_key(&self, api_key: &str, path: &str) -> Result<Value, String> {
        let mut headers = HashMap::new();
        headers.insert("x-api-key".to_string(), api_key.to_string());
        self.grpc_json("GET", path, None, headers).await
    }

    pub async fn post_json_with_api_key(
        &self,
        api_key: &str,
        path: &str,
        payload: &Value,
    ) -> Result<Value, String> {
        let mut headers = HashMap::new();
        headers.insert("x-api-key".to_string(), api_key.to_string());
        self.grpc_json(
            "POST",
            path,
            Some(serde_json::to_vec(payload).map_err(|e| e.to_string())?),
            headers,
        )
        .await
    }

    // Authentication
    pub async fn login(&self, username: &str, password: &str) -> Result<LoginResponse, String> {
        let login_request = LoginRequest {
            username: username.to_string(),
            password: password.to_string(),
        };
        let raw = self
            .grpc_json(
                "POST",
                "/api/auth/login",
                Some(serde_json::to_vec(&login_request).map_err(|e| e.to_string())?),
                HashMap::new(),
            )
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    // Trading Bots
    pub async fn get_bots(&self, token: &str) -> Result<Vec<TradingBotSummary>, String> {
        let raw = self.get_json(token, "/api/bots").await?;
        // The bot service's `/api/bots` already returns `Vec<TradingBotSummary>`.
        // The previous code tried to deserialize as `Vec<TradingBot>`, which
        // failed because `TradingBot` requires `is_minimal` and `updated_at`
        // that the summary endpoint doesn't include — the deserialization
        // error bubbled up as an empty 500 from the proxy. Parse the right
        // shape directly.
        serde_json::from_value::<Vec<TradingBotSummary>>(raw).map_err(|e| {
            tracing::error!(error = %e, "api_client.get_bots: deserialize failed");
            e.to_string()
        })
    }

    pub async fn get_bot(&self, token: &str, bot_id: Uuid) -> Result<TradingBot, String> {
        let raw = self
            .get_json(token, &format!("/api/bots/{}", bot_id))
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn list_indicators(&self) -> Result<Vec<IndicatorDescriptor>, String> {
        let raw = self.get_public_json("/api/bots/indicators").await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn create_bot(
        &self,
        token: &str,
        bot_data: CreateTradingBot,
    ) -> Result<Value, String> {
        let payload = serde_json::to_value(bot_data).map_err(|e| e.to_string())?;
        self.post_json(token, "/api/bots", &payload).await
    }

    pub async fn start_bot(&self, token: &str, bot_id: Uuid) -> Result<Value, String> {
        self.post_json(token, &format!("/api/bots/{}/start", bot_id), &Value::Null)
            .await
    }

    pub async fn stop_bot(&self, token: &str, bot_id: Uuid) -> Result<Value, String> {
        self.post_json(token, &format!("/api/bots/{}/stop", bot_id), &Value::Null)
            .await
    }

    pub async fn get_bot_performance(&self, token: &str, bot_id: Uuid) -> Result<Value, String> {
        self.get_json(token, &format!("/api/bots/{}/performance", bot_id))
            .await
    }

    // Trading data
    pub async fn get_trading_history(&self, token: &str, bot_id: Uuid) -> Result<Value, String> {
        self.get_json(token, &format!("/api/trading/history/{}", bot_id))
            .await
    }

    // Market data
    pub async fn get_market_data(
        &self,
        token: &str,
        symbol: &str,
        broker_type: &str,
        is_testnet: bool,
    ) -> Result<MarketData, String> {
        let raw = self
            .get_json(
                token,
                &format!(
                    "/api/brokers/market-data?symbol={}&broker_type={}&is_testnet={}",
                    symbol, broker_type, is_testnet
                ),
            )
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    // Generic public endpoints returning Value
    pub async fn get_public_json(&self, path: &str) -> Result<Value, String> {
        match self.grpc_json("GET", path, None, HashMap::new()).await {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("GET", path, None, HashMap::new()).await,
        }
    }

    // Generic authed endpoints returning Value
    pub async fn get_json(&self, token: &str, path: &str) -> Result<Value, String> {
        let headers = self.auth_headers(token);
        match self.grpc_json("GET", path, None, headers.clone()).await {
            Ok(value) => Ok(value),
            Err(grpc_err) => {
                tracing::warn!(
                    path = %path,
                    error = %grpc_err,
                    "get_json: gRPC failed, falling back to HTTP"
                );
                match self.http_json("GET", path, None, headers).await {
                    Ok(value) => {
                        tracing::info!(path = %path, "get_json: HTTP fallback succeeded");
                        Ok(value)
                    }
                    Err(http_err) => {
                        tracing::error!(
                            path = %path,
                            grpc_error = %grpc_err,
                            http_error = %http_err,
                            "get_json: both gRPC and HTTP fallback failed"
                        );
                        Err(http_err)
                    }
                }
            }
        }
    }

    /// Raw text GET (e.g. server-rendered HTML artifacts). HTTP only — the
    /// gRPC proxy channel is JSON-shaped and these payloads pass through
    /// verbatim. Returns (status, content_type, body).
    pub async fn get_text(&self, token: &str, path: &str) -> Result<(u16, String, String), String> {
        let url = format!("{}{}", self.base_url.trim_end_matches('/'), path);
        let mut request = self.client.get(&url);
        for (key, value) in self.auth_headers(token) {
            request = request.header(&key, &value);
        }
        let response = request.send().await.map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("text/plain; charset=utf-8")
            .to_string();
        let body = response.text().await.map_err(|e| e.to_string())?;
        Ok((status, content_type, body))
    }

    pub async fn get_admin_json(&self, token: &str, path: &str) -> Result<Value, String> {
        let headers = self.internal_admin_headers(token)?;
        match self.grpc_json("GET", path, None, headers.clone()).await {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("GET", path, None, headers).await,
        }
    }

    pub async fn post_json(
        &self,
        token: &str,
        path: &str,
        payload: &Value,
    ) -> Result<Value, String> {
        let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let headers = self.auth_headers(token);
        match self
            .grpc_json("POST", path, Some(body.clone()), headers.clone())
            .await
        {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("POST", path, Some(body), headers).await,
        }
    }

    pub async fn post_admin_json(
        &self,
        token: &str,
        path: &str,
        payload: &Value,
    ) -> Result<Value, String> {
        let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let headers = self.internal_admin_headers(token)?;
        match self
            .grpc_json("POST", path, Some(body.clone()), headers.clone())
            .await
        {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("POST", path, Some(body), headers).await,
        }
    }

    pub async fn put_json(
        &self,
        token: &str,
        path: &str,
        payload: &Value,
    ) -> Result<Value, String> {
        let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let headers = self.auth_headers(token);
        match self
            .grpc_json("PUT", path, Some(body.clone()), headers.clone())
            .await
        {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("PUT", path, Some(body), headers).await,
        }
    }

    pub async fn patch_json(
        &self,
        token: &str,
        path: &str,
        payload: &Value,
    ) -> Result<Value, String> {
        let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let headers = self.auth_headers(token);
        match self
            .grpc_json("PATCH", path, Some(body.clone()), headers.clone())
            .await
        {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("PATCH", path, Some(body), headers).await,
        }
    }

    pub async fn put_admin_json(
        &self,
        token: &str,
        path: &str,
        payload: &Value,
    ) -> Result<Value, String> {
        let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let headers = self.internal_admin_headers(token)?;
        match self
            .grpc_json("PUT", path, Some(body.clone()), headers.clone())
            .await
        {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("PUT", path, Some(body), headers).await,
        }
    }

    /// Raw CSV upload passthrough (research dataset uploads). HTTP only — the
    /// gRPC bridge is JSON-shaped and a large raw body has no business on it.
    /// Errors use the same "HTTP {code}: {detail}" format as `http_json` so
    /// `passthrough_upstream_error` keeps the bot service's status + message.
    pub async fn post_csv(
        &self,
        token: &str,
        path: &str,
        body: String,
        extra_headers: &[(String, String)],
    ) -> Result<Value, String> {
        let url = format!("{}{}", self.base_url.trim_end_matches('/'), path);
        let mut request = self
            .client
            .post(&url)
            .header(reqwest::header::CONTENT_TYPE, "text/csv");
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {}", token));
        }
        for (key, value) in extra_headers {
            request = request.header(key, value);
        }
        let response = request.body(body).send().await.map_err(|e| e.to_string())?;
        let status = response.status();
        let text = response.text().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            let detail = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|value| {
                    value
                        .get("message")
                        .and_then(|msg| msg.as_str())
                        .map(str::to_string)
                        .or_else(|| {
                            value
                                .get("error")
                                .and_then(|msg| msg.as_str())
                                .map(str::to_string)
                        })
                })
                .unwrap_or_else(|| text.clone());
            return Err(format!("HTTP {}: {}", status.as_u16(), detail));
        }
        serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())
    }

    /// POST raw bytes to one of the bot's internal-only routes, authenticated
    /// with the shared `INTERNAL_SYNC_SECRET` rather than a user token.
    ///
    /// Used by the free online chart reader, where the visitor has no account
    /// and the quota has already been settled here (see `free_tools`). Direct
    /// HTTP rather than the gRPC proxy: the proxy's body is a protobuf field
    /// built for JSON payloads, and an 8 MB image has no business travelling
    /// through it.
    pub async fn post_internal_bytes(
        &self,
        path: &str,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<Value, String> {
        let secret = std::env::var("INTERNAL_SYNC_SECRET")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "INTERNAL_SYNC_SECRET is not configured".to_string())?;
        let url = format!("{}{}", self.base_url.trim_end_matches('/'), path);
        let response = self
            .client
            .post(&url)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .header("x-internal-sync-secret", secret)
            .body(body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = response.status();
        let text = response.text().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("HTTP {}: {}", status.as_u16(), text));
        }
        serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())
    }

    pub async fn delete_json(&self, token: &str, path: &str) -> Result<Value, String> {
        let headers = self.auth_headers(token);
        match self.grpc_json("DELETE", path, None, headers.clone()).await {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("DELETE", path, None, headers).await,
        }
    }

    pub async fn delete_admin_json(&self, token: &str, path: &str) -> Result<Value, String> {
        let headers = self.internal_admin_headers(token)?;
        match self.grpc_json("DELETE", path, None, headers.clone()).await {
            Ok(value) => Ok(value),
            Err(_) => self.http_json("DELETE", path, None, headers).await,
        }
    }

    pub async fn get_raw(&self, token: &str, path: &str) -> Result<reqwest::Response, String> {
        let mut headers = HashMap::new();
        if !token.is_empty() {
            headers.insert("authorization".to_string(), format!("Bearer {}", token));
        }
        let _ = self.grpc_proxy("GET", path, Vec::new(), headers).await?;
        Err("get_raw is deprecated for gRPC transport; use get_raw_proxy".to_string())
    }

    pub async fn get_raw_proxy(
        &self,
        token: &str,
        path: &str,
    ) -> Result<(u16, Vec<u8>, String), String> {
        let mut headers = HashMap::new();
        if !token.is_empty() {
            headers.insert("authorization".to_string(), format!("Bearer {}", token));
        }
        self.grpc_proxy("GET", path, Vec::new(), headers).await
    }

    /// Forward one request verbatim and hand back the upstream
    /// `(status, body, content_type)`, so a passthrough route can relay the
    /// bot's own status codes and error bodies instead of flattening them.
    pub async fn forward_raw(
        &self,
        method: &str,
        token: Option<&str>,
        path: &str,
        body: Vec<u8>,
    ) -> Result<(u16, Vec<u8>, String), String> {
        let mut headers = HashMap::new();
        if let Some(token) = token.filter(|t| !t.is_empty()) {
            headers.insert("authorization".to_string(), format!("Bearer {}", token));
        }
        if !body.is_empty() {
            headers.insert("content-type".to_string(), "application/json".to_string());
        }
        self.grpc_proxy(method, path, body, headers).await
    }

    // Limit orders
    pub async fn create_limit_order(
        &self,
        token: &str,
        payload: CreateLimitOrder,
    ) -> Result<LimitOrderResponse, String> {
        let raw = self
            .post_json(
                token,
                "/api/limit-orders",
                &serde_json::to_value(payload).map_err(|e| e.to_string())?,
            )
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn list_limit_orders(&self, token: &str) -> Result<Vec<LimitOrder>, String> {
        let raw = self.get_json(token, "/api/limit-orders").await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn get_limit_order(&self, token: &str, order_id: Uuid) -> Result<LimitOrder, String> {
        let raw = self
            .get_json(token, &format!("/api/limit-orders/{}", order_id))
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn update_limit_order(
        &self,
        token: &str,
        order_id: Uuid,
        payload: UpdateLimitOrder,
    ) -> Result<LimitOrderResponse, String> {
        let raw = self
            .put_json(
                token,
                &format!("/api/limit-orders/{}", order_id),
                &serde_json::to_value(payload).map_err(|e| e.to_string())?,
            )
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn delete_limit_order(
        &self,
        token: &str,
        order_id: Uuid,
    ) -> Result<LimitOrderResponse, String> {
        let raw = self
            .delete_json(token, &format!("/api/limit-orders/{}", order_id))
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    // DCA strategies
    pub async fn create_dca_strategy(
        &self,
        token: &str,
        payload: CreateDCAStrategy,
    ) -> Result<DCAStrategyResponse, String> {
        let raw = self
            .post_json(
                token,
                "/api/dca",
                &serde_json::to_value(payload).map_err(|e| e.to_string())?,
            )
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn list_dca_strategies(&self, token: &str) -> Result<Vec<DCAStrategy>, String> {
        let raw = self.get_json(token, "/api/dca").await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn get_dca_strategy(
        &self,
        token: &str,
        strategy_id: Uuid,
    ) -> Result<DCAStrategy, String> {
        let raw = self
            .get_json(token, &format!("/api/dca/{}", strategy_id))
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn update_dca_strategy(
        &self,
        token: &str,
        strategy_id: Uuid,
        payload: UpdateDCAStrategy,
    ) -> Result<DCAStrategyResponse, String> {
        let raw = self
            .put_json(
                token,
                &format!("/api/dca/{}", strategy_id),
                &serde_json::to_value(payload).map_err(|e| e.to_string())?,
            )
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }

    pub async fn delete_dca_strategy(
        &self,
        token: &str,
        strategy_id: Uuid,
    ) -> Result<DCAStrategyResponse, String> {
        let raw = self
            .delete_json(token, &format!("/api/dca/{}", strategy_id))
            .await?;
        serde_json::from_value(raw).map_err(|e| e.to_string())
    }
}
