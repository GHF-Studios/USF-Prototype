//! One POC authority for preflight and publication of an accepted transition.

use std::collections::{BTreeMap, BTreeSet};
use usf_app::App;
use usf_core::{field::FieldId, phenomenon::PhenomenonId, semantic_state::SemanticStateId};
use usf_ecs::{
    Entity, TableStorage, WorldMut, WorldRef,
    semantic::{AcceptedSemanticState, FieldRepresentation},
};

use crate::{
    runtime::transition::{
        MassParticipantChange, PreparedFieldInstances, PreparedPocTransition,
        PreparedScaleTransition, prepare_scale_field_instances,
    },
    transition_error::OrbitalTransitionError,
    usf_content::{
        fields::{
            gravity::GravitationalField,
            mass::{MassContribution, MassField},
        },
        gravity::RelatedScaleGravityInput,
        phenomena::point_mass::{AverageDensity, PointMass, Position, SphericalExtent, Velocity},
        semantic_states::{
            orbit::{OrbitalClassification, OrbitalClassificationSubject},
            spherical_mass::SphericalMass,
        },
        universes::poc::PocScale,
    },
};

use super::{
    observe::{
        current_mass_procedures, field_entity, mass_semantic_entities, orbital_semantic_entity,
        point_mass_entities, point_masses_from_semantics,
    },
    resources::{PocScaleComposition, PocSimulationClock, PocTransitionResource},
};

struct PublicationEntities {
    scale: PocScale,
    orbital: Entity,
    mass_field: Entity,
    gravity_field: Entity,
    semantic_by_id: BTreeMap<PhenomenonId, Entity>,
    phenomenon_by_id: BTreeMap<PhenomenonId, Entity>,
}

pub(crate) fn publish_prepared_transition(
    world: &mut WorldMut<'_>,
    scale: PocScale,
    prepared: PreparedPocTransition,
    fields: PreparedFieldInstances,
) -> Result<(), OrbitalTransitionError> {
    publish_prepared_transitions(
        world,
        vec![PreparedScaleTransition {
            scale,
            transition: prepared,
            fields,
        }],
    )
}

/// Preflight every scale before the first accepted write, then publish the
/// complete candidate set under the single POC transition authority.
pub(crate) fn publish_prepared_transitions(
    world: &mut WorldMut<'_>,
    candidates: Vec<PreparedScaleTransition>,
) -> Result<(), OrbitalTransitionError> {
    let entities = candidates
        .iter()
        .map(|candidate| preflight(&world.as_ref(), candidate.scale, &candidate.transition))
        .collect::<Result<Vec<_>, _>>()?;
    for (candidate, entities) in candidates.iter().zip(&entities) {
        publish_mass_changes(world, &candidate.transition, entities);
    }
    for (candidate, entities) in candidates.into_iter().zip(entities) {
        publish_dependent_state(world, candidate.transition, candidate.fields, entities);
    }
    Ok(())
}

