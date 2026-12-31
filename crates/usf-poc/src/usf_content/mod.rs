//! Ordinary Rust source mapping for authored POC content units.

#[path = "../../usf-content/phenomena/Aster.phenomenon.rs"]
pub mod aster;
#[path = "../../usf-content/geometry/Cube.geometry.rs"]
pub mod cube;
#[path = "../../usf-content/geometry/MengerSponge.geometry.rs"]
pub mod menger_sponge;
#[path = "../../usf-content/universes/POC.universe.rs"]
mod poc;

pub use poc::PocUniverseDefinition;
