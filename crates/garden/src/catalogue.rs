//! Watering intervals per plant type, from plantfolio-common-plants.

use crate::model::SeasonalIntervals;
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CareEntry {
    pub id: String,
    pub type_name: String,
    /// Free text that names the species, such as `Epipremnum aureum (Golden pothos)`.
    pub common_examples: String,
    pub care_tips: String,
    pub spring_interval: Option<u32>,
    pub summer_interval: Option<u32>,
    pub fall_interval: Option<u32>,
    pub winter_interval: Option<u32>,
    pub light_preference: Light,
    pub plant_toxicity: Toxicity,
    pub category: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Light {
    LowIndirect,
    MediumIndirect,
    BrightIndirect,
    StrongDirect,
    OutdoorFullSun,
    OutdoorPartialSun,
    OutdoorShade,
}

impl Light {
    pub fn label(self) -> &'static str {
        match self {
            Light::LowIndirect => "Low, indirect light",
            Light::MediumIndirect => "Medium, indirect light",
            Light::BrightIndirect => "Bright, indirect light",
            Light::StrongDirect => "Direct sun",
            Light::OutdoorFullSun => "Outdoors, full sun",
            Light::OutdoorPartialSun => "Outdoors, partial sun",
            Light::OutdoorShade => "Outdoors, shade",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Toxicity {
    NonToxic,
    MildlyToxic,
    Toxic,
    Unknown,
}

impl Toxicity {
    pub fn label(self) -> &'static str {
        match self {
            Toxicity::NonToxic => "Not toxic to pets",
            Toxicity::MildlyToxic => "Mildly toxic to pets",
            Toxicity::Toxic => "Toxic to pets",
            Toxicity::Unknown => "Toxicity unknown",
        }
    }
}

impl CareEntry {
    /// A season without data uses the longest interval of the other seasons, because
    /// too much water harms a resting plant more than too little.
    pub fn intervals(&self) -> Option<SeasonalIntervals> {
        let seasons = [
            self.spring_interval,
            self.summer_interval,
            self.fall_interval,
            self.winter_interval,
        ];
        let longest = seasons.into_iter().flatten().max()?;
        let [spring, summer, autumn, winter] = seasons.map(|days| days.unwrap_or(longest));
        Some(SeasonalIntervals(spring, summer, autumn, winter))
    }

    fn is_houseplant(&self) -> bool {
        self.category.starts_with("Houseplants")
    }

    /// Entries that name fewer plants describe them more closely.
    fn breadth(&self) -> usize {
        self.common_examples.matches(',').count()
    }
}

/// Entries that mention `query`, those with a matching name first.
pub fn search<'a>(entries: &'a [CareEntry], query: &str, limit: usize) -> Vec<&'a CareEntry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<&CareEntry> = entries
        .iter()
        .filter(|entry| {
            entry.type_name.to_lowercase().contains(&query)
                || entry.common_examples.to_lowercase().contains(&query)
        })
        .collect();
    found.sort_by_key(|entry| {
        let name = entry.type_name.to_lowercase();
        (
            !name.contains(&query),
            !entry.is_houseplant(),
            entry.breadth(),
        )
    });
    found.truncate(limit);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = include_str!("../../../data/watering.json");

    #[test]
    fn every_shipped_entry_has_an_interval() {
        let entries: Vec<CareEntry> = serde_json::from_str(DATA).unwrap();
        assert!(entries.iter().all(|entry| entry.intervals().is_some()));
    }
}
