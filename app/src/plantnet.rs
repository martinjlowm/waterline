use garden::identification::{Candidate, Identification};
use gloo_net::http::RequestBuilder;
use web_sys::{Blob, FormData};

const CANDIDATES_MAX: usize = 4;

/// The key is public. Pl@ntNet accepts it only from the origins its owner listed.
pub fn api_key() -> Option<&'static str> {
    option_env!("WATERLINE_PLANTNET_KEY").filter(|key| !key.is_empty())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IdentifyError {
    NotConfigured,
    NoPlantFound,
    DailyLimitReached,
    Unavailable,
}

impl IdentifyError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotConfigured => {
                "Photo recognition is off in this build. Search by name instead."
            }
            Self::NoPlantFound => {
                "No plant recognised. Move closer to one leaf or flower, or search by name."
            }
            Self::DailyLimitReached => {
                "Today's shared recognition limit is used up. Search by name, or try tomorrow."
            }
            Self::Unavailable => "Pl@ntNet did not answer. Try again, or search by name.",
        }
    }
}

pub async fn identify(photo: &Blob) -> Result<Vec<Candidate>, IdentifyError> {
    let key = api_key().ok_or(IdentifyError::NotConfigured)?;
    let form = FormData::new().map_err(|_| IdentifyError::Unavailable)?;
    form.append_with_blob_and_filename("images", photo, "plant.jpg")
        .and_then(|()| form.append_with_str("organs", "auto"))
        .map_err(|_| IdentifyError::Unavailable)?;
    let response = RequestBuilder::new("https://my-api.plantnet.org/v2/identify/all")
        .method(gloo_net::http::Method::POST)
        .query([("api-key", key), ("lang", "en"), ("nb-results", "4")])
        .body(form)
        .map_err(|_| IdentifyError::Unavailable)?
        .send()
        .await
        .map_err(|_| IdentifyError::Unavailable)?;
    match response.status() {
        200 => {
            let identification: Identification = response
                .json()
                .await
                .map_err(|_| IdentifyError::Unavailable)?;
            let mut candidates = identification.results;
            candidates.truncate(CANDIDATES_MAX);
            Ok(candidates)
        }
        404 => Err(IdentifyError::NoPlantFound),
        429 => Err(IdentifyError::DailyLimitReached),
        _ => Err(IdentifyError::Unavailable),
    }
}
