//! Bevy ECS installation and transition publication for the authored POC Universe.
//!
//! This is the adapter between POC content and the generic Bevy host. The
//! authored Universe file owns scene data and configuration; this module owns
//! ECS queries, scheduling, and publication mechanics.

use bevy_ecs::prelude::{Entity, Resource, World};
use usf_bevy_host::{
    BevyEcsRuntime, DefinitionContext, FieldIdentity, HostedField, HostedSemanticState,
    PhenomenonIdentity, PhenomenonState, ScaleContext, SemanticStateIdentity,
};
use usf_core::{
    field::{FieldId, FieldRead},
    semantic_state::SemanticStateId,
};

use crate::{
    orbit::model_selection::ActiveModel,
    runtime::transition::{
        prepare_field_instances, PocTransitionState, PreparedFieldInstances, PreparedPocTransition,
    },
    transition_error::OrbitalTransitionError,
    usf_content::{
        fields::{gravity::GravitationalField, mass::MassField},
        phenomena::point_mass::{PointMass, PointMassState},
        semantic_states::orbit::{
            OrbitalClassification, OrbitalClassificationSubject, ORBITAL_CLASSIFICATION_INSTANCE_ID,
        },
        universes::poc::{PocUniverseDefinition, POINT_MASS_SCALE},
    },
};

/// Bevy storage for POC-owned transition data.
///
/// The transition state itself is ordinary POC data; this wrapper is the
/// integration point that lets the Bevy host store it as a resource.
#[derive(Resource)]
pub(crate) struct PocTransitionResource(pub(crate) PocTransitionState);

pub(super) fn install(context: &mut DefinitionContext<'_>, definition: &PocUniverseDefinition) {
    let masses = definition.initial_masses().to_vec();
    let (mass_field, gravity_field) = prepare_field_instances(
        &masses,
        definition.mass_sources(),
        definition.settings(),
        ActiveModel::SoftenedNBody,
    )
    .expect("PocUniverseDefinition validates its initial Fields before installation")
    .into_fields();

    context.install_phenomena(POINT_MASS_SCALE, masses);
    context.install_field(POINT_MASS_SCALE, mass_field);
    context.install_field(POINT_MASS_SCALE, gravity_field);
    context.install_semantic_state(POINT_MASS_SCALE, definition.initial_semantic_state());
    context.insert_resource(PocTransitionResource(PocTransitionState::new(definition)));
    context.add_update_systems(advance_poc);
}

fn advance_poc(world: &mut World) {
    if world.resource::<ScaleContext>().scale != POINT_MASS_SCALE {
        return;
    }
    if let Err(error) = prepare_and_publish_tick(world) {
        world
            .resource_mut::<PocTransitionResource>()
            .0
            .record_transition_error(error);
    }
}

fn prepare_and_publish_tick(world: &mut World) -> Result<(), OrbitalTransitionError> {
    let phenomenon_entities = world
        .iter_entities()
        .filter_map(|entity| {
            let identity = entity.get::<PhenomenonIdentity>()?;
            (identity.scale() == POINT_MASS_SCALE
                && entity.contains::<PhenomenonState<PointMassState>>())
            .then_some((identity.id(), entity.id()))
        })
        .collect::<Vec<_>>();
    let mut masses = phenomenon_entities
        .iter()
        .map(|(id, entity)| {
            let state = world
                .entity(*entity)
                .get::<PhenomenonState<PointMassState>>()
                .expect("the Phenomenon component was found above")
                .value()
                .clone();
            PointMass::new(*id, state)
        })
        .collect::<Vec<_>>();
    masses.sort_by_key(PointMass::id);

    let semantic_id = SemanticStateId::new(ORBITAL_CLASSIFICATION_INSTANCE_ID);
    let semantic_entity = one_entity(world, |entity| {
        entity
            .get::<SemanticStateIdentity>()
            .is_some_and(|identity| {
                identity.id() == &semantic_id && identity.scale() == POINT_MASS_SCALE
            })
            && entity
                .contains::<HostedSemanticState<OrbitalClassification, OrbitalClassificationSubject>>()
    })
    .ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
    let semantic = world
        .entity(semantic_entity)
        .get::<HostedSemanticState<OrbitalClassification, OrbitalClassificationSubject>>()
        .expect("validated above")
        .value()
        .clone();

    let transition = &world.resource::<PocTransitionResource>().0;
    let prepared = transition.prepare_step(&masses, &semantic)?;
    let fields = prepare_field_instances(
        &prepared.masses,
        &prepared.mass_sources,
        transition.settings(),
        prepared.coordinator.active_model(),
    )
    .map_err(OrbitalTransitionError::Gravity)?;
    publish_prepared_transition(world, prepared, fields)
}

