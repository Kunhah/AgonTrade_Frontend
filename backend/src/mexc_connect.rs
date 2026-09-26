//! MEXC — deep link to the OpenAPI page.

use crate::exchange_connect::{ConnectionGuide, Permission};

const API_KEY_URL: &str = "https://www.mexc.com/user/openapi";
const HELP_URL: &str = "https://www.mexc.com/support/articles/360055933652";

pub fn guide(app_name: &str) -> ConnectionGuide {
    let mut g =
        ConnectionGuide::new("MEXC", "mexc", API_KEY_URL, HELP_URL).with_app_label(app_name);
    g.enable_permissions = vec![Permission::Read, Permission::SpotTrade];
    g.disable_permissions = vec![Permission::Withdraw];
    g.ip_whitelist_hint = Some("Recommended. MEXC lets you bind up to several IPs per key.");
    g.notes = vec![
        "MEXC requires KYC completion before API key creation is enabled.",
        "Use the \"Spot Account\" key type for bots placing market/limit orders.",
    ];
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_link_is_mexc() {
        assert!(guide("Acme").deep_link.starts_with("https://www.mexc.com/"));
    }
}
