use gloo_net::http::Request;
use serde::Deserialize;

/// What the host of the page supplies in `/config.json`. Every value is public.
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    google_client_id: String,
    plantnet_key: String,
}

impl Config {
    /// A host without the file gets the default, which turns both services off.
    pub async fn load() -> Self {
        match Request::get("/config.json").send().await {
            Ok(response) => response.json().await.unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn google_client_id(&self) -> Option<&str> {
        Some(self.google_client_id.as_str()).filter(|id| !id.is_empty())
    }

    /// Pl@ntNet accepts the key only from the origins its owner listed.
    pub fn plantnet_key(&self) -> Option<&str> {
        Some(self.plantnet_key.as_str()).filter(|key| !key.is_empty())
    }
}
