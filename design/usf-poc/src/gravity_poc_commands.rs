//! POC-specific decoding and validation for runtime command payloads.

use std::collections::BTreeMap;

use usf_runtime_api::{InspectableValue, PhenomenonPropertyValue, RuntimeError};

use crate::{
    gravity::{PointMass, Vec3},
    orbit::OrbitalElements,
    orbital::{
        ARGUMENT_PERIAPSIS_PROPERTY_ID, ECCENTRICITY_PROPERTY_ID, INCLINATION_PROPERTY_ID,
        LONGITUDE_ASCENDING_NODE_PROPERTY_ID, MEAN_ANOMALY_PROPERTY_ID,
        SEMI_MAJOR_AXIS_PROPERTY_ID,
    },
    phenomena::{
        POINT_MASS_MASS_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID,
        POINT_MASS_VELOCITY_PROPERTY_ID,
    },
};

pub(super) fn parse_point_mass_properties(
    phenomenon: crate::phenomena::PhenomenonId,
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
                )))
            }
        }
    }
    let vector = |name: &str, values: Option<Vec<f64>>| -> Result<Vec3, RuntimeError> {
        let values =
            values.ok_or_else(|| RuntimeError(format!("missing PointMass field `{name}`")))?;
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
    };
    let mass = mass.ok_or_else(|| RuntimeError("missing PointMass field `mass`".into()))?;
    if !mass.is_finite() || mass < 0.0 {
        return Err(RuntimeError(
            "PointMass mass must be finite and nonnegative".into(),
        ));
    }
    Ok(PointMass {
        phenomenon,
        mass,
        position: vector("position", position)?,
        velocity: vector("velocity", velocity)?,
    })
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
