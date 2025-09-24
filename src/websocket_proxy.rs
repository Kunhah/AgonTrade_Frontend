use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path,
    },
    response::Response,
};
use futures::{sink::SinkExt, stream::StreamExt};
use serde_json::Value;
use tokio_tungstenite::{connect_async, tungstenite::Message as TungsteniteMessage};
use tracing::{error, info};
use uuid::Uuid;

pub async fn websocket_handler(
    ws: WebSocketUpgrade,
    Path(bot_id): Path<Uuid>,
) -> Response {
    ws.on_upgrade(move |socket| handle_websocket(socket, bot_id))
}

async fn handle_websocket(socket: WebSocket, bot_id: Uuid) {
    info!("WebSocket connection established for bot {}", bot_id);

    // Get backend WebSocket URL from environment or default
    let backend_ws_url = std::env::var("KAIROS_BACKEND_WS_URL")
        .unwrap_or_else(|_| "ws://localhost:8080".to_string());
    
    let backend_url = format!("{}/ws/{}", backend_ws_url, bot_id);
    
    match connect_to_backend(backend_url, socket).await {
        Ok(_) => info!("WebSocket proxy session completed for bot {}", bot_id),
        Err(e) => error!("WebSocket proxy error for bot {}: {}", bot_id, e),
    }
}

async fn connect_to_backend(
    backend_url: String,
    frontend_socket: WebSocket,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Connect to backend WebSocket
    let (backend_ws, _) = connect_async(&backend_url).await?;
    
    // Split both sockets for bidirectional communication
    let (mut frontend_sender, mut frontend_receiver) = frontend_socket.split();
    let (mut backend_sender, mut backend_receiver) = backend_ws.split();

    // Create tasks for forwarding messages in both directions
    let frontend_to_backend = tokio::spawn(async move {
        while let Some(msg) = frontend_receiver.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Err(e) = backend_sender.send(TungsteniteMessage::Text(text.to_string())).await {
                        error!("Error forwarding message to backend: {}", e);
                        break;
                    }
                }
                Ok(Message::Binary(data)) => {
                    if let Err(e) = backend_sender.send(TungsteniteMessage::Binary(data.to_vec())).await {
                        error!("Error forwarding binary message to backend: {}", e);
                        break;
                    }
                }
                Ok(Message::Close(_)) => {
                    info!("Frontend WebSocket closed");
                    let _ = backend_sender.send(TungsteniteMessage::Close(None)).await;
                    break;
                }
                Ok(Message::Ping(data)) => {
                    if let Err(e) = backend_sender.send(TungsteniteMessage::Ping(data.to_vec())).await {
                        error!("Error forwarding ping to backend: {}", e);
                        break;
                    }
                }
                Ok(Message::Pong(data)) => {
                    if let Err(e) = backend_sender.send(TungsteniteMessage::Pong(data.to_vec())).await {
                        error!("Error forwarding pong to backend: {}", e);
                        break;
                    }
                }
                Err(e) => {
                    error!("Error receiving message from frontend: {}", e);
                    break;
                }
            }
        }
    });

    let backend_to_frontend = tokio::spawn(async move {
        while let Some(msg) = backend_receiver.next().await {
            match msg {
                Ok(TungsteniteMessage::Text(text)) => {
                    // Process and potentially modify the message here
                    let processed_text = process_backend_message(&text);
                    if let Err(e) = frontend_sender.send(Message::Text(processed_text.into())).await {
                        error!("Error forwarding message to frontend: {}", e);
                        break;
                    }
                }
                Ok(TungsteniteMessage::Binary(data)) => {
                    if let Err(e) = frontend_sender.send(Message::Binary(data.into())).await {
                        error!("Error forwarding binary message to frontend: {}", e);
                        break;
                    }
                }
                Ok(TungsteniteMessage::Close(_)) => {
                    info!("Backend WebSocket closed");
                    let _ = frontend_sender.send(Message::Close(None)).await;
                    break;
                }
                Ok(TungsteniteMessage::Ping(data)) => {
                    if let Err(e) = frontend_sender.send(Message::Ping(data.into())).await {
                        error!("Error forwarding ping to frontend: {}", e);
                        break;
                    }
                }
                Ok(TungsteniteMessage::Pong(data)) => {
                    if let Err(e) = frontend_sender.send(Message::Pong(data.into())).await {
                        error!("Error forwarding pong to frontend: {}", e);
                        break;
                    }
                }
                Ok(TungsteniteMessage::Frame(_)) => {
                    // Handle raw frames if needed, typically this is handled internally
                    continue;
                }
                Err(e) => {
                    error!("Error receiving message from backend: {}", e);
                    break;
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
                            indicators.get("ema_long").and_then(|v| v.as_f64())
                        ) {
                            let trend = if short_ema > long_ema { "bullish" } else { "bearish" };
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
                        if let Some(profit_loss) = trade_data.get("profit_loss").and_then(|v| v.as_f64()) {
                            trade_data["profit_loss_formatted"] = Value::String(format!("${:.2}", profit_loss));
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