//! Read-only projections of accepted POC participants from the USF ECS.

use std::collections::BTreeMap;

use usf_app::App;
use usf_core::{
    field::{Field, FieldId, FieldInstance},
    phenomenon::PhenomenonId,
    semantic_state::SemanticStateId,
};
use usf_ecs::{
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
    Entity, EntityRef, TableStorage, WorldRef,
};

use crate::{
    runtime::transition::PocTransitionState,
    transition_error::OrbitalTransitionError,
    usf_content::{
        fields::mass::{MassContribution, MassField},
        phenomena::point_mass::{PhenomenonName, PointMass, PointMassBody},
        semantic_states::{
            orbit::{
                OrbitalClassification, OrbitalClassificationSubject, OrbitalSemanticStateInstance,
                ORBITAL_CLASSIFICATION_INSTANCE_ID,
            },
            spherical_mass::SphericalMass,
        },
    },
};

use super::PocTransitionResource;

pub(crate) fn point_masses_from_semantics(world: WorldRef<'_>) -> Vec<PointMassBody> {
    let mut masses = world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            let accepted = entity_ref
                .get::<AcceptedSemanticState<SphericalMass, PhenomenonId>, TableStorage>()?;
            Some(PointMassBody::new(
                *accepted.state().subject(),
                *accepted.state().state(),
            ))
        })
        .collect::<Vec<_>>();
    masses.sort_by_key(PointMassBody::id);
    masses
}

pub(crate) fn point_mass_names(world: WorldRef<'_>) -> BTreeMap<PhenomenonId, String> {
    world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            let phenomenon = entity_ref.get::<Phenomenon<PointMass>, TableStorage>()?;
            let name = entity_ref.get::<PhenomenonName, TableStorage>()?;
            Some((phenomenon.id(), name.0.clone()))
        })
        .collect()
}

pub(crate) fn orbital_semantic_state(world: WorldRef<'_>) -> Option<OrbitalSemanticStateInstance> {
    let entity = orbital_semantic_entity(&world)?;
    world
        .entity(entity)
        .get::<
            AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
            TableStorage,
        >()
        .map(|accepted| accepted.state().clone())
}

pub(super) fn mass_semantic_entities(world: &WorldRef<'_>) -> Vec<(PhenomenonId, Entity)> {
    world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            let accepted = entity_ref
                .get::<AcceptedSemanticState<SphericalMass, PhenomenonId>, TableStorage>()?;
            Some((*accepted.state().subject(), entity))
        })
        .collect()
}

pub(super) fn point_mass_entities(world: &WorldRef<'_>) -> Vec<(PhenomenonId, Entity)> {
    world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            let phenomenon = entity_ref.get::<Phenomenon<PointMass>, TableStorage>()?;
            Some((phenomenon.id(), entity))
        })
        .collect()
}

pub(super) fn orbital_semantic_entity(world: &WorldRef<'_>) -> Option<Entity> {
    one_entity(world, |entity| {
        entity
            .get::<
                AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
                TableStorage,
            >()
            .is_some_and(|accepted| {
                accepted.state().id() == &SemanticStateId::new(ORBITAL_CLASSIFICATION_INSTANCE_ID)
            })
    })
}

fn one_entity(world: &WorldRef<'_>, matches: impl Fn(&EntityRef<'_>) -> bool) -> Option<Entity> {
    let mut matching = world
        .entities()
        .filter(|entity| matches(&world.entity(*entity)));
    let entity = matching.next()?;
    matching.next().is_none().then_some(entity)
}

pub(super) fn field_entity<R>(
    world: &WorldRef<'_>,
    id: &str,
) -> Result<Entity, OrbitalTransitionError>
where
    R: Field + Send + Sync + 'static,
{
    let id = FieldId::new(id);
    one_entity(world, |entity| {
        entity
            .get::<FieldRepresentation<R>, TableStorage>()
            .is_some_and(|field| field.id() == &id)
    })
    .ok_or(OrbitalTransitionError::FieldRepresentationChanged)
}

pub(crate) fn field_instance<R>(world: &WorldRef<'_>, id: &str) -> Option<FieldInstance<R>>
where
    R: Field + Clone + Send + Sync + 'static,
{
    let id = FieldId::new(id);
    let entity = field_entity::<R>(world, id.as_str()).ok()?;
    world
        .entity(entity)
        .get::<FieldRepresentation<R>, TableStorage>()
        .map(|field| FieldInstance::new(id, field.representation().clone()))
}

/// Sample the accepted Field representation in place. UI observation may ask
/// for hundreds of locations per frame; cloning the full Field (including its
/// spatial index) for each address only to immediately sample it is wasted
/// work.
pub(crate) fn sample_field<R: Field>(
    world: &WorldRef<'_>,
    id: &str,
    address: &R::Address,
) -> Option<Result<Option<R::Value>, R::Error>>
where
    R: Send + Sync + 'static,
{
    let field_id = FieldId::new(id);
    let entity = field_entity::<R>(world, field_id.as_str()).ok()?;
    world
        .entity(entity)
        .get::<FieldRepresentation<R>, TableStorage>()
        .map(|field| field.representation().sample(address))
}

/// Sample a Field at many addresses after resolving its ECS entity once.
pub(crate) fn sample_field_batch<R: Field>(
    world: &WorldRef<'_>,
    id: &str,
    addresses: impl IntoIterator<Item = R::Address>,
) -> Option<Result<Vec<Option<R::Value>>, R::Error>>
where
    R: Send + Sync + 'static,
{
    let field_id = FieldId::new(id);
    let entity = field_entity::<R>(world, field_id.as_str()).ok()?;
    let entity = world.entity(entity);
    let field = entity.get::<FieldRepresentation<R>, TableStorage>()?;
    Some(
        addresses
            .into_iter()
            .map(|address| field.representation().sample(&address))
            .collect(),
    )
}

pub(crate) fn current_mass_procedures(
    world: &WorldRef<'_>,
) -> Result<Vec<MassContribution>, OrbitalTransitionError> {
    let field = field_instance::<MassField>(world, MassField::DEFINITION_ID)
        .ok_or(OrbitalTransitionError::FieldRepresentationChanged)?;
    Ok(field.representation().contributions().copied().collect())
}

pub(crate) fn transition_state(app: &App) -> PocTransitionState {
    app.world()
        .get_resource::<PocTransitionResource>()
        .expect("the POC App installs transition state")
        .0
        .clone()
}
