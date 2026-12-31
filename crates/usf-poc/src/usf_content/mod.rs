//! Ordinary Rust source mapping for authored POC content units.

#[path = "../../usf-content/phenomena/Aster.phenomenon.rs"]
pub mod aster;
#[path = "../../usf-content/geometry/Cube.geometry.rs"]
pub mod cube;
#[path = "../../usf-content/universes/Cube.scenario.rs"]
mod cube_scenario;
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

    pub fn all() -> [Scenario; 3] {
        [fractal_scenario(), cube(), empty()]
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
            name: "Cube",
            description: "One featureless cube, with one selected path across scales.",
            definition: super::cube_scenario::definition(),
        }
    }

    pub fn fractal_scenario() -> Scenario {
        Scenario {
            name: "Fractal",
            description: "One nested view into the authored quaternionic fractal slice.",
            definition: super::fractal_scenario::definition(),
        }
    }
}
