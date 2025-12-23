use dioxus::prelude::*;
use dioxus_router::*;

use crate::pages::{home::HomePage, analytics::AnalyticsPage, dashboard::DashboardPage, blog::BlogPage};

#[component]
pub fn App() -> Element {
    rsx! {
        div { class: "app-root",
            NavBar {}
            // Temporary: render HomePage directly. Router integration can be restored later.
            HomePage {}
        }
    }
}

#[component]
fn NavBar() -> Element {
    rsx! {
        nav { class: "navbar",
            Link { to: "/", "Home" }
            Link { to: "/analytics", "Analytics" }
            Link { to: "/dashboard", "Dashboard" }
            Link { to: "/blog", "Blog" }
        }
    }
}

#[component]
fn NotFoundPage() -> Element {
    rsx!( h1 { "404 - Page Not Found" } )
}