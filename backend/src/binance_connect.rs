//! Binance — deep link to the API management page.
//!
//! Binance does **not** expose a public deep-link with pre-filled label/permissions.
//! The "Fast API create" endpoint in [Binance Link](https://developers.binance.com/docs/binance_link/link-and-trade/fast-api/create-api-key)
//! is part of the broker partner program (approval required) and is not what this
//! module does. Here we just land the user on the right page; the structured guide
//! tells the UI what to tell them to tick.
//!
//! Verified pages (see `WebSearch` in commit history): global at binance.com, US split
//! brand at binance.us.

use crate::exchange_connect::{ConnectionGuide, Permission};

/// Region matters: Binance Global and Binance.US are legally separate brands with
/// different domains, account systems, and API endpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Global,
    US,
}

const GLOBAL_API_KEY_URL: &str = "https://www.binance.com/en/my/settings/api-management";
const US_API_KEY_URL: &str = "https://www.binance.us/usercenter/settings/api-management";
const GLOBAL_HELP_URL: &str = "https://www.binance.com/en/support/faq/360002502072";
const US_HELP_URL: &str =
    "https://support.binance.us/en/articles/9842800-how-to-create-an-api-key-on-binance-us";

pub fn guide(app_name: &str, region: Region) -> ConnectionGuide {
    let (deep_link, help_url) = match region {
        Region::Global => (GLOBAL_API_KEY_URL, GLOBAL_HELP_URL),
        Region::US => (US_API_KEY_URL, US_HELP_URL),
    };
    let slug = match region {
        Region::Global => "binance",
        Region::US => "binance-us",
    };
    let mut g = ConnectionGuide::new("Binance", slug, deep_link, help_url).with_app_label(app_name);
    g.enable_permissions = vec![Permission::Read, Permission::SpotTrade];
    g.disable_permissions = vec![Permission::Withdraw, Permission::UniversalTransfer];
    g.ip_whitelist_hint =
        Some("Recommended. Without an IP allowlist, Binance restricts new keys to read-only.");
    g.notes = vec![
        "Binance requires 2FA to be active and a non-zero Spot Wallet balance before allowing key creation.",
        "Use \"System-generated\" (HMAC) keys unless you specifically need Ed25519/RSA.",
        "The secret is shown only once at creation — copy it before closing the screen.",
    ];
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_link_matches_region() {
        assert!(guide("Acme", Region::Global)
            .deep_link
            .contains("binance.com"));
        assert!(guide("Acme", Region::US).deep_link.contains("binance.us"));
    }

    #[test]
    fn withdraw_is_always_disabled() {
        let g = guide("Acme", Region::Global);
        assert!(g.disable_permissions.contains(&Permission::Withdraw));
        assert!(!g.enable_permissions.contains(&Permission::Withdraw));
    }
}
