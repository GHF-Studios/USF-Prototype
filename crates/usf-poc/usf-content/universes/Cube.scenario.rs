//! Featureless cube proof, composed from reusable authored pieces.
use crate::usf_content::{PocUniverseDefinition, aster, cube};

pub fn definition() -> PocUniverseDefinition {
    PocUniverseDefinition::new(Some(aster::definition(cube::definition())))
}
