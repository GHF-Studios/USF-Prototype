//! Host runtime commands translated into POC-specific validation and state changes.

use std::collections::BTreeMap;

use usf_core::runtime::{
    InspectableValue, PhenomenonPropertyValue, RuntimeCommand, RuntimeCommandOutcome, RuntimeError,
};

use super::PocUniverseState;
use crate::usf_content::universes::poc::POINT_MASS_SCALE;
use crate::{
    math::Vec3,
    orbit::mechanics::OrbitalElements,
    usf_content::{
        phenomena::point_mass::{
            PointMassBody, PointMassState, POINT_MASS_DENSITY_PROPERTY_ID,
            POINT_MASS_POSITION_PROPERTY_ID, POINT_MASS_RADIUS_PROPERTY_ID, POINT_MASS_TYPE_ID,
            POINT_MASS_VELOCITY_PROPERTY_ID,
        },
        semantic_states::orbit::ELEMENTS_PROPERTY_ID,
    },
};

pub(super) fn apply(
    state: &mut PocUniverseState,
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
                .expect("the Gravity POC installs PointMassBody Phenomena at Scale 0");
            if let Some(body) = candidate.iter_mut().find(|body| body.id() == phenomenon_id) {
                set_point_mass_property(body, &property_id, value)?;
                let sources = state.mass_sources();
                state.replace_masses(candidate, sources, None)?;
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
            "no representation change from PointMassBody is defined for `{type_id}`"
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
                .expect("the Gravity POC installs PointMassBody Phenomena at Scale 0");
            match type_id.as_str() {
                POINT_MASS_TYPE_ID => candidate.push(parse_point_mass_properties(id, properties)?),
                _ => return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`"))),
            }
            let mut sources = state.mass_sources();
            sources.set(id, true);
            state.replace_masses(candidate, sources, None)?;
            state.record_current_state();
            state.next_phenomenon_id = next_id;
            Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
        }
        RuntimeCommand::RemovePhenomenon { phenomenon_id } => {
            if crate::usf_content::phenomena::point_mass::is_permanent(phenomenon_id) {
                return Err(RuntimeError(
                    "Mass A and Mass B are permanent Phenomena".into(),
                ));
            }
            state.require_mass_phenomenon(phenomenon_id)?;
            let candidate = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMassBody Phenomena at Scale 0")
                .into_iter()
                .filter(|body| body.id() != phenomenon_id)
                .collect();
            let mut sources = state.mass_sources();
            sources.set(phenomenon_id, false);
            state.replace_masses(candidate, sources, None)?;
            state.record_current_state();
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::SetSemanticStateValue {
            semantic_state_id,
            subject,
            value,
        } => {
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
                super::semantic_state_projection::orbital_semantic_state_value(&semantic_state);
            let elements_value = orbital_elements_edit(&current_value, &value)?;
            let elements = parse_orbital_elements(elements_value)?;
            let masses = state
                .point_masses(POINT_MASS_SCALE)
                .expect("the Gravity POC installs PointMassBody Phenomena at Scale 0");
            if subject != super::observation::semantic_subject_snapshot(semantic_state.subject())
                || semantic_state.subject().pair().is_none()
            {
                return Err(RuntimeError(
                    "orbital semantic state edit subjects do not match the active pair".into(),
                ));
            }
            let prepared = state
                .transition_state()
                .prepare_element_edit(&masses, &semantic_state, elements)
                .map_err(|error| RuntimeError(error.to_string()))?;
            crate::execution::publish_transition(&mut state.runtime, prepared)
                .map_err(|error| RuntimeError(error.to_string()))?;
            state.record_current_state();
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::SetFieldValue { field_id, .. } => Err(RuntimeError(format!(
            "field `{field_id}` is not editable in this POC"
        ))),
        RuntimeCommand::SetFieldContribution {
            field_id,
            source_phenomenon_id,
            included,
        } => {
            state.require_mass_phenomenon(source_phenomenon_id)?;
            if field_id != crate::usf_content::fields::mass::MassField::DEFINITION_ID {
                return Err(RuntimeError(format!(
                    "Field `{field_id}` does not accept Mass Field contributions in this POC"
                )));
            }
            let mut next_sources = state.mass_sources();
            let changed = next_sources.set(source_phenomenon_id, included);
            if changed {
                let masses = state
                    .point_masses(POINT_MASS_SCALE)
                    .expect("the Gravity POC installs PointMassBody Phenomena at Scale 0");
                state.replace_masses(
                    masses,
                    next_sources,
                    Some("Mass Field contributions changed"),
                )?;
                state.record_current_state();
            }
            Ok(RuntimeCommandOutcome::Applied)
        }
        RuntimeCommand::DuplicateSequenceItem { .. } => Err(RuntimeError(
            "PointMassBody duplication requires CreatePhenomenon with copied properties".into(),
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
) -> Result<PointMassBody, RuntimeError> {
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
                    return Err(RuntimeError(
                        "duplicate PointMassBody field `position`".into(),
                    ));
                }
            }
            (POINT_MASS_VELOCITY_PROPERTY_ID, InspectableValue::Vector(value)) => {
                if velocity.replace(value).is_some() {
                    return Err(RuntimeError(
                        "duplicate PointMassBody field `velocity`".into(),
                    ));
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
                    "invalid PointMassBody field `{property_id}`"
                )));
            }
            _ => {
                return Err(RuntimeError(format!(
                    "unknown PointMassBody field `{}`",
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
    Ok(PointMassBody::new(
        phenomenon,
        PointMassState {
            radius,
            average_density,
            position: parse_vector(
                "position",
                position
                    .ok_or_else(|| RuntimeError("missing PointMassBody field `position`".into()))?,
            )?,
            velocity: parse_vector(
                "velocity",
                velocity
                    .ok_or_else(|| RuntimeError("missing PointMassBody field `velocity`".into()))?,
            )?,
        },
    ))
}

fn set_point_mass_property(
    body: &mut PointMassBody,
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
                "invalid PointMassBody field `{property_id}`"
            )));
        }
        _ => {
            return Err(RuntimeError(format!(
                "unknown PointMassBody property `{property_id}`"
            )));
        }
    }
    Ok(())
}

fn parse_vector(name: &str, values: Vec<f64>) -> Result<Vec3, RuntimeError> {
    let axes: [f64; 3] = values.try_into().map_err(|_| {
        RuntimeError(format!(
            "PointMassBody `{name}` must have exactly three coordinates"
        ))
    })?;
    if !axes.iter().all(|axis| axis.is_finite()) {
        return Err(RuntimeError(format!(
            "PointMassBody `{name}` coordinates must be finite"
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
