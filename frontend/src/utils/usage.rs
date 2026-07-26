#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

//! Shared parsing + formatting for the tier-usage snapshot (`GET /api/tier/usage`).
//!
//! Both the Profile page and the Dashboard's "Plan usage" panel render this. They used to
//! each carry their own copy of the key list, and each copy listed only 8 of the metered
//! limits — so a user could be blocked by a quota (Monte Carlo runs, ML training, connected
//! exchanges, monthly traded volume) that no screen ever showed. The key list now lives here
//! once, and the backend (`EpochalQuant_Bot/src/api/free_tier.rs::get_free_tier_usage`) emits
//! every limit `TierLimits` actually enforces.
//!
//! Each entry declares the window it resets on, because the three kinds behave differently:
//!
//! | window       | resets                          | example                     |
//! |--------------|---------------------------------|-----------------------------|
//! | `daily`      | rolling 24h, at `resets_at`     | API calls, backtests        |
//! | `monthly`    | 30-day window, `volume_resets_at` | traded notional           |
//! | `concurrent` | never — frees when you delete   | active bots, exchanges      |
//!
//! Printing "resets at <date>" against a concurrent cap would be a lie: deleting a bot is the
//! only thing that gives the slot back.

use serde_json::Value;

use crate::i18n::{t, Language};

/// Which clock an entry's quota comes back on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageWindow {
    /// Rolling 24-hour counter.
    #[default]
    Daily,
    /// Rolling 30-day counter (traded volume).
    Monthly,
    /// A standing cap. Frees up only when the user removes something.
    Concurrent,
}

impl UsageWindow {
    fn from_str(value: &str) -> Self {
        match value {
            "monthly" => Self::Monthly,
            "concurrent" => Self::Concurrent,
            _ => Self::Daily,
        }
    }
}

/// How the numbers should be rendered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageKind {
    /// Plain counts ("6 of 10 left").
    #[default]
    Count,
    /// USD amounts ("$74,000 of $100,000 left").
    Usd,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageMetric {
    pub label: &'static str,
    pub used: f64,
    /// `None` = genuinely uncapped (enterprise contract / tier 6+). Rendered as "Unlimited",
    /// never as "0 left" — those two mean the opposite thing to a user.
    pub limit: Option<f64>,
    pub kind: UsageKind,
    pub window: UsageWindow,
}

impl UsageMetric {
    /// Quota still available. Clamped at zero: the backend counters can overshoot a limit
    /// slightly (a limit lowered mid-window, or a concurrent cap reduced by an admin), and
    /// "-3 left" is worse than useless.
    pub fn remaining(&self) -> Option<f64> {
        self.limit.map(|limit| (limit - self.used).max(0.0))
    }

    /// True when the plan doesn't include this feature at all (limit of zero), which reads
    /// very differently from "you've used it all up".
    pub fn not_included(&self) -> bool {
        self.limit == Some(0.0)
    }

    /// 0.0–1.0 fill for a progress bar. `None` when unlimited or not included.
    pub fn fraction_used(&self) -> Option<f64> {
        match self.limit {
            Some(limit) if limit > 0.0 => Some((self.used / limit).clamp(0.0, 1.0)),
            _ => None,
        }
    }

    /// "6 of 10 left" / "$74,000 of $100,000 left" / "Unlimited" / "Not in your plan".
    pub fn headline(&self, lang: Language) -> String {
        if self.not_included() {
            return t(lang, "usage.not_included").to_string();
        }
        let Some(remaining) = self.remaining() else {
            return t(lang, "usage.unlimited").to_string();
        };
        let limit = self.limit.unwrap_or_default();
        format!(
            "{} / {} {}",
            self.format_amount(remaining),
            self.format_amount(limit),
            t(lang, "usage.remaining"),
        )
    }

    /// "4 used today" — the counterpart to `headline`, so both halves of the ratio are
    /// legible without mental arithmetic.
    pub fn used_line(&self, lang: Language) -> String {
        format!(
            "{} {}",
            self.format_amount(self.used),
            t(lang, "usage.used"),
        )
    }

