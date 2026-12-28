use crate::session::{Session, SyncStatus};
use leptos::prelude::*;

#[component]
pub fn SyncBar() -> impl IntoView {
    let session = expect_context::<Session>();
    let person = move || session.state.with(|state| state.person.clone());
    let signed_in = move || {
        matches!(
            session.status.get(),
            SyncStatus::Syncing | SyncStatus::Synced | SyncStatus::Conflict(_)
        )
    };
    let can_sign_in = session
        .config
        .with_value(|config| config.google_client_id().is_some());
    let status_text = move || match session.status.get() {
        SyncStatus::SignedOut if !can_sign_in => "Saved in this browser only".to_string(),
        SyncStatus::SignedOut => "Not connected to Google Calendar".into(),
        SyncStatus::Syncing => "Updating Google Calendar".into(),
        SyncStatus::Synced => "In your Google Calendar".into(),
        SyncStatus::Conflict(_) => "Two versions found".into(),
        SyncStatus::Failed(message) => message,
    };

    view! {
        <header>
            <span class="wordmark">"Waterline"</span>
            <p class="status" role="status">
                {status_text}
                {move || {
                    person().filter(|_| signed_in()).map(|person| view! { <span>{person.email}</span> })
                }}
            </p>
            <Show when=move || can_sign_in>
                <Show
                    when=signed_in
                    fallback=move || {
                        view! {
                            <button on:click=move |_| session.sign_in()>"Sign in with Google"</button>
                        }
                    }
                >
                    <button class="quiet" on:click=move |_| session.sign_out()>
                        "Disconnect"
                    </button>
                </Show>
            </Show>
        </header>
        <Show when=move || session.storage_full.get()>
            <p class="notice" role="alert">
                "This browser refuses to save. Your changes last only until you close the page."
            </p>
        </Show>
        {move || match session.status.get() {
            SyncStatus::Conflict(remote) => {
                let here = session.state.with(|state| state.garden.plants.len());
                let there = remote.plants.len();
                let kept = remote.clone();
                Some(
                    view! {
                        <div class="notice" role="alert">
                            <p>
                                {format!(
                                    "Your plants changed here and on another device. This browser has {here}, the calendar has {there}. The version you do not keep is replaced.",
                                )}
                            </p>
                            <button on:click=move |_| {
                                session.keep_calendar(remote.clone())
                            }>"Keep the calendar's version"</button>
                            <button on:click=move |_| {
                                session.keep_this_browser(&kept)
                            }>"Keep this browser's version"</button>
                        </div>
                    },
                )
            }
            _ => None,
        }}
    }
}
