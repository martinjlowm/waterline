//! The Google Calendar resources Waterline reads and writes.

use crate::date::{Day, iso, long};
use crate::model::{Garden, Plant};
use crate::snapshot::{GardenTooLarge, from_properties, to_properties};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CALENDAR_NAME: &str = "Waterline";
/// Marks the calendar as ours, because a person can rename it.
pub const CALENDAR_MARKER: &str = "[waterline:garden]";

pub const KIND_KEY: &str = "waterline";
pub const KIND_VISIT: &str = "visit";
const KIND_HISTORY: &str = "history";
const DAY_KEY: &str = "day";
const VISIT_MINUTES: u8 = 15;
const NAMES_IN_TITLE_MAX: usize = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCalendar {
    pub summary: String,
    pub description: String,
    pub time_zone: String,
}

impl NewCalendar {
    pub fn in_time_zone(time_zone: &str) -> Self {
        Self {
            summary: CALENDAR_NAME.into(),
            description: format!("Watering visits planned by Waterline. {CALENDAR_MARKER}"),
            time_zone: time_zone.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEntry {
    pub id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub access_role: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    #[serde(default = "Vec::new")]
    pub items: Vec<T>,
    pub next_page_token: Option<String>,
}

pub fn own_calendar(entries: &[CalendarEntry]) -> Option<&CalendarEntry> {
    entries
        .iter()
        .find(|entry| entry.access_role == "owner" && entry.description.contains(CALENDAR_MARKER))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub summary: String,
    pub description: String,
    pub start: EventTime,
    pub end: EventTime,
    pub transparency: Transparency,
    pub reminders: Reminders,
    pub extended_properties: ExtendedProperties,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventTime {
    pub date_time: String,
    pub time_zone: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Transparency {
    Transparent,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminders {
    pub use_default: bool,
    pub overrides: Vec<Reminder>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reminder {
    pub method: ReminderMethod,
    pub minutes: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReminderMethod {
    Popup,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExtendedProperties {
    #[serde(default)]
    pub private: BTreeMap<String, String>,
}

/// An event as `events.list` returns it, limited to the fields the sync reads.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredEvent {
    pub id: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub extended_properties: ExtendedProperties,
}

impl StoredEvent {
    /// The planned day, which stays put when a person drags the event.
    pub fn planned_day(&self) -> Option<Day> {
        self.extended_properties.private.get(DAY_KEY)?.parse().ok()
    }

    pub fn garden(&self) -> Option<Garden> {
        from_properties(&self.extended_properties.private)
    }
}

/// When and where a person wants to be reminded.
#[derive(Clone, Copy, Debug)]
pub struct Slot<'a> {
    pub day: Day,
    pub hour: u8,
    pub time_zone: &'a str,
}

impl Slot<'_> {
    fn at_minute(self, minute: u8) -> EventTime {
        EventTime {
            date_time: format!("{}T{:02}:{minute:02}:00", iso(self.day), self.hour.min(23)),
            time_zone: self.time_zone.into(),
        }
    }
}

fn title(verb: &str, plants: &[&Plant]) -> String {
    let names: Vec<&str> = plants
        .iter()
        .take(NAMES_IN_TITLE_MAX)
        .map(|plant| plant.name.as_str())
        .collect();
    let listed = names.join(", ");
    match plants.len() {
        0 => "No plants to water".into(),
        1 => format!("{verb} {listed}"),
        count if count > NAMES_IN_TITLE_MAX => format!(
            "{verb} {count} plants: {listed} and {} more",
            count - NAMES_IN_TITLE_MAX
        ),
        count => format!("{verb} {count} plants: {listed}"),
    }
}

fn checklist(plants: &[&Plant]) -> String {
    let mut by_room: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for plant in plants {
        by_room.entry(&plant.room).or_default().push(&plant.name);
    }
    by_room
        .into_iter()
        .map(|(room, names)| {
            let heading = if room.is_empty() { "Plants" } else { room };
            format!("{heading}\n- {}", names.join("\n- "))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn visit_event(
    garden: &Garden,
    plants: &[&Plant],
    slot: Slot<'_>,
) -> Result<Event, GardenTooLarge> {
    let mut private = to_properties(garden)?;
    private.insert(KIND_KEY.into(), KIND_VISIT.into());
    private.insert(DAY_KEY.into(), slot.day.to_string());
    Ok(Event {
        summary: title("Water", plants),
        description: format!(
            "{}\n\nCheck the soil first. Mark the visit as done in Waterline to plan the next one.",
            checklist(plants)
        ),
        start: slot.at_minute(0),
        end: slot.at_minute(VISIT_MINUTES),
        transparency: Transparency::Transparent,
        reminders: Reminders {
            use_default: false,
            overrides: if plants.is_empty() {
                Vec::new()
            } else {
                vec![Reminder {
                    method: ReminderMethod::Popup,
                    minutes: 0,
                }]
            },
        },
        extended_properties: ExtendedProperties { private },
    })
}

/// The record of a finished visit. It holds no snapshot, so recovery never reads it.
pub fn history_event(plants: &[&Plant], slot: Slot<'_>) -> Event {
    Event {
        summary: title("Watered", plants),
        description: format!("{}\n\nWatered on {}.", checklist(plants), long(slot.day)),
        start: slot.at_minute(0),
        end: slot.at_minute(VISIT_MINUTES),
        transparency: Transparency::Transparent,
        reminders: Reminders {
            use_default: false,
            overrides: Vec::new(),
        },
        extended_properties: ExtendedProperties {
            private: BTreeMap::from([
                (KIND_KEY.into(), KIND_HISTORY.into()),
                (DAY_KEY.into(), slot.day.to_string()),
            ]),
        },
    }
}
