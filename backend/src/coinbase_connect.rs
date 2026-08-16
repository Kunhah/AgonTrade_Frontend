//! Coinbase — OAuth-flow guide. Pairs with `coinbase_oauth.rs`.
//!
//! Unlike the manual-key exchanges in the sibling `*_connect.rs` files, Coinbase
//! exposes a public OAuth2 flow that mints the credential for us. So the `deep_link`
//! here is **your own backend's authorize route** (default `/api/exchanges/coinbase/connect`),
//! which 302s the user to Coinbase. The frontend renders this with no checklist —
//! just a "Connect with Coinbase" button.

use crate::exchange_connect::ConnectionGuide;

const HELP_URL: &str = "https://docs.cdp.coinbase.com/coinbase-app/oauth2-integration/integrations";

/// `authorize_path` is the path on your backend that starts the OAuth flow. Pass
/// `"/api/exchanges/coinbase/connect"` (or whatever you mount the route at) so the
/// link resolves correctly through your reverse proxy.
pub fn guide(app_name: &str, authorize_path: &'static str) -> ConnectionGuide {
    ConnectionGuide::new("Coinbase", "coinbase", authorize_path, HELP_URL)
        .with_app_label(app_name)
        .oauth()
}
