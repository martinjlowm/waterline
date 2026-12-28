use crate::date::{Day, Hemisphere, Season, season};
use planner::schedule::{Cadence, Gap, Grouping, LAST_DAY, Visit, plan};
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

    fn longest_interval_days(&self) -> u32 {
        [
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ]
        .into_iter()
        .map(|season| self.interval_days(season))
        .fold(1, u32::max)
    }

    /// The first day from `today` on when the days since the last watering reach the interval
    /// of that day. A plant that is due already keeps the day its current interval gives.
    pub fn due_day(&self, today: Day, hemisphere: Hemisphere) -> Day {
        let due_by_interval_of = |day| {
            self.last_watered_day
                .saturating_add(self.interval_days(season(day, hemisphere)))
        };
        let due_today = due_by_interval_of(today);
        if due_today <= today {
            return due_today;
        }
        let latest = self
            .last_watered_day
            .saturating_add(self.longest_interval_days());
        (today..latest)
            .find(|&day| due_by_interval_of(day) <= day)
            .unwrap_or(latest)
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
        let planned_days = self
            .plants
            .iter()
            .map(Plant::longest_interval_days)
            .fold(PLANNED_DAYS, u32::max);
        let horizon = today.saturating_add(planned_days).min(LAST_DAY);
        let seasons: Vec<Season> = (today..=horizon)
            .map(|day| season(day, self.settings.hemisphere))
            .collect();
        let cadences: Vec<Cadence> = self
            .plants
            .iter()
            .map(|plant| Cadence {
                last_watered_day: plant.last_watered_day.min(today),
                gaps: seasons
                    .iter()
                    .map(|&season| {
                        Gap::new(plant.interval_days(season), self.settings.grouping.into())
                    })
                    .collect(),
            })
            .collect();
        plan(&cadences, today, horizon).expect("every cadence covers the days up to the horizon")
    }

    pub fn plants_in(&self, visit: &Visit) -> Vec<&Plant> {
        visit
            .plants
            .iter()
            .filter_map(|&index| self.plants.get(index))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::day_from_civil;

    fn day(year: i32, month: u32, day_of_month: u32) -> Day {
        day_from_civil(year, month, day_of_month).unwrap()
    }

    fn garden(
        intervals: SeasonalIntervals,
        last_watered_day: Day,
        hemisphere: Hemisphere,
    ) -> Garden {
        let mut garden = Garden::default();
        garden.settings.grouping = GroupingPreference::Exact;
        garden.settings.hemisphere = hemisphere;
        garden.add(NewPlant {
            name: "Pothos".into(),
            species: String::new(),
            room: String::new(),
            care_id: None,
            intervals,
            last_watered_day,
        });
        garden
    }

    fn visit_days(garden: &Garden, today: Day) -> Vec<Day> {
        garden.visits(today).iter().map(|visit| visit.day).collect()
    }

    const POTHOS: SeasonalIntervals = SeasonalIntervals(7, 7, 10, 14);

    #[test]
    fn a_winter_plan_uses_spring_intervals_from_march() {
        let today = day(2027, 2, 10);
        let garden = garden(POTHOS, today, Hemisphere::Northern);
        assert_eq!(
            visit_days(&garden, today)[..4],
            [
                day(2027, 2, 24),
                day(2027, 3, 3),
                day(2027, 3, 10),
                day(2027, 3, 17)
            ]
        );
    }

    #[test]
    fn an_autumn_plan_waits_longer_from_december() {
        let today = day(2026, 11, 14);
        let garden = garden(POTHOS, today, Hemisphere::Northern);
        assert_eq!(
            visit_days(&garden, today)[..3],
            [day(2026, 11, 24), day(2026, 12, 8), day(2026, 12, 22)]
        );
    }

    #[test]
    fn the_shelf_and_the_plan_agree_on_every_day_of_a_year() {
        for hemisphere in [Hemisphere::Northern, Hemisphere::Southern] {
            for intervals in [POTHOS, SeasonalIntervals(14, 10, 30, 60)] {
                for today in day(2026, 1, 1)..=day(2026, 12, 31) {
                    for waited_days in [0, 5, 9, 13, 40, 90] {
                        let garden = garden(intervals, today - waited_days, hemisphere);
                        let due = garden.plants[0].due_day(today, hemisphere);
                        assert_eq!(garden.visits(today)[0].day, due.max(today));
                    }
                }
            }
        }
    }
}
