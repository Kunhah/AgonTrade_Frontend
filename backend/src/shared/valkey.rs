use std::{collections::BTreeMap, env};

use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ValkeyDiagnosticsReport {
    pub enabled: bool,
    pub reason: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub url: String,
    pub version: Option<String>,
    pub connected_clients: Option<u64>,
    pub used_memory_human: Option<String>,
    pub used_memory_peak_human: Option<String>,
    pub maxmemory_human: Option<String>,
    pub evicted_keys: Option<u64>,
    pub keyspace_hits: Option<u64>,
    pub keyspace_misses: Option<u64>,
    pub dbsize: Option<u64>,
    pub keyspaces: BTreeMap<String, String>,
}

pub async fn fetch_diagnostics() -> ValkeyDiagnosticsReport {
    let url = env::var("VALKEY_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string());
    let generated_at = Utc::now();

    let client = match redis::Client::open(url.clone()) {
        Ok(client) => client,
        Err(err) => {
            return ValkeyDiagnosticsReport {
                enabled: false,
                reason: Some(err.to_string()),
                generated_at,
                url,
                version: None,
                connected_clients: None,
                used_memory_human: None,
                used_memory_peak_human: None,
                maxmemory_human: None,
                evicted_keys: None,
                keyspace_hits: None,
                keyspace_misses: None,
                dbsize: None,
                keyspaces: BTreeMap::new(),
            };
        }
    };

    let mut conn = match client.get_multiplexed_async_connection().await {
        Ok(conn) => conn,
        Err(err) => {
            return ValkeyDiagnosticsReport {
                enabled: false,
                reason: Some(err.to_string()),
                generated_at,
                url,
                version: None,
                connected_clients: None,
                used_memory_human: None,
                used_memory_peak_human: None,
                maxmemory_human: None,
                evicted_keys: None,
                keyspace_hits: None,
                keyspace_misses: None,
                dbsize: None,
                keyspaces: BTreeMap::new(),
            };
        }
    };

    let info: Result<String, redis::RedisError> = redis::cmd("INFO").query_async(&mut conn).await;
    let dbsize: Result<u64, redis::RedisError> = redis::cmd("DBSIZE").query_async(&mut conn).await;

    match info {
        Ok(info) => {
            let parsed = parse_info(&info);
            let keyspaces = parsed
                .iter()
                .filter(|(key, _)| key.starts_with("db"))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();

            ValkeyDiagnosticsReport {
                enabled: true,
                reason: None,
                generated_at,
                url,
                version: parsed.get("redis_version").cloned(),
                connected_clients: parsed
                    .get("connected_clients")
                    .and_then(|v| v.parse::<u64>().ok()),
                used_memory_human: parsed.get("used_memory_human").cloned(),
                used_memory_peak_human: parsed.get("used_memory_peak_human").cloned(),
                maxmemory_human: parsed.get("maxmemory_human").cloned(),
                evicted_keys: parsed
                    .get("evicted_keys")
                    .and_then(|v| v.parse::<u64>().ok()),
                keyspace_hits: parsed
                    .get("keyspace_hits")
                    .and_then(|v| v.parse::<u64>().ok()),
                keyspace_misses: parsed
                    .get("keyspace_misses")
                    .and_then(|v| v.parse::<u64>().ok()),
                dbsize: dbsize.ok(),
                keyspaces,
            }
        }
        Err(err) => ValkeyDiagnosticsReport {
            enabled: false,
            reason: Some(err.to_string()),
            generated_at,
            url,
            version: None,
            connected_clients: None,
            used_memory_human: None,
            used_memory_peak_human: None,
            maxmemory_human: None,
            evicted_keys: None,
            keyspace_hits: None,
            keyspace_misses: None,
            dbsize: None,
            keyspaces: BTreeMap::new(),
        },
    }
}

fn parse_info(info: &str) -> BTreeMap<String, String> {
    info.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once(':')?;
            Some((key.to_string(), value.to_string()))
        })
        .collect()
}