fn publish_prepared_transition(
    world: &mut World,
    prepared: PreparedPocTransition,
    fields: PreparedFieldInstances,
) -> Result<(), OrbitalTransitionError> {
    let semantic_id = SemanticStateId::new(ORBITAL_CLASSIFICATION_INSTANCE_ID);
    if prepared.semantic_state.id() != &semantic_id
        || !prepared
            .coordinator
            .is_coherent_with(&prepared.semantic_state)
    {
        return Err(OrbitalTransitionError::IncoherentSemanticState);
    }
    let semantic_entity = one_entity(world, |entity| {
        entity
            .get::<SemanticStateIdentity>()
            .is_some_and(|identity| {
                identity.id() == &semantic_id && identity.scale() == POINT_MASS_SCALE
            })
            && entity
                .contains::<HostedSemanticState<OrbitalClassification, OrbitalClassificationSubject>>()
    })
    .ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
    let (mass_field, gravity_field) = fields.into_fields();
    let mass_entity = field_entity::<MassField>(world, MassField::DEFINITION_ID)?;
    let gravity_entity =
        field_entity::<GravitationalField>(world, GravitationalField::DEFINITION_ID)?;
    if mass_field.id().as_str() != MassField::DEFINITION_ID
        || gravity_field.id().as_str() != GravitationalField::DEFINITION_ID
    {
        return Err(OrbitalTransitionError::FieldRepresentationChanged);
    }
    let phenomenon_entities = world
        .iter_entities()
        .filter_map(|entity| {
            let identity = entity.get::<PhenomenonIdentity>()?;
            (identity.scale() == POINT_MASS_SCALE
                && entity.contains::<PhenomenonState<PointMassState>>())
            .then_some((identity.id(), entity.id()))
        })
        .collect::<Vec<_>>();
    if phenomenon_entities.len() != prepared.masses.len()
        || phenomenon_entities
            .iter()
            .any(|(id, _)| !prepared.masses.iter().any(|mass| mass.id() == *id))
    {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }

    // Validate every participant before the first write: this is the POC's
    // one publication point for an accepted transition.
    for (id, entity) in phenomenon_entities {
        let next = prepared
            .masses
            .iter()
            .find(|mass| mass.id() == id)
            .expect("validated candidate");
        world
            .entity_mut(entity)
            .get_mut::<PhenomenonState<PointMassState>>()
            .expect("validated participant")
            .replace(next.state().clone());
    }
    world
        .entity_mut(semantic_entity)
        .get_mut::<HostedSemanticState<OrbitalClassification, OrbitalClassificationSubject>>()
        .expect("validated participant")
        .replace(prepared.semantic_state.clone());
    world
        .entity_mut(mass_entity)
        .get_mut::<HostedField<MassField>>()
        .expect("validated Field")
        .replace(mass_field);
    world
        .entity_mut(gravity_entity)
        .get_mut::<HostedField<GravitationalField>>()
        .expect("validated Field")
        .replace(gravity_field);
    world
        .resource_mut::<PocTransitionResource>()
        .0
        .accept(prepared);
    Ok(())
}

fn one_entity(
    world: &World,
    matches: impl Fn(&bevy_ecs::world::EntityRef<'_>) -> bool,
) -> Option<Entity> {
    let mut matching = world.iter_entities().filter(|entity| matches(entity));
    let entity = matching.next()?.id();
    matching.next().is_none().then_some(entity)
}

fn field_entity<R: FieldRead + Send + Sync + 'static>(
    world: &World,
    id: &str,
) -> Result<Entity, OrbitalTransitionError> {
    let id = FieldId::new(id);
    let entity = one_entity(world, |entity| {
        entity
            .get::<FieldIdentity>()
            .is_some_and(|identity| identity.id() == &id && identity.scale() == POINT_MASS_SCALE)
    })
    .ok_or(OrbitalTransitionError::FieldRepresentationChanged)?;
    if !world.entity(entity).contains::<HostedField<R>>() {
        return Err(OrbitalTransitionError::FieldRepresentationChanged);
    }
    Ok(entity)
}

pub(super) fn publish_transition(
    runtime: &mut BevyEcsRuntime,
    prepared: PreparedPocTransition,
) -> Result<(), OrbitalTransitionError> {
    let fields = runtime
        .with_resource::<PocTransitionResource, _>(|resource| {
            let transition = &resource.0;
            prepare_field_instances(
                &prepared.masses,
                &prepared.mass_sources,
                transition.settings(),
                prepared.coordinator.active_model(),
            )
        })
        .map_err(OrbitalTransitionError::Gravity)?;
    runtime.with_world_mut(|world| publish_prepared_transition(world, prepared, fields))
}

pub(crate) fn transition_state(runtime: &BevyEcsRuntime) -> PocTransitionState {
    runtime.with_resource::<PocTransitionResource, _>(|resource| resource.0.clone())
}

pub(crate) fn step_error(runtime: &BevyEcsRuntime) -> Option<OrbitalTransitionError> {
    runtime.with_resource::<PocTransitionResource, _>(|resource| resource.0.step_error().copied())
}
