//! Kraken — deep link to the API key page.
//!
//! Kraken has two web UIs: the legacy classic dashboard (kraken.com/u/...) and the
//! newer Kraken Pro app (pro.kraken.com/app/...) which is now the default for most
//! users. We default to Pro and expose the classic URL as a fallback.

use crate::exchange_connect::{ConnectionGuide, Permission};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Pro,
    Classic,
}

const PRO_API_KEY_URL: &str = "https://pro.kraken.com/app/settings/api";
const CLASSIC_API_KEY_URL: &str = "https://www.kraken.com/u/security/api";
const HELP_URL: &str = "https://support.kraken.com/articles/360000919966-how-to-create-an-api-key";

pub fn guide(app_name: &str, surface: Surface) -> ConnectionGuide {
    let deep_link = match surface {
        Surface::Pro => PRO_API_KEY_URL,
        Surface::Classic => CLASSIC_API_KEY_URL,
    };
    let slug = match surface {
        Surface::Pro => "kraken",
        Surface::Classic => "kraken-classic",
    };
    let mut g = ConnectionGuide::new("Kraken", slug, deep_link, HELP_URL).with_app_label(app_name);
    // Kraken uses verbose permission names like "Query Funds", "Modify Orders" — the
    // coarse Read/SpotTrade map cleanly onto its grouping.
    g.enable_permissions = vec![Permission::Read, Permission::SpotTrade];
    g.disable_permissions = vec![Permission::Withdraw];
    g.ip_whitelist_hint =
        Some("Recommended. Kraken also supports time-bounded keys (\"Key Expiration\").");
    g.notes = vec![
        "Kraken lets you set a Query Start/End date — leave it open unless you specifically need a window.",
        "Save the private key the moment it's shown — Kraken does not display it again.",
    ];
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_surfaces_point_to_kraken() {
        assert!(guide("Acme", Surface::Pro).deep_link.contains("kraken.com"));
        assert!(guide("Acme", Surface::Classic)
            .deep_link
            .contains("kraken.com"));
    }
}
