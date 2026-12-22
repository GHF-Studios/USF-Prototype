//! Runtime API command adaptation into POC-specific validation and state changes.

use std::collections::BTreeMap;

use usf_runtime_workbench_api::{
    InspectableValue, PhenomenonPropertyValue, RuntimeCommand, RuntimeCommandOutcome, RuntimeError,
};

use super::GravityState;
use crate::{POINT_MASS_SCALE, gravity_definition_runtime::GravityTransitionState};
use usf_core::field::FieldId;
use usf_poc::{
    gravity::AnchoredMass,
    gravity::{PointMass, Vec3},
    gravity_field_integration::mass_field_sources,
    orbit::OrbitalElements,
    phenomena::{
        ANCHORED_MASS_TYPE_ID, AnchoredMassState, POINT_MASS_MASS_PROPERTY_ID,
        POINT_MASS_POSITION_PROPERTY_ID, POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
        PointMassState,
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
            let mut candidate = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
            if let Some(body) = candidate.iter_mut().find(|body| body.id() == phenomenon_id) {
                set_point_mass_property(body, &property_id, value)?;
                let field_relations = state.field_relations();
                let anchored = state
                    .anchored_masses(POINT_MASS_SCALE)
                    .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0");
                state.validate_and_replace(candidate, anchored, field_relations, None)?;
            } else {
                let mut anchored = state
                    .anchored_masses(POINT_MASS_SCALE)
                    .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0");
                let mass = anchored
                    .iter_mut()
                    .find(|mass| mass.id() == phenomenon_id)
                    .ok_or_else(|| {
                        RuntimeError(format!("unknown Phenomenon {}", phenomenon_id.get()))
                    })?;
                set_anchored_mass_property(mass, &property_id, value)?;
                let field_relations = state.field_relations();
                state.validate_and_replace(candidate, anchored, field_relations, None)?;
            }
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::ReplacePhenomenonRepresentation {
            phenomenon_id,
            type_id,
        } => {
            let mut moving = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
            let mut anchored = state
                .anchored_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0");
            if type_id == ANCHORED_MASS_TYPE_ID {
                let index = moving
                    .iter()
                    .position(|mass| mass.id() == phenomenon_id)
                    .ok_or_else(|| RuntimeError(format!("PointMass Phenomenon {} is not available for this representation change", phenomenon_id.get())))?;
                let moving_mass = moving.remove(index);
                let state = *moving_mass.state();
                anchored.push(moving_mass.replace_state(AnchoredMassState {
                    mass: state.mass,
                    position: state.position,
                }));
            } else if type_id == POINT_MASS_TYPE_ID {
                let index = anchored
                    .iter()
                    .position(|mass| mass.id() == phenomenon_id)
                    .ok_or_else(|| RuntimeError(format!("AnchoredMass Phenomenon {} is not available for this representation change", phenomenon_id.get())))?;
                let anchored_mass = anchored.remove(index);
                let state = *anchored_mass.state();
                moving.push(anchored_mass.replace_state(PointMassState {
                    mass: state.mass,
                    position: state.position,
                    velocity: Vec3([0.0; 3]),
                }));
            } else {
                return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`")));
            }
            let field_relations = state.field_relations();
            state.validate_and_replace(
                moving,
                anchored,
                field_relations,
                Some("Phenomenon representation changed"),
            )?;
            Ok(RuntimeCommandOutcome::PhenomenonRepresentationChanged(
                phenomenon_id,
            ))
        }
        RuntimeCommand::CreatePhenomenon {
            type_id,
            properties,
        } => {
            let id = usf_core::phenomenon::PhenomenonId::new(state.next_phenomenon_id);
            let next_id = state
                .next_phenomenon_id
                .checked_add(1)
                .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
            let mut candidate = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
            let mut anchored = state
                .anchored_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0");
            match type_id.as_str() {
                POINT_MASS_TYPE_ID => candidate.push(parse_point_mass_properties(id, properties)?),
                ANCHORED_MASS_TYPE_ID => {
                    anchored.push(parse_anchored_mass_properties(id, properties)?)
                }
                _ => return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`"))),
            }
            let mut field_relations = state.field_relations();
            field_relations.set(
                FieldId::new(usf_poc::fields::mass::MassField::DEFINITION_ID),
                id,
                true,
            );
            state.validate_and_replace(candidate, anchored, field_relations, None)?;
            state.next_phenomenon_id = next_id;
            Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
        }
        RuntimeCommand::RemovePhenomenon { phenomenon_id } => {
            if usf_poc::phenomena::is_permanent(phenomenon_id) {
                return Err(RuntimeError(
                    "Mass A and Mass B are permanent Phenomena".into(),
                ));
            }
            state.require_mass_phenomenon(phenomenon_id)?;
            let candidate = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMass Phenomena at Scale 0")
                .into_iter()
                .filter(|body| body.id() != phenomenon_id)
                .collect();
            let anchored = state
                .anchored_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0")
                .into_iter()
                .filter(|mass| mass.id() != phenomenon_id)
                .collect();
            let mut field_relations = state.field_relations();
            field_relations.remove_phenomenon(phenomenon_id);
            state.validate_and_replace(candidate, anchored, field_relations, None)?;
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
                    &usf_core::field::FieldId::new(usf_poc::fields::mass::MassField::DEFINITION_ID),
                    &sources,
                    state.settings,
                    elements,
                )
                .map_err(|error| RuntimeError(error.to_string()))?;
            state.publish_transition(
                prepared.masses,
                state
                    .anchored_masses(POINT_MASS_SCALE)
                    .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0"),
                prepared.semantic_state,
                prepared.coordinator,
                field_relations,
            )?;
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
            state.require_mass_phenomenon(phenomenon_id)?;
            if field_id != usf_poc::fields::mass::MassField::DEFINITION_ID {
                return Err(RuntimeError(format!(
                    "Field `{field_id}` does not accept mass contributors in this POC"
                )));
            }
            let (previous_relations, mut next_coordinator) = state
                .universe
                .with_resource::<GravityTransitionState, _>(|runtime| {
                    (runtime.field_relations.clone(), runtime.coordinator.clone())
                });
            let mut next_relations = previous_relations.clone();
            let changed = next_relations.set(FieldId::new(field_id), phenomenon_id, contributes);
            if changed {
                let mut next_semantic_state = state
                    .semantic_state()
                    .expect("the Gravity POC installs its orbital Semantic State");
                next_coordinator.reset_for_discontinuity(
                    &mut next_semantic_state,
                    "Mass Field contributors changed",
                );
                let masses = state
                    .point_masses(POINT_MASS_SCALE)
                    .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
                let anchored = state
                    .anchored_masses(POINT_MASS_SCALE)
                    .expect("the Gravity POC installs AnchoredMass Phenomena at Scale 0");
                state.publish_transition(
                    masses,
                    anchored,
                    next_semantic_state,
                    next_coordinator,
                    next_relations,
                )?;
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
    phenomenon: usf_core::phenomenon::PhenomenonId,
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
    Ok(PointMass::new(
        phenomenon,
        PointMassState {
            mass,
            position: parse_vector(
                "position",
                position
                    .ok_or_else(|| RuntimeError("missing PointMass field `position`".into()))?,
            )?,
            velocity: parse_vector(
                "velocity",
                velocity
                    .ok_or_else(|| RuntimeError("missing PointMass field `velocity`".into()))?,
            )?,
        },
    ))
}

fn parse_anchored_mass_properties(
    phenomenon: usf_core::phenomenon::PhenomenonId,
    properties: Vec<PhenomenonPropertyValue>,
) -> Result<AnchoredMass, RuntimeError> {
    let mut mass = None;
    let mut position = None;
    for property in properties {
        let property_id = property.id;
        match (property_id.as_str(), property.value) {
            (
                usf_poc::phenomena::ANCHORED_MASS_MASS_PROPERTY_ID,
                InspectableValue::Scalar(value),
            ) => {
                if mass.replace(value).is_some() {
                    return Err(RuntimeError("duplicate AnchoredMass field `mass`".into()));
                }
            }
            (
                usf_poc::phenomena::ANCHORED_MASS_POSITION_PROPERTY_ID,
                InspectableValue::Vector(value),
            ) => {
                if position.replace(value).is_some() {
                    return Err(RuntimeError(
                        "duplicate AnchoredMass field `position`".into(),
                    ));
                }
            }
            ("phenomenon", _) => {
                return Err(RuntimeError(
                    "Phenomenon identity is allocated by the POC".into(),
                ));
            }
            (
                usf_poc::phenomena::ANCHORED_MASS_MASS_PROPERTY_ID
                | usf_poc::phenomena::ANCHORED_MASS_POSITION_PROPERTY_ID,
                _,
            ) => {
                return Err(RuntimeError(format!(
                    "invalid AnchoredMass field `{property_id}`"
                )));
            }
            _ => {
                return Err(RuntimeError(format!(
                    "unknown AnchoredMass field `{property_id}`"
                )));
            }
        }
    }
    let mass =
        parse_mass(mass.ok_or_else(|| RuntimeError("missing AnchoredMass field `mass`".into()))?)?;
    let position = parse_vector(
        "position",
        position.ok_or_else(|| RuntimeError("missing AnchoredMass field `position`".into()))?,
    )?;
    Ok(AnchoredMass::new(
        phenomenon,
        AnchoredMassState { mass, position },
    ))
}

fn set_point_mass_property(
    body: &mut PointMass,
    property_id: &str,
    value: InspectableValue,
) -> Result<(), RuntimeError> {
    match (property_id, value) {
        (POINT_MASS_MASS_PROPERTY_ID, InspectableValue::Scalar(mass)) => {
            body.state_mut().mass = parse_mass(mass)?;
        }
        (POINT_MASS_POSITION_PROPERTY_ID, InspectableValue::Vector(position)) => {
            body.state_mut().position = parse_vector("position", position)?;
        }
        (POINT_MASS_VELOCITY_PROPERTY_ID, InspectableValue::Vector(velocity)) => {
            body.state_mut().velocity = parse_vector("velocity", velocity)?;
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

fn set_anchored_mass_property(
    mass: &mut AnchoredMass,
    property_id: &str,
    value: InspectableValue,
) -> Result<(), RuntimeError> {
    match (property_id, value) {
        (usf_poc::phenomena::ANCHORED_MASS_MASS_PROPERTY_ID, InspectableValue::Scalar(value)) => {
            mass.state_mut().mass = parse_mass(value)?;
        }
        (
            usf_poc::phenomena::ANCHORED_MASS_POSITION_PROPERTY_ID,
            InspectableValue::Vector(value),
        ) => {
            mass.state_mut().position = parse_vector("position", value)?;
        }
        (
            usf_poc::phenomena::ANCHORED_MASS_MASS_PROPERTY_ID
            | usf_poc::phenomena::ANCHORED_MASS_POSITION_PROPERTY_ID,
            _,
        ) => {
            return Err(RuntimeError(format!(
                "invalid AnchoredMass field `{property_id}`"
            )));
        }
        _ => {
            return Err(RuntimeError(format!(
                "unknown AnchoredMass property `{property_id}`"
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
    if type_name != OrbitalElements::TYPE_NAME {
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
    let property_values = OrbitalElements::PROPERTY_IDS
        .map(|name| take(name))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    if !values.is_empty() {
        return Err(RuntimeError("unknown orbital element field".into()));
    }
    let elements = OrbitalElements::from_property_values(
        property_values
            .try_into()
            .expect("the POC declares exactly six orbital properties"),
    );
    elements.is_valid().then_some(elements).ok_or_else(|| {
        RuntimeError("orbital elements must be finite and define an elliptic orbit".into())
    })
}
