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
