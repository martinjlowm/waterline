//! Every plant as a pot. The water in it falls to the line on the day it is due.

use crate::session::Session;
use crate::store::load_photo;
use garden::date::Day;
use garden::model::Plant;
use garden::sunlight::Latitude;
use leptos::prelude::*;

/// The height of the line across the shelf, as a share of the pot.
const LINE: f64 = 0.28;
const LOST_PER_OVERDUE_DAY: f64 = 0.05;
const LOWEST: f64 = 0.04;

fn days_left(plant: &Plant, latitude: Latitude, today: Day) -> i64 {
    let due = plant.due_day(today, latitude);
    i64::from(due) - i64::from(today)
}

fn water_level(plant: &Plant, latitude: Latitude, today: Day) -> f64 {
    let due = plant.due_day(today, latitude);
    let wait_days = f64::from(due.saturating_sub(plant.last_watered_day).max(1));
    let left = days_left(plant, latitude, today) as f64;
    if left >= 0.0 {
        LINE + (1.0 - LINE) * (left / wait_days).min(1.0)
    } else {
        (LINE + left * LOST_PER_OVERDUE_DAY).max(LOWEST)
    }
}

fn due_text(days: i64) -> String {
    match days {
        i64::MIN..=-2 => format!("{} days late", -days),
        -1 => "1 day late".into(),
        0 => "Due today".into(),
        1 => "1 day left".into(),
        _ => format!("{days} days left"),
    }
}

#[component]
pub fn Shelf(selected: RwSignal<Option<u32>>, adding: RwSignal<bool>) -> impl IntoView {
    let session = expect_context::<Session>();
    let pots = move || {
        let today = session.today.get();
        session.state.with(|state| {
            let latitude = state.garden.settings.latitude();
            let mut plants: Vec<&Plant> = state.garden.plants.iter().collect();
            plants.sort_by_cached_key(|plant| days_left(plant, latitude, today));
            plants
                .into_iter()
                .map(|plant| {
                    let id = plant.id;
                    let level = format!("{:.1}%", water_level(plant, latitude, today) * 100.0);
                    view! {
                        <li>
                            <button class="plant" on:click=move |_| selected.set(Some(id))>
                                {match load_photo(id) {
                                    Some(url) => {
                                        view! { <img class="foliage" src=url alt="" /> }.into_any()
                                    }
                                    None => view! { <span class="foliage sprig"></span> }.into_any(),
                                }}
                                <span class="pot">
                                    <span class="water" style:height=level></span>
                                </span>
                                <span class="name">{plant.name.clone()}</span>
                                <span class="due">{due_text(days_left(plant, latitude, today))}</span>
                            </button>
                        </li>
                    }
                })
                .collect_view()
        })
    };
    view! {
        <section class="shelf">
            <div class="shelf-head">
                <h2>"Your plants"</h2>
                <button on:click=move |_| adding.set(true)>"Add a plant"</button>
            </div>
            <ul>{pots}</ul>
            <p class="legend">"A plant is due when its water falls to the line."</p>
        </section>
    }
}
