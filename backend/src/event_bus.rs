use std::env;

use chrono::{DateTime, Utc};
use redis::Value as RedisValue;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tokio::time;
use uuid::Uuid;

pub const DEFAULT_BOT_EVENTS_STREAM: &str = "eq:events:bot";
const DEFAULT_BOT_EVENTS_GROUP: &str = "epochalquant-notifications";

#[derive(Debug, Error)]
pub enum EventBusError {
    #[error("redis error: {0}")]
    Redis(#[from] redis::RedisError),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("invalid stream payload")]
    InvalidPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope {
    pub event_id: Uuid,
    pub event_type: String,
    pub occurred_at: DateTime<Utc>,
    pub producer: String,
    pub user_id: Option<Uuid>,
    pub org_id: Option<Uuid>,
    pub correlation_id: Option<Uuid>,
    pub idempotency_key: String,
    pub payload: Value,
}

#[derive(Debug, Clone)]
pub struct StreamEvent {
    pub stream_id: String,
    pub envelope: EventEnvelope,
}

#[derive(Clone)]
pub struct EventBus {
    client: redis::Client,
    stream: String,
    group: String,
    consumer: String,
}

impl EventBus {
    pub fn from_env() -> Result<Self, EventBusError> {
        let valkey_url =
            env::var("VALKEY_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string());
        let stream =
            env::var("EVENT_BUS_BOT_STREAM").unwrap_or_else(|_| DEFAULT_BOT_EVENTS_STREAM.into());
        let group =
            env::var("EVENT_BUS_BOT_GROUP").unwrap_or_else(|_| DEFAULT_BOT_EVENTS_GROUP.into());
        let consumer = env::var("EVENT_BUS_CONSUMER").unwrap_or_else(|_| {
            format!(
                "frontend-{}",
                env::var("HOSTNAME").unwrap_or_else(|_| std::process::id().to_string())
            )
        });
        Ok(Self {
            client: redis::Client::open(valkey_url)?,
            stream,
            group,
            consumer,
        })
    }

    pub async fn ensure_group(&self) -> Result<(), EventBusError> {
        for attempt in 1..=3 {
            match self.client.get_multiplexed_async_connection().await {
                Ok(mut conn) => {
                    let result = redis::cmd("XGROUP")
                        .arg("CREATE")
                        .arg(&self.stream)
                        .arg(&self.group)
                        .arg("0")
                        .arg("MKSTREAM")
                        .query_async::<()>(&mut conn)
                        .await;
                    match result {
                        Ok(()) => return Ok(()),
                        Err(err) if err.to_string().contains("BUSYGROUP") => return Ok(()),
                        Err(err) if attempt == 3 => return Err(err.into()),
                        Err(_) => {
                            // Connection succeeded but command failed, retry
                            time::sleep(time::Duration::from_millis(100 * attempt as u64)).await;
                            continue;
                        }
                    }
                }
                Err(err) if attempt == 3 => return Err(err.into()),
                Err(_) => {
                    // Connection failed, wait and retry
                    time::sleep(time::Duration::from_millis(500 * attempt as u64)).await;
                    continue;
                }
            }
        }
        unreachable!()
    }

    pub async fn read(
        &self,
        count: usize,
        block_ms: usize,
    ) -> Result<Vec<StreamEvent>, EventBusError> {
        for attempt in 1..=3 {
            match self.client.get_multiplexed_async_connection().await {
                Ok(mut conn) => {
                    let value = redis::cmd("XREADGROUP")
                        .arg("GROUP")
                        .arg(&self.group)
                        .arg(&self.consumer)
                        .arg("COUNT")
                        .arg(count)
                        .arg("BLOCK")
                        .arg(block_ms)
                        .arg("STREAMS")
                        .arg(&self.stream)
                        .arg(">")
                        .query_async::<RedisValue>(&mut conn)
                        .await;
                    match value {
                        Ok(value) => return parse_stream_events(value),
                        Err(err) if attempt == 3 => return Err(err.into()),
                        Err(_) => {
                            time::sleep(time::Duration::from_millis(100 * attempt as u64)).await;
                            continue;
                        }
                    }
                }
                Err(err) if attempt == 3 => return Err(err.into()),
                Err(_) => {
                    time::sleep(time::Duration::from_millis(500 * attempt as u64)).await;
                    continue;
                }
            }
        }
        unreachable!()
    }

    pub async fn ack(&self, stream_id: &str) -> Result<(), EventBusError> {
        for attempt in 1..=3 {
            match self.client.get_multiplexed_async_connection().await {
                Ok(mut conn) => {
                    let result = redis::cmd("XACK")
                        .arg(&self.stream)
                        .arg(&self.group)
                        .arg(stream_id)
                        .query_async::<i64>(&mut conn)
                        .await;
                    match result {
                        Ok(_) => return Ok(()),
                        Err(err) if attempt == 3 => return Err(err.into()),
                        Err(_) => {
                            time::sleep(time::Duration::from_millis(100 * attempt as u64)).await;
                            continue;
                        }
                    }
                }
                Err(err) if attempt == 3 => return Err(err.into()),
                Err(_) => {
                    time::sleep(time::Duration::from_millis(500 * attempt as u64)).await;
                    continue;
                }
            }
        }
        unreachable!()
    }
}

fn parse_stream_events(value: RedisValue) -> Result<Vec<StreamEvent>, EventBusError> {
    let RedisValue::Array(streams) = value else {
        return Ok(Vec::new());
    };
    let mut events = Vec::new();
    for stream in streams {
        let RedisValue::Array(mut stream_parts) = stream else {
            continue;
        };
        if stream_parts.len() != 2 {
            continue;
        }
        let entries = stream_parts.pop().unwrap_or(RedisValue::Nil);
        let RedisValue::Array(entries) = entries else {
            continue;
        };
        for entry in entries {
            let RedisValue::Array(mut entry_parts) = entry else {
                continue;
            };
            if entry_parts.len() != 2 {
                continue;
            }
            let fields = entry_parts.pop().unwrap_or(RedisValue::Nil);
            let stream_id =
                value_to_string(&entry_parts[0]).ok_or(EventBusError::InvalidPayload)?;
            let event_json = event_field_value(fields).ok_or(EventBusError::InvalidPayload)?;
            let envelope = serde_json::from_str::<EventEnvelope>(&event_json)?;
            events.push(StreamEvent {
                stream_id,
                envelope,
            });
        }
    }
    Ok(events)
}

fn event_field_value(value: RedisValue) -> Option<String> {
    let RedisValue::Array(fields) = value else {
        return None;
    };
    let mut iter = fields.iter();
    while let (Some(key), Some(value)) = (iter.next(), iter.next()) {
        if value_to_string(key).as_deref() == Some("event") {
            return value_to_string(value);
        }
    }
    None
}

fn value_to_string(value: &RedisValue) -> Option<String> {
    match value {
        RedisValue::BulkString(bytes) => String::from_utf8(bytes.clone()).ok(),
        RedisValue::SimpleString(value) => Some(value.clone()),
        _ => None,
    }
}
