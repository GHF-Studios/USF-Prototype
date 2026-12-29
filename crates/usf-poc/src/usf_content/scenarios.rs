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
    CosmicSolidCube,
    CosmicFractalCube,
    OrdinarySolidCube,
    OrdinaryFractalCube,
}

impl PocScenario {
    pub const ALL: &'static [Self] = &[
        Self::NestedEarthMoon,
        Self::TwoMassDemo,
        Self::SolarSystem,
        Self::CosmicSolidCube,
        Self::CosmicFractalCube,
        Self::OrdinarySolidCube,
        Self::OrdinaryFractalCube,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TwoMassDemo => "Two-mass demonstration",
            Self::SolarSystem => "Solar System · 36 bodies",
            Self::NestedEarthMoon => "Nested Earth–Moon scales",
            Self::CosmicSolidCube => "Cosmic cube · bounded S0 region",
            Self::CosmicFractalCube => "Cosmic fractal cube",
            Self::OrdinarySolidCube => "Ordinary solid cube",
            Self::OrdinaryFractalCube => "Ordinary fractal cube",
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
            Self::CosmicSolidCube => "A Scale 35 cube with a bounded linked Scale 0 region.",
            Self::CosmicFractalCube => "A linked cube hierarchy across S+35 through S0, with six attached cube Phenomena at each scale.",
            Self::OrdinarySolidCube => "One metre-scale cube with editable analytical geometry.",
            Self::OrdinaryFractalCube => "A linked cube hierarchy across S0 through S-35, with six attached cube Phenomena at each scale.",
        }
    }

    pub fn runtime(self, seed: u64) -> Box<dyn RuntimeAccess> {
        match self {
            Self::CosmicSolidCube => Box::new(CubeUniverseState::new(
                seed,
                CubeUniverseDefinition::scenario(CubeSceneKind::CosmicSolid),
            )),
            Self::CosmicFractalCube => Box::new(CubeUniverseState::new(
                seed,
                CubeUniverseDefinition::scenario(CubeSceneKind::CosmicFractal),
            )),
            Self::OrdinarySolidCube => Box::new(CubeUniverseState::new(
                seed,
                CubeUniverseDefinition::scenario(CubeSceneKind::OrdinarySolid),
            )),
            Self::OrdinaryFractalCube => Box::new(CubeUniverseState::new(
                seed,
                CubeUniverseDefinition::scenario(CubeSceneKind::OrdinaryFractal),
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
            Self::NestedEarthMoon | Self::CosmicSolidCube | Self::CosmicFractalCube => Some("0"),
            _ => None,
        }
    }
}
