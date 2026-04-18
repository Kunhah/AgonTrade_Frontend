#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::{
    router, use_navigator, use_route, Link, Outlet, Routable, Router, RouterConfig,
};
#[cfg(feature = "ssg")]
use dioxus_router::components::HistoryProvider;
#[cfg(feature = "ssg")]
use dioxus_history::{History, MemoryHistory};
#[cfg(target_arch = "wasm32")]
use gloo_timers::future::TimeoutFuture;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use web_sys::{
    Element as DomElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
};

use crate::{
    components::cookie_consent::CookieConsentBanner,
    components::mobile_app_prompt::MobileAppPrompt,
    i18n::{
        available_languages, detect_preferred_language, language_from_path, match_supported_language,
        t, Language,
    },
    pages::{
        vault::VaultPage,
        analytics::AnalyticsPage,
        affiliate::AffiliatePage,
        reseller::ResellerPage,
        blog::{BlogPage, BlogPostPage},
        business::BusinessPage,
        business_request::BusinessRequestPage,
        dashboard::DashboardPage,
        freebies::FreebiesPage,
        home::HomePage,
        profile::ProfilePage,
        register::RegisterPage,
        register_success::RegisterSuccessPage,
        reset_password::ResetPasswordPage,
        privacy::PrivacyPage,
        terms::TermsPage,
        crypto_checkout::CryptoCheckoutPage,
        marketplace::MarketplacePage,
    },
    pages::login::LoginPage,
};

// Global CSS bundled into the binary so it works across desktop, mobile, and wasm builds.
pub const BOOTSTRAP_CSS: &str = include_str!("../../css/bootstrap.css");
pub const STYLE_CSS: &str = include_str!("../../css/style.css");
pub const RESPONSIVE_CSS: &str = include_str!("../../css/responsive.css");
pub const FONT_AWESOME_CSS: &str = include_str!("../../css/font-awesome.min.css");
pub const LANDING_CSS: &str = include_str!("../../css/landing.css");
pub const MOBILE_FIXES_CSS: &str = r#"
:root {
  --mobile-safe-top: env(safe-area-inset-top, 0px);
  --mobile-safe-right: env(safe-area-inset-right, 0px);
  --mobile-safe-bottom: env(safe-area-inset-bottom, 0px);
  --mobile-safe-left: env(safe-area-inset-left, 0px);
}

html,
body {
  min-height: 100%;
  min-height: 100dvh;
}

body {
  padding-left: var(--mobile-safe-left);
  padding-right: var(--mobile-safe-right);
}

*,
*::before,
*::after {
  box-sizing: border-box;
}

.app-root,
.dashboard-page,
.main-content {
  min-width: 0;
}

.app-root {
  overflow-x: clip;
}

img,
svg,
canvas,
iframe {
  max-width: 100%;
}

.dashboard-page .main-content {
  padding-bottom: calc(1.5rem + var(--mobile-safe-bottom));
}

@media (max-width: 991px) {
  .navbar {
    padding-top: calc(0.75rem + var(--mobile-safe-top));
  }

  .navbar-compact .container {
    width: 100%;
    min-width: 0;
  }

  .navbar-compact .navbar-collapse {
    max-height: calc(100dvh - 6.5rem - var(--mobile-safe-top) - var(--mobile-safe-bottom));
    overflow-y: auto;
  }

  .nav-more-panel {
    min-width: 0;
  }

  .language-switch,
  .language-select,
  .nav-actions .btn {
    width: 100%;
  }
}

@media (max-width: 767px) {
  .dashboard-page .container {
    width: min(100%, 100vw - 1rem - var(--mobile-safe-left) - var(--mobile-safe-right));
    padding-left: 0.5rem;
    padding-right: 0.5rem;
  }

  .dashboard-page .auth-form {
    width: 100%;
    max-width: none;
    margin-left: 0;
    margin-right: 0;
  }
}

@media (max-width: 640px) {
  .dashboard-page .auth-form {
    padding: 1.15rem;
    border-radius: 18px;
  }

  .dashboard-page .auth-form.auth-form-register {
    max-width: 100%;
    margin-left: 0;
    margin-right: 0;
    padding: 1.15rem 0.95rem;
  }

  .dashboard-page .form-input,
  .dashboard-page .btn,
  .dashboard-page select.form-input {
    min-height: 2.75rem;
  }
}
"#;
pub const VAULT_ROUTE_SEGMENT: &str = "vault-9f3c7b";
pub const VAULT_API_PREFIX: &str = "/api/vault-9f3c7b";

