use crate::session::Session;
use garden::date::Hemisphere;
use garden::model::{GroupingPreference, Settings};
use leptos::prelude::*;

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
            <label>
                "Seasons"
                <select on:change=move |event| {
                    if let Some(hemisphere) = chosen(&HEMISPHERES, &event_target_value(&event)) {
                        change(&|settings| settings.hemisphere = hemisphere);
                    }
                }>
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
        </section>
    }
}
