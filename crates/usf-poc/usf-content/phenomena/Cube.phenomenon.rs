//! The featureless cube is a logical Phenomenon with its own model definition.
use usf_core::PhenomenonId;

use crate::{
    model::{PhenomenonDefinition, PhenomenonModelDefinition},
    usf_content::cube,
};

pub fn definition() -> PhenomenonDefinition {
    definition_with_geometry(cube::definition())
}

pub fn definition_with_geometry(geometry: crate::geometry::GeometryDefinition) -> PhenomenonDefinition {
    PhenomenonDefinition {
        id: PhenomenonId::new(1),
        name: "Cube".into(),
        model: PhenomenonModelDefinition { geometry },
    }
}
