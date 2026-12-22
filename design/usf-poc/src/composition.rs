use std::sync::{Arc, Mutex};

use crate::runtime::DefinitionContext;

use crate::gravity::{GravitySettings, PointMass};
use crate::orbital::OrbitalCoordinator;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledNode {
    pub id: &'static str,
    pub unit: &'static str,
    pub variant: Option<&'static str>,
    pub callable: &'static str,
    pub inputs: &'static [CompiledInput],
    pub fields: &'static [CompiledFieldUse],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledInput {
    pub port: &'static str,
    pub value_type: &'static str,
    pub source_node: &'static str,
    pub source_port: &'static str,
    pub transfer: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledFieldUse {
    pub binding_id: &'static str,
    pub port: &'static str,
    pub value_type: &'static str,
    pub address_type: &'static str,
    pub rust_key_type: &'static str,
    pub access: &'static str,
}

pub(super) struct Context<'borrow, 'world> {
    pub(super) definition: &'borrow mut DefinitionContext<'world>,
    pub(super) settings: GravitySettings,
    pub(super) initial_masses: Vec<PointMass>,
    pub(super) step_error: Arc<Mutex<Option<String>>>,
    pub(super) orbital_coordinator: Arc<Mutex<OrbitalCoordinator>>,
}

pub(super) fn register(
    definition: &mut DefinitionContext<'_>,
    settings: GravitySettings,
    initial_masses: Vec<PointMass>,
    step_error: Arc<Mutex<Option<String>>>,
    orbital_coordinator: Arc<Mutex<OrbitalCoordinator>>,
) {
    let mut context = Context {
        definition,
        settings,
        initial_masses,
        step_error,
        orbital_coordinator,
    };
    apply_graph(&mut context);
}

include!(concat!(env!("OUT_DIR"), "/gravity_graph.rs"));

pub(crate) fn compiled_graph() -> &'static [CompiledNode] {
    COMPILED_GRAPH
}

#[cfg(test)]
mod tests {
    use super::compiled_graph;

    #[test]
    fn generated_composition_installs_phenomena_before_registering_evolution() {
        let calls = compiled_graph();
        let installation = calls
            .iter()
            .position(|node| node.callable == "crate::definition::gravity::initialize_point_masses")
            .expect("generated composition must install initial Phenomena");
        let evolution = calls
            .iter()
            .position(|node| node.callable == "crate::definition::gravity::advance_point_masses")
            .expect("generated composition must register Phenomenon evolution");

        assert!(
            installation < evolution,
            "initial Phenomena must exist before their evolution is registered"
        );
    }
}
