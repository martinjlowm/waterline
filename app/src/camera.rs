//! Frames from the camera or a photo file, as the two sizes the app needs.

use garden::recognition::PHOTO_SIDE_PX;
use js_sys::Reflect;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, CanvasRenderingContext2d, HtmlCanvasElement, HtmlVideoElement, ImageBitmap, MediaStream,
    MediaStreamConstraints, MediaStreamTrack,
};

const VIDEO_WIDTH_PX: f64 = 1280.0;
const THUMBNAIL_SIDE_PX: f64 = 240.0;
const JPEG: &str = "image/jpeg";

#[derive(Clone)]
pub struct Photo {
    /// `PHOTO_SIDE_PX` wide and high.
    pub middle_square_rgba: Vec<u8>,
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
            ideal: VIDEO_WIDTH_PX,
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

type Draw<'a> = &'a dyn Fn(&CanvasRenderingContext2d, f64, f64) -> Result<(), JsValue>;

fn canvas(
    width: f64,
    height: f64,
) -> Result<(HtmlCanvasElement, CanvasRenderingContext2d), JsValue> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .expect("the app runs in a document");
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;
    canvas.set_width(width as u32);
    canvas.set_height(height as u32);
    let context: CanvasRenderingContext2d = canvas
        .get_context("2d")?
        .ok_or("no 2d canvas")?
        .dyn_into()?;
    // Averages the pixels of a large photo, so fine leaf patterns survive the reduction.
    Reflect::set(&context, &"imageSmoothingQuality".into(), &"high".into())?;
    Ok((canvas, context))
}

fn thumbnail_url(width: f64, height: f64, draw: Draw) -> Result<String, JsValue> {
    let scale = (THUMBNAIL_SIDE_PX / width.max(height)).min(1.0);
    let (width, height) = ((width * scale).round(), (height * scale).round());
    let (canvas, context) = canvas(width, height)?;
    draw(&context, width, height)?;
    canvas.to_data_url_with_type(JPEG)
}

fn middle_square(width: f64, height: f64, draw: Draw) -> Result<Vec<u8>, JsValue> {
    let side = PHOTO_SIDE_PX as f64;
    let scale = side / width.min(height);
    let (width, height) = (width * scale, height * scale);
    let (_, context) = canvas(side, side)?;
    context.translate((side - width) / 2.0, (side - height) / 2.0)?;
    draw(&context, width, height)?;
    Ok(context.get_image_data(0.0, 0.0, side, side)?.data().0)
}

fn photo(width: f64, height: f64, draw: Draw) -> Result<Photo, JsValue> {
    Ok(Photo {
        middle_square_rgba: middle_square(width, height, draw)?,
        thumbnail_url: thumbnail_url(width, height, draw)?,
    })
}

pub fn photo_from_video(video: &HtmlVideoElement) -> Result<Photo, JsValue> {
    let (width, height) = (
        f64::from(video.video_width()),
        f64::from(video.video_height()),
    );
    if width == 0.0 {
        return Err("the camera has no frame yet".into());
    }
    photo(width, height, &|context, width, height| {
        context.draw_image_with_html_video_element_and_dw_and_dh(video, 0.0, 0.0, width, height)
    })
}

pub async fn photo_from_file(file: &Blob) -> Result<Photo, JsValue> {
    let window = web_sys::window().expect("the app runs in a window");
    let bitmap: ImageBitmap = JsFuture::from(window.create_image_bitmap_with_blob(file)?)
        .await?
        .dyn_into()?;
    photo(
        f64::from(bitmap.width()),
        f64::from(bitmap.height()),
        &|context, width, height| {
            context.draw_image_with_image_bitmap_and_dw_and_dh(&bitmap, 0.0, 0.0, width, height)
        },
    )
}
