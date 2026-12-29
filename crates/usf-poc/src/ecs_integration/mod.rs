//! POC ECS integration facade: installation, scheduling, observation, and publication.

mod install;
mod observe;
mod publish;
mod resources;
mod scale_relations;
mod schedule;

pub(crate) use observe::{
    field_instance, orbital_semantic_state, point_mass_names, point_masses_from_semantics,
    sample_field, sample_field_batch, transition_snapshots, transition_state_at,
};
pub(crate) use publish::{publish_prepared_transitions, publish_transition};
pub(crate) use resources::{PocScaleComposition, PocSimulationClock, PocTransitionResource};
pub(crate) use schedule::register;
