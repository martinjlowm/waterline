//! The Pl@ntNet identification response, limited to the fields the app shows.

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identification {
    pub results: Vec<Candidate>,
    pub remaining_identification_requests: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Candidate {
    pub score: f64,
    pub species: Species,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Species {
    pub scientific_name_without_author: String,
    pub genus: Taxon,
    #[serde(default)]
    pub common_names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Taxon {
    pub scientific_name_without_author: String,
}

impl Candidate {
    pub fn display_name(&self) -> &str {
        self.species
            .common_names
            .first()
            .unwrap_or(&self.species.scientific_name_without_author)
    }
}
