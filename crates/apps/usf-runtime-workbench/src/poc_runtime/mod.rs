//! Runtime integration for the authored gravity POC, owned by its workbench app.

mod gravity_definition_runtime;
mod gravity_poc;
#[path = "gravity_poc_field_integration.rs"]
mod gravity_poc_field_integration;
mod orbital_inspection;

use usf_bevy_host::SpatialScale;

pub use gravity_poc::{gravity_poc, GravityPoc};
pub use orbital_inspection::orbital_semantic_state_value;

pub(crate) const POINT_MASS_SCALE: SpatialScale = SpatialScale::new(0);

pub(crate) mod definition {
    pub(crate) mod gravity {
        pub(crate) use super::super::gravity_definition_runtime::*;
    }
}
