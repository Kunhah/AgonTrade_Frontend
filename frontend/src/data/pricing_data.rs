//! Shared subscription tier definitions.
//!
//! Both the register flow (`pages::register`) and the public pricing page
//! (`pages::pricing`) render the same set of tiers. Keeping the list here avoids
//! duplicating the i18n keys / featured flags / accents in two places.

/// A single subscription tier option, described purely via i18n keys so the
/// caller can render it in any language.
#[derive(Clone, Copy)]
pub struct PricingTier {
    pub id: &'static str,
    pub name_key: &'static str,
    pub price_key: &'static str,
    pub summary_key: &'static str,
    pub featured: bool,
    pub accent: &'static str,
    pub bullet_keys: [&'static str; 3],
    /// When true the card's CTA routes to the business-request (contact sales)
    /// page instead of self-serve registration. Used by the Enterprise tier,
    /// which has no self-serve checkout (custom contract + onboarding).
    pub contact_sales: bool,
}

/// One row of the feature-comparison table. `values` are in the same order as
/// `pricing_tiers()` — [Starter, Basic, Pro, Advanced, VIP, Enterprise] — and
/// are language-neutral (numbers, "✓", "—", "Custom"), so only the label needs
/// translating. `label_key` is a full i18n key resolved via `t()` (en-us +
/// pt-br + es), so the whole table localizes like the rest of the app. The
/// comparison table is the single place a prospect sees *every* tier gate at
/// once, so it must stay in sync with the backend gates:
///   * bot counts / exchanges / research quotas → `TierLimits::for_tier`
///   * strategy types → `security::feature_gate::bot_type_min_tier`
///   * webhooks / triggers → `security::feature_gate::Feature`
///   * scanner universe → `api::scanner::universe_limit_for_tier`
///   * volume caps → `api::trading::default_monthly_trade_volume_cap_for_tier`
#[derive(Clone, Copy)]
pub struct FeatureRow {
    pub label_key: &'static str,
    pub values: [&'static str; 6],
}

/// A titled group of feature rows.
#[derive(Clone)]
pub struct FeatureGroup {
    pub title_key: &'static str,
    pub rows: Vec<FeatureRow>,
}

/// The full feature matrix behind every tier. Columns:
/// [Starter, Basic, Pro, Advanced, VIP, Enterprise].
pub fn feature_matrix() -> Vec<FeatureGroup> {
    vec![
        FeatureGroup {
            title_key: "pricing.group.bots",
            rows: vec![
                FeatureRow { label_key: "pricing.feat.tradable_markets", values: ["Top 20", "Top 32", "All", "All", "All", "All"] },
                FeatureRow { label_key: "pricing.feat.active_bots", values: ["3", "6", "15", "40", "75", "Custom"] },
                FeatureRow { label_key: "pricing.feat.connected_exchanges", values: ["1", "2", "3", "5", "8", "Custom"] },
                FeatureRow { label_key: "pricing.feat.copy_wallets", values: ["—", "1", "4", "8", "20", "Custom"] },
                FeatureRow { label_key: "pricing.feat.signal_grid_donchian", values: ["✓", "✓", "✓", "✓", "✓", "✓"] },
                FeatureRow { label_key: "pricing.feat.funding_fade", values: ["—", "✓", "✓", "✓", "✓", "✓"] },
                FeatureRow { label_key: "pricing.feat.mm_cashcarry", values: ["—", "—", "✓", "✓", "✓", "✓"] },
                FeatureRow { label_key: "pricing.feat.options_positions", values: ["3", "10", "30", "100", "300", "Custom"] },
                FeatureRow { label_key: "pricing.feat.advanced_execution", values: ["—", "—", "—", "✓", "✓", "✓"] },
                FeatureRow { label_key: "pricing.feat.onchain_dex", values: ["—", "—", "—", "✓", "✓", "✓"] },
            ],
        },
        FeatureGroup {
            title_key: "pricing.group.automation",
            rows: vec![
                FeatureRow { label_key: "pricing.feat.market_scanner", values: ["10", "20", "30", "40", "40", "Custom"] },
                FeatureRow { label_key: "pricing.feat.event_alerts", values: ["3", "10", "30", "75", "150", "Custom"] },
                FeatureRow { label_key: "pricing.feat.auto_triggers", values: ["—", "—", "✓", "✓", "✓", "✓"] },
                FeatureRow { label_key: "pricing.feat.webhook_alerts", values: ["—", "—", "✓", "✓", "✓", "✓"] },
            ],
        },
        FeatureGroup {
            title_key: "pricing.group.research",
            rows: vec![
                FeatureRow { label_key: "pricing.feat.walk_forward", values: ["✓", "✓", "✓", "✓", "✓", "✓"] },
                FeatureRow { label_key: "pricing.feat.backtests_per_day", values: ["10", "25", "100", "250", "1000", "Custom"] },
                FeatureRow { label_key: "pricing.feat.monte_carlo", values: ["10", "25", "100", "250", "1000", "Custom"] },
                FeatureRow { label_key: "pricing.feat.wf_depth", values: ["5", "6", "8", "10", "12", "Custom"] },
                FeatureRow { label_key: "pricing.feat.custom_uploads", values: ["1", "3", "10", "20", "20", "Custom"] },
                FeatureRow { label_key: "pricing.feat.ml_signal", values: ["—", "—", "—", "—", "✓", "✓"] },
            ],
        },
        FeatureGroup {
            title_key: "pricing.group.limits",
            rows: vec![
                FeatureRow { label_key: "pricing.feat.monthly_volume", values: ["$10k", "$25k", "$100k", "$250k", "$750k", "Custom"] },
                FeatureRow { label_key: "pricing.feat.volume_overage", values: ["—", "✓", "✓", "✓", "✓", "✓"] },
                FeatureRow { label_key: "pricing.feat.pro_trial", values: ["✓", "—", "—", "—", "—", "—"] },
                FeatureRow { label_key: "pricing.feat.white_label", values: ["—", "—", "—", "—", "—", "✓"] },
            ],
        },
    ]
}

/// The canonical, ordered list of subscription tiers.
pub fn pricing_tiers() -> Vec<PricingTier> {
    vec![
        PricingTier {
            id: "free",
            name_key: "register.tier.free.name",
            price_key: "register.tier.free.price",
            summary_key: "register.tier.free.summary",
            featured: false,
            accent: "rgba(125, 211, 252, 0.48)",
            bullet_keys: [
                "register.tier.free.bullet1",
                "register.tier.free.bullet2",
                "register.tier.free.bullet3",
            ],
            contact_sales: false,
        },
        PricingTier {
            id: "basic",
            name_key: "register.tier.basic.name",
            price_key: "register.tier.basic.price",
            summary_key: "register.tier.basic.summary",
            featured: false,
            accent: "rgba(96, 165, 250, 0.48)",
            bullet_keys: [
                "register.tier.basic.bullet1",
                "register.tier.basic.bullet2",
                "register.tier.basic.bullet3",
            ],
            contact_sales: false,
        },
        PricingTier {
            id: "pro",
            name_key: "register.tier.pro.name",
            price_key: "register.tier.pro.price",
            summary_key: "register.tier.pro.summary",
            featured: true,
            accent: "rgba(52, 211, 153, 0.72)",
            bullet_keys: [
                "register.tier.pro.bullet1",
                "register.tier.pro.bullet2",
                "register.tier.pro.bullet3",
            ],
            contact_sales: false,
        },
        PricingTier {
            id: "advanced",
            name_key: "register.tier.advanced.name",
            price_key: "register.tier.advanced.price",
            summary_key: "register.tier.advanced.summary",
            featured: false,
            accent: "rgba(250, 204, 21, 0.48)",
            bullet_keys: [
                "register.tier.advanced.bullet1",
                "register.tier.advanced.bullet2",
                "register.tier.advanced.bullet3",
            ],
            contact_sales: false,
        },
        PricingTier {
            id: "vip",
            name_key: "register.tier.vip.name",
            price_key: "register.tier.vip.price",
            summary_key: "register.tier.vip.summary",
            featured: false,
            accent: "rgba(168, 85, 247, 0.48)",
            bullet_keys: [
                "register.tier.vip.bullet1",
                "register.tier.vip.bullet2",
                "register.tier.vip.bullet3",
            ],
            contact_sales: false,
        },
        PricingTier {
            id: "enterprise",
            name_key: "register.tier.enterprise.name",
            price_key: "register.tier.enterprise.price",
            summary_key: "register.tier.enterprise.summary",
            featured: false,
            accent: "rgba(244, 114, 182, 0.48)",
            bullet_keys: [
                "register.tier.enterprise.bullet1",
                "register.tier.enterprise.bullet2",
                "register.tier.enterprise.bullet3",
            ],
            contact_sales: true,
        },
    ]
}
