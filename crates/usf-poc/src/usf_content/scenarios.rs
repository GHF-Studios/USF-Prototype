#[path = "../../usf-content/scenarios/HyperbolicPair.scenario.rs"]
pub mod hyperbolic_pair;
#[path = "../../usf-content/scenarios/NestedEarthMoon.scenario.rs"]
mod nested_earth_moon;
#[path = "../../usf-content/scenarios/SolarSystem.scenario.rs"]
mod solar_system;
#[path = "../../usf-content/scenarios/TwoMassDemo.scenario.rs"]
mod two_mass_demo;

use super::universes::poc::{PocUniverseDefinition, PocUniverseError};

/// Concrete development starting compositions shipped by the POC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocScenario {
    TwoMassDemo,
    SolarSystem,
    NestedEarthMoon,
}

impl PocScenario {
    pub const ALL: &'static [Self] = &[Self::NestedEarthMoon, Self::TwoMassDemo, Self::SolarSystem];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TwoMassDemo => "Two-mass demonstration",
            Self::SolarSystem => "Solar System · 36 bodies",
            Self::NestedEarthMoon => "Nested Earth–Moon scales",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::TwoMassDemo => "The compact two-body orbital and gravity example.",
            Self::SolarSystem => {
                "A same-epoch JPL state-vector import for planets, major moons, and dwarf planets."
            }
            Self::NestedEarthMoon => {
                "Sun and Earth–Moon aggregate at the parent scale; Earth and Moon evolve in a kilometre/second child domain whose local clock advances faster within each fixed host step."
            }
        }
    }

    pub fn definition(self) -> Result<PocUniverseDefinition, PocUniverseError> {
        match self {
            Self::TwoMassDemo => two_mass_demo::definition(),
            Self::SolarSystem => solar_system::definition(),
            Self::NestedEarthMoon => nested_earth_moon::definition(),
        }
    }
}
