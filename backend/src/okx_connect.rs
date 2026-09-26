//! OKX — deep link to the API management page. Requires a user-set Passphrase.

use crate::exchange_connect::{ConnectionGuide, Permission, RequiredField};

const API_KEY_URL: &str = "https://www.okx.com/account/my-api";
const HELP_URL: &str = "https://www.okx.com/en-us/help/api-faq";

pub fn guide(app_name: &str) -> ConnectionGuide {
    let mut g = ConnectionGuide::new("OKX", "okx", API_KEY_URL, HELP_URL).with_app_label(app_name);
    g.required_fields = vec![
        RequiredField::ApiKey,
        RequiredField::Secret,
        RequiredField::Passphrase,
    ];
    g.enable_permissions = vec![Permission::Read, Permission::SpotTrade];
    g.disable_permissions = vec![Permission::Withdraw];
    g.ip_whitelist_hint =
        Some("Recommended — OKX requires the IP allowlist for production API trading.");
    g.notes = vec![
        "The Passphrase is set by YOU at creation time and cannot be viewed later. Lose it = recreate the key.",
        "Select \"Trade\" as the purpose; \"Read\" alone won't allow order placement.",
        "All three of {API key, Secret, Passphrase} are required for every signed request.",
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
