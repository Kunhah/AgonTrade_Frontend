use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query,
    },
    http::{HeaderMap, StatusCode},
    response::Response,
};
use futures::{sink::SinkExt, stream::StreamExt};
use serde::Deserialize;
use serde_json::Value;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message as TungsteniteMessage},
};
use tracing::{error, info};
use uuid::Uuid;

use crate::auth::validate_access_token;

#[derive(Debug, Deserialize)]
pub struct WsQuery {
    pub token: Option<String>,
}

fn parse_allowed_origins() -> Vec<String> {
    std::env::var("ALLOWED_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn origin_allowed(headers: &HeaderMap, allowed: &[String]) -> bool {
    if allowed.is_empty() {
        return true;
    }

    match headers.get("origin").and_then(|h| h.to_str().ok()) {
        Some(origin) => allowed.iter().any(|o| o.eq_ignore_ascii_case(origin)),
        None => false,
    }
}

fn extract_auth_token(
    headers: &HeaderMap,
    token_query: Option<String>,
) -> Result<String, StatusCode> {
    if token_query.is_some() {
        return Err(StatusCode::UNAUTHORIZED);
    }

    if let Some(auth_header) = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())
    {
        if let Some(token) = auth_header.strip_prefix("Bearer ") {
            return Ok(token.to_string());
        }
    }

    if let Some(token) = cookie_value(headers, "access_token") {
        return Ok(token);
    }

    Err(StatusCode::UNAUTHORIZED)
}

pub async fn websocket_handler(
    ws: WebSocketUpgrade,
    Path(bot_id): Path<Uuid>,
    Query(params): Query<WsQuery>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let allowed_origins = parse_allowed_origins();
    if !origin_allowed(&headers, &allowed_origins) {
        return Err(StatusCode::FORBIDDEN);
    }

    let token = extract_auth_token(&headers, params.token)?;
    validate_access_token(&token).map_err(|_| StatusCode::UNAUTHORIZED)?;

    Ok(ws.on_upgrade(move |socket| handle_websocket(socket, bot_id, token)))
}

