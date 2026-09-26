//! Bybit — deep link to the API management page. Supports mainnet and testnet.

use crate::exchange_connect::{ConnectionGuide, Permission};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Mainnet,
    Testnet,
}

const MAINNET_API_KEY_URL: &str = "https://www.bybit.com/app/user/api-management";
const TESTNET_API_KEY_URL: &str = "https://testnet.bybit.com/app/user/api-management";
const HELP_URL: &str = "https://www.bybit.com/en/help-center/article/How-to-create-your-API-key";

pub fn guide(app_name: &str, env: Environment) -> ConnectionGuide {
    let deep_link = match env {
        Environment::Mainnet => MAINNET_API_KEY_URL,
        Environment::Testnet => TESTNET_API_KEY_URL,
    };
    let slug = match env {
        Environment::Mainnet => "bybit",
        Environment::Testnet => "bybit-testnet",
    };
    let mut g = ConnectionGuide::new("Bybit", slug, deep_link, HELP_URL).with_app_label(app_name);
    g.enable_permissions = vec![
        Permission::Read,
        Permission::SpotTrade,
        Permission::FuturesTrade,
    ];
    g.disable_permissions = vec![Permission::Withdraw];
    g.ip_whitelist_hint =
        Some("Required for keys without expiry. Add your server's egress IP(s) here.");
    g.notes = vec![
        "Bybit blocks API key creation for the first 48 hours after registration.",
        "2FA must be active on the account or creation will fail.",
        "Choose \"System-generated\" + \"API Transactions\" — not \"HFT\" or \"Standard Subaccount\".",
        "Bybit shows the secret exactly once; copy it before closing the dialog.",
    ];
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn testnet_url_uses_testnet_subdomain() {
        assert!(guide("Acme", Environment::Testnet)
            .deep_link
            .starts_with("https://testnet."));
        assert!(guide("Acme", Environment::Mainnet)
            .deep_link
            .starts_with("https://www."));
    }
}
