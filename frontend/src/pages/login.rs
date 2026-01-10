use dioxus::prelude::*;
use dioxus_router::use_navigator;

use crate::components::auth_panel::{AuthPanel, AuthSession};
use crate::i18n::{t, Language};
use crate::app::Route;

#[component]
pub fn LoginPage(lang: Language) -> Element {
    let language = lang;
    let navigator = use_navigator();

    let handle_auth = move |session: AuthSession| {
        let _ = session;
        navigator.replace(Route::DashboardPage { lang: language });
    };

    rsx! {
        div { class: "container", style: "padding: 2rem 0 3rem;",
            div { style: "max-width: 520px; margin: 0 auto;",
                h1 { style: "color: var(--text-light); font-weight: 700; margin-bottom: 1rem;", { t(language, "dashboard.auth.title") } }
                AuthPanel {
                    lang: language,
                    allow_register: true,
                    on_login: handle_auth,
                }
            }
        }
    }
}
