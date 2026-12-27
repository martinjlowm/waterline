use crate::date::{Day, Hemisphere, Season, season};
use planner::schedule::{Cadence, Grouping, LAST_DAY, Visit, plan};
use serde::{Deserialize, Serialize};

pub const LONGEST_INTERVAL_DAYS: u32 = 120;
const PLANNED_DAYS: u32 = 56;
const MOIST_SOIL_DAYS: u32 = 2;

/// Field names are short because every scheduled event carries the whole garden.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Garden {
    #[serde(rename = "r")]
    pub revision: u64,
    #[serde(rename = "s")]
    pub settings: Settings,
    #[serde(rename = "p")]
    pub plants: Vec<Plant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(rename = "h")]
    pub reminder_hour: u8,
    #[serde(rename = "g")]
    pub grouping: GroupingPreference,
    #[serde(rename = "e")]
    pub hemisphere: Hemisphere,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            reminder_hour: 9,
            grouping: GroupingPreference::default(),
            hemisphere: Hemisphere::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupingPreference {
    #[serde(rename = "x")]
    Exact,
    #[default]
    #[serde(rename = "b")]
    Balanced,
    #[serde(rename = "e")]
    Eager,
}

impl From<GroupingPreference> for Grouping {
    fn from(preference: GroupingPreference) -> Self {
        match preference {
            GroupingPreference::Exact => Grouping::Exact,
            GroupingPreference::Balanced => Grouping::Balanced,
            GroupingPreference::Eager => Grouping::Eager,
        }
    }
}

/// Days between waterings in each season.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonalIntervals(pub u32, pub u32, pub u32, pub u32);

impl SeasonalIntervals {
    pub fn every(days: u32) -> Self {
        Self(days, days, days, days)
    }

    pub fn during(self, season: Season) -> u32 {
        match season {
            Season::Spring => self.0,
            Season::Summer => self.1,
            Season::Autumn => self.2,
            Season::Winter => self.3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plant {
    #[serde(rename = "i")]
    pub id: u32,
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "s", default, skip_serializing_if = "String::is_empty")]
    pub species: String,
    #[serde(rename = "m", default, skip_serializing_if = "String::is_empty")]
    pub room: String,
    /// The catalogue entry the intervals came from.
    #[serde(rename = "c", default, skip_serializing_if = "Option::is_none")]
    pub care_id: Option<String>,
    #[serde(rename = "w")]
    pub intervals: SeasonalIntervals,
    /// Added to every seasonal interval. Each report of moist soil increases it.
    #[serde(rename = "a", default)]
    pub adjustment_days: i32,
    #[serde(rename = "l")]
    pub last_watered_day: Day,
}

impl Plant {
    pub fn interval_days(&self, season: Season) -> u32 {
        self.intervals
            .during(season)
            .saturating_add_signed(self.adjustment_days)
            .clamp(1, LONGEST_INTERVAL_DAYS)
    }

    pub fn due_day(&self, season: Season) -> Day {
        self.last_watered_day
            .saturating_add(self.interval_days(season))
    }
}

/// What a person enters for a plant. The garden assigns the identity.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPlant {
    pub name: String,
    pub species: String,
    pub room: String,
    pub care_id: Option<String>,
    pub intervals: SeasonalIntervals,
    pub last_watered_day: Day,
}

impl Garden {
    pub fn add(&mut self, plant: NewPlant) -> u32 {
        let id = self.plants.iter().map(|plant| plant.id).max().unwrap_or(0) + 1;
        self.plants.push(Plant {
            id,
            name: plant.name,
            species: plant.species,
            room: plant.room,
            care_id: plant.care_id,
            intervals: plant.intervals,
            adjustment_days: 0,
            last_watered_day: plant.last_watered_day,
        });
        self.revision += 1;
        id
    }

    pub fn remove(&mut self, id: u32) {
        self.plants.retain(|plant| plant.id != id);
        self.revision += 1;
    }

    pub fn water(&mut self, ids: &[u32], today: Day) {
        for plant in &mut self.plants {
            if ids.contains(&plant.id) {
                plant.last_watered_day = today;
            }
        }
        self.revision += 1;
    }

    /// Moves the plant's deadline past today, and keeps the longer interval.
    pub fn report_moist_soil(&mut self, id: u32, today: Day) {
        let season = season(today, self.settings.hemisphere);
        if let Some(plant) = self.plants.iter_mut().find(|plant| plant.id == id) {
            let wanted_days = (today + MOIST_SOIL_DAYS)
                .saturating_sub(plant.last_watered_day)
                .clamp(1, LONGEST_INTERVAL_DAYS);
            let base_days = plant.intervals.during(season);
            plant.adjustment_days = plant
                .adjustment_days
                .max(wanted_days as i32 - base_days as i32);
        }
        self.revision += 1;
    }

    pub fn change_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.revision += 1;
    }

    /// Every visit over the coming weeks. Each plant appears in at least one of them.
    pub fn visits(&self, today: Day) -> Vec<Visit> {
        let season = season(today, self.settings.hemisphere);
        let cadences: Vec<Cadence> = self
            .plants
            .iter()
            .map(|plant| {
                Cadence::new(
                    plant.last_watered_day.min(today),
                    plant.interval_days(season),
                    self.settings.grouping.into(),
                )
            })
            .collect();
        let longest_interval_days = cadences
            .iter()
            .map(|cadence| cadence.longest_gap_days)
            .max()
            .unwrap_or(0);
        let horizon = today
            .saturating_add(PLANNED_DAYS.max(longest_interval_days))
            .min(LAST_DAY);
        plan(&cadences, today, horizon).expect("cadences and horizon are in range by construction")
    }

    pub fn plants_in(&self, visit: &Visit) -> Vec<&Plant> {
        visit
            .plants
            .iter()
            .filter_map(|&index| self.plants.get(index))
            .collect()
    }
}