#[derive(Clone, Routable, PartialEq, Debug)]
pub enum Route {
    #[layout(AppShell)]
    #[route("/")]
    RootRedirect {},

    #[layout(AppShell)]
    #[route("/blog")]
    BlogAuto {},

    #[layout(AppShell)]
    #[route("/blog/:slug")]
    BlogPostAuto { slug: String },

    #[layout(AppShell)]
    #[route("/dashboard")]
    DashboardAuto {},

    #[layout(AppShell)]
    #[route("/analytics")]
    AnalyticsAuto {},

    #[layout(AppShell)]
    #[route("/vault-9f3c7b")]
    VaultAuto {},

    #[layout(AppShell)]
    #[route("/register")]
    RegisterAuto {},

    #[layout(AppShell)]
    #[route("/register/success")]
    RegisterSuccessAuto {},

    #[layout(AppShell)]
    #[route("/login")]
    LoginAuto {},

    #[layout(AppShell)]
    #[route("/reset-password")]
    ResetPasswordAuto {},

    #[layout(AppShell)]
    #[route("/freebies")]
    FreebiesAuto {},

    #[layout(AppShell)]
    #[route("/affiliate")]
    AffiliateAuto {},

    #[layout(AppShell)]
    #[route("/reseller")]
    ResellerAuto {},

    #[layout(AppShell)]
    #[route("/profile")]
    ProfileAuto {},

    #[layout(AppShell)]
    #[route("/business")]
    BusinessAuto {},

    #[layout(AppShell)]
    #[route("/business/request")]
    BusinessRequestAuto {},

    #[layout(AppShell)]
    #[route("/privacy")]
    PrivacyAuto {},

    #[layout(AppShell)]
    #[route("/terms")]
    TermsAuto {},

    #[layout(AppShell)]
    #[route("/marketplace")]
    MarketplaceAuto {},

    #[layout(AppShell)]
    #[route("/:lang/analytics")]
    AnalyticsRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/dashboard")]
    DashboardRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/vault-9f3c7b")]
    VaultRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/register")]
    RegisterRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/register/success")]
    RegisterSuccessRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/login")]
    LoginRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/reset-password")]
    ResetPasswordRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/freebies")]
    FreebiesRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/affiliate")]
    AffiliateRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/reseller")]
    ResellerRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/profile")]
    ProfileRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/business")]
    BusinessRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/business/request")]
    BusinessRequestRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/privacy")]
    PrivacyRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/terms")]
    TermsRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/payment/crypto/:invoice_id")]
    CryptoCheckoutRoute { lang: Language, invoice_id: String },

    #[layout(AppShell)]
    #[route("/:lang/blog")]
    BlogRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang/blog/:slug")]
    BlogPostRoute { lang: Language, slug: String },

    #[layout(AppShell)]
    #[route("/:lang/marketplace")]
    MarketplaceRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:lang")]
    HomeRoute { lang: Language },

    #[layout(AppShell)]
    #[route("/:.._rest")]
    NotFoundPage { _rest: Vec<String> },
}

#[component]
pub fn App() -> Element {
    rsx! {
        GlobalStyles {}
        Router::<Route> {
            config: move |_| RouterConfig::default()
        }
    }
}

#[cfg(feature = "ssg")]
#[component]
pub fn AppWithHistory(path: String) -> Element {
    use std::rc::Rc;

    let history = use_signal({
        let path = path.clone();
        move || Rc::new(MemoryHistory::with_initial_path(path)) as Rc<dyn History>
    });

    rsx! {
        GlobalStyles {}
        HistoryProvider {
            history: move |_| history.read().clone(),
            Router::<Route> {}
        }
    }
}

#[component]
fn AnalyticsRoute(lang: Language) -> Element {
    rsx!( AnalyticsPage { lang } )
}

#[component]
fn DashboardRoute(lang: Language) -> Element {
    rsx!( DashboardPage { lang } )
}

#[component]
fn VaultRoute(lang: Language) -> Element {
    rsx!( VaultPage { lang } )
}

#[component]
fn RegisterRoute(lang: Language) -> Element {
    rsx!( RegisterPage { lang } )
}

#[component]
fn RegisterSuccessRoute(lang: Language) -> Element {
    rsx!( RegisterSuccessPage { lang } )
}

