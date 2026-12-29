//! Read-only projections of accepted POC participants from the USF ECS.

use std::collections::BTreeMap;

use usf_app::App;
use usf_core::{
    field::{Field, FieldId, FieldInstance},
    phenomenon::PhenomenonId,
    semantic_state::SemanticStateId,
};
use usf_ecs::{
    Entity, EntityRef, TableStorage, WorldRef,
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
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
            },
            spherical_mass::SphericalMass,
        },
        universes::poc::{PocScale, PocScaleMembership},
    },
};

use super::PocTransitionResource;

pub(crate) fn point_masses_from_semantics(
    world: WorldRef<'_>,
    scale: PocScale,
) -> Vec<PointMassBody> {
    let mut masses = world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            if !belongs_to_scale(&entity_ref, scale) {
                return None;
            }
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

/// Accepted inputs for one POC transition, gathered in a single ECS read pass.
/// These are snapshots of accepted state; the transition coordinator remains
/// the only authority that prepares and publishes their next state.
pub(crate) struct PocScaleSnapshot {
    pub(crate) masses: Vec<PointMassBody>,
    pub(crate) orbital_semantic: Option<OrbitalSemanticStateInstance>,
    pub(crate) mass_procedures: Option<Vec<MassContribution>>,
}

/// Gather all declared scales together so the tick pays for one world walk,
/// rather than one walk per participant type and scale.
pub(crate) fn transition_snapshots(
    world: &WorldRef<'_>,
    scales: &[PocScale],
) -> Result<BTreeMap<PocScale, PocScaleSnapshot>, OrbitalTransitionError> {
    let mut snapshots = scales
        .iter()
        .copied()
        .map(|scale| {
            (
                scale,
                PocScaleSnapshot {
                    masses: Vec::new(),
                    orbital_semantic: None,
                    mass_procedures: None,
                },
            )
        })
        .collect::<BTreeMap<_, _>>();

    for entity in world.entities() {
        let entity = world.entity(entity);
        let Some(scale) = entity
            .get::<PocScaleMembership, TableStorage>()
            .map(|membership| membership.0)
            .filter(|scale| snapshots.contains_key(scale))
        else {
            continue;
        };
        let snapshot = snapshots
            .get_mut(&scale)
            .expect("scale was checked against the snapshot set");

        if let Some(accepted) =
            entity.get::<AcceptedSemanticState<SphericalMass, PhenomenonId>, TableStorage>()
        {
            snapshot.masses.push(PointMassBody::new(
                *accepted.state().subject(),
                *accepted.state().state(),
            ));
        }
        if let Some(accepted) = entity.get::<
            AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
            TableStorage,
        >() {
            let expected_id = SemanticStateId::new(format!(
                "orbital-classification/scale-{}",
                scale.label()
            ));
            if accepted.state().id() == &expected_id {
                if snapshot.orbital_semantic.is_some() {
                    return Err(OrbitalTransitionError::SemanticStateNotInstalled);
                }
                snapshot.orbital_semantic = Some(accepted.state().clone());
            }
        }
        if let Some(field) = entity.get::<FieldRepresentation<MassField>, TableStorage>() {
            if field.id() == &FieldId::new(MassField::DEFINITION_ID) {
                if snapshot.mass_procedures.is_some() {
                    return Err(OrbitalTransitionError::FieldRepresentationChanged);
                }
                snapshot.mass_procedures =
                    Some(field.representation().contributions().copied().collect());
            }
        }
    }

    for snapshot in snapshots.values_mut() {
        snapshot.masses.sort_by_key(PointMassBody::id);
    }
    Ok(snapshots)
}

pub(crate) fn point_mass_names(
    world: WorldRef<'_>,
    scale: PocScale,
) -> BTreeMap<PhenomenonId, String> {
    world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            if !belongs_to_scale(&entity_ref, scale) {
                return None;
            }
            let phenomenon = entity_ref.get::<Phenomenon<PointMass>, TableStorage>()?;
            let name = entity_ref.get::<PhenomenonName, TableStorage>()?;
            Some((phenomenon.id(), name.0.clone()))
        })
        .collect()
}

