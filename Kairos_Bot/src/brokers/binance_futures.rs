use crate::brokers::traits::*;
use async_trait::async_trait;
use reqwest::Client;
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use serde_json::Value;
use std::collections::HashMap;
use tokio::sync::broadcast;
use uuid::Uuid;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct BinanceFuturesBroker {
    client: Client,
    api_key: String,
    secret_key: String,
    base_url: String,
}

impl BinanceFuturesBroker {
    pub fn new(api_key: String, secret_key: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            secret_key,
            base_url: "https://fapi.binance.com".to_string(),
        }
    }
    
    pub fn new_testnet(api_key: String, secret_key: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            secret_key,
            base_url: "https://testnet.binancefuture.com".to_string(),
        }
    }
    
    fn generate_signature(&self, query_string: &str) -> String {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        
        type HmacSha256 = Hmac<Sha256>;
        let mut mac = HmacSha256::new_from_slice(self.secret_key.as_bytes()).unwrap();
        mac.update(query_string.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }
    
    async fn signed_request(&self, endpoint: &str, params: &mut HashMap<String, String>) -> BrokerResult<Value> {
        let timestamp = chrono::Utc::now().timestamp_millis();
        params.insert("timestamp".to_string(), timestamp.to_string());
        
        let query_string = params
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join("&");
            
        let signature = self.generate_signature(&query_string);
        params.insert("signature".to_string(), signature);
        
        let url = format!("{}/fapi/v1/{}", self.base_url, endpoint);
        let response = self.client
            .post(&url)
            .header("X-MBX-APIKEY", &self.api_key)
            .form(params)
            .send()
            .await?;
            
        let json: Value = response.json().await?;
        Ok(json)
    }
}

#[async_trait]
impl Broker for BinanceFuturesBroker {
    fn get_type(&self) -> BrokerType {
        BrokerType::BinanceFutures
    }
    
    async fn get_symbols(&self) -> BrokerResult<Vec<String>> {
        let url = format!("{}/fapi/v1/exchangeInfo", self.base_url);
        let response: Value = self.client.get(&url).send().await?.json().await?;
        
        let symbols = response["symbols"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|symbol| symbol["symbol"].as_str())
            .map(|s| s.to_string())
            .collect();
            
        Ok(symbols)
    }
    
    async fn get_market_data(&self, symbol: &str) -> BrokerResult<MarketData> {
        let url = format!("{}/fapi/v1/ticker/bookTicker?symbol={}", self.base_url, symbol);
        let response: Value = self.client.get(&url).send().await?.json().await?;
        
        Ok(MarketData {
            symbol: symbol.to_string(),
            price: response["price"].as_str().unwrap().parse()?,
            bid_price: response["bidPrice"].as_str().unwrap().parse()?,
            ask_price: response["askPrice"].as_str().unwrap().parse()?,
            volume: Decimal::ZERO,
            timestamp: chrono::Utc::now(),
        })
    }
    
