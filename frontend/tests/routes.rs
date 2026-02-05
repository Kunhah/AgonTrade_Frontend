use std::str::FromStr;

use epochalquant_frontend::app::Route;
use epochalquant_frontend::i18n::Language;

#[test]
fn routes_match_expected_paths() {
    assert_eq!(Route::from_str("/").unwrap(), Route::RootRedirect {});
    assert_eq!(Route::from_str("/dashboard").unwrap(), Route::DashboardAuto {});
    assert_eq!(Route::from_str("/analytics").unwrap(), Route::AnalyticsAuto {});
    assert_eq!(
        Route::from_str("/blog").unwrap(),
        Route::BlogAuto {}
    );
    assert_eq!(
        Route::from_str("/affiliate").unwrap(),
        Route::AffiliateAuto {}
    );
    assert_eq!(
        Route::from_str("/reseller").unwrap(),
        Route::ResellerAuto {}
    );
    assert_eq!(
        Route::from_str("/profile").unwrap(),
        Route::ProfileAuto {}
    );
    assert_eq!(
        Route::from_str("/en-us/dashboard").unwrap(),
        Route::DashboardPage {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/analytics").unwrap(),
        Route::AnalyticsPage {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/blog").unwrap(),
        Route::BlogPage {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/affiliate").unwrap(),
        Route::AffiliatePage {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/reseller").unwrap(),
        Route::ResellerPage {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us/profile").unwrap(),
        Route::ProfilePage {
            lang: Language::EnUs
        }
    );
    assert_eq!(
        Route::from_str("/en-us").unwrap(),
        Route::HomePage {
            lang: Language::EnUs
        }
    );
    assert_eq!(Route::from_str("/dashboard/").unwrap(), Route::DashboardAuto {});
    assert_eq!(
        Route::from_str("/en-us/dashboard/").unwrap(),
        Route::DashboardPage {
            lang: Language::EnUs
        }
    );
}
