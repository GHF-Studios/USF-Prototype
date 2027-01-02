//! One addressed cube, observed from its lower-X face at every finer scale.
use crate::usf_content::{cube, cube_phenomenon, PocUniverseDefinition};
use usf_core::LocalPosition;

pub fn definition() -> PocUniverseDefinition {
    let geometry = cube::definition_with_bounds([0.425; 3], [0.625; 3]);
    let mut definition =
        PocUniverseDefinition::new(Some(cube_phenomenon::definition_with_geometry(geometry)));
    definition.initial_anchor =
        LocalPosition::new([0.425, 0.525, 0.525]).expect("finite authored anchor");
    definition
}
