use crate::websocket::{WebSocketMessage, EpochalQuantWebSocketClient};
use uuid::Uuid;

// WebSocket client manager for handling connections to multiple bots
pub struct WebSocketManager {
    base_url: String,
    connections: std::collections::HashMap<Uuid, EpochalQuantWebSocketClient>,
}

impl WebSocketManager {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.to_string(),
            connections: std::collections::HashMap::new(),
        }
    }
    
    pub async fn connect_to_bot(&mut self, bot_id: Uuid) -> Result<(), Box<dyn std::error::Error>> {
        let client = EpochalQuantWebSocketClient::new(&self.base_url, bot_id);
        client.connect().await?;
        self.connections.insert(bot_id, client);
        Ok(())
    }
    
    pub async fn disconnect_from_bot(&mut self, bot_id: &Uuid) {
        self.connections.remove(bot_id);
    }
    
    pub async fn send_to_bot(&self, bot_id: &Uuid, message: WebSocketMessage) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(client) = self.connections.get(bot_id) {
            client.send_message(message).await?;
        }
        Ok(())
    }
    
    pub async fn receive_from_bot(&self, bot_id: &Uuid) -> Result<Option<WebSocketMessage>, Box<dyn std::error::Error>> {
        if let Some(client) = self.connections.get(bot_id) {
            let message = client.receive_message().await?;
            return Ok(Some(message));
        }
        Ok(None)
    }
    
    pub fn get_connected_bots(&self) -> Vec<Uuid> {
        self.connections.keys().cloned().collect()
    }
}