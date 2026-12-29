#[path = "../../usf-content/scenarios/HyperbolicPair.scenario.rs"]
pub mod hyperbolic_pair;
#[path = "../../usf-content/scenarios/NestedEarthMoon.scenario.rs"]
mod nested_earth_moon;
#[path = "../../usf-content/scenarios/SolarSystem.scenario.rs"]
mod solar_system;
#[path = "../../usf-content/scenarios/TwoMassDemo.scenario.rs"]
mod two_mass_demo;

use super::universes::cubes::{CubeSceneKind, CubeUniverseDefinition};
use crate::CubeUniverseState;
use usf_core::{RuntimeAccess, UniverseDefinition};

/// Concrete development starting compositions shipped by the POC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocScenario {
    TwoMassDemo,
    SolarSystem,
    NestedEarthMoon,
    Cube(CubeSceneKind),
}

impl PocScenario {
    pub const ALL: &'static [Self] = &[
        Self::NestedEarthMoon,
        Self::TwoMassDemo,
        Self::SolarSystem,
        Self::Cube(CubeSceneKind::CosmicSolid),
        Self::Cube(CubeSceneKind::CosmicFractal),
        Self::Cube(CubeSceneKind::OrdinarySolid),
        Self::Cube(CubeSceneKind::OrdinaryFractal),
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TwoMassDemo => "Two-mass demonstration",
            Self::SolarSystem => "Solar System · 36 bodies",
            Self::NestedEarthMoon => "Nested Earth–Moon scales",
            Self::Cube(kind) => kind.name(),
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
            Self::Cube(kind) => kind.description(),
        }
    }

    pub fn runtime(self, seed: u64) -> Box<dyn RuntimeAccess> {
        match self {
            Self::Cube(kind) => Box::new(CubeUniverseState::new(
                seed,
                CubeUniverseDefinition::scenario(kind),
            )),
            Self::TwoMassDemo => Box::new(
                two_mass_demo::definition()
                    .expect("the selected POC scenario is valid")
                    .instantiate(seed),
            ),
            Self::SolarSystem => Box::new(
                solar_system::definition()
                    .expect("the selected POC scenario is valid")
                    .instantiate(seed),
            ),
            Self::NestedEarthMoon => Box::new(
                nested_earth_moon::definition()
                    .expect("the selected POC scenario is valid")
                    .instantiate(seed),
            ),
        }
    }

    pub const fn initial_scale(self) -> Option<&'static str> {
        match self {
            Self::NestedEarthMoon => Some("0"),
            Self::Cube(kind) => kind.initial_scale(),
            Self::TwoMassDemo | Self::SolarSystem => None,
        }
    }
}
