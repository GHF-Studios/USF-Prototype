//! POC-specific projection of gravity state into runtime observation snapshots.

use usf_core::field::{FieldInstance, FieldRead};
use usf_runtime_workbench_api::{
    ComputedFieldSample, FieldEntrySnapshot, FieldSnapshot, InspectableValue, ObservationContext,
    PhenomenonPropertySnapshot, PhenomenonRepresentationTarget, PhenomenonSnapshot,
};

use usf_poc::{
    fields::{
        gravity::GravitationalField,
        mass::{MassField, MassSourceField},
    },
    gravity::{GravityError, PointMass, Vec3},
    phenomena::{
        ANCHORED_MASS_MASS_PROPERTY_ID, ANCHORED_MASS_POSITION_PROPERTY_ID, ANCHORED_MASS_TYPE_ID,
        AnchoredMassPhenomenon, MASS_A_ID, MASS_B_ID, POINT_MASS_MASS_PROPERTY_ID,
        POINT_MASS_POSITION_PROPERTY_ID, POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
        UNIVERSE_ID,
    },
};

pub(super) fn mass_field_snapshot(field: &FieldInstance<MassField>, scale: &str) -> FieldSnapshot {
    let entries = field
        .representation()
        .source_positions()
        .into_iter()
        .map(|position| {
            let value = field
                .sample(&position)
                .expect("installed Mass Field source locations are valid")
                .expect("Mass Field defines a value at every source location");
            FieldEntrySnapshot {
                address: format!("{:?}", position.0),
                value: InspectableValue::Scalar(value),
            }
        })
        .collect();
    FieldSnapshot {
        id: field.id().as_str().into(),
        scale: scale.into(),
        name: "Mass".into(),
        representation: "Analytical point-source field; source-address samples are enumerable"
            .into(),
        address_type: std::any::type_name::<Vec3>().into(),
        value_type: "f64".into(),
        entries,
    }
}

pub(super) fn phenomenon_snapshots(
    bodies: &[PointMass],
    anchored: &[AnchoredMassPhenomenon],
) -> Vec<PhenomenonSnapshot> {
    std::iter::once(PhenomenonSnapshot {
        id: UNIVERSE_ID,
        type_id: None,
        properties: Vec::new(),
        name: "Universe".into(),
        kind: "POC grouping root".into(),
        parent_id: None,
        representation_targets: Vec::new(),
    })
    .chain(bodies.iter().map(|body| PhenomenonSnapshot {
        id: body.id(),
        type_id: Some(POINT_MASS_TYPE_ID.into()),
        properties: point_mass_properties(body),
        name: point_mass_name(body.id()),
        kind: "Point mass".into(),
        parent_id: Some(UNIVERSE_ID),
        representation_targets: vec![PhenomenonRepresentationTarget {
            type_id: ANCHORED_MASS_TYPE_ID.into(),
            name: "Anchored mass".into(),
        }],
    }))
    .chain(anchored.iter().map(|mass| PhenomenonSnapshot {
        id: mass.id(),
        type_id: Some(ANCHORED_MASS_TYPE_ID.into()),
        properties: vec![
            PhenomenonPropertySnapshot {
                id: ANCHORED_MASS_MASS_PROPERTY_ID.into(),
                value: InspectableValue::Scalar(mass.state().mass),
            },
            PhenomenonPropertySnapshot {
                id: ANCHORED_MASS_POSITION_PROPERTY_ID.into(),
                value: InspectableValue::Vector(mass.state().position.0.to_vec()),
            },
        ],
        name: format!("Anchored mass {}", mass.id().get()),
        kind: "Anchored mass".into(),
        parent_id: Some(UNIVERSE_ID),
        representation_targets: vec![PhenomenonRepresentationTarget {
            type_id: POINT_MASS_TYPE_ID.into(),
            name: "Moving point mass".into(),
        }],
    }))
    .collect()
}

pub(super) fn point_mass_name(id: usf_core::phenomenon::PhenomenonId) -> String {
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
            value: InspectableValue::Scalar(body.state().mass),
        },
        PhenomenonPropertySnapshot {
            id: POINT_MASS_POSITION_PROPERTY_ID.into(),
            value: InspectableValue::Vector(body.state().position.0.to_vec()),
        },
        PhenomenonPropertySnapshot {
            id: POINT_MASS_VELOCITY_PROPERTY_ID.into(),
            value: InspectableValue::Vector(body.state().velocity.0.to_vec()),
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
    field: &Result<&FieldInstance<GravitationalField>, String>,
    address: &str,
    location: Vec<f64>,
    position: Result<Vec3, GravityError>,
    probe_id: Option<u64>,
) -> ComputedFieldSample {
    let result = position
        .map_err(|error| format!("{error:?}"))
        .and_then(|position| {
            field
                .as_ref()
                .map_err(Clone::clone)?
                .sample(&position)
                .map_err(|error| format!("{error:?}"))
                .and_then(|sample| {
                    sample.ok_or_else(|| format!("{:?}", GravityError::MissingMassSample))
                })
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
        description: "Sampled from the computed 3D gravitational interaction Field using the scalar mass Field derived from its authored mass-bearing Phenomenon contributors at this scale.".into(),
        address: address.into(),
        location,
        probe_id,
        result,
    }
}
