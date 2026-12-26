//! Gravity POC orbit mechanics and transition machinery.

mod coordinator;
pub(crate) mod evolution;
pub mod mechanics;
pub(crate) mod model_selection;

pub use coordinator::{OrbitalCoordinator, PreparedOrbitalStep};
