//! Frames from the camera or a photo file, as the two sizes the app needs.

use js_sys::{Function, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, CanvasRenderingContext2d, HtmlCanvasElement, HtmlVideoElement, ImageBitmap, MediaStream,
    MediaStreamConstraints, MediaStreamTrack,
};

/// Stays above the 800 pixels below which Pl@ntNet guarantees no quality.
const PHOTO_SIDE_PX: f64 = 1280.0;
const THUMBNAIL_SIDE_PX: f64 = 240.0;
const JPEG: &str = "image/jpeg";

#[derive(Clone)]
pub struct Photo {
    pub full: Blob,
    pub thumbnail_url: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RearCamera {
    facing_mode: &'static str,
    width: Ideal,
}

#[derive(serde::Serialize)]
struct Ideal {
    ideal: f64,
}

pub async fn open() -> Result<MediaStream, JsValue> {
    let window = web_sys::window().expect("the app runs in a window");
    let video = serde_json::to_string(&RearCamera {
        facing_mode: "environment",
        width: Ideal {
            ideal: PHOTO_SIDE_PX,
        },
    })
    .expect("a struct of plain values serializes");
    let constraints = MediaStreamConstraints::new();
    constraints.set_video(&js_sys::JSON::parse(&video)?);
    let stream = window
        .navigator()
        .media_devices()?
        .get_user_media_with_constraints(&constraints)?;
    JsFuture::from(stream).await?.dyn_into()
}

/// Turns the camera light off.
pub fn close(stream: &MediaStream) {
    for track in stream.get_tracks() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

fn canvas(
    width: f64,
    height: f64,
    side_max: f64,
    draw: impl Fn(&CanvasRenderingContext2d, f64, f64) -> Result<(), JsValue>,
) -> Result<HtmlCanvasElement, JsValue> {
    let scale = (side_max / width.max(height)).min(1.0);
    let (width, height) = ((width * scale).round(), (height * scale).round());
    let document = web_sys::window()
        .and_then(|window| window.document())
        .expect("the app runs in a document");
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;
    canvas.set_width(width as u32);
    canvas.set_height(height as u32);
    let context = canvas
        .get_context("2d")?
        .ok_or("no 2d canvas")?
        .dyn_into()?;
    draw(&context, width, height)?;
    Ok(canvas)
}

async fn photo(
    width: f64,
    height: f64,
    draw: impl Fn(&CanvasRenderingContext2d, f64, f64) -> Result<(), JsValue>,
) -> Result<Photo, JsValue> {
    let thumbnail_url =
        canvas(width, height, THUMBNAIL_SIDE_PX, &draw)?.to_data_url_with_type(JPEG)?;
    let full = canvas(width, height, PHOTO_SIDE_PX, &draw)?;
    let encoded = Promise::new(&mut |resolve: Function, reject: Function| {
        let done = Closure::once_into_js(move |blob: Option<Blob>| {
            let _ = match blob {
                Some(blob) => resolve.call1(&JsValue::NULL, &blob),
                None => reject.call0(&JsValue::NULL),
            };
        });
        let _ = full.to_blob_with_type(done.unchecked_ref(), JPEG);
    });
    Ok(Photo {
        full: JsFuture::from(encoded).await?.dyn_into()?,
        thumbnail_url,
    })
}

pub async fn photo_from_video(video: &HtmlVideoElement) -> Result<Photo, JsValue> {
    let (width, height) = (
        f64::from(video.video_width()),
        f64::from(video.video_height()),
    );
    if width == 0.0 {
        return Err("the camera has no frame yet".into());
    }
    photo(width, height, |context, width, height| {
        context.draw_image_with_html_video_element_and_dw_and_dh(video, 0.0, 0.0, width, height)
    })
    .await
}

pub async fn photo_from_file(file: &Blob) -> Result<Photo, JsValue> {
    let window = web_sys::window().expect("the app runs in a window");
    let bitmap: ImageBitmap = JsFuture::from(window.create_image_bitmap_with_blob(file)?)
        .await?
        .dyn_into()?;
    photo(
        f64::from(bitmap.width()),
        f64::from(bitmap.height()),
        |context, width, height| {
            context.draw_image_with_image_bitmap_and_dw_and_dh(&bitmap, 0.0, 0.0, width, height)
        },
    )
    .await
}
