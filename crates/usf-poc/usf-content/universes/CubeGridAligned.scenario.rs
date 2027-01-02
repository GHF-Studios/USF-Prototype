//! Same cube and sampling path, placed exactly on the radix-10 chunk grid.
use crate::usf_content::{cube, cube_phenomenon, PocUniverseDefinition};
use usf_core::LocalPosition;

pub fn definition() -> PocUniverseDefinition {
    let geometry = cube::definition_with_bounds([0.4; 3], [0.6; 3]);
    let mut definition =
        PocUniverseDefinition::new(Some(cube_phenomenon::definition_with_geometry(geometry)));
    definition.initial_anchor =
        LocalPosition::new([0.4, 0.45, 0.45]).expect("finite authored anchor");
    definition
}