pub async fn public_copy_source_websocket_handler(
    ws: WebSocketUpgrade,
    Path(bot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let allowed_origins = parse_allowed_origins();
    if !origin_allowed(&headers, &allowed_origins) {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(ws.on_upgrade(move |socket| handle_public_copy_source_websocket(socket, bot_id)))
}

async fn handle_websocket(socket: WebSocket, bot_id: Uuid, token: String) {
    info!("WebSocket connection established for bot {}", bot_id);

    // Get backend WebSocket URL from environment or default
    let backend_ws_url = std::env::var("EPOCHALQUANT_BACKEND_WS_URL")
        .unwrap_or_else(|_| "ws://localhost:5000".to_string());

    let backend_url = format!("{}/ws/{}?external=true", backend_ws_url, bot_id);

    match connect_to_backend(backend_url, socket, Some(token)).await {
        Ok(_) => info!("WebSocket proxy session completed for bot {}", bot_id),
        Err(e) => error!("WebSocket proxy error for bot {}: {}", bot_id, e),
    }
}

async fn handle_public_copy_source_websocket(socket: WebSocket, bot_id: Uuid) {
    info!(
        "Public copy-source WebSocket connection established for bot {}",
        bot_id
    );

    let backend_ws_url = std::env::var("EPOCHALQUANT_BACKEND_WS_URL")
        .unwrap_or_else(|_| "ws://localhost:5000".to_string());

    let backend_url = format!("{}/ws/public-copy/{}", backend_ws_url, bot_id);

    match connect_to_backend(backend_url, socket, None).await {
        Ok(_) => info!(
            "Public copy-source WebSocket proxy session completed for bot {}",
            bot_id
        ),
        Err(e) => error!(
            "Public copy-source WebSocket proxy error for bot {}: {}",
            bot_id, e
        ),
    }
}

async fn connect_to_backend(
    backend_url: String,
    frontend_socket: WebSocket,
    token: Option<String>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Preserve the authenticated user context so the bot backend can enforce ownership.
    let mut request = backend_url.into_client_request()?;
    if let Some(token) = token {
        request
            .headers_mut()
            .insert("Authorization", format!("Bearer {}", token).parse()?);
    }
    let (backend_ws, _) = connect_async(request).await?;

    // Split both sockets for bidirectional communication
    let (mut frontend_sender, mut frontend_receiver) = frontend_socket.split();
    let (mut backend_sender, mut backend_receiver) = backend_ws.split();

    // Create tasks for forwarding messages in both directions
    let frontend_to_backend = tokio::spawn(async move {
        while let Some(Ok(msg)) = frontend_receiver.next().await {
            match msg {
                Message::Text(text) => {
                    if let Err(e) = backend_sender
                        .send(TungsteniteMessage::Text(text.to_string().into()))
                        .await
                    {
                        error!("Error forwarding message to backend: {}", e);
                        break;
                    }
                }
                Message::Binary(data) => {
                    if let Err(e) = backend_sender.send(TungsteniteMessage::Binary(data)).await {
                        error!("Error forwarding binary message to backend: {}", e);
                        break;
                    }
                }
                Message::Close(_) => {
                    info!("Frontend WebSocket closed");
                    let _ = backend_sender.send(TungsteniteMessage::Close(None)).await;
                    break;
                }
                Message::Ping(data) => {
                    if let Err(e) = backend_sender.send(TungsteniteMessage::Ping(data)).await {
                        error!("Error forwarding ping to backend: {}", e);
                        break;
                    }
                }
                Message::Pong(data) => {
                    if let Err(e) = backend_sender.send(TungsteniteMessage::Pong(data)).await {
                        error!("Error forwarding pong to backend: {}", e);
                        break;
                    }
                }
            }
        }
    });

    let backend_to_frontend = tokio::spawn(async move {
        while let Some(Ok(msg)) = backend_receiver.next().await {
            match msg {
                TungsteniteMessage::Text(text) => {
                    // Process and potentially modify the message here
                    let processed_text = process_backend_message(&text);
                    if let Err(e) = frontend_sender
                        .send(Message::Text(processed_text.into()))
                        .await
                    {
                        error!("Error forwarding message to frontend: {}", e);
                        break;
                    }
                }
                TungsteniteMessage::Binary(data) => {
                    if let Err(e) = frontend_sender.send(Message::Binary(data.into())).await {
                        error!("Error forwarding binary message to frontend: {}", e);
                        break;
                    }
                }
                TungsteniteMessage::Close(_) => {
                    info!("Backend WebSocket closed");
                    let _ = frontend_sender.send(Message::Close(None)).await;
                    break;
                }
                TungsteniteMessage::Ping(data) => {
                    if let Err(e) = frontend_sender.send(Message::Ping(data.into())).await {
                        error!("Error forwarding ping to frontend: {}", e);
                        break;
                    }
                }
                TungsteniteMessage::Pong(data) => {
                    if let Err(e) = frontend_sender.send(Message::Pong(data.into())).await {
                        error!("Error forwarding pong to frontend: {}", e);
                        break;
                    }
                }
                TungsteniteMessage::Frame(_) => {
                    // Handle raw frames if needed, typically this is handled internally
                    continue;
                }
            }
        }
    });

    // Wait for either task to complete
    tokio::select! {
        _ = frontend_to_backend => {
            info!("Frontend to backend forwarding completed");
        }
        _ = backend_to_frontend => {
            info!("Backend to frontend forwarding completed");
        }
    }

    Ok(())
}

// Process messages from backend before sending to frontend
fn process_backend_message(message: &str) -> String {
    // Parse the message and potentially add additional fields or processing
    match serde_json::from_str::<Value>(message) {
        Ok(mut data) => {
            // Add timestamp if not present
            if data.get("timestamp").is_none() {
                data["timestamp"] = Value::String(chrono::Utc::now().to_rfc3339());
            }

            // Add any frontend-specific processing here
            match data.get("type").and_then(|t| t.as_str()) {
                Some("technical_indicators") => {
                    // Add calculated fields for frontend display
                    if let Some(indicators) = data.get_mut("data") {
                        // Calculate trend based on EMA values
                        if let (Some(short_ema), Some(long_ema)) = (
                            indicators.get("ema_short").and_then(|v| v.as_f64()),
                            indicators.get("ema_long").and_then(|v| v.as_f64()),
                        ) {
                            let trend = if short_ema > long_ema {
                                "bullish"
                            } else {
                                "bearish"
                            };
                            indicators["trend"] = Value::String(trend.to_string());
                        }

                        // Calculate RSI signal
                        if let Some(rsi) = indicators.get("rsi").and_then(|v| v.as_f64()) {
                            let signal = if rsi > 70.0 {
                                "overbought"
                            } else if rsi < 30.0 {
                                "oversold"
                            } else {
                                "neutral"
                            };
                            indicators["rsi_signal"] = Value::String(signal.to_string());
                        }
                    }
                }
                Some("trade_execution") => {
                    // Add profit/loss calculation or other trade-specific processing
                    if let Some(trade_data) = data.get_mut("data") {
                        // Add formatted values for display
                        if let Some(profit_loss) =
                            trade_data.get("profit_loss").and_then(|v| v.as_f64())
                        {
                            trade_data["profit_loss_formatted"] =
                                Value::String(format!("${:.2}", profit_loss));
                        }
                    }
                }
                _ => {}
            }

            serde_json::to_string(&data).unwrap_or_else(|_| message.to_string())
        }
        Err(_) => {
            // If it's not valid JSON, return as-is
            message.to_string()
        }
    }
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(axum::http::header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(';')
        .map(|part| part.trim())
        .find_map(|part| part.strip_prefix(&format!("{name}=")))
        .map(|value| value.to_string())
}
