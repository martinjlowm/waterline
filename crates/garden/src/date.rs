//! Calendar days as the planner counts them.

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

/// Days since 1970-01-01.
pub type Day = u32;

pub fn day_from_civil(year: i32, month: u32, day_of_month: u32) -> Option<Day> {
    let date = NaiveDate::from_ymd_opt(year, month, day_of_month)?;
    u32::try_from(date.signed_duration_since(NaiveDate::default()).num_days()).ok()
}

fn civil(day: Day) -> NaiveDate {
    NaiveDate::default() + chrono::Days::new(u64::from(day))
}

/// `2026-12-27`
pub fn iso(day: Day) -> String {
    civil(day).format("%Y-%m-%d").to_string()
}

pub fn day_from_iso(text: &str) -> Option<Day> {
    let date = NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
    day_from_civil(date.year(), date.month(), date.day())
}

/// `Sunday 27 December`
pub fn long(day: Day) -> String {
    civil(day).format("%A %-d %B").to_string()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hemisphere {
    #[default]
    #[serde(rename = "n")]
    Northern,
    #[serde(rename = "s")]
    Southern,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

pub fn season(day: Day, hemisphere: Hemisphere) -> Season {
    let month = civil(day).month0();
    let northern_month = match hemisphere {
        Hemisphere::Northern => month,
        Hemisphere::Southern => (month + 6) % 12,
    };
    match northern_month {
        2..=4 => Season::Spring,
        5..=7 => Season::Summer,
        8..=10 => Season::Autumn,
        _ => Season::Winter,
    }
}
