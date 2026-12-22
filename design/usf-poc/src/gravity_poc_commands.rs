//! POC-specific decoding and validation for runtime command payloads.

use std::collections::BTreeMap;

use usf_runtime_api::{InspectableValue, PhenomenonPropertyValue, RuntimeError};

use crate::{
    gravity::{PointMass, Vec3},
    orbit::OrbitalElements,
};

pub(super) fn parse_point_mass_properties(
    id: crate::phenomena::PhenomenonId,
    properties: Vec<PhenomenonPropertyValue>,
) -> Result<PointMass, RuntimeError> {
    if properties
        .iter()
        .any(|property| property.id == "phenomenon")
    {
        return Err(RuntimeError(
            "Phenomenon identity is allocated by the POC".into(),
        ));
    }
    let mut fields: Vec<_> = properties.into_iter().map(|p| (p.id, p.value)).collect();
    fields.push(("phenomenon".into(), InspectableValue::PhenomenonRef(id)));
    parse_point_mass(InspectableValue::Record {
        type_name: "PointMass".into(),
        fields,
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
        semi_major_axis: take("semi_major_axis")?,
        eccentricity: take("eccentricity")?,
        inclination: take("inclination")?,
        longitude_ascending_node: take("longitude_ascending_node")?,
        argument_periapsis: take("argument_periapsis")?,
        mean_anomaly: take("mean_anomaly")?,
    };
    if !values.is_empty() {
        return Err(RuntimeError("unknown orbital element field".into()));
    }
    elements.is_valid().then_some(elements).ok_or_else(|| {
        RuntimeError("orbital elements must be finite and define an elliptic orbit".into())
    })
}

pub(super) fn parse_point_mass(value: InspectableValue) -> Result<PointMass, RuntimeError> {
    let InspectableValue::Record { type_name, fields } = value else {
        return Err(RuntimeError("each PointMass value must be a record".into()));
    };
    if type_name != "PointMass" {
        return Err(RuntimeError(format!(
            "expected a PointMass record, found `{type_name}`"
        )));
    }
    let mut phenomenon = None;
    let mut mass = None;
    let mut position = None;
    let mut velocity = None;
    for (name, value) in fields {
        match (name.as_str(), value) {
            ("phenomenon", InspectableValue::PhenomenonRef(id)) => {
                if phenomenon.replace(id).is_some() {
                    return Err(RuntimeError(
                        "duplicate PointMass field `phenomenon`".into(),
                    ));
                }
            }
            ("mass", InspectableValue::Scalar(value)) => {
                if mass.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `mass`".into()));
                }
            }
            ("position", InspectableValue::Vector(value)) => {
                if position.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `position`".into()));
                }
            }
            ("velocity", InspectableValue::Vector(value)) => {
                if velocity.replace(value).is_some() {
                    return Err(RuntimeError("duplicate PointMass field `velocity`".into()));
                }
            }
            ("phenomenon" | "mass" | "position" | "velocity", _) => {
                return Err(RuntimeError(format!("invalid PointMass field `{name}`")));
            }
            _ => return Err(RuntimeError(format!("unknown PointMass field `{name}`"))),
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
    if !mass.is_finite() || mass <= 0.0 {
        return Err(RuntimeError(
            "PointMass mass must be finite and positive".into(),
        ));
    }
    Ok(PointMass {
        phenomenon: phenomenon
            .ok_or_else(|| RuntimeError("missing PointMass field `phenomenon`".into()))?,
        mass,
        position: vector("position", position)?,
        velocity: vector("velocity", velocity)?,
    })
}
