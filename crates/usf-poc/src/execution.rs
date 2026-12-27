//! POC-authored ECS installation and scheduled transition publication.
//!
//! This module adapts the POC's content types to the USF ECS substrate. The
//! mass, gravity, and orbital algorithms remain in their content modules.

use usf_app::{exclusive_system, App, Update};
use usf_core::{
    field::{FieldId, FieldInstance, FieldRead},
    phenomenon::PhenomenonId,
    semantic_state::SemanticStateId,
};
use usf_ecs::{
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
    Entity, EntityRef, TableStorage, WorldMut, WorldRef,
};

use crate::{
    orbit::model_selection::ActiveModel,
    runtime::transition::{
        prepare_field_instances, PocTransitionState, PreparedFieldInstances, PreparedPocTransition,
    },
    transition_error::OrbitalTransitionError,
    usf_content::{
        fields::{gravity::GravitationalField, mass::MassField},
        phenomena::point_mass::{
            AverageDensity, PointMass, PointMassBody, PointMassState, Position, SphericalExtent,
            Velocity,
        },
        semantic_states::orbit::{
            OrbitalClassification, OrbitalClassificationSubject, ORBITAL_CLASSIFICATION_INSTANCE_ID,
        },
        universes::poc::PocUniverseDefinition,
    },
};

/// Stateful POC mechanisms and update bookkeeping stored in the USF ECS.
pub(crate) struct PocTransitionResource(pub(crate) PocTransitionState);

/// Install the validated POC content into a USF ECS world.
pub(crate) fn install(
    world: &mut WorldMut<'_>,
    definition: &PocUniverseDefinition,
    seed: u64,
) -> Result<(), crate::usf_content::universes::poc::PocUniverseError> {
    let masses = definition.initial_masses().to_vec();
    let (mass_field, gravity_field) = prepare_field_instances(
        &masses,
        definition.mass_sources(),
        definition.settings(),
        ActiveModel::SoftenedNBody,
    )
    .map_err(|error| {
        crate::usf_content::universes::poc::PocUniverseError::InvalidFieldConfiguration(error)
    })?
    .into_fields();

    world.insert_resource(seed);
    world.insert_resource(PocTransitionResource(PocTransitionState::new(definition)));

    for mass in masses {
        let state = *mass.state();
        world.spawn((
            Phenomenon::<PointMass>::new(mass.id()),
            Position(state.position),
            Velocity(state.velocity),
            SphericalExtent(state.radius),
            AverageDensity(state.average_density),
        ));
    }

    world.spawn(FieldRepresentation::new(FieldInstance::new(
        FieldId::new(MassField::DEFINITION_ID),
        mass_field,
    )));
    world.spawn(FieldRepresentation::new(FieldInstance::new(
        FieldId::new(GravitationalField::DEFINITION_ID),
        gravity_field,
    )));
    world.spawn(AcceptedSemanticState::new(
        definition.initial_semantic_state(),
    ));
    Ok(())
}

/// Register the POC's domain-specific update in the USF App.
pub(crate) fn register(app: &mut App) {
    app.add_systems(Update, exclusive_system(advance_poc));
}

fn advance_poc(world: &mut WorldMut<'_>) {
    if let Err(error) = prepare_and_publish_tick(world) {
        if let Some(mut resource) = world.get_resource_mut::<PocTransitionResource>() {
            resource.0.record_transition_error(error);
        }
    }
}

