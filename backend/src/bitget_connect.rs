//! Bitget — deep link to the API management page. Requires a user-set Passphrase.
//!
//! Bitget's deep link does survive the login wall: the `from=` query param on
//! `bitget.com/login` is how Bitget itself round-trips users back to the API page
//! after auth, so we can use the bare URL here and let Bitget handle the redirect.

use crate::exchange_connect::{ConnectionGuide, Permission, RequiredField};

const API_KEY_URL: &str = "https://www.bitget.com/account/newapi";
const HELP_URL: &str = "https://www.bitget.com/api-doc/common/quick-start";

pub fn guide(app_name: &str) -> ConnectionGuide {
    let mut g =
        ConnectionGuide::new("Bitget", "bitget", API_KEY_URL, HELP_URL).with_app_label(app_name);
    g.required_fields = vec![
        RequiredField::ApiKey,
        RequiredField::Secret,
        RequiredField::Passphrase,
    ];
    g.enable_permissions = vec![
        Permission::Read,
        Permission::SpotTrade,
        Permission::FuturesTrade,
    ];
    g.disable_permissions = vec![Permission::Withdraw];
    g.ip_whitelist_hint =
        Some("Strongly recommended. Bitget warns of higher risk for keys without IP binding.");
    g.notes = vec![
        "The Passphrase must be 8+ characters, letters and numbers only (no symbols).",
        "Bitget cannot recover a lost Passphrase — recreate the key if it's lost.",
        "Use the \"System-generated\" key type, not \"Self-generated\" (HMAC vs RSA).",
    ];
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_passphrase() {
        assert!(guide("Acme")
            .required_fields
            .contains(&RequiredField::Passphrase));
    }
}
