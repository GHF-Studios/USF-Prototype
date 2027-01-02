//! Aster is one logical Phenomenon with an authored geometry choice.
use usf_core::PhenomenonId;

use crate::geometry::GeometryDefinition;
use crate::model::{PhenomenonDefinition, PhenomenonModelDefinition};

pub fn definition(geometry: GeometryDefinition) -> PhenomenonDefinition {
    PhenomenonDefinition {
        id: PhenomenonId::new(1),
        name: "Aster".into(),
        model: PhenomenonModelDefinition { geometry },
    }
}
