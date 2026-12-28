//! From a photo or a name to a plant with a watering interval.

use super::sheet::Sheet;
use crate::camera::{self, Photo};
use crate::plantnet;
use crate::session::Session;
use garden::catalogue::{CareEntry, Precision, care_for, search};
use garden::date::{day_from_iso, iso, season};
use garden::identification::Candidate;
use garden::model::{LONGEST_INTERVAL_DAYS, NewPlant, SeasonalIntervals};
use leptos::html::{Input, Video};
use leptos::prelude::*;
use leptos::task::spawn_local;
use web_sys::MediaStream;

const SEARCH_RESULTS_MAX: usize = 8;
/// The suggestion for a plant whose species and genus are both missing from the catalogue.
const FALLBACK_INTERVAL_DAYS: u32 = 7;

#[derive(Clone)]
struct Draft {
    name: String,
    species: String,
    care: Option<CareEntry>,
    note: &'static str,
}

#[derive(Clone)]
enum Step {
    Find,
    Identifying,
    Choose(Vec<Candidate>),
    Describe(Draft),
}

fn draft_from_candidate(candidate: &Candidate, entries: &[CareEntry]) -> Draft {
    let species = &candidate.species;
    let found = care_for(
        entries,
        &species.scientific_name_without_author,
        &species.genus.scientific_name_without_author,
    );
    Draft {
        name: candidate.display_name().into(),
        species: species.scientific_name_without_author.clone(),
        note: match found {
            Some((_, Precision::Species)) => "The interval is for this species.",
            Some((_, Precision::Genus)) => {
                "This species has no data. The interval is for a close relative."
            }
            None => "This plant has no data. Set the interval yourself.",
        },
        care: found.map(|(entry, _)| entry.clone()),
    }
}

fn draft_from_entry(entry: &CareEntry) -> Draft {
    Draft {
        name: entry.type_name.clone(),
        species: String::new(),
        care: Some(entry.clone()),
        note: "The interval is for this plant type.",
    }
}

