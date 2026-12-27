use crate::session::Session;
use garden::date::{Day, long};
use garden::model::Plant;
use leptos::prelude::*;
use planner::schedule::Visit;
use std::collections::BTreeSet;

pub fn relative_day(day: Day, today: Day) -> String {
    match day.saturating_sub(today) {
        0 => "today".into(),
        1 => "tomorrow".into(),
        _ => format!("on {}", long(day)),
    }
}

fn count(plants: usize) -> String {
    if plants == 1 {
        "1 plant".into()
    } else {
        format!("{plants} plants")
    }
}

#[component]
pub fn NextVisit(visits: Memo<Vec<Visit>>) -> impl IntoView {
    let session = expect_context::<Session>();
    let next = Memo::new(move |_| {
        let visit = visits.with(|visits| visits.first().cloned())?;
        let plants: Vec<Plant> = session.state.with(|state| {
            let plants = state.garden.plants_in(&visit);
            plants.into_iter().cloned().collect()
        });
        Some((visit.day, plants))
    });
    let skipped = RwSignal::new(BTreeSet::<u32>::new());

    move || {
        next.get().map(|(day, plants)| {
            let today = session.today.get();
            let heading = format!("Water {} {}", count(plants.len()), relative_day(day, today));
            let ids: Vec<u32> = plants.iter().map(|plant| plant.id).collect();
            let water = move |_| {
                let chosen = ids
                    .iter()
                    .copied()
                    .filter(|id| skipped.with_untracked(|skipped| !skipped.contains(id)))
                    .collect::<Vec<_>>();
                skipped.set(BTreeSet::new());
                if !chosen.is_empty() {
                    session.water(chosen);
                }
            };
            view! {
                <section class="visit">
                    <h1>{heading}</h1>
                    <ul class="round">
                        {plants
                            .into_iter()
                            .map(|plant| {
                                let id = plant.id;
                                view! {
                                    <li>
                                        <label>
                                            <input
                                                type="checkbox"
                                                prop:checked=move || {
                                                    skipped.with(|skipped| !skipped.contains(&id))
                                                }
                                                on:change=move |event| {
                                                    let watered = event_target_checked(&event);
                                                    skipped
                                                        .update(|skipped| {
                                                            if watered {
                                                                skipped.remove(&id);
                                                            } else {
                                                                skipped.insert(id);
                                                            }
                                                        });
                                                }
                                            />
                                            <span class="name">{plant.name}</span>
                                            <span class="room">{plant.room}</span>
                                        </label>
                                        <Show when=move || day == today>
                                            <button
                                                class="quiet"
                                                on:click=move |_| session.report_moist_soil(id)
                                            >
                                                "Soil still moist"
                                            </button>
                                        </Show>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                    <button class="primary" on:click=water>
                        {if day == today { "I watered these" } else { "I watered these early" }}
                    </button>
                </section>
            }
        })
    }
}

#[component]
pub fn Upcoming(visits: Memo<Vec<Visit>>) -> impl IntoView {
    let session = expect_context::<Session>();
    let later = move || {
        let visits = visits.get();
        session.state.with(|state| {
            visits
                .iter()
                .skip(1)
                .take(6)
                .map(|visit| {
                    let names: Vec<&str> = state
                        .garden
                        .plants_in(visit)
                        .into_iter()
                        .map(|plant| plant.name.as_str())
                        .collect();
                    view! {
                        <li>
                            <span class="day">{long(visit.day)}</span>
                            <span>{names.join(", ")}</span>
                        </li>
                    }
                })
                .collect_view()
        })
    };
    view! {
        <section class="upcoming">
            <h2>"After that"</h2>
            <ol>{later}</ol>
        </section>
    }
}
