//! The `/admin` honeypot.
//!
//! The real admin console lives behind an unguessable path and an admin JWT
//! bound to the operator's device. `/admin` is what scanners and curious people
//! try first, so it serves a plausible operator sign-in that authenticates
//! nobody. Anyone who submits that form has tried to log into an admin panel
//! that is not theirs; their address is flagged, and a flagged address gets the
//! same 404 a non-admin gets from the real admin API (`/api/vault-…`) until the
//! flag expires — even if they later obtain a valid admin token.
//!
//! # What is kept, and for how long
//!
//! Nothing the visitor types is read: the POST handler never extracts the body,
//! so credentials pasted into the fake form are not parsed, logged or stored.
//! The address itself is never stored either. It is reduced to a keyed HMAC
//! (IPv4 as-is, IPv6 by /64 so rotating within one allocation does not escape
//! the flag) and only that token goes into Valkey, with a TTL of
//! [`FLAG_TTL`]. A plain SHA-256 of an IPv4 address would be reversible by
//! hashing all 2^32 of them; the server-side key is what makes the token
//! useless to anyone holding only the cache.
//!
//! # Fail-open, deliberately
//!
//! The flag is defence in depth: the admin API still demands a valid,
//! device-bound admin token. If Valkey is unreachable, flags live only in this
//! process's memory, and a restart forgets them.
//!
//! # Not flagging ourselves
//!
//! A submission that carries a valid admin session is not flagged, so an
//! operator who opens `/admin` out of curiosity does not lock themselves out.
//! A shared NAT can still flag an operator through someone else's submission;
//! clear it with `redis-cli --scan --pattern 'admintrap:flag:*' | xargs redis-cli del`
//! (or wait for the TTL).