#[component]
pub fn AddPlant(on_close: impl Fn() + Copy + Send + Sync + 'static) -> impl IntoView {
    let session = expect_context::<Session>();
    let step = RwSignal::new(Step::Find);
    let photo = StoredValue::new_local(None::<Photo>);
    let error = RwSignal::new(None::<&'static str>);
    let can_identify = session
        .config
        .with_value(|config| config.plantnet_key().is_some());

    let on_photo = move |taken: Photo| {
        photo.set_value(Some(taken.clone()));
        error.set(None);
        step.set(Step::Identifying);
        spawn_local(async move {
            match plantnet::identify(session.config.get_value().plantnet_key(), &taken.full).await {
                Ok(candidates) => step.set(Step::Choose(candidates)),
                Err(failure) => {
                    error.set(Some(failure.message()));
                    step.set(Step::Find);
                }
            }
        });
    };
    let on_save = move |plant: NewPlant| {
        let thumbnail_url = photo.with_value(|photo| {
            let photo = photo.as_ref()?;
            Some(photo.thumbnail_url.clone())
        });
        session.add_plant(plant, thumbnail_url);
        on_close();
    };

    view! {
        <Sheet label="Add a plant" on_close>
            <h2>"Add a plant"</h2>
            {move || error.get().map(|message| view! { <p class="notice" role="alert">{message}</p> })}
            {move || match step.get() {
                Step::Find => {
                    view! {
                        <Show when=move || can_identify>
                            <Viewfinder on_photo on_error=move |message| error.set(Some(message)) />
                        </Show>
                        <NameSearch on_choose=move |entry| {
                            error.set(None);
                            step.set(Step::Describe(draft_from_entry(&entry)));
                        } />
                    }
                        .into_any()
                }
                Step::Identifying => {
                    view! { <p role="status">"Comparing your photo with Pl@ntNet"</p> }.into_any()
                }
                Step::Choose(candidates) => {
                    view! {
                        <p>"Which one is it?"</p>
                        <ul class="choices">
                            {candidates
                                .into_iter()
                                .map(|candidate| {
                                    let name = candidate.display_name().to_string();
                                    let species = candidate
                                        .species
                                        .scientific_name_without_author
                                        .clone();
                                    let percent = format!("{:.0}% match", candidate.score * 100.0);
                                    view! {
                                        <li>
                                            <button on:click=move |_| {
                                                let draft = session
                                                    .catalogue
                                                    .with_untracked(|entries| {
                                                        draft_from_candidate(&candidate, entries)
                                                    });
                                                step.set(Step::Describe(draft));
                                            }>
                                                <strong>{name}</strong>
                                                <span>{species}</span>
                                                <span>{percent}</span>
                                            </button>
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                        <button class="quiet" on:click=move |_| step.set(Step::Find)>
                            "None of these"
                        </button>
                    }
                        .into_any()
                }
                Step::Describe(draft) => view! { <Describe draft on_save /> }.into_any(),
            }}
        </Sheet>
    }
}

#[component]
fn Viewfinder(
    on_photo: impl Fn(Photo) + Copy + Send + Sync + 'static,
    on_error: impl Fn(&'static str) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let video = NodeRef::<Video>::new();
    let stream = StoredValue::new_local(None::<MediaStream>);
    let live = RwSignal::new(false);
    let mounted = StoredValue::new(true);

    let start = move |_| {
        spawn_local(async move {
            match camera::open().await {
                // Turns the camera off if the sheet closed while the browser asked for permission.
                Ok(opened) if mounted.try_get_value() != Some(true) => camera::close(&opened),
                Ok(opened) => {
                    if let Some(video) = video.get_untracked() {
                        video.set_src_object(Some(&opened));
                    }
                    stream.set_value(Some(opened));
                    live.set(true);
                }
                Err(_) => on_error("The camera is not available. Choose a photo instead."),
            }
        });
    };
    let shoot = move |_| {
        spawn_local(async move {
            let Some(video) = video.get_untracked() else {
                return;
            };
            match camera::photo_from_video(&video).await {
                Ok(photo) => on_photo(photo),
                Err(_) => on_error("The camera is still starting. Try again."),
            }
        });
    };
    let choose = move |event| {
        let input: web_sys::HtmlInputElement = event_target(&event);
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        spawn_local(async move {
            match camera::photo_from_file(&file).await {
                Ok(photo) => on_photo(photo),
                Err(_) => on_error("That file is not a photo this browser can open."),
            }
        });
    };
    on_cleanup(move || {
        mounted.set_value(false);
        stream.with_value(|stream| {
            if let Some(stream) = stream {
                camera::close(stream);
            }
        });
    });

    view! {
        <div class="viewfinder" class:live=move || live.get()>
            <video node_ref=video autoplay=true playsinline=true muted=true></video>
            <Show
                when=move || live.get()
                fallback=move || {
                    view! {
                        <button class="primary" on:click=start>
                            "Use the camera"
                        </button>
                    }
                }
            >
                <button class="primary" on:click=shoot>
                    "Take photo"
                </button>
            </Show>
            <label class="file">
                "Choose a photo" <input type="file" accept="image/*" on:change=choose />
            </label>
        </div>
    }
}

#[component]
fn NameSearch(on_choose: impl Fn(CareEntry) + Copy + Send + Sync + 'static) -> impl IntoView {
    let session = expect_context::<Session>();
    let query = RwSignal::new(String::new());
    let found = Memo::new(move |_| {
        session.catalogue.with(|entries| {
            search(entries, &query.get(), SEARCH_RESULTS_MAX)
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    view! {
        <label>
            "Search by name"
            <input
                type="search"
                placeholder="Monstera, basil, peace lily"
                prop:value=query
                on:input=move |event| query.set(event_target_value(&event))
            />
        </label>
        <Show when=move || !query.get().trim().is_empty() && found.with(Vec::is_empty)>
            <p role="status">"No plant type has that name. Try the genus, such as Ficus."</p>
        </Show>
        <ul class="choices">
            {move || {
                found
                    .get()
                    .into_iter()
                    .map(|entry| {
                        let name = entry.type_name.clone();
                        let examples = entry.common_examples.clone();
                        view! {
                            <li>
                                <button on:click=move |_| on_choose(entry.clone())>
                                    <strong>{name}</strong>
                                    <span class="examples">{examples}</span>
                                </button>
                            </li>
                        }
                    })
                    .collect_view()
            }}
        </ul>
    }
}

#[component]
fn Describe(draft: Draft, on_save: impl Fn(NewPlant) + Copy + 'static) -> impl IntoView {
    let session = expect_context::<Session>();
    let today = session.today.get_untracked();
    let hemisphere = session
        .state
        .with_untracked(|state| state.garden.settings.hemisphere);
    let suggested = draft
        .care
        .as_ref()
        .and_then(CareEntry::intervals)
        .unwrap_or(SeasonalIntervals::every(FALLBACK_INTERVAL_DAYS));
    let suggested_days = suggested.during(season(today, hemisphere));

    let name = NodeRef::<Input>::new();
    let room = NodeRef::<Input>::new();
    let interval = NodeRef::<Input>::new();
    let watered = NodeRef::<Input>::new();
    let care_id = draft.care.as_ref().map(|care| care.id.clone());
    let species = draft.species.clone();

    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let value = |input: NodeRef<Input>| {
            let input = input.get_untracked();
            input
                .map(|input| input.value().trim().to_string())
                .unwrap_or_default()
        };
        let days = value(interval).parse().unwrap_or(suggested_days);
        on_save(NewPlant {
            name: value(name),
            species: species.clone(),
            room: value(room),
            care_id: care_id.clone(),
            // An interval the person typed holds all year.
            intervals: if days == suggested_days {
                suggested
            } else {
                SeasonalIntervals::every(days)
            },
            last_watered_day: day_from_iso(&value(watered)).unwrap_or(today).min(today),
        });
    };

    view! {
        <form on:submit=save>
            <p class="species">{draft.species}</p>
            <label>
                "Name" <input node_ref=name required=true maxlength="60" value=draft.name />
            </label>
            <label>
                "Room" <input node_ref=room maxlength="40" placeholder="Living room" />
            </label>
            <label>
                "Days between waterings"
                <input
                    node_ref=interval
                    type="number"
                    required=true
                    min="1"
                    max=LONGEST_INTERVAL_DAYS.to_string()
                    value=suggested_days.to_string()
                />
            </label>
            <p class="hint">{draft.note}</p>
            <label>
                "Last watered"
                <input node_ref=watered type="date" required=true max=iso(today) value=iso(today) />
            </label>
            <button class="primary" type="submit">
                "Add plant"
            </button>
        </form>
    }
}
