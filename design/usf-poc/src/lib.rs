#[cfg(feature = "runtime")]
mod composition;
#[cfg(feature = "runtime")]
pub use composition::{CompiledFieldUse, CompiledInput, CompiledNode};
#[cfg(feature = "runtime")]
pub mod definition;
#[cfg(feature = "runtime")]
pub mod gravity;
#[cfg(feature = "runtime")]
pub mod gravity_field_integration;
#[cfg(feature = "runtime")]
pub mod gravity_poc;
#[cfg(feature = "runtime")]
mod gravity_poc_phenomenon_integration;
#[cfg(feature = "runtime")]
pub mod orbit;
#[cfg(feature = "runtime")]
pub mod orbital;
#[cfg(feature = "runtime")]
pub mod orbital_classifier;
#[cfg(feature = "runtime")]
mod orbital_evolution;
#[cfg(feature = "runtime")]
pub mod phenomena;
#[cfg(feature = "runtime")]
pub mod runtime;
#[cfg(feature = "runtime")]
pub mod transition_error;

#[cfg(feature = "runtime")]
pub fn compiled_composition() -> &'static [CompiledNode] {
    composition::compiled_graph()
}

#[cfg(feature = "runtime")]
pub use gravity_poc::{GravityPoc, gravity_poc};

#[cfg(feature = "runtime")]
pub mod fields;
#[cfg(feature = "runtime")]
pub mod kernels;
