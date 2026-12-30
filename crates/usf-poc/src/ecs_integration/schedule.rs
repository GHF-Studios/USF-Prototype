//! Bevy schedule registration for the POC transition.

use usf_app::{App, Update, exclusive_system};
use usf_ecs::WorldMut;

use crate::{runtime::transition_tick, transition_error::OrbitalTransitionError};

use super::{
    PocScaleComposition, PocSimulationClock, PocTransitionResource, publish_prepared_transitions,
    transition_snapshots,
};

pub(crate) fn register(app: &mut App) {
    app.add_systems(Update, exclusive_system(advance_poc));
}

fn advance_poc(world: &mut WorldMut<'_>) {
    prepare_and_publish_tick(world)
        .expect("the POC cannot advance without a coherent accepted transition");
}

fn prepare_and_publish_tick(world: &mut WorldMut<'_>) -> Result<(), OrbitalTransitionError> {
    let composition = world
        .get_resource::<PocScaleComposition>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
    let transitions = world
        .get_resource::<PocTransitionResource>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
    let current_epoch = world
        .get_resource::<PocSimulationClock>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?
        .0;
    let snapshots = transition_snapshots(&world.as_ref(), &composition.scales)?;
    let prepared = transition_tick::prepare(
        &composition.scales,
        &composition.scale_parents,
        &composition.gravity_relations,
        &composition.spacetime,
        composition.canonical_step,
        &transitions.0,
        &snapshots,
        current_epoch,
    )?;

    // The POC transition has fully prepared and validated every scale before
    // the integration adapter performs the accepted ECS writes.
    publish_prepared_transitions(world, prepared.scale_transitions)?;
    world
        .get_resource_mut::<PocSimulationClock>()
        .expect("clock was preflighted before publishing scale candidates")
        .0 = prepared.next_epoch;
    Ok(())
}
