//! Runtime API command adaptation into POC-specific validation and state changes.

use std::collections::BTreeMap;

use crate::runtime_api::{
    InspectableValue, PhenomenonPropertyValue, RuntimeCommand, RuntimeCommandOutcome, RuntimeError,
};

use super::{GravityState, PreparedGravityTransition};
use usf_poc::bevy::gravity::POINT_MASS_SCALE;
use usf_poc::{
    gravity::{PointMass, Vec3},
    gravity_field_integration::mass_field_sources,
    orbit::OrbitalElements,
    orbital::ELEMENTS_PROPERTY_ID,
    phenomena::{
        PointMassState, POINT_MASS_DENSITY_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID,
        POINT_MASS_RADIUS_PROPERTY_ID, POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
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
                let contributors = state.mass_contributors();
                state.replace_masses(candidate, contributors, None)?;
                state.record_current_state();
            } else {
                return Err(RuntimeError(format!(
                    "unknown Phenomenon {}",
                    phenomenon_id.get()
                )));
            }
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::ReplacePhenomenonRepresentation {
            phenomenon_id: _,
            type_id,
        } => Err(RuntimeError(format!(
            "no representation change from PointMass is defined for `{type_id}`"
        ))),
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
            match type_id.as_str() {
                POINT_MASS_TYPE_ID => candidate.push(parse_point_mass_properties(id, properties)?),
                _ => return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`"))),
            }
            let mut contributors = state.mass_contributors();
            contributors.set(id, true);
            state.replace_masses(candidate, contributors, None)?;
            state.record_current_state();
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
            let mut contributors = state.mass_contributors();
            contributors.set(phenomenon_id, false);
            state.replace_masses(candidate, contributors, None)?;
            state.record_current_state();
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::SetSemanticStateValue {
            semantic_state_id,
            subject_ids,
            value,
        } => {
            let runtime = state.gravity_runtime();
            let coordinator = runtime.coordinator().clone();
            let contributors = runtime.mass_contributors().clone();
            let semantic_state = state
                .semantic_state()
                .expect("the Gravity POC installs its orbital Semantic State");
            if semantic_state_id != *semantic_state.id() {
                return Err(RuntimeError(format!(
                    "semantic state instance `{}` is not editable",
                    semantic_state_id.as_str()
                )));
            }
            let current_value =
                super::super::orbital_inspection::orbital_semantic_state_value(&semantic_state);
            let elements_value = orbital_elements_edit(&current_value, &value)?;
            let elements = parse_orbital_elements(elements_value)?;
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
            let sources = mass_field_sources(&masses, &contributors);
            let prepared = coordinator
                .prepare_element_edit(
                    &semantic_state,
                    &masses,
                    &usf_core::field::FieldId::new(usf_poc::fields::mass::MassField::DEFINITION_ID),
                    &sources,
                    state.definition.settings(),
                    elements,
                )
                .map_err(|error| RuntimeError(error.to_string()))?;
            state.publish_transition(PreparedGravityTransition {
                masses: prepared.masses,
                semantic_state: prepared.semantic_state,
                coordinator: prepared.coordinator,
                mass_contributors: contributors,
            })?;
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
            let mut next_contributors = state.mass_contributors();
            let changed = next_contributors.set(phenomenon_id, contributes);
            if changed {
                let masses = state
                    .point_masses(POINT_MASS_SCALE)
                    .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
                state.replace_masses(
                    masses,
                    next_contributors,
                    Some("Mass Field contributors changed"),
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

/// Accept the inspection contract's complete semantic record while allowing
/// this POC's command to edit only its orbital-elements property.
fn orbital_elements_edit(
    current: &InspectableValue,
    incoming: &InspectableValue,
) -> Result<InspectableValue, RuntimeError> {
    let InspectableValue::Record {
        type_name: current_type,
        fields: current_fields,
    } = current
    else {
        return Err(RuntimeError(
            "current orbital semantic state is not a record".into(),
        ));
    };
    let InspectableValue::Record {
        type_name: incoming_type,
        fields: incoming_fields,
    } = incoming
    else {
        return Err(RuntimeError("semantic state edits require a record".into()));
    };
    if current_type != incoming_type || current_fields.len() != incoming_fields.len() {
        return Err(RuntimeError(
            "semantic state structure cannot be changed".into(),
        ));
    }

    let mut elements = None;
    for ((current_name, current_value), (incoming_name, incoming_value)) in
        current_fields.iter().zip(incoming_fields)
    {
        if current_name != incoming_name {
            return Err(RuntimeError(
                "semantic state properties cannot be reordered or renamed".into(),
            ));
        }
        if current_name == ELEMENTS_PROPERTY_ID {
            elements = Some(incoming_value.clone());
        } else if current_value != incoming_value {
            return Err(RuntimeError(format!(
                "semantic state property `{current_name}` is read-only"
            )));
        }
    }
    elements.ok_or_else(|| RuntimeError("orbital semantic state has no elements property".into()))
}

pub(super) fn parse_point_mass_properties(
    phenomenon: usf_core::phenomenon::PhenomenonId,
    properties: Vec<PhenomenonPropertyValue>,
) -> Result<PointMass, RuntimeError> {
    let mut radius = None;
    let mut average_density = None;
    let mut position = None;
    let mut velocity = None;
    for property in properties {
        let property_id = property.id;
        match (property_id.as_str(), property.value) {
            (POINT_MASS_RADIUS_PROPERTY_ID, InspectableValue::Scalar(value)) => {
                if radius.replace(value).is_some() {
                    return Err(RuntimeError("duplicate sphere field `radius`".into()));
                }
            }
            (POINT_MASS_DENSITY_PROPERTY_ID, InspectableValue::Scalar(value)) => {
                if average_density.replace(value).is_some() {
                    return Err(RuntimeError(
                        "duplicate sphere field `average_density`".into(),
                    ));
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
                POINT_MASS_RADIUS_PROPERTY_ID
                | POINT_MASS_DENSITY_PROPERTY_ID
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
    let radius =
        parse_radius(radius.ok_or_else(|| RuntimeError("missing sphere field `radius`".into()))?)?;
    let average_density = parse_density(
        average_density
            .ok_or_else(|| RuntimeError("missing sphere field `average_density`".into()))?,
    )?;
    Ok(PointMass::new(
        phenomenon,
        PointMassState {
            radius,
            average_density,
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

fn set_point_mass_property(
    body: &mut PointMass,
    property_id: &str,
    value: InspectableValue,
) -> Result<(), RuntimeError> {
    match (property_id, value) {
        (POINT_MASS_RADIUS_PROPERTY_ID, InspectableValue::Scalar(radius)) => {
            body.state_mut().radius = parse_radius(radius)?;
        }
        (POINT_MASS_DENSITY_PROPERTY_ID, InspectableValue::Scalar(density)) => {
            body.state_mut().average_density = parse_density(density)?;
        }
        (POINT_MASS_POSITION_PROPERTY_ID, InspectableValue::Vector(position)) => {
            body.state_mut().position = parse_vector("position", position)?;
        }
        (POINT_MASS_VELOCITY_PROPERTY_ID, InspectableValue::Vector(velocity)) => {
            body.state_mut().velocity = parse_vector("velocity", velocity)?;
        }
        (POINT_MASS_RADIUS_PROPERTY_ID, _)
        | (POINT_MASS_DENSITY_PROPERTY_ID, _)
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

fn parse_radius(radius: f64) -> Result<f64, RuntimeError> {
    if radius.is_finite() && radius > 0.0 {
        Ok(radius)
    } else {
        Err(RuntimeError(
            "sphere radius must be finite and positive".into(),
        ))
    }
}

fn parse_density(density: f64) -> Result<f64, RuntimeError> {
    if density.is_finite() && density >= 0.0 {
        Ok(density)
    } else {
        Err(RuntimeError(
            "sphere average density must be finite and nonnegative".into(),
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