#[component]
fn LoginRoute(lang: Language) -> Element {
    rsx!( LoginPage { lang } )
}

#[component]
fn ResetPasswordRoute(lang: Language) -> Element {
    rsx!( ResetPasswordPage { lang } )
}

#[component]
fn FreebiesRoute(lang: Language) -> Element {
    rsx!( FreebiesPage { lang } )
}

#[component]
fn AffiliateRoute(lang: Language) -> Element {
    rsx!( AffiliatePage { lang } )
}

#[component]
fn ResellerRoute(lang: Language) -> Element {
    rsx!( ResellerPage { lang } )
}

#[component]
fn ProfileRoute(lang: Language) -> Element {
    rsx!( ProfilePage { lang } )
}

#[component]
fn BusinessRoute(lang: Language) -> Element {
    rsx!( BusinessPage { lang } )
}

#[component]
fn BusinessRequestRoute(lang: Language) -> Element {
    rsx!( BusinessRequestPage { lang } )
}

#[component]
fn PrivacyRoute(lang: Language) -> Element {
    rsx!( PrivacyPage { lang } )
}

#[component]
fn TermsRoute(lang: Language) -> Element {
    rsx!( TermsPage { lang } )
}

#[component]
fn CryptoCheckoutRoute(lang: Language, invoice_id: String) -> Element {
    rsx!( CryptoCheckoutPage { lang, invoice_id } )
}

#[component]
fn MarketplaceRoute(lang: Language) -> Element {
    rsx!( MarketplacePage { lang } )
}

#[component]
fn BlogRoute(lang: Language) -> Element {
    rsx!( BlogPage { lang } )
}

#[component]
fn BlogPostRoute(lang: Language, slug: String) -> Element {
    rsx!( BlogPostPage { lang, slug } )
}

#[component]
fn HomeRoute(lang: Language) -> Element {
    rsx!( HomePage { lang } )
}

