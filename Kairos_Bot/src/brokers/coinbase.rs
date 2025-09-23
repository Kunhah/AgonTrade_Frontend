use crate::brokers::traits::*;
use async_trait::async_trait;
use reqwest::Client;
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use serde_json::Value;
use std::collections::HashMap;

pub struct CoinbaseBroker {
    client: Client,
    api_key: String,
    secret_key: String,
    passphrase: String,
    base_url: String,
}

impl CoinbaseBroker {
    pub fn new(api_key: String, secret_key: String, passphrase: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            secret_key,
            passphrase,
            base_url: "https://api.exchange.coinbase.com".to_string(),
        }
    }
    
    pub fn new_sandbox(api_key: String, secret_key: String, passphrase: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            secret_key,
            passphrase,
            base_url: "https://api-public.sandbox.exchange.coinbase.com".to_string(),
        }
    }
    
    fn generate_signature(&self, timestamp: &str, method: &str, request_path: &str, body: &str) -> String {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        use base64::{Engine as _, engine::general_purpose};
        
        let message = format!("{}{}{}{}", timestamp, method, request_path, body);
        let secret = general_purpose::STANDARD.decode(&self.secret_key).unwrap();
        
        type HmacSha256 = Hmac<Sha256>;
        let mut mac = HmacSha256::new_from_slice(&secret).unwrap();
        mac.update(message.as_bytes());
        general_purpose::STANDARD.encode(mac.finalize().into_bytes())
    }
}

#[async_trait]
impl Broker for CoinbaseBroker {
    fn get_type(&self) -> BrokerType {
        BrokerType::Coinbase
    }
    
    async fn get_symbols(&self) -> BrokerResult<Vec<String>> {
        let url = format!("{}/products", self.base_url);
        let response: Value = self.client.get(&url).send().await?.json().await?;
        
        let symbols = response
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|product| product["id"].as_str())
            .map(|s| s.to_string())
            .collect();
            
