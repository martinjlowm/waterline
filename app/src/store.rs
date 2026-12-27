//! What this browser keeps. Nothing here is sent to a Waterline server, because there is none.

use garden::date::Day;
use garden::model::Garden;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use web_sys::Storage;

const STATE_KEY: &str = "waterline.state";
const TOKEN_KEY: &str = "waterline.token";
const PHOTO_KEY: &str = "waterline.photo.";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LocalState {
    pub garden: Garden,
    /// The last revision that the calendar also held.
    pub synced_revision: u64,
    pub person: Option<Person>,
    /// Finished visits that the calendar does not record yet.
    #[serde(default)]
    pub unrecorded_waterings: Vec<Watering>,
}

impl LocalState {
    pub fn has_unsynced_changes(&self) -> bool {
        self.garden.revision > self.synced_revision
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Watering {
    pub day: Day,
    pub plants: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub sub: String,
    pub email: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Token {
    pub access_token: String,
    pub expires_at_ms: f64,
}

fn local() -> Option<Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// Session storage ends with the tab, so an access token never outlives it.
fn session() -> Option<Storage> {
    web_sys::window()?.session_storage().ok()?
}

fn read<T: DeserializeOwned>(storage: Option<Storage>, key: &str) -> Option<T> {
    serde_json::from_str(&storage?.get_item(key).ok()??).ok()
}

/// Returns whether the browser accepted the value. A full or blocked storage does not.
fn write<T: Serialize>(storage: Option<Storage>, key: &str, value: &T) -> bool {
    let (Some(storage), Ok(json)) = (storage, serde_json::to_string(value)) else {
        return false;
    };
    storage.set_item(key, &json).is_ok()
}

pub fn load_state() -> LocalState {
    read(local(), STATE_KEY).unwrap_or_default()
}

pub fn save_state(state: &LocalState) -> bool {
    write(local(), STATE_KEY, state)
}

pub fn load_token(now_ms: f64) -> Option<Token> {
    read::<Token>(session(), TOKEN_KEY).filter(|token| token.expires_at_ms > now_ms)
}

pub fn save_token(token: &Token) {
    write(session(), TOKEN_KEY, token);
}

pub fn forget_token() {
    if let Some(storage) = session() {
        let _ = storage.remove_item(TOKEN_KEY);
    }
}

pub fn load_photo(plant_id: u32) -> Option<String> {
    local()?.get_item(&format!("{PHOTO_KEY}{plant_id}")).ok()?
}

pub fn save_photo(plant_id: u32, data_url: &str) {
    if let Some(storage) = local() {
        let _ = storage.set_item(&format!("{PHOTO_KEY}{plant_id}"), data_url);
    }
}

pub fn forget_photo(plant_id: u32) {
    if let Some(storage) = local() {
        let _ = storage.remove_item(&format!("{PHOTO_KEY}{plant_id}"));
    }
}

pub fn forget_photos(plant_ids: impl IntoIterator<Item = u32>) {
    plant_ids.into_iter().for_each(forget_photo);
}
