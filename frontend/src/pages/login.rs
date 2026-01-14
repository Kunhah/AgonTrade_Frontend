use dioxus::prelude::*;
use dioxus_router::use_navigator;

use crate::components::auth_panel::{AuthPanel, AuthSession};
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, login_seo};
use crate::app::Route;

#[cfg(target_arch = "wasm32")]
use web_sys;

#[component]
pub fn LoginPage(lang: Language) -> Element {
    let language = lang;
    let navigator = use_navigator();
    let registered_message = use_signal(|| Option::<String>::None);
    let seo_content = login_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![registered_message];
            move || {
                if let Some(val) = get_query_param("registered") {
                    if !val.is_empty() && val != "0" {
                        registered_message.set(Some(
                            "Registration successful. Check your email to confirm, then log in.".to_string(),
                        ));
                    }
                }
            }
        });
    }

    let handle_auth = move |session: AuthSession| {
        let _ = session;
        navigator.replace(Route::DashboardPage { lang: language });
    };

    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    if let Some(msg) = registered_message.read().clone() {
                        div { class: "alert alert-success", style: "margin-bottom: 1rem;", "{msg}" }
                    }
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

#[cfg(target_arch = "wasm32")]
fn get_query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let location = window.location();
    let search = location.search().ok()?;
    let trimmed = search.trim_start_matches('?');
    for pair in trimmed.split('&') {
        let mut parts = pair.splitn(2, '=');
        if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
            if key == name {
                return Some(value.replace('+', " "));
            }
        }
    }
    None
}
