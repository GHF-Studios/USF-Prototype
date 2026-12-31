//! The single POC Universe composes one authored Phenomenon.
use usf_core::LocalPosition;

use crate::{
    model::PhenomenonDefinition,
    usf_content::{aster, quaternion_mandelbrot_slice},
};

#[derive(Clone, Debug)]
pub struct PocUniverseDefinition {
    pub phenomenon: PhenomenonDefinition,
    pub initial_anchor: LocalPosition,
}

impl Default for PocUniverseDefinition {
    fn default() -> Self {
        Self {
            phenomenon: aster::definition(quaternion_mandelbrot_slice::definition()),
            // Center the selected path on the authored fractal's exact boundary parameter.
            initial_anchor: LocalPosition::new([0.5, 0.5, 0.5]).expect("finite authored anchor"),
        }
    }
}
