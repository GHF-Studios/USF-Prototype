//! Ordinary Rust source mapping for authored POC content units.

#[path = "../../usf-content/phenomena/Aster.phenomenon.rs"]
pub mod aster;
#[path = "../../usf-content/geometry/Cube.geometry.rs"]
pub mod cube;
#[path = "../../usf-content/universes/POC.universe.rs"]
mod poc;
#[path = "../../usf-content/geometry/QuaternionMandelbrotSlice.geometry.rs"]
pub mod quaternion_mandelbrot_slice;

pub use poc::PocUniverseDefinition;
