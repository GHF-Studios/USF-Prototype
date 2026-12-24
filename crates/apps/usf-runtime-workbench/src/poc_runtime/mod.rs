//! Runtime integration for the authored gravity POC, owned by its workbench app.

mod gravity_poc;
mod orbital_inspection;

pub use gravity_poc::{gravity_poc, GravityPoc};
pub use orbital_inspection::orbital_semantic_state_value;
