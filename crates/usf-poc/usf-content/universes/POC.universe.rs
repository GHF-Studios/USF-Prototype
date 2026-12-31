//! The single POC Universe composes one authored Phenomenon.
use usf_core::LocalPosition;

use crate::{
    model::PhenomenonDefinition,
    usf_content::{aster, menger_sponge},
};

#[derive(Clone, Debug)]
pub struct PocUniverseDefinition {
    pub phenomenon: PhenomenonDefinition,
    pub initial_anchor: LocalPosition,
}

impl Default for PocUniverseDefinition {
    fn default() -> Self {
        Self {
            phenomenon: aster::definition(menger_sponge::definition()),
            // These cell boundaries keep the default path in retained sponge cells.
            initial_anchor: LocalPosition::new([0.1, 0.2, 0.3]).expect("finite authored anchor"),
        }
    }
}
