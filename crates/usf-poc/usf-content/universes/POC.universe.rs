//! The single POC Universe composes one authored Phenomenon.
use usf_core::LocalPosition;

use crate::model::PhenomenonDefinition;

#[derive(Clone, Debug)]
pub struct PocUniverseDefinition {
    /// The empty baseline has no authored Phenomenon; the other two POC
    /// scenarios each compose one. Keeping this optional is deliberate scope,
    /// not a general multi-Phenomenon universe model.
    pub phenomenon: Option<PhenomenonDefinition>,
    pub initial_anchor: LocalPosition,
}

impl Default for PocUniverseDefinition {
    fn default() -> Self {
        crate::usf_content::scenarios::fractal_scenario().definition
    }
}

impl PocUniverseDefinition {
    pub fn new(phenomenon: Option<PhenomenonDefinition>) -> Self {
        Self {
            phenomenon,
            initial_anchor: LocalPosition::new([0.5; 3]).expect("finite authored anchor"),
        }
    }
}
