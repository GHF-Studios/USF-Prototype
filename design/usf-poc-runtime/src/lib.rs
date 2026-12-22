//! Bevy and workbench integration for the authored USF gravity POC.
//!
//! The domain model lives in `usf-poc`; this crate adapts it to the Bevy host
//! and the runtime inspection/exchange API.

mod composition;
mod gravity_definition_runtime;
mod gravity_poc;
mod gravity_poc_phenomenon_integration;
mod inventory;
mod orbital_inspection;

use usf_bevy_runtime::SpatialScale;

pub use composition::{CompiledFieldUse, CompiledInput, CompiledNode};
pub use gravity_poc::{gravity_poc, GravityPoc};
pub use orbital_inspection::orbital_semantic_state_value;

pub(crate) const POINT_MASS_SCALE: SpatialScale = SpatialScale::new(0);

pub(crate) mod definition {
    pub(crate) mod gravity {
        pub(crate) use crate::gravity_definition_runtime::*;
    }
}

pub fn compiled_composition() -> &'static [CompiledNode] {
    composition::compiled_graph()
}