fn prepare_and_publish_tick(world: &mut WorldMut<'_>) -> Result<(), OrbitalTransitionError> {
    let masses = point_masses(world.as_ref());
    let semantic = orbital_semantic_state(world.as_ref())
        .ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
    let transition = world
        .get_resource::<PocTransitionResource>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?
        .0
        .clone();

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
    world: &mut WorldMut<'_>,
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

    let view = world.as_ref();
    let semantic_entity =
        semantic_entity(&view).ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
    let mass_entity = field_entity::<MassField>(&view, MassField::DEFINITION_ID)?;
    let gravity_entity =
        field_entity::<GravitationalField>(&view, GravitationalField::DEFINITION_ID)?;
    let phenomenon_entities = point_mass_entities(&view);
    if phenomenon_entities.len() != prepared.masses.len()
        || phenomenon_entities
            .iter()
            .any(|(id, _)| !prepared.masses.iter().any(|mass| mass.id() == *id))
    {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    if view.get_resource::<PocTransitionResource>().is_none() {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    drop(view);

    // POC policy: prepare every domain value and verify every destination
    // before the first write. The world is exclusively borrowed, so after
    // this preflight the following component writes cannot be invalidated by
    // another system between checks and publication.
    for (id, entity) in phenomenon_entities {
        let next = prepared
            .masses
            .iter()
            .find(|mass| mass.id() == id)
            .expect("preflight checked every candidate participant");
        let state = next.state();
        let mut entity = world
            .get_entity_mut(entity)
            .expect("preflight checked the participant entity");
        entity
            .get_mut::<Position, TableStorage>()
            .expect("preflight checked Position")
            .0 = state.position;
        entity
            .get_mut::<Velocity, TableStorage>()
            .expect("preflight checked Velocity")
            .0 = state.velocity;
        entity
            .get_mut::<SphericalExtent, TableStorage>()
            .expect("preflight checked SphericalExtent")
            .0 = state.radius;
        entity
            .get_mut::<AverageDensity, TableStorage>()
            .expect("preflight checked AverageDensity")
            .0 = state.average_density;
    }

    let (mass_field, gravity_field) = fields.into_fields();
    *world
        .entity_mut(mass_entity)
        .get_mut::<FieldRepresentation<MassField>, TableStorage>()
        .expect("preflight checked the Mass Field") = FieldRepresentation::new(mass_field);
    *world
        .entity_mut(gravity_entity)
        .get_mut::<FieldRepresentation<GravitationalField>, TableStorage>()
        .expect("preflight checked the Gravity Field") = FieldRepresentation::new(gravity_field);
    *world
        .entity_mut(semantic_entity)
        .get_mut::<
            AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
            TableStorage,
        >()
        .expect("preflight checked the accepted orbital Semantic State")
        .state_mut() = prepared.semantic_state.clone();
    world
        .get_resource_mut::<PocTransitionResource>()
        .expect("preflight checked POC transition state")
        .0
        .accept(prepared);
    Ok(())
}

fn point_mass_entities(world: &WorldRef<'_>) -> Vec<(PhenomenonId, Entity)> {
    world
        .entities()
        .filter_map(|entity| {
            let components = world.entity(entity);
            let phenomenon = components.get::<Phenomenon<PointMass>, TableStorage>()?;
            components.get::<Position, TableStorage>()?;
            components.get::<Velocity, TableStorage>()?;
            components.get::<SphericalExtent, TableStorage>()?;
            components.get::<AverageDensity, TableStorage>()?;
            Some((phenomenon.id(), entity))
        })
        .collect()
}

pub(crate) fn point_masses(world: WorldRef<'_>) -> Vec<PointMassBody> {
    let mut masses = world
        .entities()
        .filter_map(|entity| {
            let components = world.entity(entity);
            let phenomenon = components.get::<Phenomenon<PointMass>, TableStorage>()?;
            let position = components.get::<Position, TableStorage>()?;
            let velocity = components.get::<Velocity, TableStorage>()?;
            let extent = components.get::<SphericalExtent, TableStorage>()?;
            let density = components.get::<AverageDensity, TableStorage>()?;
            Some(PointMassBody::new(
                phenomenon.id(),
                PointMassState {
                    position: position.0,
                    velocity: velocity.0,
                    radius: extent.0,
                    average_density: density.0,
                },
            ))
        })
        .collect::<Vec<_>>();
    masses.sort_by_key(PointMassBody::id);
    masses
}

fn semantic_entity(world: &WorldRef<'_>) -> Option<Entity> {
    one_entity(world, |entity| {
        entity
            .get::<
                AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
                TableStorage,
            >()
            .is_some_and(|accepted| accepted.state().id() == &SemanticStateId::new(
                ORBITAL_CLASSIFICATION_INSTANCE_ID,
            ))
    })
}

pub(crate) fn orbital_semantic_state(
    world: WorldRef<'_>,
) -> Option<crate::usf_content::semantic_states::orbit::OrbitalSemanticStateInstance> {
    let entity = semantic_entity(&world)?;
    world
        .entity(entity)
        .get::<
            AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
            TableStorage,
        >()
        .map(|accepted| accepted.state().clone())
}

fn one_entity(world: &WorldRef<'_>, matches: impl Fn(&EntityRef<'_>) -> bool) -> Option<Entity> {
    let mut matching = world
        .entities()
        .filter(|entity| matches(&world.entity(*entity)));
    let entity = matching.next()?;
    matching.next().is_none().then_some(entity)
}

fn field_entity<R>(world: &WorldRef<'_>, id: &str) -> Result<Entity, OrbitalTransitionError>
where
    R: FieldRead + Send + Sync + 'static,
{
    let id = FieldId::new(id);
    let entity = one_entity(world, |entity| {
        entity
            .get::<FieldRepresentation<R>, TableStorage>()
            .is_some_and(|field| field.id() == &id)
    })
    .ok_or(OrbitalTransitionError::FieldRepresentationChanged)?;
    Ok(entity)
}

pub(crate) fn field_instance<R>(world: &WorldRef<'_>, id: &str) -> Option<FieldInstance<R>>
where
    R: FieldRead + Clone + Send + Sync + 'static,
{
    let id = FieldId::new(id);
    let entity = field_entity::<R>(world, id.as_str()).ok()?;
    let components = world.entity(entity);
    let field = components.get::<FieldRepresentation<R>, TableStorage>()?;
    Some(FieldInstance::new(id, field.representation().clone()))
}

pub(crate) fn publish_transition(
    app: &mut App,
    prepared: PreparedPocTransition,
) -> Result<(), OrbitalTransitionError> {
    let fields = {
        let world = app.world();
        let transition = world
            .get_resource::<PocTransitionResource>()
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        prepare_field_instances(
            &prepared.masses,
            &prepared.mass_sources,
            transition.0.settings(),
            prepared.coordinator.active_model(),
        )
        .map_err(OrbitalTransitionError::Gravity)?
    };
    publish_prepared_transition(&mut app.world_mut(), prepared, fields)
}

pub(crate) fn transition_state(app: &App) -> PocTransitionState {
    app.world()
        .get_resource::<PocTransitionResource>()
        .expect("the POC App installs transition state")
        .0
        .clone()
}

pub(crate) fn step_error(app: &App) -> Option<OrbitalTransitionError> {
    app.world()
        .get_resource::<PocTransitionResource>()
        .and_then(|resource| resource.0.step_error().copied())
}
