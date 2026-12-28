//! How much energy the sun can deliver at a place on a day.

use crate::date::{Day, Hemisphere, day_of_year};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
use std::fmt;

const SOLAR_CONSTANT_MJ_PER_M2_MINUTE: f64 = 0.0820;
const MINUTES_PER_DAY: f64 = 24.0 * 60.0;
const DAYS_PER_YEAR: f64 = 365.0;

/// Whole degrees, positive to the north. One degree is about 111 km, so it names no address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "i8", into = "i8")]
pub struct Latitude(i8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotALatitude;

impl fmt::Display for NotALatitude {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a latitude is between -90 and 90 degrees")
    }
}

impl TryFrom<i8> for Latitude {
    type Error = NotALatitude;

    fn try_from(degrees: i8) -> Result<Self, NotALatitude> {
        if (-90..=90).contains(&degrees) {
            Ok(Self(degrees))
        } else {
            Err(NotALatitude)
        }
    }
}

impl From<Latitude> for i8 {
    fn from(latitude: Latitude) -> Self {
        latitude.0
    }
}

impl Latitude {
    pub fn nearest(degrees: f64) -> Result<Self, NotALatitude> {
        if (-90.0..=90.0).contains(&degrees) {
            Ok(Self(degrees.round() as i8))
        } else {
            Err(NotALatitude)
        }
    }

    /// The latitude the catalogue's seasons are read at. The catalogue names no climate,
    /// so 40 degrees, in the middle of the temperate zone, is an assumption.
    pub fn assumed_in(hemisphere: Hemisphere) -> Self {
        match hemisphere {
            Hemisphere::Northern => Self(40),
            Hemisphere::Southern => Self(-40),
        }
    }

    pub fn hemisphere(self) -> Hemisphere {
        if self.0 < 0 {
            Hemisphere::Southern
        } else {
            Hemisphere::Northern
        }
    }
}

impl fmt::Display for Latitude {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = match self.hemisphere() {
            Hemisphere::Northern => "north",
            Hemisphere::Southern => "south",
        };
        write!(formatter, "{}° {side}", self.0.unsigned_abs())
    }
}

/// Megajoules per square metre and day, on level ground without clouds or air.
///
/// Equations 21 to 25 of FAO Irrigation and Drainage Paper 56, which combine the length of
/// the day with the angle of the sun: <https://www.fao.org/4/x0490e/x0490e07.htm>
pub fn daily_energy_mj(latitude: Latitude, day: Day) -> f64 {
    let year_angle = TAU * f64::from(day_of_year(day)) / DAYS_PER_YEAR;
    let latitude = f64::from(latitude.0).to_radians();
    let declination = 0.409 * (year_angle - 1.39).sin();
    let inverse_distance = 1.0 + 0.033 * year_angle.cos();
    // The clamp covers the polar night and the midnight sun.
    let sunset_angle = (-latitude.tan() * declination.tan())
        .clamp(-1.0, 1.0)
        .acos();
    MINUTES_PER_DAY / PI
        * SOLAR_CONSTANT_MJ_PER_M2_MINUTE
        * inverse_distance
        * (sunset_angle * latitude.sin() * declination.sin()
            + latitude.cos() * declination.cos() * sunset_angle.sin())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::day_from_civil;

    /// Example 8 of the FAO paper: 20 degrees south on 3 September gives 32.2 MJ.
    #[test]
    fn the_energy_matches_the_published_example() {
        let day = day_from_civil(2026, 9, 3).unwrap();
        let energy_mj = daily_energy_mj(Latitude(-20), day);
        assert!((energy_mj - 32.2).abs() < 0.1, "{energy_mj}");
    }

    #[test]
    fn the_polar_night_has_no_energy() {
        let day = day_from_civil(2026, 12, 21).unwrap();
        assert!(daily_energy_mj(Latitude(80), day).abs() < 1e-9);
        assert!(daily_energy_mj(Latitude(90), day).abs() < 1e-9);
    }
}
