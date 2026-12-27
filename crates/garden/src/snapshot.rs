//! The garden as calendar properties, so that any scheduled event can restore it.

use crate::model::Garden;
use planner::chunks::{join, split};
use std::collections::BTreeMap;
use std::fmt::Write;

const CHUNK_KEY: &str = "garden.";
/// An event holds 32 kB of properties. The rest is headroom for keys and markers.
const SNAPSHOT_BYTES_MAX: usize = 30_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GardenTooLarge {
    pub snapshot_bytes: usize,
}

/// Escapes everything outside ASCII, so that one byte is one character of a property.
fn ascii_json(garden: &Garden) -> String {
    let json = serde_json::to_string(garden).expect("a garden has only string keys");
    let mut ascii = String::with_capacity(json.len());
    for character in json.chars() {
        if character.is_ascii() {
            ascii.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                write!(ascii, "\\u{unit:04x}").expect("writing to a String succeeds");
            }
        }
    }
    ascii
}

pub fn to_properties(garden: &Garden) -> Result<BTreeMap<String, String>, GardenTooLarge> {
    let bytes = ascii_json(garden).into_bytes();
    if bytes.len() > SNAPSHOT_BYTES_MAX {
        return Err(GardenTooLarge {
            snapshot_bytes: bytes.len(),
        });
    }
    Ok(split(&bytes)
        .into_iter()
        .enumerate()
        .map(|(index, chunk)| {
            let value = String::from_utf8(chunk).expect("the snapshot is ASCII");
            (format!("{CHUNK_KEY}{index}"), value)
        })
        .collect())
}

/// `None` if a part is missing or cut short.
pub fn from_properties(properties: &BTreeMap<String, String>) -> Option<Garden> {
    let chunks: Vec<Vec<u8>> = (0..)
        .map_while(|index| properties.get(&format!("{CHUNK_KEY}{index}")))
        .map(|value| value.clone().into_bytes())
        .collect();
    serde_json::from_slice(&join(&chunks)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{NewPlant, SeasonalIntervals};

    // Verus proves split and join. Serde and the escaping are outside its reach.
    #[test]
    fn a_garden_survives_the_calendar() {
        let mut garden = Garden::default();
        for number in 0..60 {
            garden.add(NewPlant {
                name: format!("Bjørns \"Monstera\" 🌿 {number}"),
                species: "Monstera deliciosa".into(),
                room: "Køkken".into(),
                care_id: Some("monstera".into()),
                intervals: SeasonalIntervals(7, 7, 10, 14),
                last_watered_day: 20_000,
            });
        }
        let properties = to_properties(&garden).unwrap();
        assert!(properties.len() > 1);
        assert!(
            properties
                .values()
                .all(|value| value.chars().count() <= 1024)
        );
        assert_eq!(from_properties(&properties), Some(garden));
    }
}
