use std::{env, net::ToSocketAddrs, str::FromStr, time::Duration};

use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgPool,
};
use url::Url;

pub fn database_url_from_env() -> Result<String, env::VarError> {
    let primary_url = env::var("POSTGRES_DATABASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            env::var("DATABASE_URL")
                .ok()
                .filter(|value| !value.trim().is_empty())
        });
    let fallback_url = database_url_from_pg_env();

    if let Some(primary_url) = primary_url {
        if database_url_needs_pg_env_fallback(&primary_url) {
            if let Some(fallback_url) = fallback_url {
                return Ok(fallback_url);
            }
        }
        return Ok(primary_url);
    }

    fallback_url.ok_or(env::VarError::NotPresent)
}

fn database_url_from_pg_env() -> Option<String> {
    let host = env::var("PGHOST")
        .ok()
        .filter(|value| !value.trim().is_empty())?;
    let user = env::var("PGUSER")
        .ok()
        .filter(|value| !value.trim().is_empty())?;
    let database = env::var("PGDATABASE")
        .ok()
        .filter(|value| !value.trim().is_empty())?;
    let password = env::var("PGPASSWORD").unwrap_or_default();
    let port = env::var("PGPORT")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "5432".to_string());

    let mut url = Url::parse("postgresql://localhost").ok()?;
    if url.set_username(&user).is_err() {
        return None;
    }
    if url.set_password(Some(&password)).is_err() {
        return None;
    }
    if url.set_host(Some(&host)).is_err() {
        return None;
    }

    let parsed_port = port.parse::<u16>().ok()?;
    if url.set_port(Some(parsed_port)).is_err() {
        return None;
    }

    url.set_path(&database);
    Some(url.to_string())
}

fn database_url_needs_pg_env_fallback(database_url: &str) -> bool {
    let Ok(parsed_url) = Url::parse(database_url) else {
        return false;
    };
    let Some(host) = parsed_url.host_str() else {
        return false;
    };
    let port = parsed_url.port_or_known_default().unwrap_or(5432);
    let address = format!("{host}:{port}");
    address.to_socket_addrs().is_err()
}

/// Apply the Postgres TLS policy from the environment.
///
/// `DATABASE_SSLMODE` (disable|allow|prefer|require|verify-ca|verify-full)
/// overrides the connection string; for verify-ca/verify-full set
/// `DATABASE_SSL_ROOT_CERT`. Production should use `verify-full` so credential
/// blobs and PII can't traverse the network in plaintext. Unset → warn (rather
/// than silently allowing sqlx's `prefer` default) but don't force, so non-TLS
/// local Postgres still works.
fn apply_ssl(options: PgConnectOptions) -> PgConnectOptions {
    use sqlx::postgres::PgSslMode;
    let mut options = options;
    match env::var("DATABASE_SSLMODE") {
        Ok(raw) => {
            let mode = raw.trim().to_ascii_lowercase();
            let ssl = match mode.as_str() {
                "disable" => Some(PgSslMode::Disable),
                "allow" => Some(PgSslMode::Allow),
                "prefer" => Some(PgSslMode::Prefer),
                "require" => Some(PgSslMode::Require),
                "verify-ca" | "verify_ca" => Some(PgSslMode::VerifyCa),
                "verify-full" | "verify_full" => Some(PgSslMode::VerifyFull),
                other => {
                    eprintln!("⚠️  DATABASE_SSLMODE '{other}' unrecognized; keeping sslmode from connection string");
                    None
                }
            };
            if let Some(ssl) = ssl {
                options = options.ssl_mode(ssl);
            }
        }
        Err(_) => {
            eprintln!("⚠️  DATABASE_SSLMODE not set; Postgres TLS not enforced. Set DATABASE_SSLMODE=verify-full (+ DATABASE_SSL_ROOT_CERT) in production.");
        }
    }
    if let Ok(cert) = env::var("DATABASE_SSL_ROOT_CERT") {
        if !cert.trim().is_empty() {
            options = options.ssl_root_cert(cert);
        }
    }
    options
}

pub async fn connect(
    database_url: &str,
    min_connections: u32,
    max_connections: u32,
) -> Result<PgPool, sqlx::Error> {
    let connect_options = apply_ssl(
        PgConnectOptions::from_str(database_url)?
            .application_name("epochalquant_frontend")
            .statement_cache_capacity(1000),
    );

    let pool_builder = PgPoolOptions::new()
        .min_connections(min_connections)
        .max_connections(max_connections)
        .idle_timeout(Duration::from_secs(600))
        .max_lifetime(Duration::from_secs(1800))
        .acquire_timeout(Duration::from_secs(30));

    // Retry through transient startup failures (DNS not yet attached,
    // postgres still booting, network race after container start). Total
    // budget ≈ 2 minutes. Real errors (auth, bad URL, missing DB) are
    // not transient and exit immediately.
    let masked_url = mask_password_in_url(database_url);
    let max_attempts: u32 = std::env::var("POSTGRES_CONNECT_RETRIES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let base_delay_ms: u64 = std::env::var("POSTGRES_CONNECT_RETRY_BASE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1500);

    let mut attempt: u32 = 0;
    loop {
        attempt += 1;
        tracing::info!(
            target = "epochalquant_backend::postgres",
            "postgres connect attempt {}/{} url={}",
            attempt,
            max_attempts,
            masked_url
        );
        match pool_builder
            .clone()
            .connect_with(connect_options.clone())
            .await
        {
            Ok(pool) => {
                tracing::info!(
                    target = "epochalquant_backend::postgres",
                    "postgres connected on attempt {} url={}",
                    attempt,
                    masked_url
                );
                return Ok(pool);
            }
            Err(err) if attempt < max_attempts && is_transient_connect_error(&err) => {
                let delay =
                    Duration::from_millis(base_delay_ms.saturating_mul(attempt.min(8) as u64));
                tracing::warn!(
                    target = "epochalquant_backend::postgres",
                    "postgres connect attempt {}/{} failed (transient): {} — retrying in {:?}",
                    attempt,
                    max_attempts,
                    err,
                    delay
                );
                tokio::time::sleep(delay).await;
            }
            Err(err) => {
                tracing::error!(
                    target = "epochalquant_backend::postgres",
                    "postgres connect failed permanently after {} attempts: {} url={}",
                    attempt,
                    err,
                    masked_url
                );
                return Err(err);
            }
        }
    }
}

/// Heuristic: errors caused by DNS not being ready yet, the DB process
/// still booting, or the network attachment racing the entrypoint.
/// We only retry on these — auth failures and missing-database errors
/// are not transient and would just delay surfacing the real problem.
fn is_transient_connect_error(err: &sqlx::Error) -> bool {
    let msg = err.to_string().to_lowercase();
    msg.contains("temporary failure in name resolution")
        || msg.contains("name or service not known")
        || msg.contains("failed to lookup address information")
        || msg.contains("connection refused")
        || msg.contains("network is unreachable")
        || msg.contains("no route to host")
        || msg.contains("connection reset")
        || msg.contains("the system is starting up")
}

fn mask_password_in_url(database_url: &str) -> String {
    Url::parse(database_url)
        .map(|mut url| {
            if url.password().is_some() {
                let _ = url.set_password(Some("****"));
            }
            url.to_string()
        })
        .unwrap_or_else(|_| "<unparseable database url>".to_string())
}

pub async fn try_enable_pg_stat_statements(pool: &PgPool) -> Option<String> {
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")
        .execute(pool)
        .await
        .err()
        .map(|err| err.to_string())
}
