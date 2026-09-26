//! Axum route for `GET /api/exchanges/{slug}/connect-guide`.
//!
//! Project-specific glue (axum + the app name) — kept separate from the per-exchange
//! `*_connect.rs` files so those stay portable. The slug → guide dispatcher is the
//! one place the supported exchange list lives.

use axum::{
    extract::Path,
    http::{HeaderMap, StatusCode},
    response::Json,
};
use serde_json::Value;

use crate::exchange_connect::ConnectionGuide;
use crate::extract_auth_token;
use crate::{
    binance_connect, bitget_connect, blofin_connect, bybit_connect, coinbase_connect,
    kraken_connect, kucoin_connect, mexc_connect, okx_connect,
};

/// Pre-filled in the suggested label on each guide. Picked once here so the per-exchange
/// files stay project-agnostic.
const APP_NAME: &str = "EpochalQuant";

/// Where the Coinbase OAuth start route is mounted. Keep in sync with main.rs if it
/// ever changes (no route mounted yet — see coinbase_oauth.rs example block).
const COINBASE_AUTHORIZE_PATH: &str = "/api/exchanges/coinbase/connect";

/// Resolve a slug to a guide, or `None` if the slug isn't supported.
pub fn guide_for(slug: &str) -> Option<ConnectionGuide> {
    Some(match slug {
        "binance" => binance_connect::guide(APP_NAME, binance_connect::Region::Global),
        "binance-us" => binance_connect::guide(APP_NAME, binance_connect::Region::US),
        "kraken" => kraken_connect::guide(APP_NAME, kraken_connect::Surface::Pro),
        "kraken-classic" => kraken_connect::guide(APP_NAME, kraken_connect::Surface::Classic),
        "kucoin" => kucoin_connect::guide(APP_NAME),
        "okx" => okx_connect::guide(APP_NAME),
        "bybit" => bybit_connect::guide(APP_NAME, bybit_connect::Environment::Mainnet),
        "bybit-testnet" => bybit_connect::guide(APP_NAME, bybit_connect::Environment::Testnet),
        "mexc" => mexc_connect::guide(APP_NAME),
        "bitget" => bitget_connect::guide(APP_NAME),
        "blofin" => blofin_connect::guide(APP_NAME),
        "coinbase" => coinbase_connect::guide(APP_NAME, COINBASE_AUTHORIZE_PATH),
        _ => return None,
    })
}

/// `GET /api/exchanges/{slug}/connect-guide`
///
/// Authenticated (matches the /api/brokers pattern) — the response isn't sensitive
/// but the rest of `/api/*` requires a token, and it scopes audit logs to a user.
pub async fn connect_guide_handler(
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    let _token = extract_auth_token(&headers)?;
    let guide = guide_for(&slug).ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(
        serde_json::to_value(guide).expect("ConnectionGuide is always serializable"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange_connect::{ConnectFlow, Permission};

    /// Every documented slug resolves — guards against typos when adding exchanges.
    #[test]
    fn every_supported_slug_resolves() {
        for slug in [
            "binance",
            "binance-us",
            "kraken",
            "kraken-classic",
            "kucoin",
            "okx",
            "bybit",
            "bybit-testnet",
            "mexc",
            "bitget",
            "blofin",
            "coinbase",
        ] {
            let g = guide_for(slug).unwrap_or_else(|| panic!("slug {slug} did not resolve"));
            assert_eq!(g.slug, slug, "slug round-trip mismatch for {slug}");
            assert!(
                g.deep_link.starts_with("http") || g.deep_link.starts_with('/'),
                "deep_link should be a URL or backend path for {slug}"
            );
        }
    }

    #[test]
    fn unknown_slug_returns_none() {
        assert!(guide_for("ftx").is_none());
        assert!(guide_for("").is_none());
    }

    #[test]
    fn manual_key_exchanges_disable_withdraw() {
        for slug in [
            "binance", "kraken", "kucoin", "okx", "bybit", "mexc", "bitget",
        ] {
            let g = guide_for(slug).unwrap();
            assert_eq!(
                g.flow,
                ConnectFlow::ManualKey,
                "{slug} should be manual-key"
            );
            assert!(
                g.disable_permissions.contains(&Permission::Withdraw),
                "{slug} must explicitly disable Withdraw"
            );
        }
    }

    /// Locks in the JSON shape the frontend consumes. If a field or enum-variant name
    /// changes, this test fails and the frontend bug is caught before it ships.
    #[test]
    fn binance_serializes_with_snake_case_enums() {
        let g = guide_for("binance").unwrap();
        let json = serde_json::to_value(&g).unwrap();
        assert_eq!(json["flow"], "manual_key");
        // Locks in the wire spelling — bare snake_case would produce "o_auth".
        let coinbase = guide_for("coinbase").unwrap();
        let cb_json = serde_json::to_value(&coinbase).unwrap();
        assert_eq!(
            cb_json["flow"], "oauth",
            "OAuth wire format must be \"oauth\", not \"o_auth\""
        );
        assert_eq!(json["slug"], "binance");
        assert_eq!(
            json["required_fields"],
            serde_json::json!(["api_key", "secret"])
        );
        assert!(json["enable_permissions"]
            .as_array()
            .unwrap()
            .contains(&serde_json::Value::from("spot_trade")));
        assert!(json["disable_permissions"]
            .as_array()
            .unwrap()
            .contains(&serde_json::Value::from("withdraw")));
    }

    #[test]
    fn coinbase_is_oauth_and_points_at_backend_route() {
        let g = guide_for("coinbase").unwrap();
        assert_eq!(g.flow, ConnectFlow::OAuth);
        assert!(
            g.deep_link.starts_with('/'),
            "OAuth deep_link should be a backend route"
        );
        assert!(
            g.required_fields.is_empty(),
            "OAuth flow has nothing for the user to paste"
        );
    }
}
