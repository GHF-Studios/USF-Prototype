#[path = "../../usf-content/scenarios/Cubes.scenario.rs"]
pub mod cubes;
#[path = "../../usf-content/scenarios/HyperbolicPair.scenario.rs"]
#[allow(dead_code)] // Standalone H³ research spike; not an installed POC scenario.
pub(crate) mod hyperbolic_pair;
#[path = "../../usf-content/scenarios/NestedEarthMoon.scenario.rs"]
pub(crate) mod nested_earth_moon;
#[path = "../../usf-content/scenarios/SolarSystem.scenario.rs"]
pub(crate) mod solar_system;
#[path = "../../usf-content/scenarios/TwoMassDemo.scenario.rs"]
pub(crate) mod two_mass_demo;
