//! POC ECS integration facade and accepted-publication boundary.

mod install;
mod observe;
mod schedule;

use std::collections::{BTreeMap, BTreeSet};
use usf_app::App;
use usf_core::{phenomenon::PhenomenonId, semantic_state::SemanticStateId};
use usf_ecs::{
    semantic::{AcceptedSemanticState, FieldRepresentation},
    TableStorage, WorldMut,
};

use crate::{
    runtime::transition::{
        prepare_field_instances, MassParticipantChange, PocTransitionState, PreparedFieldInstances,
        PreparedPocTransition,
    },
    transition_error::OrbitalTransitionError,
    usf_content::{
        fields::{gravity::GravitationalField, mass::MassField},
        phenomena::point_mass::{AverageDensity, PointMass, Position, SphericalExtent, Velocity},
        semantic_states::{
            orbit::{
                OrbitalClassification, OrbitalClassificationSubject,
                ORBITAL_CLASSIFICATION_INSTANCE_ID,
            },
            spherical_mass::SphericalMass,
        },
    },
};

pub(crate) use install::install;
pub(crate) use observe::{
    current_mass_procedures, field_instance, orbital_semantic_state, point_mass_names,
    point_masses_from_semantics, transition_state,
};
use observe::{field_entity, mass_semantic_entities, orbital_semantic_entity, point_mass_entities};
pub(crate) use schedule::register;

/// Stateful POC mechanisms and update bookkeeping stored in the USF ECS.
pub(crate) struct PocTransitionResource(pub(crate) PocTransitionState);

fn publish_prepared_transition(
    world: &mut WorldMut<'_>,
    prepared: PreparedPocTransition,
    fields: PreparedFieldInstances,
) -> Result<(), OrbitalTransitionError> {
    let orbital_id = SemanticStateId::new(ORBITAL_CLASSIFICATION_INSTANCE_ID);
    if prepared.semantic_state.id() != &orbital_id
        || !prepared
            .coordinator
            .is_coherent_with(&prepared.semantic_state)
    {
        return Err(OrbitalTransitionError::IncoherentSemanticState);
    }

    let view = world.as_ref();
    let orbital_entity =
        orbital_semantic_entity(&view).ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
    let mass_field_entity = field_entity::<MassField>(&view, MassField::DEFINITION_ID)?;
    let gravity_field_entity =
        field_entity::<GravitationalField>(&view, GravitationalField::DEFINITION_ID)?;
    let semantic_rows = mass_semantic_entities(&view);
    let phenomenon_rows = point_mass_entities(&view);
    let semantic_entities = semantic_rows.iter().copied().collect::<BTreeMap<_, _>>();
    let phenomenon_entities = phenomenon_rows.iter().copied().collect::<BTreeMap<_, _>>();
    let current_procedures = current_mass_procedures(&view)?;
    let semantic_ids = semantic_entities.keys().copied().collect::<BTreeSet<_>>();
    let procedures_by_id = current_procedures
        .iter()
        .map(|procedure| (procedure.identity, procedure))
        .collect::<BTreeMap<_, _>>();
    let procedure_ids = procedures_by_id.keys().copied().collect::<BTreeSet<_>>();
    let mut change_ids = BTreeSet::new();
    for change in &prepared.mass_changes {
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
            && (!semantic_entities.contains_key(&id) || !phenomenon_entities.contains_key(&id))
        {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
    }
    if semantic_entities.len() != semantic_rows.len()
        || phenomenon_entities.len() != phenomenon_rows.len()
        || semantic_entities.keys().ne(phenomenon_entities.keys())
        || semantic_ids != procedure_ids
        || procedures_by_id.len() != current_procedures.len()
    {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    for (id, entity) in &phenomenon_entities {
        let entity = view.entity(*entity);
        let Some(semantic_entity) = semantic_entities.get(id) else {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        };
        let semantic_entity_ref = view.entity(*semantic_entity);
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
    if view.get_resource::<PocTransitionResource>().is_none() {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    drop(view);

    // Check every destination before the first accepted write. The exclusive
    // World borrow prevents another system from invalidating the preflight.
    for change in &prepared.mass_changes {
        match change {
            MassParticipantChange::Upsert { semantic_state, .. } => {
                let id = *semantic_state.subject();
                if let Some(entity) = semantic_entities.get(&id) {
                    *world
                        .entity_mut(*entity)
                        .get_mut::<AcceptedSemanticState<SphericalMass, PhenomenonId>, TableStorage>()
                        .expect("preflight checked mass Semantic State")
                        .state_mut() = semantic_state.clone();
                } else {
                    world.spawn(AcceptedSemanticState::new(semantic_state.clone()));
                }

                let state = semantic_state.state();
                if let Some(&entity) = phenomenon_entities.get(&id) {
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
                    world.spawn(PointMass::manifestation(
                        id,
                        format!("Spherical mass {}", id.get()),
                        *state,
                    ));
                }
            }
            MassParticipantChange::Remove { phenomenon_id } => {
                world.despawn(semantic_entities[phenomenon_id]);
                world.despawn(phenomenon_entities[phenomenon_id]);
            }
        }
    }

    let (mass_field, gravity_field) = fields.into_fields();
    *world
        .entity_mut(mass_field_entity)
        .get_mut::<FieldRepresentation<MassField>, TableStorage>()
        .expect("preflight checked the Mass Field") = FieldRepresentation::new(mass_field);
    *world
        .entity_mut(gravity_field_entity)
        .get_mut::<FieldRepresentation<GravitationalField>, TableStorage>()
        .expect("preflight checked the Gravity Field") = FieldRepresentation::new(gravity_field);
    *world
        .entity_mut(orbital_entity)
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
        .accept(&prepared);
    Ok(())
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
        let current_procedures = current_mass_procedures(&world)?;
        let next_procedures = prepared.procedures_after(&current_procedures)?;
        prepare_field_instances(
            &next_procedures,
            transition.0.mass_baseline_density(),
            transition.0.gravity_baseline_acceleration(),
            transition.0.settings(),
            prepared.coordinator.active_model(),
        )
        .map_err(OrbitalTransitionError::Gravity)?
    };
    publish_prepared_transition(&mut app.world_mut(), prepared, fields)
}
