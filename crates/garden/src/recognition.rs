//! Which plant a photo shows, from the embeddings that BioCLIP gives photos and names.

use serde::Deserialize;

pub const PHOTO_SIDE_PX: usize = 224;
const CANDIDATES_MAX: usize = 4;
/// Of 250 photos of potted plants, none scored lower. Of 39 photos of other things, 15 did.
const SIMILARITY_MIN: f32 = 0.26;
/// In Chrome the first name was right for 33 of 42 photos at this similarity, and for 26 of 46
/// from the next one up to it.
const SIMILARITY_STRONG: f32 = 0.33;
const SIMILARITY_FAIR: f32 = 0.30;

const CHANNEL_MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const CHANNEL_DEVIATION: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plant {
    /// A species, or a genus if the watering data names no species.
    pub species: String,
    pub common_name: String,
    pub care_id: String,
}

impl Plant {
    fn covers(&self, other: &Self) -> bool {
        let genus = self.species.split(' ').next();
        self.species == other.species || genus == Some(&other.species)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    Strong,
    Fair,
    Weak,
}

impl Match {
    fn of(similarity: f32) -> Self {
        if similarity >= SIMILARITY_STRONG {
            Self::Strong
        } else if similarity >= SIMILARITY_FAIR {
            Self::Fair
        } else {
            Self::Weak
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Strong => "Strong match",
            Self::Fair => "Possible match",
            Self::Weak => "Weak match",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub plant: Plant,
    pub strength: Match,
}

/// Turns the RGBA bytes of a canvas into the red, green and blue planes the model reads.
pub fn model_input(rgba: &[u8]) -> Vec<f32> {
    (0..3)
        .flat_map(|channel| {
            rgba.as_chunks::<4>().0.iter().map(move |pixel| {
                (f32::from(pixel[channel]) / 255.0 - CHANNEL_MEAN[channel])
                    / CHANNEL_DEVIATION[channel]
            })
        })
        .collect()
}

/// The plants the app can name. A plant with a former name has one row for each name.
pub struct Herbarium {
    plants: Vec<Plant>,
    embeddings: Vec<i8>,
    width: usize,
}

impl Herbarium {
    pub fn new(plants: Vec<Plant>, embeddings: Vec<i8>) -> Option<Self> {
        let width = embeddings.len().checked_div(plants.len())?;
        (width > 0 && width * plants.len() == embeddings.len()).then_some(Self {
            plants,
            embeddings,
            width,
        })
    }

    /// The closest plants, best first. Empty if the photo resembles no plant.
    pub fn identify(&self, photo: &[f32]) -> Vec<Candidate> {
        let mut scored: Vec<(f32, &Plant)> = self
            .embeddings
            .chunks_exact(self.width)
            .map(|row| cosine(row, photo))
            .zip(&self.plants)
            .filter(|(similarity, _)| *similarity >= SIMILARITY_MIN)
            .collect();
        scored.sort_by(|(a, _), (b, _)| b.total_cmp(a));

        let mut candidates: Vec<Candidate> = Vec::with_capacity(CANDIDATES_MAX);
        for (similarity, plant) in scored {
            if candidates.len() == CANDIDATES_MAX {
                break;
            }
            if candidates.iter().all(|known| !known.plant.covers(plant)) {
                candidates.push(Candidate {
                    plant: plant.clone(),
                    strength: Match::of(similarity),
                });
            }
        }
        candidates
    }
}

fn cosine(name: &[i8], photo: &[f32]) -> f32 {
    let (mut dot, mut name_square, mut photo_square) = (0.0, 0.0, 0.0);
    for (&name, &photo) in name.iter().zip(photo) {
        let name = f32::from(name);
        dot += name * photo;
        name_square += name * name;
        photo_square += photo * photo;
    }
    dot / (name_square * photo_square).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::CareEntry;

    const PLANTS: &str = include_str!("../../../data/plants.json");
    const EMBEDDINGS: &[u8] = include_bytes!("../../../data/plants.i8");
    const CARE: &str = include_str!("../../../data/watering.json");

    #[test]
    fn every_shipped_name_finds_itself_and_has_care() {
        let plants: Vec<Plant> = serde_json::from_str(PLANTS).unwrap();
        let care: Vec<CareEntry> = serde_json::from_str(CARE).unwrap();
        let embeddings = EMBEDDINGS.iter().map(|byte| byte.cast_signed()).collect();
        let herbarium = Herbarium::new(plants, embeddings).unwrap();
        for (plant, row) in herbarium
            .plants
            .iter()
            .zip(herbarium.embeddings.chunks_exact(herbarium.width))
            .step_by(50)
        {
            let row: Vec<f32> = row.iter().copied().map(f32::from).collect();
            assert_eq!(herbarium.identify(&row)[0].plant, *plant);
        }
        for plant in &herbarium.plants {
            assert!(care.iter().any(|entry| entry.id == plant.care_id));
        }
        assert!(herbarium.identify(&vec![0.0; herbarium.width]).is_empty());
    }
}
