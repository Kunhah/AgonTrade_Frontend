use dioxus::prelude::*;
use dioxus_router::{Link, Outlet, Routable, Router};

use crate::pages::{analytics::AnalyticsPage, blog::BlogPage, dashboard::DashboardPage, home::HomePage};

// Global CSS bundled into the binary so it works across desktop, mobile, and wasm builds.
const BOOTSTRAP_CSS: &str = include_str!("../../css/bootstrap.css");
const STYLE_CSS: &str = include_str!("../../css/style.css");
const RESPONSIVE_CSS: &str = include_str!("../../css/responsive.css");
const FONT_AWESOME_CSS: &str = include_str!("../../css/font-awesome.min.css");
const LANDING_CSS: &str = include_str!("../../css/landing.css");

#[derive(Clone, Routable, PartialEq)]
pub enum Route {
    #[layout(AppShell)]
    #[route("/")]
    HomePage {},
    #[route("/analytics")]
    AnalyticsPage {},
    #[route("/dashboard")]
    DashboardPage {},
    #[route("/blog")]
    BlogPage {},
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
    rsx! {
        div { class: "app-root",
            NavBar {}
            Outlet::<Route> {}
        }
    }
}

#[component]
fn NavBar() -> Element {
    rsx! {
        nav { class: "navbar",
            Link { to: Route::HomePage {}, "Home" }
            Link { to: Route::AnalyticsPage {}, "Analytics" }
            Link { to: Route::DashboardPage {}, "Dashboard" }
            Link { to: Route::BlogPage {}, "Blog" }
        }
    }
}

#[component]
fn NotFoundPage(_rest: Vec<String>) -> Element {
    rsx!( h1 { "404 - Page Not Found" } )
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
