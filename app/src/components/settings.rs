use crate::location;
use crate::session::Session;
use garden::date::Hemisphere;
use garden::model::{GroupingPreference, Settings};
use leptos::prelude::*;
use leptos::task::spawn_local;

const GROUPINGS: [(GroupingPreference, &str); 3] = [
    (GroupingPreference::Exact, "Never early"),
    (GroupingPreference::Balanced, "Up to a quarter early"),
    (
        GroupingPreference::Eager,
        "Up to a third early, fewest trips",
    ),
];
const HEMISPHERES: [(Hemisphere, &str); 2] = [
    (Hemisphere::Northern, "Northern hemisphere"),
    (Hemisphere::Southern, "Southern hemisphere"),
];

/// The options carry their index, because a `<select>` holds only text.
fn chosen<T: Copy>(options: &[(T, &str)], value: &str) -> Option<T> {
    options
        .get(value.parse::<usize>().ok()?)
        .map(|(option, _)| *option)
}

#[derive(Clone, Copy, PartialEq)]
enum Search {
    Idle,
    Asking,
    NoAnswer,
}

#[component]
fn Place(settings: Memo<Settings>) -> impl IntoView {
    let session = expect_context::<Session>();
    let search = RwSignal::new(Search::Idle);
    let ask = move |_| {
        search.set(Search::Asking);
        spawn_local(async move {
            let Some(latitude) = location::latitude().await else {
                search.set(Search::NoAnswer);
                return;
            };
            search.set(Search::Idle);
            let mut changed = settings.get_untracked();
            changed.share_latitude(latitude);
            session.change_settings(changed);
        });
    };
    let forget = move |_| {
        session.change_settings(Settings {
            shared_latitude: None,
            ..settings.get_untracked()
        });
    };
    let choose_hemisphere = move |event| {
        if let Some(hemisphere) = chosen(&HEMISPHERES, &event_target_value(&event)) {
            session.change_settings(Settings {
                hemisphere,
                ..settings.get_untracked()
            });
        }
    };
    let without_latitude = move || {
        view! {
            <label>
                "Where your plants are"
                <select on:change=choose_hemisphere>
                    {HEMISPHERES
                        .iter()
                        .enumerate()
                        .map(|(index, (hemisphere, label))| {
                            view! {
                                <option
                                    value=index.to_string()
                                    selected=move || settings.get().hemisphere == *hemisphere
                                >
                                    {*label}
                                </option>
                            }
                        })
                        .collect_view()}
                </select>
            </label>
            <p class="hint" role="status">
                {move || match search.get() {
                    Search::Idle => {
                        "Your location makes the intervals follow the sun where you live. Waterline keeps only the latitude, to the nearest degree."
                    }
                    Search::Asking => "Waiting for the browser.",
                    Search::NoAnswer => {
                        "The browser gave no location. Allow it for this site, or choose a hemisphere."
                    }
                }}
            </p>
            <button on:click=ask disabled=move || search.get() == Search::Asking>
                "Use my location"
            </button>
        }
    };
    move || match settings.get().shared_latitude {
        Some(latitude) => view! {
            <p>{format!("Your plants are at {latitude}. The intervals follow the sun there.")}</p>
            <button class="quiet" on:click=forget>
                "Forget my location"
            </button>
        }
        .into_any(),
        None => without_latitude().into_any(),
    }
}

#[component]
pub fn SettingsPanel() -> impl IntoView {
    let session = expect_context::<Session>();
    let settings = Memo::new(move |_| session.state.with(|state| state.garden.settings));
    let change = move |edit: &dyn Fn(&mut Settings)| {
        let mut changed = settings.get_untracked();
        edit(&mut changed);
        session.change_settings(changed);
    };
    view! {
        <section class="settings">
            <h2>"Reminders"</h2>
            <label>
                "Remind me at"
                <select on:change=move |event| {
                    if let Ok(hour) = event_target_value(&event).parse() {
                        change(&|settings| settings.reminder_hour = hour);
                    }
                }>
                    {(5_u8..=22)
                        .map(|hour| {
                            view! {
                                <option
                                    value=hour.to_string()
                                    selected=move || settings.get().reminder_hour == hour
                                >
                                    {format!("{hour:02}:00")}
                                </option>
                            }
                        })
                        .collect_view()}
                </select>
            </label>
            <label>
                "Water early to save a trip"
                <select on:change=move |event| {
                    if let Some(grouping) = chosen(&GROUPINGS, &event_target_value(&event)) {
                        change(&|settings| settings.grouping = grouping);
                    }
                }>
                    {GROUPINGS
                        .iter()
                        .enumerate()
                        .map(|(index, (grouping, label))| {
                            view! {
                                <option
                                    value=index.to_string()
                                    selected=move || settings.get().grouping == *grouping
                                >
                                    {*label}
                                </option>
                            }
                        })
                        .collect_view()}
                </select>
            </label>
            <Place settings />
        </section>
    }
}
