use crate::date::{Day, Hemisphere};
use crate::sunlight::{Latitude, daily_energy_mj};
use planner::schedule::{Cadence, Gap, Grouping, LAST_DAY, Visit, plan};
use serde::{Deserialize, Serialize};

pub const LONGEST_INTERVAL_DAYS: u32 = 120;
const PLANNED_DAYS: u32 = 56;
const MOIST_SOIL_DAYS: u32 = 2;
/// Soil that is dry today ran out of water at least this long ago.
const DRY_SOIL_DAYS: u32 = 1;
const WHOLE_PERMILLE: u32 = 1000;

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
    #[serde(rename = "l", default, skip_serializing_if = "Option::is_none")]
    pub shared_latitude: Option<Latitude>,
}

impl Settings {
    pub fn latitude(&self) -> Latitude {
        self.shared_latitude
            .unwrap_or(Latitude::assumed_in(self.hemisphere))
    }

    /// Sets the hemisphere too, so it still holds after the person removes the latitude.
    pub fn share_latitude(&mut self, latitude: Latitude) {
        self.shared_latitude = Some(latitude);
        self.hemisphere = latitude.hemisphere();
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            reminder_hour: 9,
            grouping: GroupingPreference::default(),
            hemisphere: Hemisphere::default(),
            shared_latitude: None,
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

/// The solar energy that stands for each season of the catalogue, in megajoules per square
/// metre and day. Each is the energy in the middle of that season at 40 degrees north.
const SPRING_ENERGY_MJ: f64 = 34.7;
const SUMMER_ENERGY_MJ: f64 = 40.8;
const AUTUMN_ENERGY_MJ: f64 = 22.5;
const WINTER_ENERGY_MJ: f64 = 15.0;

/// Days between waterings in spring, summer, autumn and winter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonalIntervals(pub u32, pub u32, pub u32, pub u32);

impl SeasonalIntervals {
    pub fn every(days: u32) -> Self {
        Self(days, days, days, days)
    }

    fn longest(self) -> u32 {
        self.0.max(self.1).max(self.2).max(self.3)
    }

    pub fn at_energy(self, energy_mj: f64) -> u32 {
        let by_rising_energy = [
            (WINTER_ENERGY_MJ, self.3),
            (AUTUMN_ENERGY_MJ, self.2),
            (SPRING_ENERGY_MJ, self.0),
            (SUMMER_ENERGY_MJ, self.1),
        ];
        for pair in by_rising_energy.windows(2) {
            let [(darker_mj, darker_days), (brighter_mj, brighter_days)] = [pair[0], pair[1]];
            if energy_mj <= brighter_mj {
                let share = ((energy_mj - darker_mj) / (brighter_mj - darker_mj)).max(0.0);
                let days = f64::from(darker_days)
                    + share * (f64::from(brighter_days) - f64::from(darker_days));
                return days.round() as u32;
            }
        }
        self.1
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
    /// Added to the interval of every day, until a soil report replaces it with a share.
    #[serde(rename = "a", default)]
    pub adjustment_days: i32,
    /// The part of each interval the plant waits, in thousandths. A part suits a long winter
    /// interval and a short summer one alike, where a number of days fits only one of them.
    #[serde(
        rename = "k",
        default = "whole_permille",
        skip_serializing_if = "is_whole"
    )]
    pub interval_share_permille: u32,
    #[serde(rename = "l")]
    pub last_watered_day: Day,
}

fn whole_permille() -> u32 {
    WHOLE_PERMILLE
}

fn is_whole(share_permille: &u32) -> bool {
    *share_permille == WHOLE_PERMILLE
}

impl Plant {
    fn shortened(&self, interval_days: u32) -> u32 {
        (interval_days * self.interval_share_permille + WHOLE_PERMILLE / 2) / WHOLE_PERMILLE
    }

    fn adjusted(&self, interval_days: u32) -> u32 {
        self.shortened(interval_days)
            .saturating_add_signed(self.adjustment_days)
            .clamp(1, LONGEST_INTERVAL_DAYS)
    }

    fn interval_days(&self, energy_mj: f64) -> u32 {
        self.adjusted(self.intervals.at_energy(energy_mj))
    }

    pub fn interval_days_on(&self, day: Day, latitude: Latitude) -> u32 {
        self.interval_days(daily_energy_mj(latitude, day))
    }

    fn fit_interval(&mut self, energy_mj: f64, wanted_days: u32) {
        let catalogue_days = self.intervals.at_energy(energy_mj).max(1);
        self.interval_share_permille = wanted_days * WHOLE_PERMILLE / catalogue_days;
        self.adjustment_days = 0;
    }

    fn longest_interval_days(&self) -> u32 {
        self.adjusted(self.intervals.longest())
    }

