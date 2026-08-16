//! Shared types for exchange "deep-link" connect flows.
//!
//! Each per-exchange module (`binance_connect`, `kraken_connect`, …) returns a
//! [`ConnectionGuide`] that the UI can render uniformly: a button that opens
//! `deep_link` in a new tab, plus a checklist showing the right permissions, the
//! fields the user will need to paste back, and any IP-whitelist hint.
//!
//! # Why "deep link" and not OAuth
//!
//! Only Coinbase (in this project's set) exposes a public OAuth2 flow for non-partners
//! — see `coinbase_oauth.rs`. The other exchanges restrict OAuth/broker key minting to
//! approved partner programs (Binance Link, OKX Broker, KuCoin Broker, Bybit Broker,
//! Bitget Broker, MEXC Affiliate). Until those approvals exist, the realistic UX win is
//! to land the user on the exact API-creation page with a clear checklist of what to
//! tick — the same value proposition without the partnership paperwork.
//!
//! # Portability
//!
//! This file plus any single `*_connect.rs` is enough to lift one exchange's guide
//! into another project. No web-framework coupling, no crate-internal deps.

use serde::{Deserialize, Serialize};

/// What kind of "Connect" button the UI should render.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectFlow {
    /// User opens `deep_link` on the exchange, creates the key by hand, pastes the
    /// API key / secret / (passphrase) back into your app. The checklist applies.
    ManualKey,
    /// `deep_link` is YOUR backend route (e.g. `/api/exchanges/coinbase/connect`)
    /// that 302s the user to the exchange's OAuth consent screen. The exchange
    /// redirects back to your callback, which persists the credential. The checklist
    /// is not shown — there's nothing for the user to copy.
    // Explicit rename: `rename_all = "snake_case"` would turn `OAuth` into `o_auth`
    // because the snake-case heuristic splits CamelCase on every uppercase boundary.
    // `oauth` is the conventional wire spelling.
    #[serde(rename = "oauth")]
    OAuth,
}

/// Render this as a help panel next to the "Connect" button on each exchange tile.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConnectionGuide {
    /// Display name (e.g. "Binance", "OKX").
    pub exchange: &'static str,
    /// Stable kebab-case identifier — what the frontend sends in the route path.
    pub slug: &'static str,
    /// How the UI should treat the Connect button.
    pub flow: ConnectFlow,
    /// For `ManualKey`: URL on the exchange. For `OAuth`: your backend's authorize
    /// route. Either way, the frontend just opens it in a new tab.
    pub deep_link: &'static str,
    /// Suggested value for the "API key label/name" field on the exchange side.
    /// Composed from the caller's `app_name` so this stays project-agnostic.
    pub suggested_label: String,
    /// What the user must copy back into your app after creation.
    pub required_fields: Vec<RequiredField>,
    /// Permissions to enable — render as a green checklist.
    pub enable_permissions: Vec<Permission>,
    /// Permissions to leave OFF — render as a red "do not enable" list.
    /// Always includes `Withdraw` for safety.
    pub disable_permissions: Vec<Permission>,
    /// One-line hint about IP allowlisting. `None` if the exchange doesn't support it.
    pub ip_whitelist_hint: Option<&'static str>,
    /// The exchange's own "how to create an API key" help article.
    pub help_url: &'static str,
    /// Per-exchange gotchas worth surfacing inline (e.g. "Bybit hides the secret after
    /// the first view"). Render as bullet points.
    pub notes: Vec<&'static str>,
}

/// Which credential fields the user will paste back into your app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequiredField {
    ApiKey,
    Secret,
    /// User-chosen secret set at creation time. Coinbase, KuCoin, OKX, Bitget use this.
    Passphrase,
}

/// A coarse-grained permission as it appears on the exchange's UI. The exact label
/// differs per exchange (e.g. "Spot Trade" vs "Spot & Margin Trade") — the calling UI
/// can map these to the exchange's exact wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Read,
    SpotTrade,
    MarginTrade,
    FuturesTrade,
    /// Internal asset transfers between sub-accounts / wallets. Some bots need this.
    UniversalTransfer,
    /// Should always be disabled for a trading-bot key.
    Withdraw,
}

impl ConnectionGuide {
    /// Common builder shortcut so each exchange file stays terse. Defaults to
    /// [`ConnectFlow::ManualKey`] — call [`Self::oauth`] to switch.
    pub fn new(
        exchange: &'static str,
        slug: &'static str,
        deep_link: &'static str,
        help_url: &'static str,
    ) -> Self {
        Self {
            exchange,
            slug,
            flow: ConnectFlow::ManualKey,
            deep_link,
            suggested_label: format!("{exchange} bot"),
            required_fields: vec![RequiredField::ApiKey, RequiredField::Secret],
            enable_permissions: vec![Permission::Read, Permission::SpotTrade],
            disable_permissions: vec![Permission::Withdraw],
            ip_whitelist_hint: None,
            help_url,
            notes: vec![],
        }
    }

    /// Flip the guide into the OAuth flow. The caller paste-and-checklist fields are
    /// cleared because the user never sees them.
    pub fn oauth(mut self) -> Self {
        self.flow = ConnectFlow::OAuth;
        self.required_fields = vec![];
        self.enable_permissions = vec![];
        self.disable_permissions = vec![];
        self.ip_whitelist_hint = None;
        self
    }

    /// Replace the default `"<exchange> bot"` label with `"<app_name> — <exchange>"`.
    pub fn with_app_label(mut self, app_name: &str) -> Self {
        self.suggested_label = format!("{app_name} — {}", self.exchange);
        self
    }
}
