//! The state of the open app, and how it stays equal to the calendar.

use crate::browser::{now_ms, time_zone, today};
use crate::config::Config;
use crate::google::{ApiError, Client, request_token, revoke};
use crate::store::{self, LocalState, Token, Watering};
use garden::calendar::{Slot, history_event};
use garden::catalogue::CareEntry;
use garden::date::Day;
use garden::model::{Garden, NewPlant, Plant, Settings};
use garden::snapshot::GardenTooLarge;
use garden::sync::{Decision, Operation, decide, operations, recover};
use leptos::prelude::*;
use leptos::task::spawn_local;

#[derive(Clone, Debug, PartialEq)]
pub enum SyncStatus {
    SignedOut,
    Syncing,
    Synced,
    /// Two devices changed the garden. The calendar's version waits for a choice.
    Conflict(Garden),
    Failed(String),
}

enum SyncError {
    Api(ApiError),
    TooLarge,
}

impl From<ApiError> for SyncError {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl From<GardenTooLarge> for SyncError {
    fn from(_: GardenTooLarge) -> Self {
        Self::TooLarge
    }
}

#[derive(Clone, Copy)]
pub struct Session {
    pub config: StoredValue<Config>,
    pub state: RwSignal<LocalState>,
    pub today: RwSignal<Day>,
    pub status: RwSignal<SyncStatus>,
    pub catalogue: RwSignal<Vec<CareEntry>>,
    pub storage_full: RwSignal<bool>,
    sync_requested: StoredValue<bool>,
}

impl Session {
    pub fn start(config: Config) -> Self {
        let session = Self {
            config: StoredValue::new(config),
            state: RwSignal::new(store::load_state()),
            today: RwSignal::new(today()),
            status: RwSignal::new(SyncStatus::SignedOut),
            catalogue: RwSignal::new(Vec::new()),
            storage_full: RwSignal::new(false),
            sync_requested: StoredValue::new(false),
        };
        Effect::new(move |_| {
            let saved = session.state.with(store::save_state);
            session.storage_full.set(!saved);
        });
        spawn_local(async move {
            if let Ok(response) = gloo_net::http::Request::get("/watering.json").send().await
                && let Ok(entries) = response.json::<Vec<CareEntry>>().await
            {
                session.catalogue.set(entries);
            }
        });
        session.sync();
        session
    }

    /// Call when the tab becomes visible, because the day can have changed since.
    pub fn resume(self) {
        self.today.set(today());
        self.sync();
    }

    pub fn garden(self) -> Garden {
        self.state.with(|state| state.garden.clone())
    }

    pub fn add_plant(self, plant: NewPlant, thumbnail_url: Option<String>) {
        self.change(|garden| {
            let id = garden.add(plant);
            match thumbnail_url {
                Some(url) => store::save_photo(id, &url),
                None => store::forget_photo(id),
            }
        });
    }

    pub fn remove_plant(self, id: u32) {
        store::forget_photo(id);
        self.change(|garden| garden.remove(id));
    }

    pub fn water(self, ids: Vec<u32>) {
        let day = self.today.get_untracked();
        self.state.update(|state| {
            state.garden.water(&ids, day);
            if state.person.is_some() {
                state
                    .unrecorded_waterings
                    .push(Watering { day, plants: ids });
            }
        });
        self.sync();
    }

    pub fn report_moist_soil(self, id: u32) {
        let day = self.today.get_untracked();
        self.change(|garden| garden.report_moist_soil(id, day));
    }

    pub fn water_dry_soil(self, id: u32) {
        let day = self.today.get_untracked();
        self.state
            .update(|state| state.garden.report_dry_soil(id, day));
        self.water(vec![id]);
    }

    pub fn change_settings(self, settings: Settings) {
        self.change(|garden| garden.change_settings(settings));
    }

    fn change(self, edit: impl FnOnce(&mut Garden)) {
        self.state.update(|state| edit(&mut state.garden));
        self.sync();
    }

    pub fn sign_in(self) {
        spawn_local(async move {
            let known = self.state.with_untracked(|state| state.person.clone());
            let token = match request_token(
                self.config.get_value().google_client_id(),
                known.as_ref().map(|person| person.email.as_str()),
            )
            .await
            {
                Ok(token) => token,
                Err(error) => {
                    self.status.set(SyncStatus::Failed(error.message().into()));
                    return;
                }
            };
            let person = match Client::new(token.clone()).person().await {
                Ok(person) => person,
                Err(error) => {
                    self.status.set(SyncStatus::Failed(error.message()));
                    return;
                }
            };
            if let Some(known) = known.filter(|known| known.sub != person.sub) {
                if self.state.with_untracked(LocalState::has_unsynced_changes) {
                    self.status.set(SyncStatus::Failed(format!(
                        "This browser has changes that belong to {}. Sign in with that account first.",
                        known.email
                    )));
                    return;
                }
                let plant_ids = self.garden().plants.into_iter().map(|plant| plant.id);
                store::forget_photos(plant_ids);
                self.state.set(LocalState::default());
            }
            self.state.update(|state| state.person = Some(person));
            store::save_token(&token);
            self.sync();
        });
    }

