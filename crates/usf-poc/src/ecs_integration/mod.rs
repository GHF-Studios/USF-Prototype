//! The POC's concrete USF ECS installation, observation, and transition boundary.

use std::collections::{BTreeMap, BTreeSet};
use usf_app::{App, Update, exclusive_system};
use usf_core::{
    field::{FieldId, FieldInstance, FieldRead},
    phenomenon::PhenomenonId,
    semantic_state::SemanticStateId,
};
use usf_ecs::{
    Entity, EntityRef, TableStorage, WorldMut, WorldRef,
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
};

use crate::{
    orbit::model_selection::ActiveModel,
    runtime::transition::{
        MassParticipantChange, PocTransitionState, PreparedFieldInstances, PreparedPocTransition,
        prepare_field_instances,
    },
    transition_error::OrbitalTransitionError,
    usf_content::{
        fields::{
            gravity::GravitationalField,
            mass::{MassContribution, MassContributionField, MassField},
        },
        phenomena::point_mass::{
            AverageDensity, PhenomenonName, PointMass, PointMassBody, Position, SphericalExtent,
            Velocity,
        },
        semantic_states::{
            orbit::{
                ORBITAL_CLASSIFICATION_INSTANCE_ID, OrbitalClassification,
                OrbitalClassificationSubject,
            },
            spherical_mass::SphericalMass,
        },
        universes::poc::PocUniverseDefinition,
    },
};

/// Stateful POC mechanisms and update bookkeeping stored in the USF ECS.
pub(crate) struct PocTransitionResource(pub(crate) PocTransitionState);

pub(crate) fn install(
    world: &mut WorldMut<'_>,
    definition: &PocUniverseDefinition,
    seed: u64,
) -> Result<(), crate::usf_content::universes::poc::PocUniverseError> {
    let procedures = definition.initial_mass_procedures();
    let mut transition = PocTransitionState::new(definition);
    let mass_states = transition
        .classify_initial_procedures(&procedures)
        .expect("validated bootstrap procedure must classify in the initial transition");

    let (mass_field, gravity_field) = prepare_field_instances(
        &procedures,
        definition.content().fields.mass_baseline_density,
        definition.content().fields.gravity_baseline_acceleration,
        definition.settings(),
        ActiveModel::SoftenedNBody,
    )
    .map_err(|error| {
        crate::usf_content::universes::poc::PocUniverseError::InvalidFieldConfiguration(error)
    })?
    .into_fields();

    world.insert_resource(seed);
    world.insert_resource(PocTransitionResource(transition));

    for accepted in &mass_states {
        world.spawn(AcceptedSemanticState::new(accepted.clone()));
        world.spawn(PointMass::manifestation(
            *accepted.subject(),
            definition
                .initial_phenomenon_name(*accepted.subject())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Spherical mass {}", accepted.subject().get())),
            *accepted.state(),
        ));
    }
    world.spawn(FieldRepresentation::new(mass_field));
    world.spawn(FieldRepresentation::new(gravity_field));
    world.spawn(AcceptedSemanticState::new(
        definition.initial_semantic_state(),
    ));
    Ok(())
}

pub(crate) fn register(app: &mut App) {
    app.add_systems(Update, exclusive_system(advance_poc));
}

fn advance_poc(world: &mut WorldMut<'_>) {
    prepare_and_publish_tick(world)
        .expect("the POC cannot advance without a coherent accepted transition");
}

fn prepare_and_publish_tick(world: &mut WorldMut<'_>) -> Result<(), OrbitalTransitionError> {
    let masses = point_masses_from_semantics(world.as_ref());
    let semantic = orbital_semantic_state(world.as_ref())
        .ok_or(OrbitalTransitionError::SemanticStateNotInstalled)?;
    let transition = world
        .get_resource::<PocTransitionResource>()
        .ok_or(OrbitalTransitionError::CandidatePhenomenonSetChanged)?
        .0
        .clone();
    let current_procedures = current_mass_procedures(&world.as_ref())?;
    let prepared = transition.prepare_step(&masses, &semantic)?;
    let next_procedures = prepared.procedures_after(&current_procedures)?;
    let fields = prepare_field_instances(
        &next_procedures,
        transition.mass_baseline_density(),
        transition.gravity_baseline_acceleration(),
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

fn mass_semantic_entities(world: &WorldRef<'_>) -> Vec<(PhenomenonId, Entity)> {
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

fn point_mass_entities(world: &WorldRef<'_>) -> Vec<(PhenomenonId, Entity)> {
    world
        .entities()
        .filter_map(|entity| {
            let entity_ref = world.entity(entity);
            let phenomenon = entity_ref.get::<Phenomenon<PointMass>, TableStorage>()?;
            Some((phenomenon.id(), entity))
        })
        .collect()
}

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

fn orbital_semantic_entity(world: &WorldRef<'_>) -> Option<Entity> {
    one_entity(world, |entity| {
        entity
            .get::<
                AcceptedSemanticState<OrbitalClassification, OrbitalClassificationSubject>,
                TableStorage,
            >()
            .is_some_and(|accepted| {
                accepted.state().id()
                    == &SemanticStateId::new(ORBITAL_CLASSIFICATION_INSTANCE_ID)
            })
    })
}

pub(crate) fn orbital_semantic_state(
    world: WorldRef<'_>,
) -> Option<crate::usf_content::semantic_states::orbit::OrbitalSemanticStateInstance> {
    let entity = orbital_semantic_entity(&world)?;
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
    one_entity(world, |entity| {
        entity
            .get::<FieldRepresentation<R>, TableStorage>()
            .is_some_and(|field| field.id() == &id)
    })
    .ok_or(OrbitalTransitionError::FieldRepresentationChanged)
}

pub(crate) fn field_instance<R>(world: &WorldRef<'_>, id: &str) -> Option<FieldInstance<R>>
where
    R: FieldRead + Clone + Send + Sync + 'static,
{
    let id = FieldId::new(id);
    let entity = field_entity::<R>(world, id.as_str()).ok()?;
    world
        .entity(entity)
        .get::<FieldRepresentation<R>, TableStorage>()
        .map(|field| FieldInstance::new(id, field.representation().clone()))
}

fn current_mass_procedures(
    world: &WorldRef<'_>,
) -> Result<Vec<MassContribution>, OrbitalTransitionError> {
    let field = field_instance::<MassField>(world, MassField::DEFINITION_ID)
        .ok_or(OrbitalTransitionError::FieldRepresentationChanged)?;
    Ok(field.representation().contributions().to_vec())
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

pub(crate) fn transition_state(app: &App) -> PocTransitionState {
    app.world()
        .get_resource::<PocTransitionResource>()
        .expect("the POC App installs transition state")
        .0
        .clone()
}
