//! What to change in the calendar, and which side to trust.

use crate::calendar::{Event, Slot, StoredEvent, visit_event};
use crate::date::Day;
use crate::model::{Garden, Plant};
use crate::snapshot::GardenTooLarge;
use planner::reconcile::reconcile;
use planner::revisions::{Resolution, newest, resolve};

#[derive(Clone, Debug, PartialEq)]
pub enum Operation {
    Insert(Box<Event>),
    Replace { id: String, event: Box<Event> },
    Delete { id: String },
}

/// The newest garden that any scheduled event still holds.
pub fn recover(events: &[StoredEvent]) -> Option<Garden> {
    let mut gardens: Vec<Garden> = events.iter().filter_map(StoredEvent::garden).collect();
    let revisions: Vec<u64> = gardens.iter().map(|garden| garden.revision).collect();
    newest(&revisions).map(|index| gardens.swap_remove(index))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    KeepLocal,
    Adopt(Garden),
    /// Both sides changed since they last agreed, so a person has to choose.
    Conflict(Garden),
}

pub fn decide(local: &Garden, synced_revision: u64, remote: Option<Garden>) -> Decision {
    let Some(remote) = remote else {
        return Decision::KeepLocal;
    };
    // An interrupted sync leaves the same garden on both sides.
    if remote == *local {
        return Decision::KeepLocal;
    }
    match resolve(local.revision, synced_revision, remote.revision) {
        Resolution::KeepLocal => Decision::KeepLocal,
        Resolution::AdoptRemote => Decision::Adopt(remote),
        Resolution::Conflict => Decision::Conflict(remote),
    }
}

/// Brings the calendar to the garden's plan. Deletions come last, so a snapshot exists
/// at every moment of an interrupted sync.
pub fn operations(
    garden: &Garden,
    existing: &[StoredEvent],
    today: Day,
    time_zone: &str,
) -> Result<Vec<Operation>, GardenTooLarge> {
    let visits = garden.visits(today);
    let mut wanted: Vec<(Day, Vec<&Plant>)> = visits
        .iter()
        .map(|visit| (visit.day, garden.plants_in(visit)))
        .collect();
    if wanted.is_empty() {
        // An empty garden needs a snapshot too, or recovery finds the plants again.
        wanted.push((today, Vec::new()));
    }

    let (dated, undated): (Vec<_>, Vec<_>) = existing
        .iter()
        .partition(|event| event.planned_day().is_some());
    let existing_days: Vec<Day> = dated
        .iter()
        .filter_map(|event| event.planned_day())
        .collect();
    let wanted_days: Vec<Day> = wanted.iter().map(|(day, _)| *day).collect();
    let changes = reconcile(&existing_days, &wanted_days);

    let mut operations = Vec::new();
    for ((day, plants), matched) in wanted.iter().zip(&changes.matches) {
        let slot = Slot {
            day: *day,
            hour: garden.settings.reminder_hour,
            time_zone,
        };
        let event = Box::new(visit_event(garden, plants, slot)?);
        match matched.map(|index| dated[index]) {
            None => operations.push(Operation::Insert(event)),
            Some(stored) if is_current(stored, &event) => {}
            Some(stored) => operations.push(Operation::Replace {
                id: stored.id.clone(),
                event,
            }),
        }
    }
    operations.extend(
        changes
            .deletions
            .iter()
            .map(|&index| dated[index])
            .chain(undated)
            .map(|event| Operation::Delete {
                id: event.id.clone(),
            }),
    );
    Ok(operations)
}

fn is_current(stored: &StoredEvent, wanted: &Event) -> bool {
    stored.summary == wanted.summary && stored.extended_properties == wanted.extended_properties
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{NewPlant, SeasonalIntervals};

    /// Applies operations the way Google Calendar does.
    fn apply(calendar: &mut Vec<StoredEvent>, operations: Vec<Operation>) {
        let stored = |id: String, event: Event| StoredEvent {
            id,
            summary: event.summary,
            extended_properties: event.extended_properties,
        };
        for operation in operations {
            match operation {
                Operation::Insert(event) => {
                    let id = format!("event-{}", calendar.len());
                    calendar.push(stored(id, *event));
                }
                Operation::Replace { id, event } => {
                    let slot = calendar.iter_mut().find(|event| event.id == id).unwrap();
                    *slot = stored(id, *event);
                }
                Operation::Delete { id } => calendar.retain(|event| event.id != id),
            }
        }
    }

    // Covers the conversion between calendar events and the planner, which Verus does not prove.
    #[test]
    fn a_cleared_browser_recovers_from_the_calendar() {
        let today = 20_800;
        let mut garden = Garden::default();
        for (name, days) in [("Monstera", 7), ("Fern", 5), ("Cactus", 60)] {
            garden.add(NewPlant {
                name: name.into(),
                species: String::new(),
                room: String::new(),
                care_id: None,
                intervals: SeasonalIntervals::every(days),
                last_watered_day: today,
            });
        }
        let mut calendar = Vec::new();
        let plan = operations(&garden, &calendar, today, "Europe/Copenhagen").unwrap();
        apply(&mut calendar, plan);

        let recovered = recover(&calendar);
        assert_eq!(recovered.as_ref(), Some(&garden));
        assert_eq!(
            decide(&Garden::default(), 0, recovered),
            Decision::Adopt(garden.clone())
        );
        let unchanged = operations(&garden, &calendar, today, "Europe/Copenhagen").unwrap();
        assert_eq!(unchanged, Vec::new());

        for id in [1, 2, 3] {
            garden.remove(id);
        }
        let plan = operations(&garden, &calendar, today + 3, "Europe/Copenhagen").unwrap();
        apply(&mut calendar, plan);
        assert_eq!(calendar.len(), 1);
        assert_eq!(recover(&calendar), Some(garden));
    }
}
