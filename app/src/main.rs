#![recursion_limit = "512"]

mod app;
mod browser;
mod camera;
mod components;
mod config;
mod google;
mod location;
mod recognition;
mod session;
mod store;

use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        let config = config::Config::load().await;
        leptos::mount::mount_to_body(move || view! { <app::App config /> });
    });
}