use std::collections::HashMap;
use std::env;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use axum::{
    extract::{ConnectInfo, Extension, Path},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::auth::AuthService;

type HmacSha256 = Hmac<Sha256>;

/// How long a form submission keeps an address out of the admin API.
const FLAG_TTL: Duration = Duration::from_secs(14 * 24 * 60 * 60);
/// Page loads allowed per window before the address is held (and flagged —
/// a human does not reload a login page seven times a minute).
const PROBES_PER_WINDOW: u32 = 6;
const PROBE_WINDOW: Duration = Duration::from_secs(60);
const PROBE_HOLD: Duration = Duration::from_secs(15 * 60);
/// A failed sign-in that answers instantly is a free oracle for a brute
/// forcer; a real one takes a moment.
const SUBMIT_DELAY: Duration = Duration::from_millis(1400);
/// Bound on every Valkey round trip so a hung cache cannot stall the admin API.
const VALKEY_TIMEOUT: Duration = Duration::from_millis(400);
/// In-memory maps are pruned past this many entries.
const MAX_LOCAL_ENTRIES: usize = 8_000;

const VALKEY_PREFIX: &str = "admintrap:flag:";

#[derive(Debug, Clone)]
struct ProbeWindow {
    window_started_at: Instant,
    hits_in_window: u32,
    blocked_until: Option<Instant>,
}

pub struct AdminTrap {
    probes: Mutex<HashMap<String, ProbeWindow>>,
    /// Flags raised by this process, checked first and used alone when Valkey
    /// is down.
    local_flags: Mutex<HashMap<String, Instant>>,
    valkey: Mutex<Option<redis::aio::MultiplexedConnection>>,
}

impl AdminTrap {
    pub fn new() -> Self {
        Self {
            probes: Mutex::new(HashMap::new()),
            local_flags: Mutex::new(HashMap::new()),
            valkey: Mutex::new(None),
        }
    }

    /// True when this address submitted the trap form within [`FLAG_TTL`].
    pub async fn is_flagged(&self, ip: IpAddr) -> bool {
        let key = visitor_key(ip);
        {
            let mut flags = self.local_flags.lock().await;
            match flags.get(&key) {
                Some(until) if *until > Instant::now() => return true,
                Some(_) => {
                    flags.remove(&key);
                }
                None => {}
            }
        }
        let Some(mut conn) = self.valkey().await else {
            return false;
        };
        let mut cmd = redis::cmd("EXISTS");
        cmd.arg(format!("{VALKEY_PREFIX}{key}"));
        let query = cmd.query_async::<u32>(&mut conn);
        match tokio::time::timeout(VALKEY_TIMEOUT, query).await {
            Ok(Ok(found)) => found > 0,
            _ => {
                self.drop_valkey().await;
                false
            }
        }
    }

    async fn flag(&self, key: &str) {
        let now = Instant::now();
        {
            let mut flags = self.local_flags.lock().await;
            if flags.len() > MAX_LOCAL_ENTRIES {
                flags.retain(|_, until| *until > now);
            }
            flags.insert(key.to_string(), now + FLAG_TTL);
        }
        let Some(mut conn) = self.valkey().await else {
            return;
        };
        let mut cmd = redis::cmd("SET");
        cmd.arg(format!("{VALKEY_PREFIX}{key}"))
            .arg(1)
            .arg("EX")
            .arg(FLAG_TTL.as_secs());
        let query = cmd.query_async::<()>(&mut conn);
        if !matches!(tokio::time::timeout(VALKEY_TIMEOUT, query).await, Ok(Ok(()))) {
            self.drop_valkey().await;
        }
    }

    /// Counts a page load. Returns the remaining hold in seconds once the
    /// address has exceeded [`PROBES_PER_WINDOW`].
    async fn register_probe(&self, key: &str) -> Option<u64> {
        let now = Instant::now();
        let mut probes = self.probes.lock().await;

        if probes.len() > MAX_LOCAL_ENTRIES {
            probes.retain(|_, state| {
                state
                    .blocked_until
                    .map(|until| until > now)
                    .unwrap_or_else(|| now.duration_since(state.window_started_at) <= PROBE_WINDOW)
            });
        }

        let state = probes.entry(key.to_string()).or_insert(ProbeWindow {
            window_started_at: now,
            hits_in_window: 0,
            blocked_until: None,
        });

        if let Some(until) = state.blocked_until {
            if until > now {
                return Some((until - now).as_secs().max(1));
            }
            state.blocked_until = None;
            state.window_started_at = now;
            state.hits_in_window = 0;
        }

        if now.duration_since(state.window_started_at) > PROBE_WINDOW {
            state.window_started_at = now;
            state.hits_in_window = 0;
        }

        state.hits_in_window += 1;
        if state.hits_in_window > PROBES_PER_WINDOW {
            state.blocked_until = Some(now + PROBE_HOLD);
            return Some(PROBE_HOLD.as_secs());
        }
        None
    }

    async fn valkey(&self) -> Option<redis::aio::MultiplexedConnection> {
        let mut slot = self.valkey.lock().await;
        if let Some(conn) = slot.as_ref() {
            return Some(conn.clone());
        }
        let url = env::var("VALKEY_URL")
            .ok()
            .filter(|value| !value.trim().is_empty())?;
        let client = redis::Client::open(url).ok()?;
        let conn = tokio::time::timeout(VALKEY_TIMEOUT, client.get_multiplexed_async_connection())
            .await
            .ok()?
            .ok()?;
        *slot = Some(conn.clone());
        Some(conn)
    }

    async fn drop_valkey(&self) {
        *self.valkey.lock().await = None;
    }
}

/// Key for the HMAC. Domain-separated from every other use of
/// `INTERNAL_SYNC_SECRET` by the message prefix in [`visitor_key`], so these
/// tokens cannot be joined against the free-tools quota keys.
fn secret() -> &'static [u8] {
    static SECRET: OnceLock<Vec<u8>> = OnceLock::new();
    SECRET.get_or_init(|| {
        env::var("ADMIN_TRAP_SECRET")
            .ok()
            .or_else(|| env::var("INTERNAL_SYNC_SECRET").ok())
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(|value| value.into_bytes())
            .unwrap_or_else(|| {
                tracing::warn!(
                    "admin trap: no ADMIN_TRAP_SECRET or INTERNAL_SYNC_SECRET; \
                     flags are forgotten on every restart"
                );
                Uuid::new_v4().as_bytes().to_vec()
            })
    })
}

/// The address as the flag sees it: IPv4 whole, IPv6 by its /64.
fn address_bucket(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => {
                let s = v6.segments();
                format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
            }
        },
    }
}

fn visitor_key(ip: IpAddr) -> String {
    let mut mac = HmacSha256::new_from_slice(secret()).expect("HMAC accepts any key length");
    mac.update(b"admin-trap:");
    mac.update(address_bucket(ip).as_bytes());
    hex::encode(&mac.finalize().into_bytes()[..16])
}