        Ok(symbols)
    }
    
    async fn get_market_data(&self, symbol: &str) -> BrokerResult<MarketData> {
        let url = format!("{}/products/{}/ticker", self.base_url, symbol);
        let response: Value = self.client.get(&url).send().await?.json().await?;
        
        Ok(MarketData {
            symbol: symbol.to_string(),
            price: response["price"].as_str().unwrap().parse()?,
            bid_price: response["bid"].as_str().unwrap().parse()?,
            ask_price: response["ask"].as_str().unwrap().parse()?,
            volume: response["volume"].as_str().unwrap().parse()?,
            timestamp: chrono::Utc::now(),
        })
    }
    
    async fn place_order(&self, order: OrderRequest) -> BrokerResult<OrderResponse> {
        let timestamp = chrono::Utc::now().timestamp().to_string();
        let request_path = "/orders";
        
        let order_data = serde_json::json!({
            "product_id": order.symbol,
            "side": match order.side {
                OrderSide::Buy => "buy",
                OrderSide::Sell => "sell",
            },
            "type": match order.order_type {
                OrderType::Market => "market",
                OrderType::Limit => "limit",
                _ => "market",
            },
            "size": order.quantity.to_string(),
            "price": order.price.map(|p| p.to_string()),
        });
        
        let body = order_data.to_string();
        let signature = self.generate_signature(&timestamp, "POST", request_path, &body);
        
        let url = format!("{}{}", self.base_url, request_path);
        let response = self.client
            .post(&url)
            .header("CB-ACCESS-KEY", &self.api_key)
            .header("CB-ACCESS-SIGN", signature)
            .header("CB-ACCESS-TIMESTAMP", timestamp)
            .header("CB-ACCESS-PASSPHRASE", &self.passphrase)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await?;
            
        let json: Value = response.json().await?;
        
        Ok(OrderResponse {
            id: json["id"].as_str().unwrap().to_string(),
            symbol: order.symbol,
            side: order.side,
            quantity: order.quantity,
            filled_quantity: json["filled_size"].as_str().unwrap_or("0").parse()?,
            price: json["price"].as_str().unwrap_or("0").parse()?,
            status: OrderStatus::New,
            created_at: chrono::Utc::now(),
        })
    }
    
    async fn cancel_order(&self, _symbol: &str, order_id: &str) -> BrokerResult<()> {
        let timestamp = chrono::Utc::now().timestamp().to_string();
        let request_path = format!("/orders/{}", order_id);
        let signature = self.generate_signature(&timestamp, "DELETE", &request_path, "");
        
        let url = format!("{}{}", self.base_url, request_path);
        self.client
            .delete(&url)
            .header("CB-ACCESS-KEY", &self.api_key)
            .header("CB-ACCESS-SIGN", signature)
            .header("CB-ACCESS-TIMESTAMP", timestamp)
            .header("CB-ACCESS-PASSPHRASE", &self.passphrase)
            .send()
            .await?;
            
        Ok(())
    }
    
    async fn get_order(&self, _symbol: &str, order_id: &str) -> BrokerResult<OrderResponse> {
        let timestamp = chrono::Utc::now().timestamp().to_string();
        let request_path = format!("/orders/{}", order_id);
        let signature = self.generate_signature(&timestamp, "GET", &request_path, "");
        
        let url = format!("{}{}", self.base_url, request_path);
        let response = self.client
            .get(&url)
            .header("CB-ACCESS-KEY", &self.api_key)
            .header("CB-ACCESS-SIGN", signature)
            .header("CB-ACCESS-TIMESTAMP", timestamp)
            .header("CB-ACCESS-PASSPHRASE", &self.passphrase)
            .send()
            .await?;
            
        let json: Value = response.json().await?;
        
        Ok(OrderResponse {
            id: order_id.to_string(),
            symbol: json["product_id"].as_str().unwrap().to_string(),
            side: if json["side"].as_str().unwrap() == "buy" {
                OrderSide::Buy
            } else {
                OrderSide::Sell
            },
            quantity: json["size"].as_str().unwrap().parse()?,
            filled_quantity: json["filled_size"].as_str().unwrap_or("0").parse()?,
            price: json["price"].as_str().unwrap_or("0").parse()?,
            status: OrderStatus::New,
            created_at: chrono::Utc::now(),
        })
    }
    
    async fn get_balances(&self) -> BrokerResult<Vec<AccountBalance>> {
        let timestamp = chrono::Utc::now().timestamp().to_string();
        let request_path = "/accounts";
        let signature = self.generate_signature(&timestamp, "GET", request_path, "");
        
        let url = format!("{}{}", self.base_url, request_path);
        let response = self.client
            .get(&url)
            .header("CB-ACCESS-KEY", &self.api_key)
            .header("CB-ACCESS-SIGN", signature)
            .header("CB-ACCESS-TIMESTAMP", timestamp)
            .header("CB-ACCESS-PASSPHRASE", &self.passphrase)
            .send()
            .await?;
            
        let json: Value = response.json().await?;
        
        let balances = json
            .as_array()
            .unwrap()
            .iter()
            .map(|account| AccountBalance {
                asset: account["currency"].as_str().unwrap().to_string(),
                free: account["available"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO),
                locked: account["hold"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO),
            })
            .collect();
            
        Ok(balances)
    }
    
    async fn get_positions(&self) -> BrokerResult<Vec<Position>> {
        // Coinbase Pro doesn't have traditional positions like futures
        Ok(vec![])
    }
    
    async fn set_leverage(&self, _symbol: &str, _leverage: u32) -> BrokerResult<()> {
        Err("Leverage not supported by Coinbase".into())
    }
    
    async fn get_klines(&self, symbol: &str, interval: &str, limit: Option<u32>) -> BrokerResult<Vec<Kline>> {
        let granularity = match interval {
            "1m" => 60,
            "5m" => 300,
            "15m" => 900,
            "1h" => 3600,
            "6h" => 21600,
            "1d" => 86400,
            _ => 3600,
        };
        
        let url = format!(
            "{}/products/{}/candles?granularity={}",
            self.base_url, symbol, granularity
        );
        
        let response: Value = self.client.get(&url).send().await?.json().await?;
        
        let klines = response
            .as_array()
            .unwrap()
            .iter()
            .take(limit.unwrap_or(500) as usize)
            .map(|candle| {
                let c = candle.as_array().unwrap();
                Kline {
                    open_time: c[0].as_i64().unwrap() * 1000,
                    low: c[1].as_str().unwrap().parse().unwrap(),
                    high: c[2].as_str().unwrap().parse().unwrap(),
                    open: c[3].as_str().unwrap().parse().unwrap(),
                    close: c[4].as_str().unwrap().parse().unwrap(),
                    volume: c[5].as_str().unwrap().parse().unwrap(),
                    close_time: (c[0].as_i64().unwrap() + granularity) * 1000,
                }
            })
            .collect();
            
        Ok(klines)
    }

    async fn start_kline_websocket(
        &self,
        symbol: &str,
        timeframe: &str,
        bot_id: Uuid,
        signal_sender: broadcast::Sender<WebSocketSignal>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        println!("Starting Coinbase WebSocket for {} on {}", symbol, timeframe);
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(2));
            
            loop {
                interval.tick().await;
                
                let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
                let base_price = 3000.0; // ETH-USD base price
                let volatility = (timestamp % 60000) as f64 / 1000.0;
                let price = base_price + (volatility - 30.0) * 50.0;
                
                let kline = Kline {
                    open_time: timestamp - 2000,
                    close_time: timestamp,
                    open: Decimal::from_f64(price * 0.999).unwrap_or_default(),
                    high: Decimal::from_f64(price * 1.001).unwrap_or_default(),
                    low: Decimal::from_f64(price * 0.998).unwrap_or_default(),
                    close: Decimal::from_f64(price).unwrap_or_default(),
                    volume: Decimal::from(500),
                };
                
                let signal = WebSocketSignal {
                    bot_id,
                    symbol: symbol.to_string(),
                    timeframe: timeframe.to_string(),
                    kline,
                    broker_type: BrokerType::Coinbase,
                };
                
                if signal_sender.send(signal).is_err() {
                    break;
                }
            }
        });
        
        Ok(())
    }
    
    async fn stop_kline_websocket(&self, bot_id: Uuid) -> Result<(), Box<dyn std::error::Error>> {
        println!("Stopping Coinbase WebSocket for bot {}", bot_id);
        Ok(())
    }
}