pub(crate) fn orbital_semantic_state(
    world: WorldRef<'_>,
    scale: PocScale,
) -> Option<OrbitalSemanticStateInstance> {
    let entity = orbital_semantic_entity(&world, scale)?;
    world
        .entity(entity)
        .get::<
            AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
            TableStorage,
        >()
        .map(|accepted| accepted.state().clone())
}

pub(super) fn mass_semantic_entities(
    world: &WorldRef<'_>,
    scale: PocScale,
) -> Vec<(PhenomenonId, Entity)> {
    world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            if !belongs_to_scale(&entity_ref, scale) {
                return None;
            }
            let accepted = entity_ref
                .get::<AcceptedSemanticState<SphericalMass, PhenomenonId>, TableStorage>()?;
            Some((*accepted.state().subject(), entity))
        })
        .collect()
}

pub(super) fn point_mass_entities(
    world: &WorldRef<'_>,
    scale: PocScale,
) -> Vec<(PhenomenonId, Entity)> {
    world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            if !belongs_to_scale(&entity_ref, scale) {
                return None;
            }
            let phenomenon = entity_ref.get::<Phenomenon<PointMass>, TableStorage>()?;
            Some((phenomenon.id(), entity))
        })
        .collect()
}

pub(super) fn orbital_semantic_entity(world: &WorldRef<'_>, scale: PocScale) -> Option<Entity> {
    one_entity(world, |entity| {
        belongs_to_scale(entity, scale)
            && entity
            .get::<
                AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
                TableStorage,
            >()
            .is_some_and(|accepted| {
                accepted.state().id()
                    == &SemanticStateId::new(format!(
                        "orbital-classification/scale-{}",
                        scale.label()
                    ))
            })
    })
}

fn belongs_to_scale(entity: &EntityRef<'_>, scale: PocScale) -> bool {
    entity
        .get::<PocScaleMembership, TableStorage>()
        .is_some_and(|membership| membership.0 == scale)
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
    scale: PocScale,
) -> Result<Entity, OrbitalTransitionError>
where
    R: Field + Send + Sync + 'static,
{
    let id = FieldId::new(id);
    one_entity(world, |entity| {
        belongs_to_scale(entity, scale)
            && entity
                .get::<FieldRepresentation<R>, TableStorage>()
                .is_some_and(|field| field.id() == &id)
    })
    .ok_or(OrbitalTransitionError::FieldRepresentationChanged)
}

pub(crate) fn field_instance<R>(
    world: &WorldRef<'_>,
    id: &str,
    scale: PocScale,
) -> Option<FieldInstance<R>>
where
    R: Field + Clone + Send + Sync + 'static,
{
    let id = FieldId::new(id);
    let entity = field_entity::<R>(world, id.as_str(), scale).ok()?;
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
    scale: PocScale,
) -> Option<Result<Option<R::Value>, R::Error>>
where
    R: Send + Sync + 'static,
{
    let field_id = FieldId::new(id);
    let entity = field_entity::<R>(world, field_id.as_str(), scale).ok()?;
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
    scale: PocScale,
) -> Option<Result<Vec<Option<R::Value>>, R::Error>>
where
    R: Send + Sync + 'static,
{
    let field_id = FieldId::new(id);
    let entity = field_entity::<R>(world, field_id.as_str(), scale).ok()?;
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
    scale: PocScale,
) -> Result<Vec<MassContribution>, OrbitalTransitionError> {
    let entity = field_entity::<MassField>(world, MassField::DEFINITION_ID, scale)?;
    let entity = world.entity(entity);
    let field = entity
        .get::<FieldRepresentation<MassField>, TableStorage>()
        .ok_or(OrbitalTransitionError::FieldRepresentationChanged)?;
    Ok(field.representation().contributions().copied().collect())
}

pub(crate) fn transition_state_at(app: &App, scale: PocScale) -> PocTransitionState {
    app.world()
        .get_resource::<PocTransitionResource>()
        .expect("the POC App installs transition state")
        .0
        .get(&scale)
        .expect("the POC App installs each declared scale transition state")
        .clone()
}
