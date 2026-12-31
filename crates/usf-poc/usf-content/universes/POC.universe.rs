//! The single POC Universe composes one authored Phenomenon.
use usf_core::LocalPosition;

use crate::{model::PhenomenonDefinition, usf_content::aster};

#[derive(Clone, Debug)]
pub struct PocUniverseDefinition {
    pub phenomenon: PhenomenonDefinition,
    pub initial_anchor: LocalPosition,
}

impl Default for PocUniverseDefinition {
    fn default() -> Self {
        Self {
            phenomenon: aster::definition(),
            initial_anchor: LocalPosition::new([0.54321, 0.45678, 0.56789])
                .expect("finite authored anchor"),
        }
    }
}
