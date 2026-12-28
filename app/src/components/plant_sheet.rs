use super::sheet::Sheet;
use crate::session::Session;
use garden::date::long;
use leptos::prelude::*;

#[component]
pub fn PlantSheet(id: u32, on_close: impl Fn() + Copy + Send + Sync + 'static) -> impl IntoView {
    let session = expect_context::<Session>();
    let details = move || {
        let today = session.today.get();
        let (plant, settings) = session.state.with(|state| {
            let plant = state.garden.plants.iter().find(|plant| plant.id == id);
            (plant.cloned(), state.garden.settings)
        });
        let plant = plant?;
        let interval = plant.interval_days_on(today, settings.latitude());
        let care = session.catalogue.with(|entries| {
            let care_id = plant.care_id.as_ref()?;
            entries.iter().find(|entry| &entry.id == care_id).cloned()
        });
        Some(view! {
            <h2>{plant.name}</h2>
            <p class="species">{plant.species}</p>
            <dl>
                <dt>"Waters every"</dt>
                <dd>{format!("{interval} days at this time of year")}</dd>
                <dt>"Last watered"</dt>
                <dd>{long(plant.last_watered_day)}</dd>
                {care
                    .map(|care| {
                        view! {
                            <dt>"Light"</dt>
                            <dd>{care.light_preference.label()}</dd>
                            <dt>"Pets"</dt>
                            <dd>{care.plant_toxicity.label()}</dd>
                            <dt>"Care"</dt>
                            <dd>{care.care_tips}</dd>
                        }
                    })}
            </dl>
        })
    };
    view! {
        <Sheet label="Plant details" on_close>
            {details}
            <div class="actions">
                <button
                    class="primary"
                    on:click=move |_| {
                        session.water(vec![id]);
                        on_close();
                    }
                >
                    "I watered it"
                </button>
                <button on:click=move |_| {
                    session.water_dry_soil(id);
                    on_close();
                }>"Soil was dry, I watered it"</button>
                <button
                    class="quiet"
                    on:click=move |_| {
                        on_close();
                        session.remove_plant(id);
                    }
                >
                    "Remove plant"
                </button>
            </div>
        </Sheet>
    }
}