#[component]
fn AppShell() -> Element {
    let route: Route = use_route();
    let router_ctx = router();
    let route_language = current_language(&route);
    let language_ctx = use_signal(|| route_language);
    use_context_provider(|| language_ctx.clone());
    {
        let mut language_ctx = language_ctx.clone();
        use_effect(move || {
            if *language_ctx.read() != route_language {
                language_ctx.set(route_language);
            }
        });
    }
    let language = route_language;
    let lang_path = language.as_path().to_string();
    let on_home = matches!(route, Route::HomeRoute { .. });
    let mut nav_open = use_signal(|| false);
    let navigator = use_navigator();
    let route_for_lang_switch = route.clone();

    {
        let route = route.clone();
        use_effect(move || {
            let full = router_ctx.full_route_string();
            let prefix = router_ctx.prefix();
            debug_log(format!(
                "[router] matched route: {:?} | full_path: {} | prefix: {:?}",
                route, full, prefix
            ));
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let route = route.clone();
        use_effect(move || {
            let _ = route.clone();
            init_scroll_reveal();
        });
    }

    rsx! {
        div { class: "app-root",
            nav { class: "navbar navbar-expand-lg fixed-top navbar-compact", id: "mainNav",
                div { class: "container",
                    Link { class: "navbar-brand", to: Route::HomeRoute { lang: language },
                        i { class: "fas fa-chart-line" }
                        span { style: "margin-left: 0.5rem;", { t(language, "brand.name") } }
                    }
                    button {
                        class: "navbar-toggler",
                        onclick: move |_| {
                            let open = *nav_open.read();
                            nav_open.set(!open);
                        },
                        i { class: "fas fa-bars", style: "color: var(--accent-green);" }
                    }
                    div { class: format!("collapse navbar-collapse {}", if *nav_open.read() { "show" } else { "" }), id: "navbarNav",
                        ul { class: "navbar-nav nav-primary",
                            if on_home {
                                li { class: "nav-item", a { class: "nav-link", href: format!("/{}/#features", lang_path), { t(language, "home.nav.features") } } }
                                li { class: "nav-item", a { class: "nav-link", href: format!("/{}/#pricing", lang_path), { t(language, "home.nav.pricing") } } }
                                li { class: "nav-item", a { class: "nav-link", href: format!("/{}/#testimonials", lang_path), { t(language, "home.nav.testimonials") } } }
                            } else {
                                li { class: "nav-item", Link { class: "nav-link", to: Route::HomeRoute { lang: language }, { t(language, "nav.home") } } }
                            }
                            li { class: "nav-item", Link { class: "nav-link", to: Route::BlogRoute { lang: language }, { t(language, "nav.blog") } } }
                            li { class: "nav-item", Link { class: "nav-link", to: Route::DashboardRoute { lang: language }, { t(language, "dashboard.title") } } }
                        }
                        ul { class: "navbar-nav nav-secondary",
                            li { class: "nav-item nav-more",
                                details { class: "nav-more-menu",
                                    summary { class: "nav-link nav-more-toggle", { t(language, "nav.more") } }
                                    div { class: "nav-more-panel",
                                        Link { class: "nav-link", to: Route::RegisterRoute { lang: language }, { t(language, "nav.register") } }
                                        Link { class: "nav-link", to: Route::FreebiesRoute { lang: language }, { t(language, "nav.freebies") } }
                                        Link { class: "nav-link", to: Route::AffiliateRoute { lang: language }, { t(language, "nav.affiliate") } }
                                        Link { class: "nav-link", to: Route::ResellerRoute { lang: language }, { t(language, "nav.reseller") } }
                                        Link { class: "nav-link", to: Route::BusinessRoute { lang: language }, { t(language, "nav.business") } }
                                        Link { class: "nav-link", to: Route::ProfileRoute { lang: language }, { t(language, "nav.profile") } }
                                    }
                                }
                            }
                        }
                        div { class: "nav-actions",
                            Link { class: "btn btn-outline-custom", to: Route::LoginRoute { lang: language }, { t(language, "nav.login") } }
                            Link { class: "btn btn-primary-custom nav-cta", to: Route::RegisterRoute { lang: language }, { t(language, "home.cta.start") } }
                            div { class: "language-switch",
                                i { class: "fas fa-globe" }
                                label { class: "sr-only", r#for: "language-select", { t(language, "nav.language") } }
                                select {
                                    class: "language-select",
                                    id: "language-select",
                                    key: "{language.as_path()}",
                                    value: language.as_path(),
                                    onchange: {
                                        let route_for_lang_switch = route_for_lang_switch.clone();
                                        move |evt| {
                                            let value = evt.value().clone();
                                            let next_lang = language_from_path(&value);
                                            let target = route_for_language(&route_for_lang_switch, next_lang);
                                            let target_path = target.to_string();
                                            #[cfg(target_arch = "wasm32")]
                                            let scroll_y = web_sys::window()
                                                .and_then(|w| w.scroll_y().ok())
                                                .unwrap_or(0.0);
                                            navigator.replace(target);
                                            #[cfg(target_arch = "wasm32")]
                                            if let Some(window) = web_sys::window() {
                                                spawn_local(async move {
                                                    TimeoutFuture::new(0).await;
                                                    window.scroll_to_with_x_and_y(0.0, scroll_y);
                                                });
                                            }
                                            debug_log(format!("[lang] change -> {}", target_path));
                                        }
                                    },
                                    for lang in available_languages().iter() {
                                        option {
                                            value: lang.as_path(),
                                            selected: *lang == language,
                                            { lang.label() }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Outlet::<Route> {}
            MobileAppPrompt { lang: language }
            CookieConsentBanner { lang: language }
        }
    }
}

#[component]
fn NotFoundPage(_rest: Vec<String>) -> Element {
    let navigator = use_navigator();
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let lang = _rest
        .first()
        .and_then(|f| match_supported_language(f))
        .unwrap_or(preferred);
    let attempted_path = if _rest.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", _rest.join("/"))
    };

    rsx! {
        div { class: "container", style: "padding: 6rem 0 3rem;",
            div { class: "text-center",
                h1 { style: "color: var(--text-light); font-size: 3rem; font-weight: 700; margin-bottom: 0.5rem;", "404" }
                p { style: "color: var(--text-muted); margin-bottom: 1.5rem;", "The page you are looking for could not be found." }
                div { class: "d-flex justify-content-center", style: "gap: 0.75rem;",
                    Link { class: "btn btn-primary-custom", to: Route::HomeRoute { lang }, "Go home" }
                    Link { class: "btn btn-outline-custom", to: Route::DashboardRoute { lang }, "Open dashboard" }
                    button {
                        class: "btn btn-outline-custom",
                        onclick: move |_| navigator.go_back(),
                        "Go back"
                    }
                }
                p { style: "color: var(--text-muted); margin-top: 1rem;", "Tried: {attempted_path}" }
            }
        }
    }
}

#[component]
fn RootRedirect() -> Element {
    let navigator = use_navigator();
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);

    use_effect(move || {
        navigator.replace(Route::HomeRoute { lang: preferred });
        // Fallback for cases where the router doesn't update the URL on first load.
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(window) = web_sys::window() {
                let expected = format!("/{}", preferred.as_path());
                if window.location().pathname().ok().as_deref() != Some(&expected) {
                    let _ = window.location().set_href(&expected);
                }
            }
        }
    });

    rsx!( div {} )
}

#[component]
fn BlogAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::BlogRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn BlogPostAuto(slug: String) -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();
    let slug = slug.clone();

    use_effect(move || {
        navigator.replace(Route::BlogPostRoute { lang: preferred, slug: slug.clone() });
    });

    rsx!( div {} )
}

#[component]
fn DashboardAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::DashboardRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn AnalyticsAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::AnalyticsRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn DebugOverlay(route: Route, lang: Language) -> Element {
    // Collect runtime info to render on screen for debugging navigation/hydration.
    let href = current_location();
    let route_str = route.to_string();
    rsx! {
        div {
            class: "router-debug-overlay",
            style: "position: fixed; bottom: 12px; left: 12px; z-index: 9999; background: rgba(10,10,10,0.85); color: #9ef8c7; padding: 10px 12px; border: 1px solid rgba(0,182,133,0.35); border-radius: 8px; font-family: monospace; font-size: 12px; max-width: 320px; word-break: break-all;",
            div { "route: {route:?}" }
            div { "route string: {route_str}" }
            div { "lang: {lang:?}" }
            if let Some(href) = href {
                div { "location.href: {href}" }
            }
            div { "history prefix: {router().prefix().unwrap_or_else(|| \"<none>\".into())}" }
            div { "history current: {router().full_route_string()}" }
        }
    }
}

fn current_location() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        use web_sys::Window;
        let win: Window = web_sys::window()?;
        Some(win.location().href().ok()?)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

fn debug_log(msg: impl std::fmt::Display) {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::console::log_1(&format!("{}", msg).into());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        println!("{}", msg);
    }
}

#[cfg(target_arch = "wasm32")]
fn init_scroll_reveal() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    if let Some(root) = document.document_element() {
        let _ = root.class_list().add_1("reveal-ready");
    }
    let Ok(nodes) = document.query_selector_all(".reveal-on-scroll:not(.is-visible)") else {
        return;
    };
    if nodes.length() == 0 {
        return;
    }

    let callback = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    let target = entry.target();
                    let _ = target.class_list().add_1("is-visible");
                    let _ = observer.unobserve(&target);
                }
            }
        },
    );

    let mut options = IntersectionObserverInit::new();
    options.threshold(&JsValue::from_f64(0.22));
    options.root_margin("0px 0px -8% 0px");

    let Ok(observer) = IntersectionObserver::new_with_options(
        callback.as_ref().unchecked_ref(),
        &options,
    ) else {
        return;
    };

    for i in 0..nodes.length() {
        let Some(node) = nodes.item(i) else {
            continue;
        };
        let Ok(element) = node.dyn_into::<DomElement>() else {
            continue;
        };
        let _ = observer.observe(&element);
    }

    callback.forget();
    std::mem::forget(observer);
}

#[component]
fn VaultAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::VaultRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn RegisterAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::RegisterRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn RegisterSuccessAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::RegisterSuccessRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn LoginAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::LoginRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn ResetPasswordAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::ResetPasswordRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn FreebiesAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::FreebiesRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn AffiliateAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::AffiliateRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn ResellerAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::ResellerRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn ProfileAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::ProfileRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn BusinessAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::BusinessRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn BusinessRequestAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::BusinessRequestRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn PrivacyAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::PrivacyRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn TermsAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::TermsRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[component]
fn MarketplaceAuto() -> Element {
    let preferred = detect_preferred_language().unwrap_or(Language::EnUs);
    let navigator = use_navigator();

    use_effect(move || {
        navigator.replace(Route::MarketplaceRoute { lang: preferred });
    });

    rsx!( div {} )
}

#[cfg(test)]
mod tests {
    use super::Route;
    use crate::i18n::Language;
    use std::str::FromStr;

    #[test]
    fn parses_known_static_routes() {
        assert!(matches!(Route::from_str("/"), Ok(Route::RootRedirect {})));
        assert!(matches!(Route::from_str("/blog"), Ok(Route::BlogAuto {})));
        assert!(matches!(Route::from_str("/blog/example-post"), Ok(Route::BlogPostAuto { slug }) if slug == "example-post"));
        assert!(matches!(Route::from_str("/dashboard"), Ok(Route::DashboardAuto {})));
        assert!(matches!(Route::from_str("/analytics"), Ok(Route::AnalyticsAuto {})));
        assert!(matches!(Route::from_str("/vault-9f3c7b"), Ok(Route::VaultAuto {})));
        assert!(matches!(Route::from_str("/register"), Ok(Route::RegisterAuto {})));
        assert!(matches!(Route::from_str("/register/success"), Ok(Route::RegisterSuccessAuto {})));
        assert!(matches!(Route::from_str("/login"), Ok(Route::LoginAuto {})));
        assert!(matches!(Route::from_str("/reset-password"), Ok(Route::ResetPasswordAuto {})));
        assert!(matches!(Route::from_str("/freebies"), Ok(Route::FreebiesAuto {})));
        assert!(matches!(Route::from_str("/affiliate"), Ok(Route::AffiliateAuto {})));
        assert!(matches!(Route::from_str("/reseller"), Ok(Route::ResellerAuto {})));
        assert!(matches!(Route::from_str("/profile"), Ok(Route::ProfileAuto {})));
        assert!(matches!(Route::from_str("/business"), Ok(Route::BusinessAuto {})));
        assert!(matches!(Route::from_str("/business/request"), Ok(Route::BusinessRequestAuto {})));
        assert!(matches!(Route::from_str("/privacy"), Ok(Route::PrivacyAuto {})));
        assert!(matches!(Route::from_str("/terms"), Ok(Route::TermsAuto {})));
    }

    #[test]
    fn parses_language_routes() {
        assert!(matches!(
            Route::from_str("/en-us/dashboard"),
            Ok(Route::DashboardRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/pt-br/analytics"),
            Ok(Route::AnalyticsRoute { lang }) if lang == Language::PtBr
        ));
        assert!(matches!(
            Route::from_str("/en-us/vault-9f3c7b"),
            Ok(Route::VaultRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/blog/example-post"),
            Ok(Route::BlogPostRoute { lang, slug }) if lang == Language::EnUs && slug == "example-post"
        ));
        assert!(matches!(
            Route::from_str("/en-us/register"),
            Ok(Route::RegisterRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/register/success"),
            Ok(Route::RegisterSuccessRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/login"),
            Ok(Route::LoginRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/reset-password"),
            Ok(Route::ResetPasswordRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/freebies"),
            Ok(Route::FreebiesRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/reseller"),
            Ok(Route::ResellerRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/affiliate"),
            Ok(Route::AffiliateRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/profile"),
            Ok(Route::ProfileRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/business"),
            Ok(Route::BusinessRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/business/request"),
            Ok(Route::BusinessRequestRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/privacy"),
            Ok(Route::PrivacyRoute { lang }) if lang == Language::EnUs
        ));
        assert!(matches!(
            Route::from_str("/en-us/terms"),
            Ok(Route::TermsRoute { lang }) if lang == Language::EnUs
        ));
    }

    #[test]
    fn falls_back_to_not_found_for_unknown() {
        assert!(matches!(
            Route::from_str("/made-up/segment"),
            Ok(Route::NotFoundPage { _rest }) if _rest == vec!["made-up".to_string(), "segment".to_string()]
        ));
    }
}

#[component]
fn GlobalStyles() -> Element {
    rsx! {
        style { "{BOOTSTRAP_CSS}" }
        style { "{FONT_AWESOME_CSS}" }
        style { "{STYLE_CSS}" }
        style { "{RESPONSIVE_CSS}" }
        style { "{LANDING_CSS}" }
        style { "{MOBILE_FIXES_CSS}" }
    }
}

fn current_language(route: &Route) -> Language {
    match route {
        Route::HomeRoute { lang }
        | Route::AnalyticsRoute { lang }
        | Route::DashboardRoute { lang }
        | Route::BlogRoute { lang }
        | Route::BlogPostRoute { lang, .. }
        | Route::VaultRoute { lang }
        | Route::RegisterRoute { lang }
        | Route::RegisterSuccessRoute { lang }
        | Route::LoginRoute { lang }
        | Route::ResetPasswordRoute { lang }
        | Route::FreebiesRoute { lang }
        | Route::AffiliateRoute { lang }
        | Route::ResellerRoute { lang }
        | Route::ProfileRoute { lang }
        | Route::BusinessRoute { lang }
        | Route::BusinessRequestRoute { lang }
        | Route::PrivacyRoute { lang }
        | Route::TermsRoute { lang }
        | Route::CryptoCheckoutRoute { lang, .. }
        | Route::MarketplaceRoute { lang } => *lang,
        Route::BlogAuto {}
        | Route::BlogPostAuto { .. }
        | Route::DashboardAuto {}
        | Route::AnalyticsAuto {}
        | Route::VaultAuto {}
        | Route::RegisterAuto {}
        | Route::RegisterSuccessAuto {}
        | Route::LoginAuto {}
        | Route::ResetPasswordAuto {}
        | Route::FreebiesAuto {}
        | Route::AffiliateAuto {}
        | Route::ResellerAuto {}
        | Route::ProfileAuto {}
        | Route::BusinessAuto {}
        | Route::BusinessRequestAuto {}
        | Route::PrivacyAuto {}
        | Route::TermsAuto {}
        | Route::MarketplaceAuto {} => detect_preferred_language().unwrap_or(Language::EnUs),
        Route::NotFoundPage { _rest } => {
            if let Some(first) = _rest.first() {
                language_from_path(first)
            } else {
                Language::EnUs
            }
        }
        Route::RootRedirect {} => detect_preferred_language().unwrap_or(Language::EnUs),
    }
}

fn route_for_language(route: &Route, language: Language) -> Route {
    match route {
        Route::HomeRoute { .. } | Route::RootRedirect {} => Route::HomeRoute { lang: language },
        Route::BlogAuto {} | Route::BlogRoute { .. } => Route::BlogRoute { lang: language },
        Route::BlogPostAuto { slug } | Route::BlogPostRoute { slug, .. } => {
            Route::BlogPostRoute { lang: language, slug: slug.clone() }
        }
        Route::DashboardAuto {} | Route::DashboardRoute { .. } => Route::DashboardRoute { lang: language },
        Route::AnalyticsAuto {} | Route::AnalyticsRoute { .. } => Route::AnalyticsRoute { lang: language },
        Route::VaultAuto {} | Route::VaultRoute { .. } => Route::VaultRoute { lang: language },
        Route::RegisterAuto {} | Route::RegisterRoute { .. } => Route::RegisterRoute { lang: language },
        Route::RegisterSuccessAuto {} | Route::RegisterSuccessRoute { .. } => {
            Route::RegisterSuccessRoute { lang: language }
        }
        Route::LoginAuto {} | Route::LoginRoute { .. } => Route::LoginRoute { lang: language },
        Route::ResetPasswordAuto {} | Route::ResetPasswordRoute { .. } => {
            Route::ResetPasswordRoute { lang: language }
        }
        Route::FreebiesAuto {} | Route::FreebiesRoute { .. } => Route::FreebiesRoute { lang: language },
        Route::AffiliateAuto {} | Route::AffiliateRoute { .. } => Route::AffiliateRoute { lang: language },
        Route::ResellerAuto {} | Route::ResellerRoute { .. } => Route::ResellerRoute { lang: language },
        Route::ProfileAuto {} | Route::ProfileRoute { .. } => Route::ProfileRoute { lang: language },
        Route::BusinessAuto {} | Route::BusinessRoute { .. } => Route::BusinessRoute { lang: language },
        Route::BusinessRequestAuto {} | Route::BusinessRequestRoute { .. } => Route::BusinessRequestRoute { lang: language },
        Route::PrivacyAuto {} | Route::PrivacyRoute { .. } => Route::PrivacyRoute { lang: language },
        Route::TermsAuto {} | Route::TermsRoute { .. } => Route::TermsRoute { lang: language },
        Route::CryptoCheckoutRoute { invoice_id, .. } => Route::CryptoCheckoutRoute { lang: language, invoice_id: invoice_id.clone() },
        Route::MarketplaceAuto {} | Route::MarketplaceRoute { .. } => Route::MarketplaceRoute { lang: language },
        Route::NotFoundPage { .. } => Route::HomeRoute { lang: language },
    }
}
