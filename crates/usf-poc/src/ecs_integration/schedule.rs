//! Bevy schedule registration for the POC transition.

use usf_app::{exclusive_system, App, Update};
use usf_ecs::WorldMut;

use crate::{runtime::transition_tick, transition_error::PocTransitionError};

use super::{
    publish_prepared_transitions, transition_snapshots, PocScaleComposition, PocSimulationClock,
    PocTransitionResource,
};

pub(crate) fn register(app: &mut App) {
    app.add_systems(Update, exclusive_system(advance_poc));
}

fn advance_poc(world: &mut WorldMut<'_>) {
    prepare_and_publish_tick(world)
        .expect("the POC cannot advance without a coherent accepted transition");
}

fn prepare_and_publish_tick(world: &mut WorldMut<'_>) -> Result<(), PocTransitionError> {
    let composition = world
        .get_resource::<PocScaleComposition>()
        .ok_or(PocTransitionError::RuntimeStateNotInstalled)?;
    let transitions = world
        .get_resource::<PocTransitionResource>()
        .ok_or(PocTransitionError::RuntimeStateNotInstalled)?;
    let current_epoch = world
        .get_resource::<PocSimulationClock>()
        .ok_or(PocTransitionError::RuntimeStateNotInstalled)?
        .0;
    let snapshots = transition_snapshots(&world.as_ref(), &composition.gravity_scales)?;
    let prepared = transition_tick::prepare(
        &composition.gravity_scales,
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
