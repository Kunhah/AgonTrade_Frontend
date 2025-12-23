use dioxus::prelude::*;

mod app;
mod pages;
mod components;
use app::App;

#[cfg(feature = "web")]
fn main() {
    dioxus_web::launch(App);
}

#[cfg(feature = "desktop")]
fn main() {
    dioxus_desktop::launch(App);
}

#[cfg(feature = "mobile")]
fn main() {
    dioxus_mobile::launch(App);
}