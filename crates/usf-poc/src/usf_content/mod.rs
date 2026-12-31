//! Ordinary Rust source mapping for the three authored content units.

#[path = "../../usf-content/phenomena/Aster.phenomenon.rs"]
pub mod aster;
#[path = "../../usf-content/geometry/Cube.geometry.rs"]
pub mod cube;
#[path = "../../usf-content/universes/POC.universe.rs"]
mod poc;

pub use poc::PocUniverseDefinition;
