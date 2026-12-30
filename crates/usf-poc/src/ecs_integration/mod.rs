//! POC ECS integration facade: installation, scheduling, observation, and publication.

mod install;
mod observe;
mod publish;
mod resources;
mod schedule;

pub(crate) use observe::{
    current_mass_procedures, orbital_semantic_state, point_mass_names, point_masses_from_semantics,
    sample_field_batch, transition_snapshots, transition_state_at, with_field,
};
pub(crate) use publish::{publish_prepared_transitions, publish_transition};
pub(crate) use resources::{PocScaleComposition, PocSimulationClock, PocTransitionResource};
pub(crate) use schedule::register;
