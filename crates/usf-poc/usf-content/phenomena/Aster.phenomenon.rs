//! Aster is one logical Phenomenon with an authored geometry choice.
use usf_core::PhenomenonId;

use crate::{model::PhenomenonDefinition, usf_content::menger_sponge};

pub fn definition() -> PhenomenonDefinition {
    PhenomenonDefinition {
        id: PhenomenonId::new(1),
        name: "Aster".into(),
        geometry: menger_sponge::definition(),
    }
}
