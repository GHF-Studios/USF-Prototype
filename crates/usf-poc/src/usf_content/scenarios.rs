#[path = "../../usf-content/scenarios/HyperbolicPair.scenario.rs"]
pub mod hyperbolic_pair;
#[path = "../../usf-content/scenarios/NestedEarthMoon.scenario.rs"]
mod nested_earth_moon;
#[path = "../../usf-content/scenarios/SolarSystem.scenario.rs"]
mod solar_system;
#[path = "../../usf-content/scenarios/TwoMassDemo.scenario.rs"]
mod two_mass_demo;

use super::{
    geometry::cubes,
    scales::PocScale,
    universes::poc::{PocContent, PocUniverseDefinition, PocUniverseError},
};
use usf_core::{RuntimeAccess, UniverseDefinition};

/// Concrete development starting compositions shipped by the POC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocScenario {
    TwoMassDemo,
    SolarSystem,
    NestedEarthMoon,
    Cube(cubes::CubeSceneKind),
}

impl PocScenario {
    pub const ALL: &'static [Self] = &[
        Self::NestedEarthMoon,
        Self::TwoMassDemo,
        Self::SolarSystem,
        Self::Cube(cubes::CubeSceneKind::CosmicSolid),
        Self::Cube(cubes::CubeSceneKind::CosmicFractal),
        Self::Cube(cubes::CubeSceneKind::OrdinarySolid),
        Self::Cube(cubes::CubeSceneKind::OrdinaryFractal),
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
            Self::Cube(kind) => Box::new(
                cube_definition(kind)
                    .expect("the selected geometry POC scenario is valid")
                    .instantiate(seed),
            ),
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

/// Compose one authored scenario bucket into the single POC Universe.
/// Scenario content defines its geometry and scale domains; this catalog owns
/// only the choice of which homogeneous buckets enter the composition.
fn cube_definition(kind: cubes::CubeSceneKind) -> Result<PocUniverseDefinition, PocUniverseError> {
    let (scale_domains, geometry) = cubes::CubeContent::scenario(kind);
    PocUniverseDefinition::from_content(PocContent {
        canonical_step: 1.0,
        canonical_time_unit: "s",
        scale_domains,
        default_scale: PocScale::new(0),
        gravity_scales: Vec::new(),
        geometry: Some(geometry),
        gravity_scale_relations: Vec::new(),
    })
}
