//! Ordinary Rust source mapping for authored POC content units.

#[path = "../../usf-content/geometry/Cube.geometry.rs"]
pub mod cube;
#[path = "../../usf-content/phenomena/Cube.phenomenon.rs"]
pub mod cube_phenomenon;
#[path = "../../usf-content/universes/Cube.scenario.rs"]
mod cube_misaligned_scenario;
#[path = "../../usf-content/universes/CubeGridAligned.scenario.rs"]
mod cube_aligned_scenario;
#[path = "../../usf-content/universes/Empty.scenario.rs"]
mod empty_scenario;
#[path = "../../usf-content/universes/POC.universe.rs"]
mod poc;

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
        [cube_aligned(), cube(), empty()]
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

}
