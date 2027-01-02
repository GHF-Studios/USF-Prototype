//! Ordinary Rust source mapping for authored POC content units.

#[path = "../../usf-content/phenomena/Aster.phenomenon.rs"]
pub mod aster;
#[path = "../../usf-content/geometry/Cube.geometry.rs"]
pub mod cube;
#[path = "../../usf-content/universes/CubeGridAligned.scenario.rs"]
mod cube_aligned_scenario;
#[path = "../../usf-content/universes/Cube.scenario.rs"]
mod cube_misaligned_scenario;
#[path = "../../usf-content/phenomena/Cube.phenomenon.rs"]
pub mod cube_phenomenon;
#[path = "../../usf-content/universes/Empty.scenario.rs"]
mod empty_scenario;
#[path = "../../usf-content/universes/Fractal.scenario.rs"]
mod fractal_scenario;
#[path = "../../usf-content/universes/POC.universe.rs"]
mod poc;
#[path = "../../usf-content/geometry/QuaternionMandelbrotSlice.geometry.rs"]
pub mod quaternion_mandelbrot_slice;

pub use poc::PocUniverseDefinition;

/// Authored startup alternatives for the same POC Universe.
pub mod scenarios {
    use super::PocUniverseDefinition;

    pub struct Scenario {
        pub name: &'static str,
        pub description: &'static str,
        pub definition: PocUniverseDefinition,
    }

    pub fn all() -> [Scenario; 4] {
        [cube_aligned(), cube(), fractal(), empty()]
    }

    pub fn empty() -> Scenario {
        Scenario {
            name: "Empty Universe",
            description: "No authored Phenomena; the scale grid is the baseline.",
            definition: super::empty_scenario::definition(),
        }
    }

    pub fn cube() -> Scenario {
        Scenario {
            name: "Cube · grid-misaligned",
            description: "A cube offset from the radix-10 chunk and 10-division sample grids.",
            definition: super::cube_misaligned_scenario::definition(),
        }
    }

    pub fn cube_aligned() -> Scenario {
        Scenario {
            name: "Cube · grid-aligned",
            description: "The same cube aligned to the radix-10 chunk and sample grids.",
            definition: super::cube_aligned_scenario::definition(),
        }
    }

    pub fn fractal() -> Scenario {
        Scenario {
            name: "Quaternion Mandelbrot · scale windows",
            description: "A quaternion slice with three bounded, overlapping scale windows per local chart.",
            definition: super::fractal_scenario::definition(),
        }
    }
}
