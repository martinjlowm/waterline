//! Runs the recognition model in a worker, so that the page stays responsive.

use futures_channel::mpsc;
use futures_util::StreamExt;
use garden::recognition::{Candidate, Herbarium, Plant, model_input};
use gloo_net::http::Request;
use js_sys::Float32Array;
use wasm_bindgen::prelude::*;
use web_sys::{MessageEvent, Worker, WorkerOptions, WorkerType};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    /// The first photo in a browser. The browser keeps the model for the next one.
    Downloading {
        percent: u8,
    },
    Comparing,
}

impl Progress {
    pub fn message(self) -> String {
        match self {
            Self::Downloading { percent } => {
                format!("Getting the plant model, 104 MB, for the first photo: {percent}%")
            }
            Self::Comparing => "Comparing your photo".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IdentifyError {
    NoPlantFound,
    Unavailable,
}

impl IdentifyError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NoPlantFound => {
                "No plant recognised. Move closer to one leaf or flower, or search by name."
            }
            Self::Unavailable => {
                "Photo recognition did not start. Check your connection, or search by name."
            }
        }
    }
}

#[wasm_bindgen]
extern "C" {
    /// What `recognition/recognise.mjs` posts. Each message has one of the fields.
    type Answer;
    #[wasm_bindgen(method, getter)]
    fn progress(this: &Answer) -> Option<f64>;
    #[wasm_bindgen(method, getter)]
    fn embedding(this: &Answer) -> Option<Float32Array>;
}

/// Ends the worker on drop, which gives the memory of the model back.
struct Recogniser(Worker);

impl Drop for Recogniser {
    fn drop(&mut self) {
        self.0.terminate();
    }
}

async fn embed(pixels: &[f32], on_progress: impl Fn(Progress)) -> Option<Vec<f32>> {
    let options = WorkerOptions::new();
    options.set_type(WorkerType::Module);
    let recogniser = Recogniser(Worker::new_with_options("/recognise.mjs", &options).ok()?);
    let (sender, mut answers) = mpsc::unbounded::<Option<Answer>>();
    let on_message = {
        let sender = sender.clone();
        Closure::<dyn Fn(MessageEvent)>::new(move |event: MessageEvent| {
            let _ = sender.unbounded_send(Some(event.data().unchecked_into()));
        })
    };
    let on_error = Closure::<dyn Fn()>::new(move || {
        let _ = sender.unbounded_send(None);
    });
    let worker = &recogniser.0;
    worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
    worker.post_message(&Float32Array::from(pixels)).ok()?;

    while let Some(answer) = answers.next().await.flatten() {
        match answer.progress() {
            Some(done) if done < 1.0 => on_progress(Progress::Downloading {
                percent: (done * 100.0) as u8,
            }),
            Some(_) => on_progress(Progress::Comparing),
            None => return answer.embedding().map(|embedding| embedding.to_vec()),
        }
    }
    None
}

async fn herbarium() -> Option<Herbarium> {
    let plants = Request::get("/plants.json").send().await.ok()?;
    let embeddings = Request::get("/plants.i8").send().await.ok()?;
    Herbarium::new(
        plants.json::<Vec<Plant>>().await.ok()?,
        embeddings
            .binary()
            .await
            .ok()?
            .into_iter()
            .map(u8::cast_signed)
            .collect(),
    )
}

pub async fn identify(
    rgba: &[u8],
    on_progress: impl Fn(Progress),
) -> Result<Vec<Candidate>, IdentifyError> {
    let herbarium = herbarium().await.ok_or(IdentifyError::Unavailable)?;
    let embedding = embed(&model_input(rgba), on_progress)
        .await
        .ok_or(IdentifyError::Unavailable)?;
    let candidates = herbarium.identify(&embedding);
    if candidates.is_empty() {
        Err(IdentifyError::NoPlantFound)
    } else {
        Ok(candidates)
    }
}
