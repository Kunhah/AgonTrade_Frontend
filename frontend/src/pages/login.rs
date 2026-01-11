use dioxus::prelude::*;
use dioxus_router::use_navigator;

use crate::components::auth_panel::{AuthPanel, AuthSession};
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, login_seo};
use crate::app::Route;

#[component]
pub fn LoginPage(lang: Language) -> Element {
    let language = lang;
    let navigator = use_navigator();
    let seo_content = login_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let handle_auth = move |session: AuthSession| {
        let _ = session;
        navigator.replace(Route::DashboardPage { lang: language });
    };

    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    AuthPanel {
                        lang: language,
                        allow_register: true,
                        on_login: handle_auth,
                    }
                }
            }
        }
    }
}