    fn format_amount(&self, value: f64) -> String {
        match self.kind {
            UsageKind::Count => format_thousands(value.round() as i64),
            UsageKind::Usd => format!("${}", format_thousands(value.round() as i64)),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageSnapshot {
    pub tier_label: String,
    /// UTC midnight tonight — when every `Daily` counter goes back to zero.
    pub resets_at: Option<String>,
    /// End of the current 30-day volume window.
    pub volume_resets_at: Option<String>,
    pub items: Vec<UsageMetric>,
}

impl UsageSnapshot {
    /// The reset caption for one entry: a date for windowed quotas, an explanation for
    /// concurrent caps, and nothing at all for entries the plan doesn't include.
    pub fn reset_caption(&self, lang: Language, metric: &UsageMetric) -> Option<String> {
        if metric.not_included() || metric.limit.is_none() {
            return None;
        }
        match metric.window {
            UsageWindow::Concurrent => Some(t(lang, "usage.resets_concurrent").to_string()),
            UsageWindow::Daily => self
                .resets_at
                .as_deref()
                .map(|raw| format!("{} {}", t(lang, "usage.resets_at"), format_reset_stamp(raw))),
            UsageWindow::Monthly => self
                .volume_resets_at
                .as_deref()
                .map(|raw| format!("{} {}", t(lang, "usage.resets_at"), format_reset_stamp(raw))),
        }
    }
}

/// Every metric the endpoint can return, in display order. `(json key, i18n key)`.
///
/// Order is deliberate: the limits people actually hit (bots, volume, research runs) lead;
/// the plumbing counters (API calls, market data, websockets) trail.
const USAGE_KEYS: &[(&str, &str)] = &[
    ("active_bots", "usage.item.active_bots"),
    ("monthly_volume_usd", "usage.item.monthly_volume"),
    ("trading_calls", "usage.item.trade_calls"),
    ("backtests_today", "usage.item.backtests"),
    ("monte_carlo_today", "usage.item.monte_carlo"),
    ("exchanges", "usage.item.exchanges"),
    ("datasets", "usage.item.datasets"),
    ("copy_trading_wallets", "usage.item.copy_wallets"),
    ("limit_orders", "usage.item.limit_orders"),
    ("dca_strategies", "usage.item.dca_strategies"),
    ("sniper_configs", "usage.item.sniper_configs"),
    ("portfolio_sources", "usage.item.portfolio_sources"),
    ("ml_train_today", "usage.item.ml_train"),
    ("ml_predict_today", "usage.item.ml_predict"),
    ("api_calls_today", "usage.item.api_calls"),
    ("market_data_today", "usage.item.market_data"),
    ("websocket_connections", "usage.item.websockets"),
];

/// Sentinel the backend uses for "effectively unlimited" (Enterprise `max_exchanges`, and
/// `i64::MAX` dataset counts). Anything at or above this is reported as uncapped rather than
/// printed as a nonsense number.
const UNLIMITED_THRESHOLD: f64 = 999_999.0;

pub fn parse_usage_snapshot(lang: Language, value: &Value) -> UsageSnapshot {
    let mut items = Vec::new();
    if let Some(usage) = value.get("usage").and_then(Value::as_object) {
        for (key, label_key) in USAGE_KEYS.iter().copied() {
            let Some(entry) = usage.get(key) else {
                continue;
            };
            let window = entry
                .get("window")
                .and_then(Value::as_str)
                .map(UsageWindow::from_str)
                .unwrap_or_default();

            // Volume ships as decimal strings under `used_usd`/`limit_usd` so no precision is
            // lost in transit; everything else is a plain integer count.
            let (used, limit, kind) = if key == "monthly_volume_usd" {
                (
                    entry.get("used_usd").and_then(json_to_f64).unwrap_or(0.0),
                    entry.get("limit_usd").and_then(json_to_f64),
                    UsageKind::Usd,
                )
            } else {
                (
                    entry.get("used").and_then(json_to_f64).unwrap_or(0.0),
                    entry.get("limit").and_then(json_to_f64),
                    UsageKind::Count,
                )
            };

            let limit = limit.filter(|value| *value < UNLIMITED_THRESHOLD);

            items.push(UsageMetric {
                label: t(lang, leak_key(label_key)),
                used,
                limit,
                kind,
                window,
            });
        }
    }

    UsageSnapshot {
        tier_label: value
            .get("tier")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        resets_at: value
            .get("resets_at")
            .and_then(Value::as_str)
            .map(str::to_string),
        volume_resets_at: value
            .get("volume_resets_at")
            .and_then(Value::as_str)
            .map(str::to_string),
        items,
    }
}

/// `t()` takes `&'static str`, and `USAGE_KEYS` is a `&'static` table, so this is a no-op
/// widening rather than an actual leak.
fn leak_key(key: &'static str) -> &'static str {
    key
}

fn json_to_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse::<f64>().ok(),
        _ => None,
    }
}

/// `2026-07-24T00:00:00Z` → `2026-07-24 00:00 UTC`. Deliberately not localized to the
/// viewer's timezone: the server resets on UTC boundaries, and showing a local time that
/// doesn't match when the counter actually rolls over causes support tickets.
pub fn format_reset_stamp(raw: &str) -> String {
    let trimmed = raw.trim_end_matches('Z');
    match trimmed.split_once('T') {
        Some((date, time)) => {
            let hhmm = time.get(..5).unwrap_or(time);
            format!("{date} {hhmm} UTC")
        }
        None => raw.to_string(),
    }
}

/// 1234567 → "1,234,567". Grouping only; no locale-specific separators, matching how prices
/// are already rendered elsewhere on these screens.
fn format_thousands(value: i64) -> String {
    let negative = value < 0;
    let digits = value.abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if negative { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn thousands_grouping() {
        assert_eq!(format_thousands(0), "0");
        assert_eq!(format_thousands(999), "999");
        assert_eq!(format_thousands(1_000), "1,000");
        assert_eq!(format_thousands(1_234_567), "1,234,567");
        assert_eq!(format_thousands(-4_500), "-4,500");
    }

    #[test]
    fn reset_stamp_is_readable_and_stays_utc() {
        assert_eq!(
            format_reset_stamp("2026-07-24T00:00:00Z"),
            "2026-07-24 00:00 UTC"
        );
        // Anything unparseable passes through rather than rendering an empty caption.
        assert_eq!(format_reset_stamp("unknown"), "unknown");
    }

    #[test]
    fn remaining_never_goes_negative() {
        let metric = UsageMetric {
            label: "Bots",
            used: 12.0,
            limit: Some(10.0),
            kind: UsageKind::Count,
            window: UsageWindow::Concurrent,
        };
        assert_eq!(metric.remaining(), Some(0.0));
        assert_eq!(metric.fraction_used(), Some(1.0));
    }

    #[test]
    fn zero_limit_is_not_included_rather_than_exhausted() {
        let metric = UsageMetric {
            label: "ML training",
            used: 0.0,
            limit: Some(0.0),
            kind: UsageKind::Count,
            window: UsageWindow::Daily,
        };
        assert!(metric.not_included());
        assert_eq!(metric.fraction_used(), None);
    }

    #[test]
    fn sentinel_limits_parse_as_unlimited() {
        let snapshot = parse_usage_snapshot(
            Language::EnUs,
            &json!({
                "tier": "Enterprise",
                "usage": {
                    "exchanges": { "used": 4, "limit": 999_999, "window": "concurrent" },
                },
                "resets_at": "2026-07-24T00:00:00Z",
            }),
        );
        let exchanges = snapshot.items.first().expect("exchanges entry");
        assert_eq!(exchanges.limit, None);
        assert_eq!(exchanges.remaining(), None);
        // No reset caption for an uncapped entry — there is nothing to reset.
        assert_eq!(snapshot.reset_caption(Language::EnUs, exchanges), None);
    }

    #[test]
    fn volume_reads_its_own_window_and_stamp() {
        let snapshot = parse_usage_snapshot(
            Language::EnUs,
            &json!({
                "tier": "Pro",
                "usage": {
                    "monthly_volume_usd": {
                        "used_usd": "26000",
                        "limit_usd": "100000",
                        "enforced": true,
                        "window": "monthly",
                    },
                },
                "resets_at": "2026-07-24T00:00:00Z",
                "volume_resets_at": "2026-08-11T09:30:00Z",
            }),
        );
        let volume = snapshot.items.first().expect("volume entry");
        assert_eq!(volume.kind, UsageKind::Usd);
        assert_eq!(volume.remaining(), Some(74_000.0));
        assert!(volume.headline(Language::EnUs).starts_with("$74,000 / $100,000"));
        // Monthly window must use `volume_resets_at`, not the daily midnight stamp.
        let caption = snapshot
            .reset_caption(Language::EnUs, volume)
            .expect("caption");
        assert!(caption.contains("2026-08-11"), "got {caption}");
    }

    #[test]
    fn concurrent_caps_do_not_claim_a_reset_date() {
        let snapshot = parse_usage_snapshot(
            Language::EnUs,
            &json!({
                "tier": "Free",
                "usage": { "active_bots": { "used": 2, "limit": 3, "window": "concurrent" } },
                "resets_at": "2026-07-24T00:00:00Z",
            }),
        );
        let bots = snapshot.items.first().expect("bots entry");
        let caption = snapshot.reset_caption(Language::EnUs, bots).expect("caption");
        assert!(!caption.contains("2026-07-24"), "got {caption}");
    }

    #[test]
    fn unknown_keys_are_skipped_and_order_follows_the_table() {
        let snapshot = parse_usage_snapshot(
            Language::EnUs,
            &json!({
                "tier": "Basic",
                "usage": {
                    "api_calls_today": { "used": 5, "limit": 800, "window": "daily" },
                    "active_bots": { "used": 1, "limit": 6, "window": "concurrent" },
                    "something_new": { "used": 1, "limit": 2, "window": "daily" },
                },
                "resets_at": "2026-07-24T00:00:00Z",
            }),
        );
        assert_eq!(snapshot.items.len(), 2);
        // `active_bots` precedes `api_calls_today` in USAGE_KEYS regardless of JSON order.
        assert_eq!(snapshot.items[0].label, t(Language::EnUs, "usage.item.active_bots"));
    }
}
