//! Aster is one logical Phenomenon with a cube geometry choice.
use usf_core::PhenomenonId;

use crate::{model::PhenomenonDefinition, usf_content::cube};

pub fn definition() -> PhenomenonDefinition {
    PhenomenonDefinition {
        id: PhenomenonId::new(1),
        name: "Aster".into(),
        geometry: cube::definition(),
    }
}
