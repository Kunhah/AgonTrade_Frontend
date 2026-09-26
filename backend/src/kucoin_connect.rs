//! KuCoin — deep link to the API management page. Requires a user-set Passphrase.

use crate::exchange_connect::{ConnectionGuide, Permission, RequiredField};

const API_KEY_URL: &str = "https://www.kucoin.com/account/api";
const HELP_URL: &str = "https://www.kucoin.com/support/360015102174";

pub fn guide(app_name: &str) -> ConnectionGuide {
    let mut g =
        ConnectionGuide::new("KuCoin", "kucoin", API_KEY_URL, HELP_URL).with_app_label(app_name);
    g.required_fields = vec![
        RequiredField::ApiKey,
        RequiredField::Secret,
        RequiredField::Passphrase,
    ];
    g.enable_permissions = vec![Permission::Read, Permission::SpotTrade];
    g.disable_permissions = vec![Permission::Withdraw];
    g.ip_whitelist_hint =
        Some("Strongly recommended. KuCoin restricts trade permissions for unrestricted IPs.");
    g.notes = vec![
        "The Passphrase is set by YOU at creation time — choose something memorable but unguessable; KuCoin cannot recover it.",
        "Use the \"General\" key type for spot/margin trading bots; the \"Trade\" key is for high-frequency only.",
    ];
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_passphrase() {
        let g = guide("Acme");
        assert!(g.required_fields.contains(&RequiredField::Passphrase));
    }
}
