//! Runtime API command adaptation into POC-specific validation and state changes.

use std::collections::BTreeMap;

use usf_runtime_api::{
    InspectableValue, PhenomenonPropertyValue, RuntimeCommand, RuntimeCommandOutcome, RuntimeError,
};

use super::GravityState;
use crate::{
    gravity_definition_runtime::GravityTransitionState,
    gravity_poc_phenomenon_integration::point_mass_phenomenon,
    orbital_inspection::{
        ARGUMENT_PERIAPSIS_PROPERTY_ID, ECCENTRICITY_PROPERTY_ID, INCLINATION_PROPERTY_ID,
        LONGITUDE_ASCENDING_NODE_PROPERTY_ID, MEAN_ANOMALY_PROPERTY_ID,
        SEMI_MAJOR_AXIS_PROPERTY_ID,
    },
    POINT_MASS_SCALE,
};
use usf::field::FieldId;
use usf_poc::{
    gravity::{PointMass, Vec3},
    gravity_field_integration::mass_field_sources,
    orbit::OrbitalElements,
    phenomena::{
        PointMassState, POINT_MASS_MASS_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID,
        POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
    },
};

pub(super) fn apply(
    state: &mut GravityState,
    command: RuntimeCommand,
) -> Result<RuntimeCommandOutcome, RuntimeError> {
    match command {
        RuntimeCommand::SetPhenomenonProperty {
            phenomenon_id,
            property_id,
            value,
        } => {
            state.require_point_mass(phenomenon_id)?;
            let mut candidate = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
            let body = candidate
                .iter_mut()
                .find(|body| body.phenomenon == phenomenon_id)
                .expect("the PointMass was checked above");
            set_point_mass_property(body, &property_id, value)?;
            let field_relations = state.field_relations();
            state.validate_and_replace(candidate, field_relations)?;
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::CreatePhenomenon {
            type_id,
            properties,
        } => {
            if type_id != POINT_MASS_TYPE_ID {
                return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`")));
            }
            let id = usf::phenomenon::PhenomenonId::new(state.next_phenomenon_id);
            let next_id = state
                .next_phenomenon_id
                .checked_add(1)
                .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
            let body = parse_point_mass_properties(id, properties)?;
            let mut candidate = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
            candidate.push(body);
            let mut field_relations = state.field_relations();
            field_relations.set(
                FieldId::new(usf_poc::fields::mass::MassField::DEFINITION_ID),
                id,
                true,
            );
            state.validate_and_replace(candidate, field_relations)?;
            state.next_phenomenon_id = next_id;
            Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
        }
        RuntimeCommand::RemovePhenomenon { phenomenon_id } => {
            state.require_point_mass(phenomenon_id)?;
            if usf_poc::phenomena::is_permanent(phenomenon_id) {
                return Err(RuntimeError(
                    "Mass A and Mass B are permanent Phenomena".into(),
                ));
            }
            let candidate = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0")
                .into_iter()
                .filter(|body| body.phenomenon != phenomenon_id)
                .collect();
            let mut field_relations = state.field_relations();
            field_relations.remove_phenomenon(phenomenon_id);
            state.validate_and_replace(candidate, field_relations)?;
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::SetSemanticStateValue {
            semantic_state_id,
            subject_ids,
            value,
        } => {
            let (coordinator, field_relations) = state
                .universe
                .with_resource::<GravityTransitionState, _>(|runtime| {
                    (runtime.coordinator.clone(), runtime.field_relations.clone())
                });
            let semantic_state = state
                .semantic_state()
                .expect("the Gravity POC installs its orbital Semantic State");
            let previous_semantic_state = semantic_state.clone();
            let previous_coordinator = coordinator.clone();
            if semantic_state_id != *semantic_state.id() {
                return Err(RuntimeError(format!(
                    "semantic state instance `{}` is not editable",
                    semantic_state_id.as_str()
                )));
            }
            let elements = parse_orbital_elements(value)?;
            let masses = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
            let expected_subjects = semantic_state
                .subject()
                .pair()
                .map(|pair| vec![pair.first, pair.second])
                .unwrap_or_default();
            if subject_ids != expected_subjects || subject_ids.is_empty() {
                return Err(RuntimeError(
                    "orbital semantic state edit subjects do not match the active pair".into(),
                ));
            }
            let sources = mass_field_sources(&masses, &field_relations);
            let prepared = coordinator
                .prepare_element_edit(
                    &semantic_state,
                    &masses,
                    &usf::field::FieldId::new(usf_poc::fields::mass::MassField::DEFINITION_ID),
                    &sources,
                    state.settings,
                    elements,
                )
                .map_err(|error| RuntimeError(error.to_string()))?;
            if !state
                .universe
                .replace_semantic_state(POINT_MASS_SCALE, prepared.semantic_state)
            {
                return Err(RuntimeError(
                    "orbital Semantic State is not installed".into(),
                ));
            }
            state.universe.replace_phenomena::<PointMassState>(
                POINT_MASS_SCALE,
                prepared
                    .masses
                    .into_iter()
                    .map(point_mass_phenomenon)
                    .collect(),
            );
            state
                .universe
                .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                    runtime.coordinator = prepared.coordinator;
                });
            if let Err(error) = state.synchronize_field_instances() {
                state.universe.replace_phenomena::<PointMassState>(
                    POINT_MASS_SCALE,
                    masses.into_iter().map(point_mass_phenomenon).collect(),
                );
                assert!(state
                    .universe
                    .replace_semantic_state(POINT_MASS_SCALE, previous_semantic_state));
                state
                    .universe
                    .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                        runtime.coordinator = previous_coordinator;
                    });
                return Err(error);
            }
            state.record_current_state();
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::SetFieldValue { field_id, .. } => Err(RuntimeError(format!(
            "field `{field_id}` is not editable in this POC"
        ))),
        RuntimeCommand::SetFieldContributor {
            field_id,
            phenomenon_id,
            contributes,
        } => {
            state.require_point_mass(phenomenon_id)?;
            if field_id != usf_poc::fields::mass::MassField::DEFINITION_ID {
                return Err(RuntimeError(format!(
                    "Field `{field_id}` does not accept PointMass contributors in this POC"
                )));
            }
            let (previous_relations, previous_coordinator) = state
                .universe
                .with_resource::<GravityTransitionState, _>(|runtime| {
                    (runtime.field_relations.clone(), runtime.coordinator.clone())
                });
            let mut next_relations = previous_relations.clone();
            let changed = next_relations.set(FieldId::new(field_id), phenomenon_id, contributes);
            if changed {
                let mut next_coordinator = previous_coordinator.clone();
                let mut next_semantic_state = state
                    .semantic_state()
                    .expect("the Gravity POC installs its orbital Semantic State");
                let previous_semantic_state = next_semantic_state.clone();
                next_coordinator.reset_for_discontinuity(
                    &mut next_semantic_state,
                    "Mass Field contributors changed",
                );
                if !state
                    .universe
                    .replace_semantic_state(POINT_MASS_SCALE, next_semantic_state)
                {
                    return Err(RuntimeError(
                        "orbital Semantic State is not installed".into(),
                    ));
                }
                state
                    .universe
                    .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                        runtime.field_relations = next_relations;
                        runtime.coordinator = next_coordinator;
                    });
                if let Err(error) = state.synchronize_field_instances() {
                    state
                        .universe
                        .replace_semantic_state(POINT_MASS_SCALE, previous_semantic_state);
                    state
                        .universe
                        .with_resource_mut::<GravityTransitionState, _>(|runtime| {
                            runtime.field_relations = previous_relations;
                            runtime.coordinator = previous_coordinator;
                        });
                    return Err(error);
                }
                state.record_current_state();
            }
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::DuplicateSequenceItem { .. } => Err(RuntimeError(
            "PointMass duplication requires CreatePhenomenon with copied properties".into(),
        )),
    }
}

pub(super) fn parse_point_mass_properties(
    phenomenon: usf::phenomenon::PhenomenonId,
    properties: Vec<PhenomenonPropertyValue>,
) -> Result<PointMass, RuntimeError> {
    let mut mass = None;
    let mut position = None;
    let mut velocity = None;
    for property in properties {
        let property_id = property.id;
        match (property_id.as_str(), property.value) {
            (POINT_MASS_MASS_PROPERTY_ID, InspectableValue::Scalar(value)) => {
                if mass.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `mass`".into()));
                }
            }
            (POINT_MASS_POSITION_PROPERTY_ID, InspectableValue::Vector(value)) => {
                if position.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `position`".into()));
                }
            }
            (POINT_MASS_VELOCITY_PROPERTY_ID, InspectableValue::Vector(value)) => {
                if velocity.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `velocity`".into()));
                }
            }
            ("phenomenon", _) => {
                return Err(RuntimeError(
                    "Phenomenon identity is allocated by the POC".into(),
                ));
            }
            (
                POINT_MASS_MASS_PROPERTY_ID
                | POINT_MASS_POSITION_PROPERTY_ID
                | POINT_MASS_VELOCITY_PROPERTY_ID,
                _,
            ) => {
                return Err(RuntimeError(format!(
                    "invalid PointMass field `{property_id}`"
                )));
            }
            _ => {
                return Err(RuntimeError(format!(
                    "unknown PointMass field `{}`",
                    property_id
                )));
            }
        }
    }
    let mass =
        parse_mass(mass.ok_or_else(|| RuntimeError("missing PointMass field `mass`".into()))?)?;
    Ok(PointMass {
        phenomenon,
        mass,
        position: parse_vector(
            "position",
            position.ok_or_else(|| RuntimeError("missing PointMass field `position`".into()))?,
        )?,
        velocity: parse_vector(
            "velocity",
            velocity.ok_or_else(|| RuntimeError("missing PointMass field `velocity`".into()))?,
        )?,
    })
}

fn set_point_mass_property(
    body: &mut PointMass,
    property_id: &str,
    value: InspectableValue,
) -> Result<(), RuntimeError> {
    match (property_id, value) {
        (POINT_MASS_MASS_PROPERTY_ID, InspectableValue::Scalar(mass)) => {
            body.mass = parse_mass(mass)?;
        }
        (POINT_MASS_POSITION_PROPERTY_ID, InspectableValue::Vector(position)) => {
            body.position = parse_vector("position", position)?;
        }
        (POINT_MASS_VELOCITY_PROPERTY_ID, InspectableValue::Vector(velocity)) => {
            body.velocity = parse_vector("velocity", velocity)?;
        }
        (POINT_MASS_MASS_PROPERTY_ID, _)
        | (POINT_MASS_POSITION_PROPERTY_ID, _)
        | (POINT_MASS_VELOCITY_PROPERTY_ID, _) => {
            return Err(RuntimeError(format!(
                "invalid PointMass field `{property_id}`"
            )));
        }
        _ => {
            return Err(RuntimeError(format!(
                "unknown PointMass property `{property_id}`"
            )));
        }
    }
    Ok(())
}

fn parse_vector(name: &str, values: Vec<f64>) -> Result<Vec3, RuntimeError> {
    let axes: [f64; 3] = values.try_into().map_err(|_| {
        RuntimeError(format!(
            "PointMass `{name}` must have exactly three coordinates"
        ))
    })?;
    if !axes.iter().all(|axis| axis.is_finite()) {
        return Err(RuntimeError(format!(
            "PointMass `{name}` coordinates must be finite"
        )));
    }
    Ok(Vec3(axes))
}

fn parse_mass(mass: f64) -> Result<f64, RuntimeError> {
    if mass.is_finite() && mass >= 0.0 {
        Ok(mass)
    } else {
        Err(RuntimeError(
            "PointMass mass must be finite and nonnegative".into(),
        ))
    }
}

pub(super) fn parse_orbital_elements(
    value: InspectableValue,
) -> Result<OrbitalElements, RuntimeError> {
    let InspectableValue::Record { type_name, fields } = value else {
        return Err(RuntimeError(
            "Orbital semantic state edits require an OrbitalElements record".into(),
        ));
    };
    if type_name != "OrbitalElements" {
        return Err(RuntimeError(format!(
            "expected OrbitalElements, found `{type_name}`"
        )));
    }
    let mut values = BTreeMap::new();
    for (name, value) in fields {
        let InspectableValue::Scalar(value) = value else {
            return Err(RuntimeError(format!(
                "orbital element `{name}` must be scalar"
            )));
        };
        if values.insert(name, value).is_some() {
            return Err(RuntimeError("duplicate orbital element field".into()));
        }
    }
    let mut take = |name: &str| {
        values
            .remove(name)
            .ok_or_else(|| RuntimeError(format!("missing orbital element `{name}`")))
    };
    let elements = OrbitalElements {
        semi_major_axis: take(SEMI_MAJOR_AXIS_PROPERTY_ID)?,
        eccentricity: take(ECCENTRICITY_PROPERTY_ID)?,
        inclination: take(INCLINATION_PROPERTY_ID)?,
        longitude_ascending_node: take(LONGITUDE_ASCENDING_NODE_PROPERTY_ID)?,
        argument_periapsis: take(ARGUMENT_PERIAPSIS_PROPERTY_ID)?,
        mean_anomaly: take(MEAN_ANOMALY_PROPERTY_ID)?,
    };
    if !values.is_empty() {
        return Err(RuntimeError("unknown orbital element field".into()));
    }
    elements.is_valid().then_some(elements).ok_or_else(|| {
        RuntimeError("orbital elements must be finite and define an elliptic orbit".into())
    })
}
