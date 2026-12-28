use crate::components::add_plant::AddPlant;
use crate::components::plant_sheet::PlantSheet;
use crate::components::settings::SettingsPanel;
use crate::components::shelf::Shelf;
use crate::components::sync_bar::SyncBar;
use crate::components::visits::{NextVisit, Upcoming};
use crate::config::Config;
use crate::session::Session;
use leptos::ev::visibilitychange;
use leptos::prelude::*;
use planner::schedule::Visit;
use web_sys::VisibilityState;

#[component]
pub fn App(config: Config) -> impl IntoView {
    let session = Session::start(config);
    provide_context(session);

    // This event bubbles from the document to the window.
    let resumed = window_event_listener(visibilitychange, move |_| {
        if document().visibility_state() == VisibilityState::Visible {
            session.resume();
        }
    });
    on_cleanup(move || resumed.remove());

    let visits: Memo<Vec<Visit>> = Memo::new(move |_| {
        let today = session.today.get();
        session.state.with(|state| state.garden.visits(today))
    });
    let has_plants =
        Memo::new(move |_| session.state.with(|state| !state.garden.plants.is_empty()));
    let adding = RwSignal::new(false);
    let selected = RwSignal::new(None::<u32>);

    view! {
        <SyncBar />
        <main>
            <Show when=move || has_plants.get() fallback=move || view! { <Welcome adding /> }>
                <NextVisit visits />
                <Shelf selected adding />
                <div class="lower">
                    <Upcoming visits />
                    <SettingsPanel />
                </div>
            </Show>
        </main>
        <footer>
            <p>
                "Watering intervals: "
                <a href="https://github.com/Luminoid/plantfolio-common-plants">"Plantfolio Common Plants"</a>
                " by Luminoid, trimmed, "
                <a href="https://creativecommons.org/licenses/by-nc-sa/4.0/">"CC BY-NC-SA 4.0"</a> "."
            </p>
            <p>
                "The image-based plant species identification service used is based on the Pl@ntNet recognition API, regularly updated and accessible through the site "
                <a href="https://my.plantnet.org/">"my.plantnet.org"</a> "."
            </p>
        </footer>
        <Show when=move || adding.get()>
            <AddPlant on_close=move || adding.set(false) />
        </Show>
        {move || {
            selected.get().map(|id| view! { <PlantSheet id on_close=move || selected.set(None) /> })
        }}
    }
}

#[component]
fn Welcome(adding: RwSignal<bool>) -> impl IntoView {
    view! {
        <section class="welcome">
            <h1>"Water them all on the same day."</h1>
            <p>
                "Add your plants. Waterline looks up how often each one drinks, then groups them into as few trips as it can and puts those trips in your Google Calendar."
            </p>
            <button class="primary" on:click=move |_| adding.set(true)>
                "Add your first plant"
            </button>
        </section>
    }
}
