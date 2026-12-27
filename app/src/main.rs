#![recursion_limit = "512"]

mod app;
mod browser;
mod camera;
mod components;
mod google;
mod plantnet;
mod session;
mod store;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
