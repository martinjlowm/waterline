//! A modal dialog. The browser supplies focus trapping and the Escape key.

use leptos::html::Dialog;
use leptos::prelude::*;

#[component]
pub fn Sheet(
    label: &'static str,
    on_close: impl Fn() + Copy + 'static,
    children: Children,
) -> impl IntoView {
    let dialog = NodeRef::<Dialog>::new();
    Effect::new(move |_| {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
        }
    });
    view! {
        <dialog node_ref=dialog aria-label=label on:close=move |_| on_close()>
            <button class="close" aria-label="Close" on:click=move |_| on_close()>
                "Close"
            </button>
            {children()}
        </dialog>
    }
}
