use std::sync::{Arc, Mutex};

use crate::runtime::DefinitionContext;

use crate::gravity::{GravityError, GravitySettings, PointMass};

pub(super) struct Context<'borrow, 'world> {
    pub(super) definition: &'borrow mut DefinitionContext<'world>,
    pub(super) settings: GravitySettings,
    pub(super) initial_masses: Vec<PointMass>,
    pub(super) step_error: Arc<Mutex<Option<GravityError>>>,
}

pub(super) fn register(
    definition: &mut DefinitionContext<'_>,
    settings: GravitySettings,
    initial_masses: Vec<PointMass>,
    step_error: Arc<Mutex<Option<GravityError>>>,
) {
    let mut context = Context {
        definition,
        settings,
        initial_masses,
        step_error,
    };
    apply_graph(&mut context);
}

include!(concat!(env!("OUT_DIR"), "/gravity_graph.rs"));