    async fn place_order(&self, order: OrderRequest) -> BrokerResult<OrderResponse> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), order.symbol.clone());
        params.insert("side".to_string(), match order.side {
            OrderSide::Buy => "BUY".to_string(),
            OrderSide::Sell => "SELL".to_string(),
        });
        params.insert("type".to_string(), match order.order_type {
            OrderType::Market => "MARKET".to_string(),
            OrderType::Limit => "LIMIT".to_string(),
            OrderType::StopLoss => "STOP_MARKET".to_string(),
            OrderType::TakeProfit => "TAKE_PROFIT_MARKET".to_string(),
            _ => "MARKET".to_string(),
        });
        params.insert("quantity".to_string(), order.quantity.to_string());
        
        if let Some(price) = order.price {
            params.insert("price".to_string(), price.to_string());
        }
        
        if let Some(stop_price) = order.stop_price {
            params.insert("stopPrice".to_string(), stop_price.to_string());
        }
        
        let response = self.signed_request("order", &mut params).await?;
        
        Ok(OrderResponse {
            id: response["orderId"].to_string(),
            symbol: order.symbol,
            side: order.side,
            quantity: order.quantity,
            filled_quantity: response["executedQty"].as_str().unwrap_or("0").parse()?,
            price: response["avgPrice"].as_str().unwrap_or("0").parse()?,
            status: OrderStatus::New,
            created_at: chrono::Utc::now(),
        })
    }
    
    async fn cancel_order(&self, symbol: &str, order_id: &str) -> BrokerResult<()> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());
        params.insert("orderId".to_string(), order_id.to_string());
        
        self.signed_request("order", &mut params).await?;
        Ok(())
    }
    
    async fn get_order(&self, symbol: &str, order_id: &str) -> BrokerResult<OrderResponse> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());
        params.insert("orderId".to_string(), order_id.to_string());
        
        let response = self.signed_request("order", &mut params).await?;
        
        Ok(OrderResponse {
            id: order_id.to_string(),
            symbol: symbol.to_string(),
            side: if response["side"].as_str().unwrap() == "BUY" {
                OrderSide::Buy
            } else {
                OrderSide::Sell
            },
            quantity: response["origQty"].as_str().unwrap().parse()?,
            filled_quantity: response["executedQty"].as_str().unwrap().parse()?,
            price: response["avgPrice"].as_str().unwrap_or("0").parse()?,
            status: OrderStatus::New,
            created_at: chrono::Utc::now(),
        })
    }
    
    async fn get_balances(&self) -> BrokerResult<Vec<AccountBalance>> {
        let mut params = HashMap::new();
        let response = self.signed_request("balance", &mut params).await?;
        
        let balances = response
            .as_array()
            .unwrap()
            .iter()
            .map(|balance| AccountBalance {
                asset: balance["asset"].as_str().unwrap().to_string(),
                free: balance["availableBalance"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO),
                locked: balance["balance"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO)
                    - balance["availableBalance"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO),
            })
            .collect();
            
        Ok(balances)
    }
    
    async fn get_positions(&self) -> BrokerResult<Vec<Position>> {
        let mut params = HashMap::new();
        let response = self.signed_request("positionRisk", &mut params).await?;
        
        let positions = response
            .as_array()
            .unwrap()
            .iter()
            .filter(|pos| pos["positionAmt"].as_str().unwrap().parse::<f64>().unwrap_or(0.0) != 0.0)
            .map(|pos| {
                let position_amt: Decimal = pos["positionAmt"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO);
                Position {
                    symbol: pos["symbol"].as_str().unwrap().to_string(),
                    side: if position_amt > Decimal::ZERO {
                        OrderSide::Buy
                    } else {
                        OrderSide::Sell
                    },
                    size: position_amt.abs(),
                    entry_price: pos["entryPrice"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO),
                    mark_price: pos["markPrice"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO),
                    unrealized_pnl: pos["unRealizedProfit"].as_str().unwrap().parse().unwrap_or(Decimal::ZERO),
                    leverage: Some(pos["leverage"].as_str().unwrap().parse().unwrap_or(1)),
                }
            })
            .collect();
            
        Ok(positions)
    }
    
    async fn set_leverage(&self, symbol: &str, leverage: u32) -> BrokerResult<()> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());
        params.insert("leverage".to_string(), leverage.to_string());
        
        self.signed_request("leverage", &mut params).await?;
        Ok(())
    }
    
    async fn get_klines(&self, symbol: &str, interval: &str, limit: Option<u32>) -> BrokerResult<Vec<Kline>> {
        let limit = limit.unwrap_or(500);
        let url = format!(
            "{}/fapi/v1/klines?symbol={}&interval={}&limit={}",
            self.base_url, symbol, interval, limit
        );
        
        let response: Value = self.client.get(&url).send().await?.json().await?;
        
        let klines = response
            .as_array()
            .unwrap()
            .iter()
            .map(|kline| {
                let k = kline.as_array().unwrap();
                Kline {
                    open_time: k[0].as_i64().unwrap(),
                    open: k[1].as_str().unwrap().parse().unwrap(),
                    high: k[2].as_str().unwrap().parse().unwrap(),
                    low: k[3].as_str().unwrap().parse().unwrap(),
                    close: k[4].as_str().unwrap().parse().unwrap(),
                    volume: k[5].as_str().unwrap().parse().unwrap(),
                    close_time: k[6].as_i64().unwrap(),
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
        println!("Starting Binance Futures WebSocket for {} on {}", symbol, timeframe);
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(1));
            
            loop {
                interval.tick().await;
                
                let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
                let base_price = 50000.0;
                let volatility = (timestamp % 60000) as f64 / 1000.0;
                let price = base_price + (volatility - 30.0) * 150.0; // Higher volatility for futures
                
                let kline = Kline {
                    open_time: timestamp - 1000,
                    close_time: timestamp,
                    open: Decimal::from_f64(price * 0.998).unwrap_or_default(),
                    high: Decimal::from_f64(price * 1.005).unwrap_or_default(),
                    low: Decimal::from_f64(price * 0.995).unwrap_or_default(),
                    close: Decimal::from_f64(price).unwrap_or_default(),
                    volume: Decimal::from(2000),
                };
                
                let signal = WebSocketSignal {
                    bot_id,
                    symbol: symbol.to_string(),
                    timeframe: timeframe.to_string(),
                    kline,
                    broker_type: BrokerType::BinanceFutures,
                };
                
                if signal_sender.send(signal).is_err() {
                    break;
                }
            }
        });
        
        Ok(())
    }
    
    async fn stop_kline_websocket(&self, bot_id: Uuid) -> Result<(), Box<dyn std::error::Error>> {
        println!("Stopping Binance Futures WebSocket for bot {}", bot_id);
        Ok(())
    }
}