//! The clock and time zone of the browser, read in one place.

use garden::date::{Day, day_from_civil};
use js_sys::{Array, Date, Intl, Object, Reflect};

/// The local calendar day, which is not always the UTC day.
pub fn today() -> Day {
    let now = Date::new_0();
    day_from_civil(
        now.get_full_year() as i32,
        now.get_month() + 1,
        now.get_date(),
    )
    .expect("the browser clock is set after 1970")
}

pub fn now_ms() -> f64 {
    Date::now()
}

/// The IANA name, such as `Europe/Copenhagen`.
pub fn time_zone() -> String {
    let options = Intl::DateTimeFormat::new(&Array::new(), &Object::new()).resolved_options();
    Reflect::get(&options, &"timeZone".into())
        .ok()
        .and_then(|name| name.as_string())
        .unwrap_or_else(|| "UTC".into())
}