    /// The first day from `today` on when the days since the last watering reach the interval
    /// of that day. A plant that is due already keeps the day its current interval gives.
    pub fn due_day(&self, today: Day, latitude: Latitude) -> Day {
        let due_by_interval_of = |day| {
            self.last_watered_day
                .saturating_add(self.interval_days_on(day, latitude))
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
            interval_share_permille: WHOLE_PERMILLE,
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
        let energy_mj = daily_energy_mj(self.settings.latitude(), today);
        if let Some(plant) = self.plants.iter_mut().find(|plant| plant.id == id) {
            let wanted_days = (today + MOIST_SOIL_DAYS)
                .saturating_sub(plant.last_watered_day)
                .min(LONGEST_INTERVAL_DAYS);
            if wanted_days > plant.interval_days(energy_mj) {
                plant.fit_interval(energy_mj, wanted_days);
            }
        }
        self.revision += 1;
    }

    /// Shortens the interval if the soil dried out before the plant was due. Call it before
    /// `water`, because the days since the last watering are the evidence.
    ///
    /// One report takes away at most half of the interval.
    pub fn report_dry_soil(&mut self, id: u32, today: Day) {
        let energy_mj = daily_energy_mj(self.settings.latitude(), today);
        if let Some(plant) = self.plants.iter_mut().find(|plant| plant.id == id) {
            let waited_days = today.saturating_sub(plant.last_watered_day);
            let interval_days = plant.interval_days(energy_mj);
            let wanted_days = waited_days
                .saturating_sub(DRY_SOIL_DAYS)
                .max(interval_days.div_ceil(2));
            if waited_days > 0 && wanted_days < interval_days {
                plant.fit_interval(energy_mj, wanted_days);
            }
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
        let latitude = self.settings.latitude();
        let energies_mj: Vec<f64> = (today..=horizon)
            .map(|day| daily_energy_mj(latitude, day))
            .collect();
        let cadences: Vec<Cadence> = self
            .plants
            .iter()
            .map(|plant| Cadence {
                last_watered_day: plant.last_watered_day.min(today),
                gaps: energies_mj
                    .iter()
                    .map(|&energy_mj| {
                        Gap::new(
                            plant.interval_days(energy_mj),
                            self.settings.grouping.into(),
                        )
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

    const POTHOS: SeasonalIntervals = SeasonalIntervals(7, 7, 10, 14);

    fn day(year: i32, month: u32, day_of_month: u32) -> Day {
        day_from_civil(year, month, day_of_month).unwrap()
    }

    fn latitude(degrees: i8) -> Latitude {
        degrees.try_into().unwrap()
    }

    fn days_in(intervals: SeasonalIntervals, degrees: i8, day: Day) -> u32 {
        intervals.at_energy(daily_energy_mj(latitude(degrees), day))
    }

    #[test]
    fn the_middle_of_each_season_has_the_interval_of_the_catalogue() {
        let intervals = SeasonalIntervals(14, 10, 30, 60);
        let middles = [
            day(2026, 4, 15),
            day(2026, 7, 15),
            day(2026, 10, 15),
            day(2026, 1, 15),
        ];
        assert_eq!(
            middles.map(|day| days_in(intervals, 40, day)),
            [14, 10, 30, 60]
        );
    }

    #[test]
    fn the_interval_follows_the_sun_of_the_place() {
        let [june, october, december] = [day(2026, 6, 21), day(2026, 10, 15), day(2026, 12, 21)];
        let in_place = |degrees| [june, october, december].map(|day| days_in(POTHOS, degrees, day));
        assert_eq!(in_place(56), [7, 14, 14]);
        assert_eq!(in_place(1), [7, 7, 7]);
        assert_eq!(in_place(-34), [13, 7, 7]);
    }

    #[test]
    fn the_interval_changes_by_one_day_at_a_time() {
        for degrees in [-40, 40, 56] {
            for today in day(2026, 1, 1)..day(2027, 1, 1) {
                let [now, next] = [today, today + 1].map(|day| days_in(POTHOS, degrees, day));
                assert!(now.abs_diff(next) <= 1);
            }
        }
    }

    #[test]
    fn the_shelf_and_the_plan_agree_on_every_day_of_a_year() {
        for degrees in [-40, 1, 40, 56, 80] {
            for intervals in [POTHOS, SeasonalIntervals(14, 10, 30, 60)] {
                for today in day(2026, 1, 1)..=day(2026, 12, 31) {
                    for waited_days in [0, 5, 9, 13, 40, 90] {
                        let mut garden = Garden::default();
                        garden.settings.grouping = GroupingPreference::Exact;
                        garden.settings.share_latitude(latitude(degrees));
                        garden.add(NewPlant {
                            name: "Pothos".into(),
                            species: String::new(),
                            room: String::new(),
                            care_id: None,
                            intervals,
                            last_watered_day: today - waited_days,
                        });
                        let due = garden.plants[0].due_day(today, latitude(degrees));
                        assert_eq!(garden.visits(today)[0].day, due.max(today));
                    }
                }
            }
        }
    }

    fn winter_garden(intervals: SeasonalIntervals, waited_days: u32) -> Garden {
        let mut garden = Garden::default();
        garden.add(NewPlant {
            name: "Cactus".into(),
            species: String::new(),
            room: String::new(),
            care_id: None,
            intervals,
            last_watered_day: JANUARY_15_2026 - waited_days,
        });
        garden
    }

    fn winter_and_summer_days(garden: &Garden) -> [u32; 2] {
        [JANUARY_15_2026, JANUARY_15_2026 + 181]
            .map(|day| garden.plants[0].interval_days_on(day, latitude(40)))
    }

    const JANUARY_15_2026: Day = 20_468;
    const CACTUS: SeasonalIntervals = SeasonalIntervals(14, 14, 30, 90);

    #[test]
    fn dry_soil_in_winter_shortens_the_summer_in_proportion() {
        let mut garden = winter_garden(CACTUS, 61);
        assert_eq!(winter_and_summer_days(&garden), [90, 14]);
        garden.report_dry_soil(1, JANUARY_15_2026);
        assert_eq!(winter_and_summer_days(&garden), [60, 9]);
    }

    #[test]
    fn dry_soil_shortens_only_a_plant_that_was_not_late() {
        for (waited_days, expected_days) in [
            (0, 14),
            (1, 7),
            (5, 7),
            (10, 9),
            (14, 13),
            (15, 14),
            (30, 14),
        ] {
            let mut garden = winter_garden(POTHOS, waited_days);
            garden.report_dry_soil(1, JANUARY_15_2026);
            assert_eq!(winter_and_summer_days(&garden)[0], expected_days);
        }
    }

    #[test]
    fn moist_soil_in_winter_lengthens_the_summer_in_proportion() {
        let mut garden = winter_garden(CACTUS, 98);
        garden.report_moist_soil(1, JANUARY_15_2026);
        assert_eq!(winter_and_summer_days(&garden), [100, 16]);
    }

    #[test]
    fn moist_soil_gives_two_more_days_from_today() {
        for (waited_days, expected_days) in [(5, 14), (12, 14), (14, 16), (20, 22), (200, 120)] {
            let mut garden = winter_garden(POTHOS, waited_days);
            garden.report_moist_soil(1, JANUARY_15_2026);
            assert_eq!(winter_and_summer_days(&garden)[0], expected_days);
        }
    }

    #[test]
    fn the_latest_report_decides_the_interval() {
        let mut garden = winter_garden(POTHOS, 18);
        garden.report_moist_soil(1, JANUARY_15_2026);
        assert_eq!(winter_and_summer_days(&garden), [20, 10]);
        garden.report_dry_soil(1, JANUARY_15_2026);
        assert_eq!(winter_and_summer_days(&garden), [17, 8]);
        garden.report_moist_soil(1, JANUARY_15_2026);
        assert_eq!(winter_and_summer_days(&garden), [20, 10]);
    }

    #[test]
    fn a_report_turns_added_days_into_a_share() {
        let mut garden = winter_garden(POTHOS, 19);
        garden.plants[0].adjustment_days = 5;
        assert_eq!(winter_and_summer_days(&garden), [19, 12]);
        garden.report_moist_soil(1, JANUARY_15_2026);
        assert_eq!(winter_and_summer_days(&garden), [21, 11]);
        assert_eq!(garden.plants[0].adjustment_days, 0);
    }

    #[test]
    fn every_early_report_gives_exactly_the_interval_it_asks_for() {
        for winter_days in 2..=LONGEST_INTERVAL_DAYS {
            for waited_days in winter_days.div_ceil(2) + 1..=winter_days {
                let intervals = SeasonalIntervals(7, 7, 10, winter_days);
                let mut garden = winter_garden(intervals, waited_days);
                garden.report_dry_soil(1, JANUARY_15_2026);
                assert_eq!(winter_and_summer_days(&garden)[0], waited_days - 1);
            }
        }
    }

    #[test]
    fn a_plant_saved_without_a_share_keeps_its_interval() {
        let saved = r#"{"i":1,"n":"Pothos","w":[7,7,10,14],"a":2,"l":20468}"#;
        let plant: Plant = serde_json::from_str(saved).unwrap();
        assert_eq!(plant.interval_days_on(JANUARY_15_2026, latitude(40)), 16);
        assert_eq!(serde_json::to_string(&plant).unwrap(), saved);
    }

    #[test]
    fn settings_saved_without_a_latitude_still_load() {
        let settings: Settings = serde_json::from_str(r#"{"h":9,"g":"b","e":"s"}"#).unwrap();
        assert_eq!(settings.latitude(), latitude(-40));
        assert_eq!(
            serde_json::to_string(&settings).unwrap(),
            r#"{"h":9,"g":"b","e":"s"}"#
        );
    }
}
