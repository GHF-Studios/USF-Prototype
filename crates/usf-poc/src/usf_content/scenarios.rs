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
}

impl PocScenario {
    pub const ALL: &'static [Self] = &[Self::TwoMassDemo, Self::SolarSystem];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TwoMassDemo => "Two-mass demonstration",
            Self::SolarSystem => "Solar System · 36 bodies",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::TwoMassDemo => "The compact two-body orbital and gravity example.",
            Self::SolarSystem => {
                "A same-epoch JPL state-vector import for planets, major moons, and dwarf planets."
            }
        }
    }

    pub fn definition(self) -> Result<PocUniverseDefinition, PocUniverseError> {
        match self {
            Self::TwoMassDemo => two_mass_demo::definition(),
            Self::SolarSystem => solar_system::definition(),
        }
    }
}