/// Short, log-safe user agent: enough to tell scanners apart, no control
/// characters to forge log lines with.
fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("<none>")
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect()
}

async fn is_admin_session(auth_service: &AuthService, headers: &HeaderMap) -> bool {
    let Ok(token) = crate::extract_auth_token(headers) else {
        return false;
    };
    auth_service
        .get_user_identity(&token)
        .await
        .map(|identity| identity.is_admin)
        .unwrap_or(false)
}

fn no_store(status: StatusCode, html: String) -> Response {
    (
        status,
        [
            (header::CACHE_CONTROL, "no-store, max-age=0"),
            (header::PRAGMA, "no-cache"),
            (
                header::HeaderName::from_static("x-robots-tag"),
                "noindex, nofollow, noarchive",
            ),
        ],
        Html(html),
    )
        .into_response()
}

fn held_response(seconds: u64) -> Response {
    let mut response = no_store(
        StatusCode::TOO_MANY_REQUESTS,
        render(Some(&format!(
            "Too many requests from this network. Try again in {} minutes.",
            seconds.div_ceil(60)
        ))),
    );
    if let Ok(value) = header::HeaderValue::from_str(&seconds.to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

/// `GET /admin`
pub async fn page(
    Extension(trap): Extension<Arc<AdminTrap>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let ip = crate::resolve_client_ip(&headers, addr);
    let key = visitor_key(ip);
    if let Some(seconds) = trap.register_probe(&key).await {
        trap.flag(&key).await;
        tracing::warn!(visitor = &key[..12], ua = %user_agent(&headers), "admin trap: probe burst, held and flagged");
        return held_response(seconds);
    }
    tracing::info!(visitor = &key[..12], ua = %user_agent(&headers), "admin trap: page view");
    no_store(StatusCode::OK, render(None))
}

/// `POST /admin` — the body is never read.
pub async fn submit(
    Extension(trap): Extension<Arc<AdminTrap>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let ip = crate::resolve_client_ip(&headers, addr);
    let key = visitor_key(ip);
    let held = trap.register_probe(&key).await;
    if is_admin_session(&auth_service, &headers).await {
        tracing::info!(visitor = &key[..12], "admin trap: submission from an admin session, not flagged");
    } else {
        trap.flag(&key).await;
        tracing::warn!(visitor = &key[..12], ua = %user_agent(&headers), "admin trap: sign-in attempt, flagged");
    }
    if let Some(seconds) = held {
        return held_response(seconds);
    }
    tokio::time::sleep(SUBMIT_DELAY).await;
    no_store(
        StatusCode::UNAUTHORIZED,
        render(Some("Sign-in failed. Check your credentials and security key, then try again.")),
    )
}

fn known_lang(lang: &str) -> bool {
    matches!(lang.trim().to_ascii_lowercase().as_str(), "en-us" | "pt-br" | "es")
}

/// `GET /{lang}/admin`
pub async fn page_localized(
    Path(lang): Path<String>,
    trap: Extension<Arc<AdminTrap>>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !known_lang(&lang) {
        return StatusCode::NOT_FOUND.into_response();
    }
    page(trap, connect, headers).await
}

/// `POST /{lang}/admin`
pub async fn submit_localized(
    Path(lang): Path<String>,
    trap: Extension<Arc<AdminTrap>>,
    auth_service: Extension<Arc<AuthService>>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !known_lang(&lang) {
        return StatusCode::NOT_FOUND.into_response();
    }
    submit(trap, auth_service, connect, headers).await
}

/// The sign-in page. Script-free, so it works under the site CSP
/// (`script-src 'self'`) and looks the same to a headless scanner as to a
/// browser. `error` is always a fixed string from this module, never input.
fn render(error: Option<&str>) -> String {
    let alert = error
        .map(|message| format!(r#"<p class="alert" role="alert">{message}</p>"#))
        .unwrap_or_default();
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="robots" content="noindex, nofollow">
  <title>Operator sign-in · EpochalQuant</title>
  <style>
    :root {{ color-scheme: dark; }}
    * {{ box-sizing: border-box; }}
    body {{ margin: 0; min-height: 100vh; display: grid; place-items: center; padding: 24px 16px;
      font: 15px/1.5 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
      background: #0a0e13; color: #dbe4ec; }}
    main {{ width: 100%; max-width: 380px; }}
    .brand {{ display: flex; align-items: center; gap: 10px; margin-bottom: 28px; font-weight: 600; letter-spacing: .01em; }}
    .mark {{ width: 28px; height: 28px; border-radius: 7px; background: linear-gradient(140deg, #22c3e6, #0e6f88); }}
    .card {{ background: #10161d; border: 1px solid #1d2731; border-radius: 12px; padding: 28px 24px; }}
    h1 {{ margin: 0 0 4px; font-size: 1.15rem; font-weight: 600; }}
    .sub {{ margin: 0 0 22px; color: #8597a7; font-size: .875rem; }}
    label {{ display: block; margin: 14px 0 6px; font-size: .8rem; color: #9fb0bf; }}
    input {{ width: 100%; padding: 10px 12px; border-radius: 8px; border: 1px solid #263340;
      background: #0b1117; color: #e8eef4; font: inherit; }}
    input:focus {{ outline: 2px solid #22c3e6; outline-offset: 1px; border-color: transparent; }}
    button {{ width: 100%; margin-top: 22px; padding: 11px; border: 0; border-radius: 8px; cursor: pointer;
      background: #22c3e6; color: #04141a; font: inherit; font-weight: 600; }}
    button:hover {{ background: #4fd3f0; }}
    .alert {{ margin: 0 0 18px; padding: 10px 12px; border-radius: 8px; font-size: .85rem;
      background: rgba(239, 96, 96, .1); border: 1px solid rgba(239, 96, 96, .35); color: #f3b0b0; }}
    .foot {{ margin-top: 18px; text-align: center; font-size: .78rem; color: #6b7d8c; }}
  </style>
</head>
<body>
  <main>
    <div class="brand"><span class="mark" aria-hidden="true"></span>EpochalQuant</div>
    <div class="card">
      <h1>Operator sign-in</h1>
      <p class="sub">Restricted to provisioned operators. A registered security key is required.</p>
      {alert}
      <form method="post" autocomplete="off">
        <label for="email">Work email</label>
        <input id="email" name="email" type="email" required>
        <label for="password">Password</label>
        <input id="password" name="password" type="password" required>
        <label for="otp">Authenticator code</label>
        <input id="otp" name="otp" inputmode="numeric" pattern="[0-9]{{6}}" maxlength="6" required>
        <button type="submit">Sign in</button>
      </form>
    </div>
    <p class="foot">Access is monitored. Sessions are bound to the enrolled device.</p>
  </main>
</body>
</html>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn ipv6_is_bucketed_by_64() {
        let a: IpAddr = "2001:db8:1:2:aaaa::1".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:ffff::9".parse().unwrap();
        let c: IpAddr = "2001:db8:1:3::1".parse().unwrap();
        assert_eq!(visitor_key(a), visitor_key(b));
        assert_ne!(visitor_key(a), visitor_key(c));
    }

    #[test]
    fn mapped_ipv4_matches_plain_ipv4() {
        let v4 = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7));
        let mapped = IpAddr::V6(Ipv4Addr::new(203, 0, 113, 7).to_ipv6_mapped());
        assert_eq!(visitor_key(v4), visitor_key(mapped));
    }

    #[test]
    fn key_does_not_contain_the_address() {
        let ip = IpAddr::V6(Ipv6Addr::LOCALHOST);
        let key = visitor_key(ip);
        assert_eq!(key.len(), 32);
        assert!(!key.contains("::"));
    }

    #[tokio::test]
    async fn flag_is_seen_without_valkey() {
        let trap = AdminTrap::new();
        let ip: IpAddr = "198.51.100.4".parse().unwrap();
        assert!(!trap.is_flagged(ip).await);
        trap.flag(&visitor_key(ip)).await;
        assert!(trap.is_flagged(ip).await);
    }

    #[tokio::test]
    async fn probe_burst_is_held() {
        let trap = AdminTrap::new();
        for _ in 0..PROBES_PER_WINDOW {
            assert!(trap.register_probe("k").await.is_none());
        }
        assert!(trap.register_probe("k").await.is_some());
    }

    #[test]
    fn page_has_no_inline_script() {
        let html = render(Some("x"));
        assert!(!html.contains("<script"));
        assert!(html.contains(r#"method="post""#));
    }
}
