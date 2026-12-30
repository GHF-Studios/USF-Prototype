//! POC development scenarios and their runtime factories.
//!
//! Authored scenario definitions live in `usf-content/scenarios/`; this module
//! selects one and instantiates it through the POC runtime.

use crate::usf_content::scenarios::{cubes, nested_earth_moon, solar_system, two_mass_demo};
use usf_core::{RuntimeAccess, UniverseDefinition};

/// Concrete development starting compositions shipped by the POC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocScenario {
    TwoMassDemo,
    SolarSystem,
    NestedEarthMoon,
    CosmicCube,
}

impl PocScenario {
    pub const ALL: &'static [Self] = &[
        Self::NestedEarthMoon,
        Self::TwoMassDemo,
        Self::SolarSystem,
        Self::CosmicCube,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TwoMassDemo => "Two-mass demonstration",
            Self::SolarSystem => "Solar System · 36 bodies",
            Self::NestedEarthMoon => "Nested Earth–Moon scales",
            Self::CosmicCube => "Cosmic cube",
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
            Self::CosmicCube => "One canonical cube with charts from S+35 through S-35.",
        }
    }

    pub fn runtime(self, seed: u64) -> Box<dyn RuntimeAccess> {
        let definition = match self {
            Self::CosmicCube => cubes::definition(),
            Self::TwoMassDemo => two_mass_demo::definition(),
            Self::SolarSystem => solar_system::definition(),
            Self::NestedEarthMoon => nested_earth_moon::definition(),
        }
        .expect("the selected POC scenario is valid");
        Box::new(definition.instantiate(seed))
    }
}