    /// Withdraws consent. Plants stay in this browser and events stay in the calendar.
    pub fn sign_out(self) {
        if let Some(token) = store::load_token(now_ms()) {
            revoke(&token);
        }
        store::forget_token();
        self.status.set(SyncStatus::SignedOut);
    }

    pub fn keep_this_browser(self, remote: &Garden) {
        self.state.update(|state| {
            state.garden.revision = remote.revision + 1;
            state.synced_revision = remote.revision;
        });
        self.status.set(SyncStatus::SignedOut);
        self.sync();
    }

    pub fn keep_calendar(self, remote: Garden) {
        self.adopt(remote);
        self.status.set(SyncStatus::SignedOut);
        self.sync();
    }

    fn adopt(self, garden: Garden) {
        self.state.update(|state| {
            state.synced_revision = garden.revision;
            state.garden = garden;
        });
    }

    /// Runs one sync at a time. A change made during a sync starts another after it.
    pub fn sync(self) {
        match self.status.get_untracked() {
            SyncStatus::Syncing => {
                self.sync_requested.set_value(true);
                return;
            }
            SyncStatus::Conflict(_) => return,
            _ => {}
        }
        let Some(token) = store::load_token(now_ms()) else {
            self.status.set(SyncStatus::SignedOut);
            return;
        };
        self.status.set(SyncStatus::Syncing);
        spawn_local(async move {
            loop {
                self.sync_requested.set_value(false);
                let outcome = self.sync_once(&token).await;
                let signed_out = store::load_token(now_ms()).is_none();
                match outcome {
                    Ok(_) if signed_out => self.status.set(SyncStatus::SignedOut),
                    Ok(None) if self.sync_requested.get_value() => continue,
                    Ok(None) => self.status.set(SyncStatus::Synced),
                    Ok(Some(remote)) => self.status.set(SyncStatus::Conflict(remote)),
                    Err(SyncError::Api(error)) => {
                        if error == ApiError::SignInExpired {
                            store::forget_token();
                        }
                        self.status.set(SyncStatus::Failed(error.message()));
                    }
                    Err(SyncError::TooLarge) => self.status.set(SyncStatus::Failed(
                        "This garden is too large for one calendar event. Shorten names or remove plants.".into(),
                    )),
                }
                return;
            }
        });
    }

    /// Returns the calendar's garden if a person has to choose between the two.
    async fn sync_once(self, token: &Token) -> Result<Option<Garden>, SyncError> {
        let client = Client::new(token.clone());
        let time_zone = time_zone();
        let calendar_id = client.find_or_create_calendar(&time_zone).await?;
        let events = client.visits(&calendar_id).await?;

        let (local, synced_revision) = self
            .state
            .with_untracked(|state| (state.garden.clone(), state.synced_revision));
        match decide(&local, synced_revision, recover(&events)) {
            Decision::KeepLocal => {}
            Decision::Adopt(garden) => self.adopt(garden),
            Decision::Conflict(garden) => return Ok(Some(garden)),
        }

        let garden = self.garden();
        if garden.revision == 0 {
            return Ok(None);
        }
        let day = self.today.get_untracked();
        for operation in operations(&garden, &events, day, &time_zone)? {
            match operation {
                Operation::Insert(event) => client.insert_event(&calendar_id, &event).await?,
                Operation::Replace { id, event } => {
                    client.replace_event(&calendar_id, &id, &event).await?;
                }
                Operation::Delete { id } => client.delete_event(&calendar_id, &id).await?,
            }
        }
        self.state
            .update(|state| state.synced_revision = garden.revision);
        self.record_waterings(&client, &calendar_id, &garden, &time_zone)
            .await?;
        Ok(None)
    }

    async fn record_waterings(
        self,
        client: &Client,
        calendar_id: &str,
        garden: &Garden,
        time_zone: &str,
    ) -> Result<(), ApiError> {
        while let Some(watering) = self
            .state
            .with_untracked(|state| state.unrecorded_waterings.first().cloned())
        {
            let plants: Vec<&Plant> = garden
                .plants
                .iter()
                .filter(|plant| watering.plants.contains(&plant.id))
                .collect();
            if !plants.is_empty() {
                let slot = Slot {
                    day: watering.day,
                    hour: garden.settings.reminder_hour,
                    time_zone,
                };
                client
                    .insert_event(calendar_id, &history_event(&plants, slot))
                    .await?;
            }
            self.state.update(|state| {
                state.unrecorded_waterings.remove(0);
            });
        }
        Ok(())
    }
}
