use dioxus::prelude::*;
use dioxus_router::{use_navigator, use_route, Link, Outlet, Routable, Router};

use crate::{
    i18n::{
        available_languages, detect_preferred_language, language_from_path, match_supported_language,
        t, Language,
    },
    pages::{analytics::AnalyticsPage, blog::BlogPage, dashboard::DashboardPage, home::HomePage},
};

// Global CSS bundled into the binary so it works across desktop, mobile, and wasm builds.
const BOOTSTRAP_CSS: &str = include_str!("../../css/bootstrap.css");
const STYLE_CSS: &str = include_str!("../../css/style.css");
const RESPONSIVE_CSS: &str = include_str!("../../css/responsive.css");
const FONT_AWESOME_CSS: &str = include_str!("../../css/font-awesome.min.css");
const LANDING_CSS: &str = include_str!("../../css/landing.css");

#[derive(Clone, Routable, PartialEq, Debug)]
pub enum Route {
    #[route("/")]
    RootRedirect {},

    #[layout(AppShell)]
    #[route("/:lang/analytics")]
    AnalyticsPage { lang: String },

    #[route("/:lang/dashboard")]
    DashboardPage { lang: String },

    #[route("/:lang/blog")]
    BlogPage { lang: String },

    #[route("/:lang")]
    HomePage { lang: String },

    #[route("/:.._rest")]
    NotFoundPage { _rest: Vec<String> },
}

#[component]
pub fn App() -> Element {
    rsx! {
        GlobalStyles {}
        Router::<Route> {}
    }
}

#[component]
fn AppShell() -> Element {
    let route: Route = use_route();
    let language = current_language(&route);
    use_context_provider(|| language);

    rsx! {
        div { class: "app-root",
            NavBar { route: route.clone(), language }
            Outlet::<Route> {}
        }
    }
}

#[component]
fn NavBar(route: Route, language: Language) -> Element {
    let navigator = use_navigator();

    let switch_language = move |new_lang: Language| {
        let target = route_for_language(&route, new_lang);
        navigator.replace(target);
    };

    rsx! {
        nav { class: "navbar glass-nav",
            div { class: "brand",
                img { src: "/images/KairosLogoV2(nobg).svg", alt: "Kairos logo", class: "brand-mark" }
                span { class: "brand-name", { t(language, "brand.name") } }
            }
            div { class: "nav-links",
                Link { class: "nav-link", to: Route::HomePage { lang: language.as_path().to_string() }, { t(language, "nav.about") } }
                Link { class: "nav-link", to: Route::HomePage { lang: language.as_path().to_string() }, { t(language, "nav.home") } }
                Link { class: "nav-link", to: Route::BlogPage { lang: language.as_path().to_string() }, { t(language, "nav.blog") } }
                Link { class: "nav-link", to: Route::DashboardPage { lang: language.as_path().to_string() }, { t(language, "nav.login") } }
            }
            div { class: "nav-lang", style: "display:flex; align-items:center; gap:0.35rem;",
                span { class: "nav-lang-label", { t(language, "nav.language") } }
                select {
                    style: "background: transparent; color: var(--text-light); border: 1px solid var(--border-color); padding: 0.35rem 0.5rem; border-radius: 6px;",
                    value: language.as_path(),
                    onchange: move |evt| {
                        let value = evt.value().clone();
                        let next_lang = language_from_path(&value);
                        switch_language(next_lang);
                    },
                    for lang in available_languages().iter() {
                        option { value: lang.as_path(), selected: *lang == language, { lang.label() } }
                    }
                }
            }
        }
    }
}

#[component]
fn NotFoundPage(_rest: Vec<String>) -> Element {
    let navigator = use_navigator();
    let lang = _rest
        .first()
        .and_then(|f| match_supported_language(f))
        .unwrap_or(Language::EnUs);
    let lang_str = lang.as_path().to_string();

    use_effect(move || {
        let target = match _rest.get(1).map(|s| s.as_str()) {
            Some("analytics") => Route::AnalyticsPage { lang: lang_str.clone() },
            Some("dashboard") => Route::DashboardPage { lang: lang_str.clone() },
            Some("blog") => Route::BlogPage { lang: lang_str.clone() },
            _ => Route::HomePage { lang: lang_str.clone() },
        };
        navigator.replace(target);
    });

    rsx!( div {} )
}

#[component]
fn RootRedirect() -> Element {
    let navigator = use_navigator();

    use_effect(move || {
        let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
        navigator.replace(Route::HomePage {
            lang: preferred.as_path().to_string(),
        });
    });

    rsx!( div {} )
}

#[component]
fn GlobalStyles() -> Element {
    rsx! {
        style { "{BOOTSTRAP_CSS}" }
        style { "{FONT_AWESOME_CSS}" }
        style { "{STYLE_CSS}" }
        style { "{RESPONSIVE_CSS}" }
        style { "{LANDING_CSS}" }
    }
}

fn current_language(route: &Route) -> Language {
    match route {
        Route::HomePage { lang }
        | Route::AnalyticsPage { lang }
        | Route::DashboardPage { lang }
        | Route::BlogPage { lang } => language_from_path(lang),
        Route::NotFoundPage { _rest } => {
            if let Some(first) = _rest.first() {
                language_from_path(first)
            } else {
                Language::EnUs
            }
        }
        Route::RootRedirect {} => Language::EnUs,
    }
}

fn route_for_language(route: &Route, language: Language) -> Route {
    let lang = language.as_path().to_string();
    match route {
        Route::HomePage { .. } | Route::RootRedirect {} => Route::HomePage { lang },
        Route::AnalyticsPage { .. } => Route::AnalyticsPage { lang },
        Route::DashboardPage { .. } => Route::DashboardPage { lang },
        Route::BlogPage { .. } => Route::BlogPage { lang },
        Route::NotFoundPage { .. } => Route::HomePage { lang },
    }
}
