//! Fractal proof, composed from reusable authored pieces.
use crate::usf_content::{PocUniverseDefinition, aster, quaternion_mandelbrot_slice};

pub fn definition() -> PocUniverseDefinition {
    PocUniverseDefinition::new(Some(aster::definition(
        quaternion_mandelbrot_slice::definition(),
    )))
}
