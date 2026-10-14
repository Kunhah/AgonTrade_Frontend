use std::str::FromStr;

use epochalquant_frontend::app::Route;
use epochalquant_frontend::i18n::Language;

#[test]
fn routes_match_expected_paths() {
    assert_eq!(Route::from_str("/").unwrap(), Route::RootRedirect {});
    assert_eq!(Route::from_str("/dashboard").unwrap(), Route::DashboardAuto {});
    assert_eq!(Route::from_str("/analytics").unwrap(), Route::AnalyticsAuto {});
    assert_eq!(Route::from_str("/agent").unwrap(), Route::AgentAuto {});
    assert_eq!(
        Route::from_str("/blog").unwrap(),
        Route::BlogAuto {}
    );
    assert_eq!(
        Route::from_str("/affiliate").unwrap(),
        Route::AffiliateAuto {}
    );
    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // assert_eq!(
        // Route::from_str("/reseller").unwrap(),
        // Route::ResellerAuto {}
    // );
    assert_eq!(
        Route::from_str("/profile").unwrap(),
        Route::ProfileAuto {}
    );
    assert_eq!(
        Route::from_str("/en-us/dashboard").unwrap(),
        Route::DashboardRoute {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/analytics").unwrap(),
        Route::AnalyticsRoute {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/agent").unwrap(),
        Route::AgentRoute {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/blog").unwrap(),
        Route::BlogRoute {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/affiliate").unwrap(),
        Route::AffiliateRoute {
            lang: Language::EnUs
        }
    );
    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // assert_eq!(
        // Route::from_str("/en-us/reseller").unwrap(),
        // Route::ResellerRoute {
            // lang: Language::EnUs
        // }
    // );
    assert_eq!(
        Route::from_str("/en-us/profile").unwrap(),
        Route::ProfileRoute {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us").unwrap(),
        Route::HomeRoute {
            lang: Language::EnUs
        }
    );
    assert_eq!(Route::from_str("/dashboard/").unwrap(), Route::DashboardAuto {});
    assert_eq!(
        Route::from_str("/en-us/dashboard/").unwrap(),
        Route::DashboardRoute {
            lang: Language::EnUs
        }
    );
}

/// The landing families share a `/trade` prefix and differ only by segment
/// count, so a new route declared above them could silently swallow one — and
/// the failure mode is a few hundred indexed URLs quietly rendering the wrong
/// page. Pin the four shapes.
#[test]
fn trade_landing_routes_do_not_shadow_each_other() {
    assert_eq!(
        Route::from_str("/en-us/trade").unwrap(),
        Route::TradeHubRoute {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/trade/solana").unwrap(),
        Route::TradeAssetRoute {
            lang: Language::EnUs,
            asset: "solana".to_string(),
        }
    );
    assert_eq!(
        Route::from_str("/en-us/trade/solana/okx").unwrap(),
        Route::TradeSeoRoute {
            lang: Language::EnUs,
            asset: "solana".to_string(),
            exchange: "okx".to_string(),
        }
    );
    assert_eq!(
        Route::from_str("/en-us/trade-on/okx").unwrap(),
        Route::TradeVenueRoute {
            lang: Language::EnUs,
            exchange: "okx".to_string(),
        }
    );
    assert_eq!(
        Route::from_str("/en-us/compare").unwrap(),
        Route::CompareHubRoute {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/compare/3commas").unwrap(),
        Route::ComparisonSeoRoute {
            lang: Language::EnUs,
            competitor: "3commas".to_string(),
        }
    );

    // Un-prefixed variants, which redirect to the detected locale.
    assert_eq!(Route::from_str("/trade").unwrap(), Route::TradeHubAuto {});
    assert_eq!(
        Route::from_str("/trade/solana").unwrap(),
        Route::TradeAssetAuto {
            asset: "solana".to_string()
        }
    );
    assert_eq!(
        Route::from_str("/trade-on/okx").unwrap(),
        Route::TradeVenueAuto {
            exchange: "okx".to_string()
        }
    );
    assert_eq!(Route::from_str("/compare").unwrap(), Route::CompareHubAuto {});

    // Trailing slashes are how the sitemap writes them.
    assert_eq!(
        Route::from_str("/en-us/trade/solana/okx/").unwrap(),
        Route::TradeSeoRoute {
            lang: Language::EnUs,
            asset: "solana".to_string(),
            exchange: "okx".to_string(),
        }
    );
}
