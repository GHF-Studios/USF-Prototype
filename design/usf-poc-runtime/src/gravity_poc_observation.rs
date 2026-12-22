//! POC-specific projection of gravity state into runtime observation snapshots.

use usf::field::{FieldInstance, FieldRead};
use usf_runtime_api::{
    ComputedFieldSample, InspectableValue, ObservationContext, PhenomenonPropertySnapshot,
    PhenomenonSnapshot,
};

use usf_poc::{
    gravity::{GravitationalField, GravityError, PointMass, Vec3},
    gravity_field_integration::sample_unsoftened_field,
    phenomena::{
        MASS_A_ID, MASS_B_ID, POINT_MASS_MASS_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID,
        POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID, UNIVERSE_ID,
    },
};

pub(super) fn phenomenon_snapshots(bodies: &[PointMass]) -> Vec<PhenomenonSnapshot> {
    std::iter::once(PhenomenonSnapshot {
        id: UNIVERSE_ID,
        type_id: None,
        properties: Vec::new(),
        name: "Universe".into(),
        kind: "POC grouping root".into(),
        parent_id: None,
    })
    .chain(bodies.iter().map(|body| PhenomenonSnapshot {
        id: body.phenomenon,
        type_id: Some(POINT_MASS_TYPE_ID.into()),
        properties: point_mass_properties(body),
        name: point_mass_name(body.phenomenon),
        kind: "Point mass".into(),
        parent_id: Some(UNIVERSE_ID),
    }))
    .collect()
}

pub(super) fn point_mass_name(id: usf::phenomenon::PhenomenonId) -> String {
    match id {
        MASS_A_ID => "Mass A".into(),
        MASS_B_ID => "Mass B".into(),
        _ => format!("Mass {}", id.get()),
    }
}

pub(super) fn point_mass_properties(body: &PointMass) -> Vec<PhenomenonPropertySnapshot> {
    vec![
        PhenomenonPropertySnapshot {
            id: POINT_MASS_MASS_PROPERTY_ID.into(),
            value: InspectableValue::Scalar(body.mass),
        },
        PhenomenonPropertySnapshot {
            id: POINT_MASS_POSITION_PROPERTY_ID.into(),
            value: InspectableValue::Vector(body.position.0.to_vec()),
        },
        PhenomenonPropertySnapshot {
            id: POINT_MASS_VELOCITY_PROPERTY_ID.into(),
            value: InspectableValue::Vector(body.velocity.0.to_vec()),
        },
    ]
}

pub(super) fn probe_position(location: &[f64]) -> Result<Vec3, GravityError> {
    if location.len() != 3 {
        return Err(GravityError::InvalidSamplePosition);
    }
    let mut position = [0.0; 3];
    for (axis, coordinate) in location.iter().copied().take(3).enumerate() {
        position[axis] = coordinate;
    }
    Ok(Vec3(position))
}

pub(super) fn scale_address(context: &ObservationContext) -> String {
    context.scale.clone().unwrap_or_else(|| "0".into())
}

pub(super) fn computed_field_sample(
    field: &Result<FieldInstance<GravitationalField>, String>,
    sources: Option<&[PointMass]>,
    exact_pair: bool,
    gravitational_constant: f64,
    address: &str,
    location: Vec<f64>,
    position: Result<Vec3, GravityError>,
    probe_id: Option<u64>,
) -> ComputedFieldSample {
    let result = position
        .map_err(|error| format!("{error:?}"))
        .and_then(|position| {
            if exact_pair {
                sample_unsoftened_field(
                    sources.ok_or_else(|| "no masses available".to_string())?,
                    gravitational_constant,
                    position,
                )
                .map_err(|error| format!("{error:?}"))
            } else {
                field
                    .as_ref()
                    .map_err(Clone::clone)?
                    .sample(&position)
                    .map_err(|error| format!("{error:?}"))
                    .and_then(|sample| {
                        sample.ok_or_else(|| format!("{:?}", GravityError::MissingMassSample))
                    })
            }
        })
        .map(|sample| InspectableValue::Vector(sample.0.to_vec()));

    ComputedFieldSample {
        field_id: field
            .as_ref()
        .map_or(usf_poc::fields::gravity::GravitationalField::DEFINITION_ID, |field| {
                field.id().as_str()
            })
            .into(),
        source_field_id: Some(usf_poc::fields::mass::MassField::DEFINITION_ID.into()),
        field_name: "Gravitational acceleration".into(),
        description: "Sampled from the computed 3D gravitational interaction field using the scalar mass Field derived from PointMass Phenomena at this scale.".into(),
        address: address.into(),
        location,
        probe_id,
        result,
    }
}
