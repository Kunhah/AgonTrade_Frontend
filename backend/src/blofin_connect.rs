//! BloFin — deep link to the API management page. Requires a user-set Passphrase.
//!
//! BloFin is a futures-only venue: every market is a USDT-margined perpetual,
//! so there is no spot permission to grant and `SpotTrade` is deliberately
//! absent from the enable list.

use crate::exchange_connect::{ConnectionGuide, Permission, RequiredField};

const API_KEY_URL: &str = "https://blofin.com/account/apis";
const HELP_URL: &str = "https://docs.blofin.com/index.html#overview";

pub fn guide(app_name: &str) -> ConnectionGuide {
    let mut g =
        ConnectionGuide::new("BloFin", "blofin", API_KEY_URL, HELP_URL).with_app_label(app_name);
    g.required_fields = vec![
        RequiredField::ApiKey,
        RequiredField::Secret,
        RequiredField::Passphrase,
    ];
    // No SpotTrade: BloFin lists no spot market.
    g.enable_permissions = vec![Permission::Read, Permission::FuturesTrade];
    g.disable_permissions = vec![Permission::Withdraw];
    g.ip_whitelist_hint =
        Some("Strongly recommended. BloFin lets you bind a key to specific IPs on creation.");
    g.notes = vec![
        "BloFin shows the Secret Key once, at creation — copy it before closing the dialog.",
        "The Passphrase is chosen by you when creating the key; BloFin cannot recover it.",
        "Keep the account in one-way (net) position mode — hedge mode is not supported.",
        "Every BloFin market is a USDT-margined perpetual; there is no spot trading.",
    ];
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_passphrase() {
        assert!(
            guide("Acme")
                .required_fields
                .contains(&RequiredField::Passphrase)
        );
    }

    #[test]
    fn does_not_request_spot_permission() {
        // BloFin has no spot market; asking for it would confuse users looking
        // for a checkbox that doesn't exist.
        let g = guide("Acme");
        assert!(!g.enable_permissions.contains(&Permission::SpotTrade));
        assert!(g.enable_permissions.contains(&Permission::FuturesTrade));
    }
}