fn preflight(
    world: &WorldRef<'_>,
    scale: PocScale,
    prepared: &PreparedPocTransition,
) -> Result<PublicationEntities, OrbitalTransitionError> {
    let orbital_id =
        SemanticStateId::new(format!("orbital-classification/scale-{}", scale.label()));
    if prepared.semantic_state.id() != &orbital_id
        || !prepared
            .coordinator
            .is_coherent_with(&prepared.semantic_state)
    {
        return Err(OrbitalTransitionError::IncoherentSemanticState);
    }

    let orbital = orbital_semantic_entity(world, scale)
        .ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
    let mass_field_id = FieldId::new(MassField::DEFINITION_ID);
    let gravity_field_id = FieldId::new(GravitationalField::DEFINITION_ID);
    let mass_field = field_entity::<MassField>(world, &mass_field_id, scale)?;
    let gravity_field = field_entity::<GravitationalField>(world, &gravity_field_id, scale)?;
    let semantic_rows = mass_semantic_entities(world, scale);
    let phenomenon_rows = point_mass_entities(world, scale);
    let semantic_by_id = semantic_rows.iter().copied().collect::<BTreeMap<_, _>>();
    let phenomenon_by_id = phenomenon_rows.iter().copied().collect::<BTreeMap<_, _>>();
    let current_procedures = current_mass_procedures(world, scale)?;
    let semantic_ids = semantic_by_id.keys().copied().collect::<BTreeSet<_>>();
    let procedures_by_id = procedure_map(&current_procedures)?;
    // This gravity proof currently models one mass procedure, accepted mass
    // Semantic State, and PointMass manifestation per logical identity. Keep
    // this local invariant explicit; Core Fields need not have this cardinality.
    if semantic_by_id.len() != semantic_rows.len()
        || phenomenon_by_id.len() != phenomenon_rows.len()
        || semantic_by_id.keys().ne(phenomenon_by_id.keys())
        || semantic_ids != procedures_by_id.keys().copied().collect()
    {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    validate_change_set(&prepared.mass_changes, &semantic_by_id, &phenomenon_by_id)?;
    validate_current_participants(world, &semantic_by_id, &phenomenon_by_id, &procedures_by_id)?;
    if world
        .get_resource::<PocTransitionResource>()
        .is_none_or(|resource| !resource.0.contains_key(&scale))
    {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    Ok(PublicationEntities {
        scale,
        orbital,
        mass_field,
        gravity_field,
        semantic_by_id,
        phenomenon_by_id,
    })
}

fn procedure_map(
    procedures: &[MassContribution],
) -> Result<BTreeMap<PhenomenonId, &MassContribution>, OrbitalTransitionError> {
    let by_id = procedures
        .iter()
        .map(|procedure| (procedure.identity, procedure))
        .collect::<BTreeMap<_, _>>();
    if by_id.len() != procedures.len() {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    Ok(by_id)
}

fn validate_change_set(
    changes: &[MassParticipantChange],
    semantic_by_id: &BTreeMap<PhenomenonId, Entity>,
    phenomenon_by_id: &BTreeMap<PhenomenonId, Entity>,
) -> Result<(), OrbitalTransitionError> {
    let mut change_ids = BTreeSet::new();
    for change in changes {
        let id = match change {
            MassParticipantChange::Upsert {
                semantic_state,
                procedure,
            } => {
                let id = *semantic_state.subject();
                if procedure.identity != id {
                    return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
                }
                id
            }
            MassParticipantChange::Remove { phenomenon_id } => *phenomenon_id,
        };
        if !change_ids.insert(id) {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        if matches!(change, MassParticipantChange::Remove { .. })
            && (!semantic_by_id.contains_key(&id) || !phenomenon_by_id.contains_key(&id))
        {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
    }
    Ok(())
}

fn validate_current_participants(
    world: &WorldRef<'_>,
    semantic_by_id: &BTreeMap<PhenomenonId, Entity>,
    phenomenon_by_id: &BTreeMap<PhenomenonId, Entity>,
    procedures_by_id: &BTreeMap<PhenomenonId, &MassContribution>,
) -> Result<(), OrbitalTransitionError> {
    for (id, entity) in phenomenon_by_id {
        let entity = world.entity(*entity);
        let Some(semantic_entity) = semantic_by_id.get(id) else {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        };
        let semantic_entity_ref = world.entity(*semantic_entity);
        let Some(semantic) = semantic_entity_ref
            .get::<AcceptedSemanticState<SphericalMass, PhenomenonId>, TableStorage>()
            .map(|accepted| accepted.state().state())
        else {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        };
        let Some(procedure) = procedures_by_id.get(id) else {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        };
        let components = (
            entity.get::<Position, TableStorage>(),
            entity.get::<Velocity, TableStorage>(),
            entity.get::<SphericalExtent, TableStorage>(),
            entity.get::<AverageDensity, TableStorage>(),
        );
        let (Some(position), Some(velocity), Some(extent), Some(density)) = components else {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        };
        if procedure.position != semantic.position
            || procedure.velocity != semantic.velocity
            || procedure.radius != semantic.radius
            || procedure.average_density != semantic.average_density
            || procedure.total_mass() != Some(semantic.total_mass)
            || position.0 != semantic.position
            || velocity.0 != semantic.velocity
            || extent.0 != semantic.radius
            || density.0 != semantic.average_density
        {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
    }
    Ok(())
}

fn publish_mass_changes(
    world: &mut WorldMut<'_>,
    prepared: &PreparedPocTransition,
    entities: &PublicationEntities,
) {
    for change in &prepared.mass_changes {
        match change {
            MassParticipantChange::Upsert { semantic_state, .. } => {
                let id = *semantic_state.subject();
                if let Some(entity) = entities.semantic_by_id.get(&id) {
                    *world
                        .entity_mut(*entity)
                        .get_mut::<AcceptedSemanticState<SphericalMass, PhenomenonId>, TableStorage>()
                        .expect("preflight checked mass Semantic State")
                        .state_mut() = semantic_state.clone();
                } else {
                    world.spawn((
                        crate::usf_content::universes::poc::PocScaleMembership(entities.scale),
                        AcceptedSemanticState::new(semantic_state.clone()),
                    ));
                }

                let state = semantic_state.state();
                if let Some(&entity) = entities.phenomenon_by_id.get(&id) {
                    let mut entity = world
                        .get_entity_mut(entity)
                        .expect("preflight checked the Phenomenon entity");
                    entity
                        .get_mut::<Position, TableStorage>()
                        .expect("preflight")
                        .0 = state.position;
                    entity
                        .get_mut::<Velocity, TableStorage>()
                        .expect("preflight")
                        .0 = state.velocity;
                    entity
                        .get_mut::<SphericalExtent, TableStorage>()
                        .expect("preflight")
                        .0 = state.radius;
                    entity
                        .get_mut::<AverageDensity, TableStorage>()
                        .expect("preflight")
                        .0 = state.average_density;
                } else {
                    let (phenomenon, name, position, velocity, extent, density) =
                        PointMass::manifestation(
                            id,
                            format!("Spherical mass {}", id.get()),
                            *state,
                        );
                    world.spawn((
                        crate::usf_content::universes::poc::PocScaleMembership(entities.scale),
                        phenomenon,
                        name,
                        position,
                        velocity,
                        extent,
                        density,
                    ));
                }
            }
            MassParticipantChange::Remove { phenomenon_id } => {
                world.despawn(entities.semantic_by_id[phenomenon_id]);
                world.despawn(entities.phenomenon_by_id[phenomenon_id]);
            }
        }
    }
}

fn publish_dependent_state(
    world: &mut WorldMut<'_>,
    prepared: PreparedPocTransition,
    fields: PreparedFieldInstances,
    entities: PublicationEntities,
) {
    let (mass_field, gravity_field) = fields.into_fields();
    *world
        .entity_mut(entities.mass_field)
        .get_mut::<FieldRepresentation<MassField>, TableStorage>()
        .expect("preflight checked the Mass Field") = FieldRepresentation::new(mass_field);
    *world
        .entity_mut(entities.gravity_field)
        .get_mut::<FieldRepresentation<GravitationalField>, TableStorage>()
        .expect("preflight checked the Gravity Field") = FieldRepresentation::new(gravity_field);
    *world
        .entity_mut(entities.orbital)
        .get_mut::<
            AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
            TableStorage,
        >()
        .expect("preflight checked orbital Semantic State")
        .state_mut() = prepared.semantic_state.clone();
    world
        .get_resource_mut::<PocTransitionResource>()
        .expect("preflight checked transition state")
        .0
        .get_mut(&entities.scale)
        .expect("preflight checked scale transition state")
        .accept(&prepared);
}

pub(crate) fn publish_transition(
    app: &mut App,
    scale: PocScale,
    prepared: PreparedPocTransition,
) -> Result<(), OrbitalTransitionError> {
    let (fields, dependent_gravity_fields) = {
        let world = app.world();
        let composition = world
            .get_resource::<PocScaleComposition>()
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let canonical_epoch = world
            .get_resource::<PocSimulationClock>()
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?
            .0;
        let candidate_bodies = composition
            .gravity_scales
            .iter()
            .map(|&candidate_scale| {
                let bodies = if candidate_scale == scale {
                    prepared.masses.clone()
                } else {
                    point_masses_from_semantics(app.world(), candidate_scale)
                };
                (candidate_scale, bodies)
            })
            .collect::<BTreeMap<_, _>>();
        crate::runtime::gravity_relations::validate_gravity_scale_relations(
            &candidate_bodies,
            &composition.gravity_relations,
            &composition.spacetime,
            canonical_epoch,
        )?;
        let transition = world
            .get_resource::<PocTransitionResource>()
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?
            .0
            .get(&scale)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let current_procedures = current_mass_procedures(&world, scale)?;
        let next_procedures = prepared.procedures_after(&current_procedures)?;
        let scale_mapping = composition
            .spacetime
            .get(&scale)
            .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?;
        let parent_relation = composition
            .gravity_relations
            .iter()
            .find(|relation| relation.detail_scale == scale);
        let parent_procedures = parent_relation
            .map(|relation| current_mass_procedures(&world, relation.aggregate_scale))
            .transpose()?;
        let parent_scale = parent_relation
            .zip(parent_procedures.as_deref())
            .map(|(relation, parent_procedures)| {
                let parent_mapping = composition
                    .spacetime
                    .get(&relation.aggregate_scale)
                    .copied()
                    .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
                Ok::<_, OrbitalTransitionError>(RelatedScaleGravityInput {
                    relation,
                    parent_procedures,
                    parent_mapping,
                    detail_mapping: *scale_mapping,
                    canonical_epoch,
                })
            })
            .transpose()?;
        let fields = prepare_scale_field_instances(
            transition.kernels(),
            &next_procedures,
            parent_scale,
            transition.mass_baseline_density(),
            transition.gravity_baseline_acceleration(),
            transition.settings(),
            prepared.coordinator.active_model(),
        )
        .map_err(OrbitalTransitionError::Gravity)?;

        // A parent edit also changes its children's imported gravity procedures.
        // Prepare dependent Fields and resolve every destination before publishing
        // any accepted state, so a failed dependent build cannot leave a mixed
        // cross-scale snapshot.
        let mut dependent = Vec::new();
        for relation in composition
            .gravity_relations
            .iter()
            .filter(|relation| relation.aggregate_scale == scale)
        {
            let detail_mapping = composition
                .spacetime
                .get(&relation.detail_scale)
                .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
            let detail_transition = world
                .get_resource::<PocTransitionResource>()
                .and_then(|resource| resource.0.get(&relation.detail_scale))
                .ok_or(OrbitalTransitionError::ScaleRelationMismatch)?;
            let detail_procedures = current_mass_procedures(&world, relation.detail_scale)?;
            let related_scale = RelatedScaleGravityInput {
                relation,
                parent_procedures: &next_procedures,
                parent_mapping: *scale_mapping,
                detail_mapping: *detail_mapping,
                canonical_epoch,
            };
            let (_, gravity_field) = prepare_scale_field_instances(
                detail_transition.kernels(),
                &detail_procedures,
                Some(related_scale),
                detail_transition.mass_baseline_density(),
                detail_transition.gravity_baseline_acceleration(),
                detail_transition.settings(),
                detail_transition.coordinator().active_model(),
            )
            .map_err(OrbitalTransitionError::Gravity)?
            .into_fields();
            let field_id = FieldId::new(GravitationalField::DEFINITION_ID);
            let entity =
                field_entity::<GravitationalField>(&world, &field_id, relation.detail_scale)?;
            dependent.push((entity, gravity_field));
        }
        (fields, dependent)
    };
    let mut world = app.world_mut();
    publish_prepared_transition(&mut world, scale, prepared, fields)?;
    for (entity, gravity_field) in dependent_gravity_fields {
        *world
            .entity_mut(entity)
            .get_mut::<FieldRepresentation<GravitationalField>, TableStorage>()
            .expect("dependent Gravity Field destinations were preflighted") =
            FieldRepresentation::new(gravity_field);
    }
    Ok(())
}
