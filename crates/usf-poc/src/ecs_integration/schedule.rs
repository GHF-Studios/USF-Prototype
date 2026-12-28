//! Bevy schedule registration and one-tick POC transition orchestration.

use usf_app::{exclusive_system, App, Update};
use usf_ecs::WorldMut;

use crate::{
    runtime::transition::prepare_field_instances, transition_error::OrbitalTransitionError,
};

use super::{
    current_mass_procedures, orbital_semantic_state, point_masses_from_semantics,
    publish_prepared_transition, PocTransitionResource,
};

pub(crate) fn register(app: &mut App) {
    app.add_systems(Update, exclusive_system(advance_poc));
}

fn advance_poc(world: &mut WorldMut<'_>) {
    prepare_and_publish_tick(world)
        .expect("the POC cannot advance without a coherent accepted transition");
}

fn prepare_and_publish_tick(world: &mut WorldMut<'_>) -> Result<(), OrbitalTransitionError> {
    let masses = point_masses_from_semantics(world.as_ref());
    let semantic = orbital_semantic_state(world.as_ref())
        .ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
    let transition = world
        .get_resource::<PocTransitionResource>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?
        .0
        .clone();
    let current_procedures = current_mass_procedures(&world.as_ref())?;
    let prepared = transition.prepare_step(&masses, &semantic)?;
    let next_procedures = prepared.procedures_after(&current_procedures)?;
    let fields = prepare_field_instances(
        &next_procedures,
        transition.mass_baseline_density(),
        transition.gravity_baseline_acceleration(),
        transition.settings(),
        prepared.coordinator.active_model(),
    )
    .map_err(OrbitalTransitionError::Gravity)?;
    publish_prepared_transition(world, prepared, fields)
}
