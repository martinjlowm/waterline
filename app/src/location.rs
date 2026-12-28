//! The latitude of the device, asked for once.

use garden::sunlight::Latitude;
use js_sys::{Promise, Reflect};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::PositionOptions;

const ANSWER_TIMEOUT_MS: u32 = 20_000;
/// The latitude is rounded to a degree, so a position from the past day is as good as a new one.
const POSITION_AGE_MS_MAX: u32 = 24 * 60 * 60 * 1000;

async fn position() -> Result<JsValue, JsValue> {
    let geolocation = web_sys::window()
        .expect("the app runs in a window")
        .navigator()
        .geolocation()?;
    let options = PositionOptions::new();
    options.set_enable_high_accuracy(false);
    options.set_timeout(ANSWER_TIMEOUT_MS);
    options.set_maximum_age(POSITION_AGE_MS_MAX);
    let answer = Promise::new(&mut |resolve, reject| {
        let asked = geolocation.get_current_position_with_error_callback_and_options(
            &resolve,
            Some(&reject),
            &options,
        );
        if let Err(error) = asked {
            let _ = reject.call1(&JsValue::NULL, &error);
        }
    });
    JsFuture::from(answer).await
}

/// `None` if the person or the host refuses, or if the device does not know its position.
pub async fn latitude() -> Option<Latitude> {
    let position = position().await.ok()?;
    let coordinates = Reflect::get(&position, &"coords".into()).ok()?;
    let degrees = Reflect::get(&coordinates, &"latitude".into()).ok()?;
    Latitude::nearest(degrees.as_f64()?).ok()
}
